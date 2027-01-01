//! Transient pressure fronts owned by one server simulation. Distances are
//! face-connected water cells, not straight lines through solid terrain.
use crate::{hydraulics::Pos, world::Simulation};
use mod_api::ExplosionPrimeEvent;
use std::collections::{BTreeMap, BTreeSet};

pub const SURGE: u16 = 64;
const RANGE: u8 = 12;
type Water = BTreeMap<Pos, u8>;

// The first four neighbours carry horizontal surface motion. Submerged
// pressure can also travel vertically before it reaches an exposed face.
fn neighbours([x, y, z]: Pos) -> [Pos; 6] {
    [
        [x + 1, y, z],
        [x, y, z + 1],
        [x - 1, y, z],
        [x, y, z - 1],
        [x, y + 1, z],
        [x, y - 1, z],
    ]
}

#[derive(Default)]
pub struct Surges {
    pending: BTreeMap<Pos, u8>,
    waves: Vec<Wave>,
}

struct Wave {
    front: BTreeMap<Pos, u8>,
    reached: BTreeSet<Pos>,
}

// This listen-only hook follows explosion_start cancellation. Keep normal
// damage, knockback and block selection under control of the game.
pub fn prime(sim: &mut Simulation, dimension: &str, event: &ExplosionPrimeEvent) {
    if dimension != "minecraft:overworld"
        || !event.center.iter().all(|v| v.is_finite())
        || !event.radius.is_finite()
        || event.radius <= 0.0
        || sim.paused
        || sim.fault
    {
        return;
    }
    let p = event.center.map(|v| v.floor() as i32);
    if let Some(shore) = &mut sim.shore
        && shore.available()
        && shore.effects & SURGE != 0
        && let Some(i) = shore.local(p)
    {
        let height = (event.center[1] - f64::from(shore.origin[1])) as f32;
        shore.pool.blast(i, height, event.radius);
    }
    if !sim.waiting
        && sim
            .region
            .as_ref()
            .is_some_and(|r| r.enabled && r.effects & SURGE != 0 && r.contains(p))
    {
        let strength = (event.radius * 2.0).ceil().min(f32::from(RANGE)) as u8;
        sim.surges.seed(p, strength);
    }
}

impl Surges {
    // Simultaneous impulses in a cell combine, saturated at the maximum
    // lifetime. Even a chain explosion queues at most one entry per cell.
    fn seed(&mut self, p: Pos, strength: u8) {
        if strength == 0 {
            return;
        }
        let n = self.pending.entry(p).or_default();
        *n = n.saturating_add(strength).min(RANGE);
    }

    pub fn displacement(&mut self, displaced: &[(Pos, u8)]) {
        for &(p, units) in displaced {
            self.seed(p, units.div_ceil(2));
        }
    }

    pub fn advance(&mut self, water: &mut Water, open: &BTreeSet<Pos>, effects: u16) {
        if effects & SURGE == 0 {
            self.pending.clear();
            self.waves.clear();
            return;
        }
        if !self.pending.is_empty() {
            let mut front = BTreeMap::new();
            for (p, energy) in std::mem::take(&mut self.pending) {
                // An impact just above the surface, or a block which has
                // displaced its water, can touch adjacent fluid directly.
                if water.contains_key(&p) {
                    merge(&mut front, p, energy);
                } else {
                    for q in neighbours(p) {
                        if water.contains_key(&q) {
                            merge(&mut front, q, energy);
                        }
                    }
                }
            }
            self.waves.push(Wave {
                reached: front.keys().copied().collect(),
                front,
            });
        }
        // One front per solver pass, each losing one unit per pass.
        self.waves.retain_mut(|wave| wave.step(water, open));
    }
}

fn merge(front: &mut BTreeMap<Pos, u8>, p: Pos, energy: u8) {
    let n = front.entry(p).or_default();
    *n = (*n).max(energy);
}

impl Wave {
    fn step(&mut self, water: &mut Water, open: &BTreeSet<Pos>) -> bool {
        let mut next = BTreeMap::new();
        for (p, energy) in std::mem::take(&mut self.front) {
            let Some(&here) = water.get(&p) else { continue };
            if !open.contains(&p) {
                continue;
            }
            let adjacent = neighbours(p);
            let above = adjacent[4];
            let surface = here < 8 || (open.contains(&above) && !water.contains_key(&above));
            let mut exits = [[0; 3]; 4];
            let mut count = 0;
            for (i, q) in adjacent.into_iter().enumerate() {
                if self.reached.contains(&q) || !open.contains(&q) {
                    continue;
                }
                let Some(&there) = water.get(&q) else {
                    continue;
                };
                if energy > 1 {
                    merge(&mut next, q, energy - 1);
                }
                if !surface || i >= 4 {
                    continue;
                }
                // A saturated neighbour takes its crest in the open cell
                // above it. Never lift through a slab, ceiling or boundary.
                let mut to = q;
                if there == 8 {
                    to[1] += 1;
                    if !open.contains(&to) || water.get(&to) == Some(&8) {
                        continue;
                    }
                }
                exits[count] = to;
                count += 1;
            }
            if count == 0 {
                continue;
            }
            let mut left = here;
            let mut budget = energy.min(here);
            for (i, &q) in exits[..count].iter().enumerate() {
                let dst = water.entry(q).or_default();
                let amount = (8 - *dst).min(budget.div_ceil((count - i) as u8));
                if amount == 0 {
                    continue;
                }
                *dst += amount;
                budget -= amount;
                left -= amount;
                if budget == 0 {
                    break;
                }
            }
            if left == 0 {
                water.remove(&p);
            } else if left != here {
                water.insert(p, left);
            }
        }
        self.reached.extend(next.keys().copied());
        self.front = next;
        !self.front.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Region;

    #[test]
    fn attenuates_in_a_channel_and_leaves_the_far_pool_undisturbed() {
        let mut water = (0..8)
            .filter(|&x| x != 4)
            .map(|x| ([x, 0, 0], 4))
            .collect::<Water>();
        let open = water.keys().flat_map(|&p| [p, [p[0], 1, 0]]).collect();
        let mut surges = Surges::default();
        surges.seed([0, 0, 0], 4);
        for (i, expected) in [8, 7, 6].into_iter().enumerate() {
            surges.advance(&mut water, &open, SURGE);
            assert_eq!(water[&[i as i32 + 1, 0, 0]], expected);
            assert_eq!(water.values().copied().sum::<u8>(), 28);
            assert!(water.values().all(|n| (1..=8).contains(n)));
        }
        surges.advance(&mut water, &open, SURGE);
        assert!(surges.waves.is_empty());
        assert_eq!(water[&[5, 0, 0]], 4);
    }

    #[test]
    fn a_gate_closed_in_front_of_the_wave_stops_it() {
        let mut water = (0..6).map(|x| ([x, 0, 0], 3)).collect::<Water>();
        let mut open = water.keys().copied().collect::<BTreeSet<_>>();
        let mut surges = Surges::default();
        surges.seed([0, 0, 0], RANGE);
        surges.advance(&mut water, &open, SURGE);
        assert_eq!(water[&[1, 0, 0]], 6);
        open.remove(&[2, 0, 0]);
        surges.advance(&mut water, &open, SURGE);
        assert!(surges.waves.is_empty());
        assert_eq!(water[&[2, 0, 0]], 3);
        assert_eq!(water[&[3, 0, 0]], 3);
        assert_eq!(water.values().copied().sum::<u8>(), 18);
    }

    #[test]
    fn submerged_blast_lifts_a_crest_without_creating_water() {
        let mut sim = Simulation::default();
        let mut region = Region::new([-1, 0, 0], [1, 2, 0]).unwrap();
        region.effects |= SURGE;
        let open = region.cells().collect();
        sim.region = Some(region);
        let event = ExplosionPrimeEvent {
            center: [-0.5, 0.5, 0.5],
            radius: 4.0,
        };
        let mut water = Water::from([([-1, 0, 0], 8), ([-1, 1, 0], 8), ([0, 1, 0], 8)]);
        prime(&mut sim, "minecraft:the_nether", &event);
        assert!(sim.surges.pending.is_empty());
        prime(&mut sim, "minecraft:overworld", &event);
        sim.surges.advance(&mut water, &open, SURGE);
        assert!(!water.contains_key(&[0, 2, 0]));
        sim.surges.advance(&mut water, &open, SURGE);
        assert_eq!(water[&[0, 2, 0]], 7);
        assert_eq!(water.values().copied().sum::<u8>(), 24);
    }

    #[test]
    fn displacement_is_bounded_and_disabling_discards_pending_impulses() {
        let mut surges = Surges::default();
        let mut water = Water::from([([1, 0, 0], 4), ([2, 0, 0], 4)]);
        let open = water.keys().copied().collect();
        surges.displacement(&[([0, 0, 0], 4)]);
        surges.advance(&mut water, &open, SURGE);
        assert_eq!(water[&[2, 0, 0]], 6);
        surges.displacement(&[([0, 0, 0], 8); 512]);
        assert_eq!(surges.pending.len(), 1);
        surges.advance(&mut water, &open, 0);
        surges.advance(&mut water, &open, SURGE);
        assert_eq!(water[&[2, 0, 0]], 6);
    }
}
