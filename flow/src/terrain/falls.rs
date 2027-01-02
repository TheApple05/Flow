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
                                height: 1.,
                                units: 0,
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
    height: f64,
    units: u8,
}

#[derive(Clone, Copy)]
pub(crate) struct Spill {
    pub p: Pos,
    pub sides: u8,
    pub units: u8,
}

#[derive(Default)]
pub(crate) struct Falls {
    cells: Vec<Sample>,
    pub(crate) faces: Vec<PipelineQuad>,
    pub(crate) submitted: usize,
    pub(crate) nearby: usize,
    pub(crate) pours: usize,
    recent: std::collections::BTreeMap<Pos, (i64, Spill)>,
}

fn face(cell: &Sample, head: f64, side: usize, flags: u8) -> PipelineQuad {
    let [x, y, z] = cell.p;
    // Identical plane and winding to the translucent section face. Keep
    // horizontal phase continuous at the 256-block fold and between sides.
    let a = [[0, 0], [0, 1], [1, 1], [1, 0]];
    let [[u, v], [r, s]] = [a[side], a[(side + 1) % 4]];
    let corners = [[u, 1, v], [u, 0, v], [r, 0, s], [r, 1, s]];
    let base = (x + z).rem_euclid(256) as f32;
    // Full-height stock falling water uses the first band. The second
    // band carries partial finite cells and measured discharge in alpha.
    let band = if cell.units == 0 { 512. } else { 1024. };
    let opacity = if cell.units == 0 {
        255
    } else {
        u32::from(cell.units) * 255 / 8
    };
    let dy = |b| f64::from(b) * cell.height;
    PipelineQuad::new(
        corners.map(|[a, b, c]| [f64::from(x + a), f64::from(y) + dy(b), f64::from(z + c)]),
        corners.map(|[a, b, c]| {
            [
                base + (a + c) as f32 - band,
                (head - f64::from(y) - dy(b)) as f32 + 512. * f32::from(flags),
            ]
        }),
        (opacity << 24) | 0xffffff,
    )
}

impl Falls {
    // Regions step every four ticks. Bridge a missed draw but retire a
    // closed gate quickly. The scene owns the clock and resets on unload.
    pub(crate) fn receive(&mut self, now: i64, spills: &[Spill]) {
        for &s in spills {
            if self.recent.len() < 96 || self.recent.contains_key(&s.p) {
                self.recent.insert(s.p, (now, s));
            }
        }
    }

    fn expire(&mut self, now: i64) {
        self.recent
            .retain(|_, (t, _)| (0..=6).contains(&now.saturating_sub(*t)));
    }

    pub(crate) fn refresh(
        &mut self,
        host: &dyn ClientHost,
        level: LevelRef,
        now: i64,
        pos: [f64; 3],
        area: Option<Area>,
        radius: i32,
        style: u8,
        sun: f32,
        foam: bool,
    ) {
        self.nearby = 0;
        self.pours = 0;
        self.expire(now);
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
        for (_, s) in self.recent.values() {
            let [x, y, z] = s.p;
            if x.abs_diff(eye[0]) <= radius as u32
                && z.abs_diff(eye[2]) <= radius as u32
                && y.abs_diff(eye[1]) <= 24
                && area.is_none_or(|site| !site.excludes(s.p))
            {
                self.cells.push(Sample {
                    p: s.p,
                    sides: s.sides,
                    light: [0, 0],
                    height: 1.,
                    units: s.units,
                });
            }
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
            if state.block() != keys.water {
                return false;
            }
            let [x, y, z] = s.p;
            let falling = super::falling(state, || {
                level.fluid_state(host, s.p).is_some_and(|w| w.falling)
            });
            if falling != (s.units == 0) {
                return false;
            }
            if s.units != 0 {
                let above = [x, y + 1, z];
                let Some(block) = level.block(host, above) else {
                    return false;
                };
                if !keys.wet(block) {
                    let Some(fluid) = level.fluid_state(host, s.p) else {
                        return false;
                    };
                    s.height = f64::from(fluid.amount.min(8)) / 9.;
                    if s.height <= 0. {
                        return false;
                    }
                }
                s.light = [LightLayer::Sky, LightLayer::Block].map(|layer| {
                    level.brightness(host, layer, s.p).unwrap_or(0).clamp(0, 15) as u8
                });
            }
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
        let mut head = 0.;
        for c in &self.cells {
            let [x, y, z] = c.p;
            if last != Some([x, y + 1, z]) {
                head = f64::from(y) + c.height;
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
                    self.faces.push(face(c, head, i, flags));
                    self.pours += usize::from(c.units != 0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_spill_expires_and_joins_the_face_below_at_the_same_phase() {
        let mut falls = Falls::default();
        let top = Spill {
            p: [-2, 9, 1],
            sides: 4,
            units: 2,
        };
        falls.receive(81, &[top]);
        falls.expire(85);
        assert_eq!(falls.recent.len(), 1);
        falls.expire(88);
        assert!(falls.recent.is_empty());

        let upper = Sample {
            p: top.p,
            sides: top.sides,
            units: top.units,
            height: 0.25,
            light: [13, 1],
        };
        let lower = Sample {
            p: [-2, 8, 1],
            height: 1.,
            ..upper
        };
        falls.cells.extend([lower, upper]);
        falls.build(1, 0.25, true);
        assert_eq!(falls.pours, 2);
        let [a, b] = falls.faces.as_slice() else {
            unreachable!()
        };
        assert_eq!(a.corners[0][1], 9.25);
        assert_eq!(a.corners[1], b.corners[0]);
        assert_eq!(a.uv[1], b.uv[0]);
        assert_eq!(b.uv[1][1] - a.uv[0][1], 1.25);
        assert_eq!(a.color >> 24, 63);
        assert!(a.uv[0][0] < -600.);
    }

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
