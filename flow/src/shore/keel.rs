//! Follow the visible hull through the moving sheet. The stock renderer
//! masks the interior of a boat. A replacement model suppresses that mask.
//! A small patch of the sheet follows the timber down to the keel instead
//! of painting displaced water across the seats. No server water is removed.
use super::codec::Sample;
use super::hulls;
use crate::menu::Moment;
use crate::surf::{H, N, W};
use crate::surface::drift::plane_at;

#[derive(Clone, Copy)]
pub(super) struct Hull {
    pub position: [f64; 3],
    pub travel: [f32; 2],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub water: f32,
    pub blade: Option<usize>,
}

#[derive(Clone, Copy)]
struct Section {
    keel: [f32; 3],
    sin: f32,
    cos: f32,
    slope: [f32; 2],
    dry: f32,
    travel: [f32; 2],
}

impl Section {
    fn new(hull: Hull, origin: [f64; 3]) -> Self {
        let (sin, cos) = hull.yaw.sin_cos();
        // The same pivot and order as the kept model. Work in shore
        // coordinates so a long trip from spawn loses no precision.
        let mut keel = std::array::from_fn(|k| (hull.position[k] - origin[k]) as f32);
        let normal_y = hull.pitch.cos() * hull.roll.cos();
        keel[1] += 0.375 * (1. - 1. / normal_y.max(0.25));
        Self {
            keel,
            travel: hull.travel,
            sin,
            cos,
            slope: [-hull.roll.tan() / hull.pitch.cos(), hull.pitch.tan()],
            dry: ((1. - hull.water) / 0.36).clamp(0., 1.)
                * ((normal_y - 0.53) / 0.28).clamp(0., 1.),
        }
    }

    fn contact(&self, [x, y, z]: [f32; 3]) -> f32 {
        let dx = x - self.keel[0];
        let dz = z - self.keel[2];
        let across = dx * self.cos + dz * self.sin;
        let along = dz * self.cos - dx * self.sin;
        let bottom = self.keel[1] + self.slope[0] * across + self.slope[1] * along;
        let height = y - bottom;
        if !(0.0..1.04).contains(&height) {
            return y;
        }
        // The floor is half a block wide on each side. The side rail
        // projects another eighth, with its lower edge 3/16 above the keel.
        // Turn the well up inside the timber, not out in the open water.
        let q = [across.abs() - 0.46, along.abs() - 0.82];
        let outside = (q[0].max(0.).powi(2) + q[1].max(0.).powi(2)).sqrt();
        let d = outside + q[0].max(q[1]).min(0.) - 0.16;
        if d >= 0.60 {
            return y;
        }
        let wash = ((1.04 - height) / 0.29).clamp(0., 1.) * self.dry;
        let ramp = |s: f32| {
            let t = s.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let rail = 0.21 * ramp((d + 0.29) / 0.16);
        let inside = 1. - ramp((d + 0.16) / 0.21);
        // The coarse block supporting a local driver can sit below the
        // continuous surface. Join the dry rail to that surface across
        // part of a block. At the measured 0.737 depth the former sharp
        // edge hid the wood. A breaking crest still sweeps over the boat.
        let shoulder = 1. - ramp((d - 0.036) / 0.564);
        let drawdown = (height - 0.39).clamp(0., 0.38) * shoulder;
        let sink = drawdown + (height - drawdown - rail).max(0.) * inside;

        // Raise a low pressure ridge on the advancing side. Its support
        // ends inside the refined patch so stationary neighbours still
        // share the two edges of the original sheet.
        let mut rise = 0.;
        if outside > 0. && height > 0.04 {
            let right = q[0].max(0.) * across.signum() / outside;
            let forward = q[1].max(0.) * along.signum() / outside;
            let dx = self.cos * right - self.sin * forward;
            let dz = self.sin * right + self.cos * forward;
            let approach = self.travel[0] * dx + self.travel[1] * dz;
            let bow = ramp(approach * 5.) * 0.085;
            let taper = 1. - ramp((d - 0.075).abs() / 0.245);
            rise = (0.012 + bow) * taper * ramp((d + 0.11) / 0.15);
        }
        y + (rise - sink) * wash
    }
}

struct Dip {
    point: [f64; 3],
    stamp: Moment,
    direction: u16,
}

impl Dip {
    fn new(point: [f64; 3], b: &Section, side: usize) -> Self {
        // The pull is mostly aft, slightly outboard. Save that bearing at
        // entry, independent of subsequent changes to the boat's heading.
        let out = if side == 0 { 0.28 } else { -0.28 };
        let [x, z] = [b.sin + out * b.cos, -b.cos + out * b.sin]
            .map(|v| (15.5 + 14.9 * v).round().clamp(0., 31.) as u16);
        Self {
            point,
            stamp: Moment::now(),
            direction: x | (z << 5),
        }
    }

    fn encode(&self, origin: [i32; 3]) -> [f32; 4] {
        let [x, y, z] = std::array::from_fn(|k| (self.point[k] - f64::from(origin[k])) as f32);
        // Five bits per axis leave at least 14 fractional bits for age.
        // Never round up to the next direction in the last frame.
        let age = (self.stamp.elapsed().as_secs_f32() / LIFETIME).min(0.9999);
        [x, y, z, f32::from(self.direction) + age]
    }
}

// Each touched cell names at most the 24 boats the fleet can track.
// An empty scene has no cell table to clear and no per-vertex work.
#[derive(Default)]
pub(super) struct Contacts {
    boats: Vec<Section>,
    cells: Vec<u32>,
    strokes: Vec<Dip>,
    pub(super) entries: u32,
}

pub(super) const STROKES: usize = 4;
const LIFETIME: f32 = 2.6;
const DIV: usize = 6;
const ROW: usize = DIV + 1;
type Quad = [[f32; 3]; 4];
type UV = [[f32; 2]; 4];

impl Contacts {
    #[inline]
    pub fn empty(&self) -> bool {
        self.boats.is_empty()
    }

    // Share the interpolated section that actually cut this frame's water.
    // The two vectors replace a stale axis-aligned reflection proxy in the
    // existing actor budget. Keep orientation in the keel basis.
    pub(super) fn sections(&self) -> impl ExactSizeIterator<Item = [[f32; 4]; 2]> + '_ {
        self.boats.iter().map(|b| {
            let [x, y, z] = b.keel;
            // Eight bits of dryness and two seven-bit velocity codes fit
            // exactly in one f32. Travel is measured per tick. Encode a
            // block per second as eight increments. A stopped boat is 64.
            let [u, v] = b.travel.map(|d| (d * 160.).round().clamp(-63., 63.) + 64.);
            let packed = (b.dry * 255.).round() + 256. * (u + 128. * v);
            [[x, y, z, packed], [b.sin, b.cos, b.slope[0], b.slope[1]]]
        })
    }

    // A dip stays in the water after the oar and the boat have moved on.
    // Keep the hit in world coordinates. Only the small offset gets rounded.
    fn dip(&mut self, b: &Section, side: usize, origin: [f64; 3], cells: &[Sample]) {
        let [x, y, z] = b.keel;
        let [px, pz] = crate::vessel::blade([x, z], [-b.sin, b.cos], side);
        if b.dry <= 0. || !(0.0..W as f32).contains(&px) || !(0.0..H as f32).contains(&pz) {
            return;
        }
        let water = cells[pz as usize * W + px as usize];
        if !crate::vessel::touches(water.depth, water.height - y) {
            return;
        }
        let at = [px, water.height, pz];
        let world = std::array::from_fn(|k| origin[k] + f64::from(at[k]));
        if self.strokes.len() == STROKES {
            self.strokes.remove(0);
        }
        self.entries = self.entries.saturating_add(1);
        self.strokes.push(Dip::new(world, b, side));
    }

    pub(super) fn strokes(&self, origin: [i32; 3]) -> impl ExactSizeIterator<Item = [f32; 4]> + '_ {
        self.strokes.iter().map(move |dip| dip.encode(origin))
    }

    pub fn observe(&mut self, origin: [f64; 3], detailed: bool, cells: &[Sample]) {
        self.boats.clear();
        self.strokes
            .retain(|dip| detailed && dip.stamp.elapsed().as_secs_f32() < LIFETIME);
        hulls::take_drawn(|h| {
            if detailed {
                let boat = Section::new(h, origin);
                if let Some(side) = h.blade {
                    self.dip(&boat, side, origin, cells);
                }
                self.add(boat);
            }
        });
    }

    fn add(&mut self, hull: Section) {
        let [x, _, z] = hull.keel;
        // The box, apron, and the largest allowed horizontal corner lean.
        const R: f32 = 1.87;
        if hull.dry <= 0.
            || self.boats.len() >= crate::vessel::MAX
            || x < -R
            || x >= W as f32 + R
            || z < -R
            || z >= H as f32 + R
        {
            return;
        }
        if self.boats.is_empty() {
            self.cells.resize(N, 0);
            self.cells.fill(0);
        }
        let bit = 1u32 << self.boats.len();
        self.boats.push(hull);
        for j in (z - R) as usize..((z + R).ceil() as usize).min(H) {
            for i in (x - R) as usize..((x + R).ceil() as usize).min(W) {
                self.cells[j * W + i] |= bit;
            }
        }
    }

    pub fn refine(&self, i: usize, corners: Quad, mut draw: impl FnMut(Quad, UV)) -> bool {
        if self.boats.is_empty() || self.cells[i] == 0 {
            return false;
        }
        let mut points = [[0.; 3]; ROW * ROW];
        let mut changed = false;
        let mut uv = [[0.; 2]; ROW * ROW];
        for k in 0..points.len() {
            let u = (k % ROW) as f32 / DIV as f32;
            let v = (k / ROW) as f32 / DIV as f32;
            // Match the two original triangles, including both sloping
            // sides. Neighbouring cells therefore share their edge.
            let a = if v > u { 1 } else { 3 };
            // Interpolate the two edges in cell space. Adjacent tiles
            // evaluate shared samples in the same direction, even at
            // fractions like 1/6 that are inexact in binary.
            let p = std::array::from_fn(|axis| {
                let from = corners[0][axis];
                let mid = corners[a][axis];
                let first = if u.max(v) == 1. {
                    mid
                } else {
                    from + (mid - from) * u.max(v)
                };
                first + (corners[2][axis] - mid) * u.min(v)
            });
            let mut mask = self.cells[i];
            let mut y = p[1];
            while mask != 0 {
                let next = self.boats[mask.trailing_zeros() as usize].contact(p);
                // A dry interior wins over another boat's pressure ridge.
                y = if y < p[1] || next < p[1] {
                    y.min(next)
                } else {
                    y.max(next)
                };
                mask &= mask - 1;
            }
            points[k] = [p[0], y, p[2]];
            changed |= y != p[1];
            uv[k] = [(i % W) as f32 + u, (i / W) as f32 + v];
        }
        if !changed {
            return false;
        }
        for j in 0..DIV {
            for x in 0..DIV {
                let a = j * ROW + x;
                let indices = [a, a + ROW, a + ROW + 1, a + 1];
                draw(indices.map(|k| points[k]), indices.map(|k| uv[k]));
            }
        }
        true
    }

    pub fn level(&self, i: usize, corners: Quad, x: f32, z: f32) -> Option<f32> {
        let mut h = None;
        if self.refine(i, corners, |quad, _| {
            if h.is_none() {
                h = plane_at(quad, x, z);
            }
        }) {
            h
        } else {
            plane_at(corners, x, z)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hull(yaw: f32, water: f32, roll: f32) -> Section {
        let base = [18_000_000., 56., -18_000_000.];
        Section::new(
            Hull {
                position: [base[0] + 4.75, base[1] + 2.5, base[2] + 5.5],
                travel: [0.; 2],
                yaw,
                water,
                roll,
                pitch: 0.,
                blade: None,
            },
            base,
        )
    }
    fn tile(x: usize) -> Quad {
        // Both sides query the same sloping sheet at a shared vertex.
        let point = |x: usize, z: f32| {
            let x = x as f32;
            [x, 3.2 - 0.03 * (x - 4.) - 0.04 * (z - 5.), z]
        };
        [
            point(x, 5.),
            point(x, 6.),
            point(x + 1, 6.),
            point(x + 1, 5.),
        ]
    }
    #[test]
    fn interior_is_clear_without_drying_a_swamped_hull_or_the_neighbouring_lake() {
        let h = hull(0., 0., 0.);
        assert_eq!(h.contact([4.75, 3.22, 5.5]), 2.5);
        assert_eq!(h.contact([4.75, 3.65, 5.5]), 3.65);
        assert_eq!(h.contact([4.75, 2.40, 5.5]), 2.40);
        assert_eq!(h.contact([6., 3.22, 5.5]), 3.22);
        assert_eq!(hull(0., 1., 0.).contact([4.75, 3.22, 5.5]), 3.22);
        assert_eq!(hull(0., 0., 1.05).contact([4.75, 3.22, 5.5]), 3.22);
        let bow = [4.75, 3.22, 6.1];
        assert!(h.contact(bow) + 0.13 < hull(std::f32::consts::FRAC_PI_2, 0., 0.).contact(bow));
    }

    #[test]
    fn the_recovered_rail_stays_visible_while_the_surrounding_wave_keeps_its_height() {
        let mut boat = hull(0., 0., 0.);
        let y = 2.5 + 0.737;
        let at = |b: &Section, d: f32| b.contact([4.75 + 0.62 + d, y, 5.5]);
        let surface = at(&boat, 0.);
        assert!(surface > 2.8 && surface < 2.95);
        assert!(surface < at(&boat, 0.29) && at(&boat, 0.29) < y);
        assert_eq!(at(&boat, 0.61), y);
        boat.dry = 0.;
        assert_eq!(at(&boat, 0.), y);
        assert_eq!(hull(0., 0., 0.).contact([5.37, 3.56, 5.5]), 3.56);
    }

    #[test]
    fn the_bow_rises_ahead_of_the_moving_hull_and_the_sheet_stays_level_beyond_it() {
        let still = hull(0., 0., 0.);
        let mut moving = still;
        moving.travel[1] = 0.21;
        let ahead = [4.75, 2.82, 6.56];
        let astern = [4.75, 2.82, 4.44];
        assert!(moving.contact(ahead) > still.contact(ahead) + 0.07);
        assert_eq!(moving.contact(astern), still.contact(astern));
        assert_eq!(moving.contact([4.75, 2.82, 6.92]), 2.82);
        assert_eq!(moving.contact([4.75, 2.82, 5.5]), 2.5);
    }

    #[test]
    fn only_a_drawn_wet_section_can_bend_the_bow_reflection() {
        let mut c = Contacts::default();
        c.add(hull(0., 1., 0.));
        assert_eq!(c.sections().len(), 0);
        let mut moving = hull(0.34, 0.1, -0.17);
        moving.travel = [0.15, -0.025];
        c.add(moving);
        c.add(hull(0., 0., 0.));
        let mut sections = c.sections();
        let [position, shape] = sections.next().unwrap();
        let code = position[3] as u32;
        assert_eq!([code & 255, (code >> 8) & 127, code >> 15], [255, 88, 60]);
        assert_eq!(
            shape,
            [moving.sin, moving.cos, moving.slope[0], moving.slope[1]]
        );
        assert_eq!(sections.next().unwrap()[0][3] as u32 >> 8, 64 + (64 << 7));
    }

    #[test]
    fn a_swinging_blade_pushes_behind_and_outward_on_each_side() {
        let origin = [0; 3];
        let mut b = hull(0., 0., 0.);
        for turn in 0..16 {
            (b.sin, b.cos) = (turn as f32 * std::f32::consts::TAU / 16.).sin_cos();
            for side in 0..2 {
                let hit = Dip::new([0.; 3], &b, side);
                let code = hit.encode(origin)[3] as u32;
                let x = ((code & 31) as f32 - 15.5) / 14.9;
                let z = ((code >> 5) as f32 - 15.5) / 14.9;
                assert!(x * b.sin - z * b.cos > 0.94);
                let across = x * b.cos + z * b.sin;
                assert!((if side == 0 { across } else { -across }) > 0.22);
            }
        }
    }

    #[test]
    fn a_paddle_trail_needs_water_and_stays_at_the_station_where_it_was_made() {
        let mut c = Contacts::default();
        let origin = [18_000_000, 56, -18_000_000];
        let mut water = vec![Sample::default(); N];
        let mut b = hull(0., 0., 0.);
        c.dip(&b, 0, origin.map(f64::from), &water);
        assert_eq!(c.strokes(origin).len(), 0);
        let wet = &mut water[6 * W + 5];
        wet.height = 2.8;
        wet.depth = 1.0;
        c.dip(&b, 0, origin.map(f64::from), &water);
        c.dip(&b, 1, origin.map(f64::from), &water);
        b.keel[2] += 3.;
        c.add(b);
        let mut hits = c.strokes(origin);
        let [x, y, z, _] = hits.next().unwrap();
        assert_eq!(c.entries, 1);
        assert!((x - 5.99).abs() < 0.001 && (z - 6.01).abs() < 0.001 && (y - 2.8).abs() < 0.001);
        assert!(hits.next().is_none());
    }

    #[test]
    fn waterline_queries_and_contacts_share_the_seam_for_two_tilted_boats() {
        let mut c = Contacts::default();
        c.add(hull(0.65, 0., 0.12));
        let mut other = hull(0., 0.2, -0.19);
        other.keel[0] += 1.36;
        c.add(other);
        let i = W * 5 + 4;
        assert!(c.level(i, tile(4), 4.75, 5.5).unwrap() < 2.52);
        for lean in [0., 0.1875, -0.1875] {
            let [mut left, mut right] = [tile(4), tile(5)];
            left[2][0] += lean;
            right[1][0] += lean;
            assert_eq!([left[3], left[2]], [right[0], right[1]]);
            for v in 0..=16 {
                let t = v as f32 / 16.;
                let (x, z) = (5. + lean * t, 5. + t);
                let a = c.level(i, left, x, z).unwrap();
                let b = c.level(i + 1, right, x, z).unwrap();
                assert!((a - b).abs() < 1e-5, "lean {lean} at {t}: {a} vs {b}");
            }
        }
        let mut count = 0;
        assert!(c.refine(i, tile(4), |vs, uv| {
            // No travel in this case. Only the 12 mm meniscus can rise.
            for [x, y, z] in vs {
                let original = 3.2 - 0.03 * (x - 4.) - 0.04 * (z - 5.);
                assert!(y <= original + 0.012001 && y > 2.2);
            }
            assert_eq!(vs.map(|p| [p[0], p[2]]), uv);
            count += 1;
        }));
        assert_eq!(count, DIV * DIV);
        assert!(!c.refine(i + 7, tile(11), |_, _| panic!("unrelated column")));
        c.boats.clear();
        assert!(!c.refine(i, tile(4), |_, _| panic!("stale hull")));
    }
}
