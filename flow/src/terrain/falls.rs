//! Exposed falling water in an ordinary world, including caves under land.
//! Section workers report locations only. The client validates them against
//! loaded blocks before adding any moving highlights to the terrain faces.
use super::{Area, COLUMNS, KEYS, SIDES, VIEW_OVERWORLD};
use mod_api::*;
use std::collections::HashMap;
use std::sync::atomic::Ordering;

type Pos = [i32; 3];
const SECTIONS: usize = 2048;
const HINTS: usize = 128;

#[derive(Default)]
pub(super) struct Index(HashMap<Pos, Vec<Hint>>);

#[derive(Clone, Copy)]
pub(super) struct Hint {
    local: [u8; 3],
    sides: u8,
    light: [u8; 2],
}

impl Hint {
    pub(super) fn collect(out: &mut Vec<Self>, local: Pos, sides: u8, light: [u8; 2]) {
        if sides != 0 && out.len() < HINTS {
            out.push(Self {
                local: local.map(|v| v as u8),
                sides,
                light,
            });
        }
    }
}

impl Index {
    pub(super) fn sections(&self) -> usize {
        self.0.len()
    }
    pub(super) fn replace(&mut self, origin: Pos, cells: Vec<Hint>) {
        let key = origin.map(|v| v >> 4);
        if cells.is_empty() {
            self.0.remove(&key);
        } else if self.0.len() < SECTIONS || self.0.contains_key(&key) {
            self.0.insert(key, cells);
        }
    }

    pub(super) fn forget(&mut self, [x, z]: [i32; 2]) {
        if !self.0.is_empty() {
            for y in -4..20 {
                self.0.remove(&[x, y, z]);
            }
        }
    }

    fn near(&self, out: &mut Vec<Sample>, [x, y, z]: Pos, r: i32, area: Option<Area>) {
        if self.0.is_empty() || !(-128..=383).contains(&y) {
            return;
        }
        for i in (x - r) >> 4..=(x + r) >> 4 {
            for j in (y - 24) >> 4..=(y + 40) >> 4 {
                for k in (z - r) >> 4..=(z + r) >> 4 {
                    let Some(hints) = self.0.get(&[i, j, k]) else {
                        continue;
                    };
                    for cell in hints {
                        let [a, b, c] = cell.local.map(i32::from);
                        let p = [i * 16 + a, j * 16 + b, k * 16 + c];
                        if (p[0] - x).abs() <= r
                            && (p[2] - z).abs() <= r
                            && (y - 24..=y + 40).contains(&p[1])
                            && area.is_none_or(|site| !site.excludes(p))
                        {
                            out.push(Sample {
                                p,
                                sides: cell.sides,
                                light: cell.light,
                            });
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Sample {
    p: Pos,
    sides: u8,
    light: [u8; 2],
}

#[derive(Default)]
pub(crate) struct Falls {
    cells: Vec<Sample>,
    pub(crate) faces: Vec<PipelineQuad>,
    pub(crate) submitted: usize,
    pub(crate) nearby: usize,
}

fn face([x, y, z]: Pos, head: i32, side: usize, flags: u8) -> PipelineQuad {
    // Identical plane and winding to the translucent section face. Keep
    // horizontal phase continuous at the 256-block fold and between sides.
    let a = [[0, 0], [0, 1], [1, 1], [1, 0]];
    let [[u, v], [r, s]] = [a[side], a[(side + 1) % 4]];
    let corners = [[u, 1, v], [u, 0, v], [r, 0, s], [r, 1, s]];
    let base = (x + z).rem_euclid(256) as f32;
    PipelineQuad::new(
        corners.map(|[a, b, c]| [x + a, y + b, z + c].map(f64::from)),
        corners.map(|[a, b, c]| {
            [
                base + (a + c) as f32 - 512.,
                (head - y - b) as f32 + 512. * f32::from(flags),
            ]
        }),
        0xffffffff,
    )
}

impl Falls {
    pub(crate) fn refresh(
        &mut self,
        host: &dyn ClientHost,
        level: LevelRef,
        pos: [f64; 3],
        area: Option<Area>,
        radius: i32,
        style: u8,
        sun: f32,
        foam: bool,
    ) {
        self.nearby = 0;
        self.cells.clear();
        self.faces.clear();
        if !VIEW_OVERWORLD.load(Ordering::Acquire) || radius == 0 {
            return;
        }
        let Some(keys) = KEYS.get() else { return };
        let eye = pos.map(|v| v.floor() as i32);
        if let Ok(m) = COLUMNS.lock() {
            m.falls.near(&mut self.cells, eye, radius, area);
        }
        self.nearby = self.cells.len();
        let limit = radius.clamp(1, 16) as usize * 16;
        if self.cells.len() > limit {
            self.cells.select_nth_unstable_by_key(limit, |s| {
                let [x, y, z] = std::array::from_fn(|i| s.p[i] - eye[i]);
                (x * x + z * z + y * y / 4, s.p)
            });
            self.cells.truncate(limit);
        }
        // A delayed mesh job or an edit can leave an obsolete hint. Never
        // turn a source, a standing pool or a closed face into a waterfall.
        self.cells.retain_mut(|s| {
            let Some(state) = level.block_state(host, s.p) else {
                return false;
            };
            if state.block() != keys.water
                || !super::falling(state, || {
                    level.fluid_state(host, s.p).is_some_and(|w| w.falling)
                })
            {
                return false;
            }
            let [x, y, z] = s.p;
            for (k, [u, v]) in SIDES.into_iter().enumerate() {
                if s.sides & (1 << k) != 0
                    && !level
                        .block(host, [x + u, y, z + v])
                        .is_some_and(|b| keys.air.contains(&b))
                {
                    s.sides &= !(1 << k);
                }
            }
            s.sides != 0
        });
        self.build(style, sun, foam);
    }

    fn build(&mut self, style: u8, sun: f32, foam: bool) {
        let daylight = (0.6 + (sun * std::f32::consts::TAU).sin() * 1.5).clamp(0.22, 1.);
        self.cells
            .sort_unstable_by_key(|s| (s.p[0], s.p[2], -s.p[1]));
        let mut last = None;
        let mut head = 0;
        for c in &self.cells {
            let [x, y, z] = c.p;
            if last != Some([x, y + 1, z]) {
                head = y + 1;
            }
            last = Some(c.p);
            let [sky, lamp] = c.light;
            let light = ((daylight * f32::from(sky)).round() as u8)
                .max(lamp)
                .min(15);
            let flags =
                light * 4 + u8::from(style == 2) + 64 * u8::from(style == 3) + 2 * u8::from(foam);
            for i in 0..4 {
                if c.sides & (1 << i) != 0 {
                    self.faces.push(face(c.p, head, i, flags));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_boundaries_do_not_restart_a_falling_sheet() {
        let mut m = Index::default();
        for (y, local) in [(16, 0), (0, 15)] {
            let mut hints = Vec::new();
            Hint::collect(&mut hints, [15, local, 0], 3, [0, 11]);
            m.replace([-16, y, -16], hints);
        }
        let mut f = Falls::default();
        m.near(&mut f.cells, [0, 21, -13], 8, None);
        f.build(2, 0.25, true);
        assert_eq!(f.faces.len(), 4);
        let [a, _, b, _] = f.faces.as_slice() else {
            unreachable!()
        };
        assert_eq!(a.corners[1], b.corners[0]);
        assert_eq!(a.uv[1], b.uv[0]);
        assert_eq!(b.uv[1][1] - a.uv[0][1], 2.);
        assert!(a.uv[0][0] < -64.);
        m.forget([-1, -1]);
        assert!(m.0.is_empty());
    }

    #[test]
    fn a_gap_restarts_the_head_and_managed_water_has_no_duplicate() {
        let mut m = Index::default();
        let mut h = Vec::new();
        for y in [0, 2, 3] {
            Hint::collect(&mut h, [3, y, 1], 1, [14, 0]);
        }
        m.replace([0, 32, 0], h);
        let region = Area {
            min: [0, 35, 0],
            max: [7, 38, 2],
            water_y: 36,
            lip: None,
            reach: [0; 32],
        };
        let mut f = Falls::default();
        m.near(&mut f.cells, [3, 34, 1], 8, Some(region));
        f.build(1, 0.25, false);
        assert_eq!(f.faces.len(), 2);
        assert_eq!(f.faces[0].uv[0], f.faces[1].uv[0]);
        assert_eq!(f.faces[0].corners[0][1], 35.);
        m.replace([0, 32, 0], Vec::new());
        assert!(m.0.is_empty());
    }
}
