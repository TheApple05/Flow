//! Stock boats take the highest fluid contact across their entire box.
//! A single thin crest above the rail engages underwater gravity on the
//! driver's machine. Server pushes cannot correct a locally driven boat.
//! Limit only the coarse collision surface, never the waves or bilge.
use crate::surf::{Column, H, MAX_BED, MIN_BED, N, UNIT, W};

const OPEN: i8 = i8::MAX;
const RELEASED: i8 = OPEN - 1;

#[derive(Clone)]
pub(super) struct Rails {
    limit: Box<[i8]>,
    pub priority: Vec<usize>,
}

impl Default for Rails {
    fn default() -> Self {
        Self {
            limit: vec![OPEN; N].into_boxed_slice(),
            priority: Vec::new(),
        }
    }
}

impl Rails {
    pub fn begin(&mut self) {
        // Keep a departed footprint eligible for a one-eighth repair
        // even if this frame runs out of normal projection budget.
        for i in self.priority.drain(..) {
            self.limit[i] = RELEASED;
        }
    }

    pub fn reopen(&mut self, center: usize) {
        // Saves retain the last block projection and the hull's center
        // cell. Any of its eight neighbors could be under a 1.375-wide
        // boat. Reconcile those cells once, even if the player logged off.
        let (x, z) = (center % W, center / W);
        for row in z.saturating_sub(1)..=(z + 1).min(H - 1) {
            for col in x.saturating_sub(1)..=(x + 1).min(W - 1) {
                self.limit[row * W + col] = RELEASED;
            }
        }
    }

    pub fn cover(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        // A free surface uses ninths for contact height and eighths
        // for stored volume. Leave half a level for one network tick.
        let rail = hi[1] - 0.5 / 9.;
        if !(MIN_BED as f32..MAX_BED as f32).contains(&rail) {
            return;
        }
        let y = rail.floor();
        let cap = 8 * y as i8 + ((rail - y) * 9.).floor() as i8;
        let range =
            |axis: usize, size| (lo[axis].floor() as usize)..(hi[axis].ceil() as usize).min(size);
        for z in range(2, H) {
            for x in range(0, W) {
                let i = z * W + x;
                if self.limit[i] >= RELEASED {
                    self.priority.push(i);
                }
                self.limit[i] = self.limit[i].min(cap);
            }
        }
    }

    pub fn target(&self, i: usize, c: &Column, old: i32) -> Option<i32> {
        let bed = c.bed * 8;
        let water = (bed + c.mass / (UNIT / 8)).min(MAX_BED * 8);
        let cap = i32::from(self.limit[i]);
        // Leave actual breakers, deep immersion and shallow beds alone.
        // Even at the cap, keep the last wet layer under the boat.
        let next = if cap > bed && water - cap <= 3 {
            water.min(cap)
        } else {
            water
        };
        // Six ninths support a resting keel only 0.30 above the block.
        // The rail can then admit seven, but the normal one-eighth
        // tolerance would leave it stranded at six indefinitely.
        let rise = self.limit[i] < RELEASED && old < next && next <= cap;
        (next != old
            && ((next - old).abs() >= 2
                || rise
                || c.mass == 0
                || old == bed
                || old > cap
                || self.limit[i] == RELEASED))
            .then_some(next)
    }

    pub fn settled(&mut self, i: usize) {
        if self.limit[i] == RELEASED {
            self.limit[i] = OPEN;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn water(eighths: i32) -> Column {
        Column {
            bed: -2,
            mass: (16 + eighths) * (UNIT / 8),
            ..Column::default()
        }
    }

    #[test]
    fn crossing_the_cell_boundary_keeps_a_dry_rail_clear_then_restores_the_crest() {
        // Y 62.46935 and Z 11.627 at the multiplayer failure. The stock
        // rail sat only 32 mm above the edge of a source at Y 62.
        let mut r = Rails::default();
        let y = -0.53065;
        r.cover([0.946, y, 10.939], [2.321, y + 0.5625, 12.314]);
        let crest = water(1);
        for z in 10..=12 {
            for x in 0..=2 {
                let i = z * W + x;
                assert_eq!(r.target(i, &crest, 1), Some(0));
                assert_eq!(r.target(i, &crest, 0), None);
            }
        }
        let edge = 12 * W + 2;
        assert_eq!(r.target(edge + 1, &crest, 1), None);
        r.begin();
        r.begin(); // restore must survive a missed budget
        assert_eq!(r.target(edge, &crest, 0), Some(1));
        r.settled(edge);
        assert_eq!(r.target(edge, &water(2), 1), None);
    }

    #[test]
    fn a_driver_can_rise_from_the_six_eighths_recorded_at_the_landing() {
        // The nine liquid masses in the stopped alpha.53 world. The
        // surface the driver received had six ninths in every top block.
        let mut rails = Rails::default();
        let x = 16.54089;
        let z = 23.59112;
        let cells = [
            12381, 12410, 12108, 12572, 13357, 12589, 12573, 16834, 16473,
        ];
        // Begin at the recorded seat, then check the next equilibrium
        // on a 7/9 surface. Never expose liquid above the available mass.
        let mut old = [-2; 9];
        for y in [-0.70142, -0.58785] {
            rails.begin();
            rails.cover(
                [x - 0.6875, y, z - 0.6875],
                [x + 0.6875, y + 0.5625, z + 0.6875],
            );
            assert_eq!(rails.priority.len(), 9);
            for (j, mass) in cells.into_iter().enumerate() {
                let i = (22 + j / 3) * W + 15 + j % 3;
                let c = Column {
                    bed: if j < 7 { -3 } else { -4 },
                    mass,
                    ..Column::default()
                };
                let new = rails.target(i, &c, old[j]).unwrap_or(old[j]);
                let available = c.bed * 8 + mass / (UNIT / 8);
                assert_eq!(new, (old[j] + 1).min(available));
                old[j] = new;
            }
        }
        assert_eq!(old, [0, 0, -1, 0, 0, 0, 0, 0, 0]);
        // Keep the one-level tolerance for ordinary water and don't
        // force a rise through a rail that is still too low.
        let i = 22 * W + 15;
        assert_eq!(rails.target(i, &water(1), 0), None);
        assert_eq!(rails.target(0, &water(0), -1), None);
    }

    #[test]
    fn shared_contact_respects_the_lower_rail_and_never_drains_a_shallow_bed() {
        let mut r = Rails::default();
        r.cover([-0.3, -0.6, -0.6], [1., -0.04, 1.]);
        r.cover([0., -0.2, 0.], [1.5, 0.36, 1.3]);
        assert_eq!(r.priority.len(), 4);
        assert_eq!(r.target(0, &water(2), 2), Some(0));
        assert_eq!(r.target(1, &water(2), 2), None);
        let shoal = Column {
            mass: UNIT / 4,
            ..Column::default()
        };
        assert_eq!(r.target(0, &shoal, 2), None);
        assert_eq!(r.target(0, &water(6), 6), None);
        assert_eq!(r.target(0, &water(-2), -2), None);
    }
}
