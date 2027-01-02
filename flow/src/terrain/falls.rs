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
                                cap: [1.; 4],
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
    cap: [f32; 4],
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
    pub(crate) validated: [usize; 3],
    pub(crate) pours: usize,
    recent: std::collections::BTreeMap<Pos, (i64, Spill)>,
}

// A falling face meets exactly the same two upper corners as the
// terrain. Use current, loaded neighbours, including one across a
// section boundary. A full column cannot be pulled down by a thin one.
fn spill_cap(
    host: &dyn ClientHost,
    level: LevelRef,
    keys: super::Keys,
    p: Pos,
    sides: u8,
) -> Option<[f32; 4]> {
    let height = |q: Pos| {
        let [x, y, z] = q;
        if keys.wet(level.block_state(host, [x, y + 1, z])?.block()) {
            return Some(1.);
        }
        let f = level.fluid_state(host, q)?;
        if f.falling {
            Some(1.)
        } else {
            (f.amount > 0).then_some(f64::from(f.amount.min(8)) / 9.)
        }
    };
    let own = height(p)?;
    if own >= 1. {
        return Some([1.; 4]);
    }
    let [x, y, z] = p;
    let mut cap = [own as f32; 4];
    for (k, [dx, dz]) in [[-1, -1], [-1, 1], [1, 1], [1, -1]].into_iter().enumerate() {
        if sides & ((1 << k) | (1 << ((k + 3) % 4))) == 0 {
            continue;
        }
        let mut edge = super::WaterCorner::default();
        edge.water(own);
        for [i, j] in [[dx, 0], [0, dz], [dx, dz]] {
            let q = [x + i, y, z + j];
            let Some(b) = level.block_state(host, q).map(|s| s.block()) else {
                continue;
            };
            if keys.wet(b) {
                if let Some(h) = height(q) {
                    edge.water(h);
                }
            } else if keys.air.contains(&b)
                && let Some(under) = level.block_state(host, [x + i, y - 1, z + j])
                && !keys.wet(under.block())
                && !keys.air.contains(&under.block())
            {
                edge.dry_bed();
            }
        }
        cap[k] = edge.level() as f32;
    }
    Some(cap)
}

fn face(cell: &Sample, head: f64, side: usize, flags: u8) -> PipelineQuad {
    let [x, y, z] = cell.p;
    // Identical plane and winding to the translucent section face. Keep
    // horizontal phase continuous at the 256-block fold and between sides.
    let a = [[0, 0], [0, 1], [1, 1], [1, 0]];
    let [[u, v], [r, s]] = [a[side], a[(side + 1) % 4]];
    let h = f64::from(cell.cap[side]);
    let end = f64::from(cell.cap[(side + 1) % 4]);
    let corners = [(u, h, v), (u, 0., v), (r, 0., s), (r, end, s)];
    let base = (x + z).rem_euclid(256) as f32;
    // Full-height stock falling water uses the first band. The second
    // band carries partial finite cells and measured discharge in alpha.
    let band = if cell.units == 0 { 512. } else { 1024. };
    let opacity = if cell.units == 0 {
        255
    } else {
        u32::from(cell.units) * 255 / 8
    };
    PipelineQuad::new(
        corners.map(|(a, b, c)| [f64::from(x + a), f64::from(y) + b, f64::from(z + c)]),
        corners.map(|(a, b, c)| {
            [
                base + (a + c) as f32 - band,
                (head - f64::from(y) - b) as f32 + 512. * f32::from(flags),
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
        self.validated = [0; 3];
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
                    cap: [1.; 4],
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
        let [mut wet, mut matched, mut open] = [0usize; 3];
        self.cells.retain_mut(|s| {
            let Some(state) = level.block_state(host, s.p) else {
                return false;
            };
            if state.block() != keys.water {
                return false;
            }
            wet += 1;
            let falling = super::falling(state, || {
                level.fluid_state(host, s.p).is_some_and(|w| w.falling)
            });
            if falling != (s.units == 0) {
                return false;
            }
            matched += 1;
            let [x, y, z] = s.p;
            for (k, [u, v]) in SIDES.into_iter().enumerate() {
                if s.sides & (1 << k) != 0
                    && !level
                        .block_state(host, [x + u, y, z + v])
                        .is_some_and(|b| keys.air.contains(&b.block()))
                {
                    s.sides &= !(1 << k);
                }
            }
            if s.sides == 0 {
                return false;
            }
            open += 1;
            if s.units != 0 {
                let Some(cap) = spill_cap(host, level, *keys, s.p, s.sides) else {
                    return false;
                };
                s.cap = cap;
                s.light = [LightLayer::Sky, LightLayer::Block].map(|layer| {
                    level.brightness(host, layer, s.p).unwrap_or(0).clamp(0, 15) as u8
                });
            }
            true
        });
        self.validated = [wet, matched, open];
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
                head = f64::from(y) + f64::from(c.cap.into_iter().fold(0., f32::max));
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
            cap: [0.25; 4],
            light: [13, 1],
        };
        let lower = Sample {
            p: [-2, 8, 1],
            cap: [1.; 4],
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
    fn finite_spill_rides_the_two_sloping_edges_and_joins_the_face_below() {
        let cell = Sample {
            p: [15, 31, -1],
            sides: 4,
            cap: [1., 1., 0.375, 0.75],
            units: 4,
            light: [15, 0],
        };
        let low = Sample {
            p: [15, 30, -1],
            cap: [1.; 4],
            ..cell
        };
        let mut falls = Falls::default();
        falls.cells.extend([low, cell]);
        falls.build(1, 0.25, true);
        let [a, b] = falls.faces.as_slice() else {
            unreachable!()
        };
        assert_eq!(a.corners[0], [16., 31.375, 0.]);
        assert_eq!(a.corners[3], [16., 31.75, -1.]);
        for (i, j) in [(1, 0), (2, 3)] {
            assert_eq!(a.corners[i], b.corners[j]);
            assert_eq!(a.uv[i], b.uv[j]);
        }
        assert_eq!(a.uv[0][1] - a.uv[3][1], 0.375);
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
