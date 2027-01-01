//! Event-driven, finite water in a loaded world. The queue stores positions,
//! never volumes. Each pass reads the current blocks, so an unloaded chunk,
//! a rejected write or a bucket edit cannot replay a stale water snapshot.

use super::hydraulics::{self, Pos};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const TILE: i32 = 4;
const MAX_TILES: usize = 256;
const MAX_READS: usize = 512;
const RADIUS: u8 = 12;
const RETRIES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    Water(u8),
    Solid,
    /// A live, checked ocean inlet. It is never part of the mutable water.
    Ocean,
    /// A legacy falling state, unregistered sea or other externally owned cell.
    Protected,
    /// Unloaded or temporarily unavailable. Outside build height is Solid.
    Missing,
}

/// Sparse wet maps in eighths. Commit their diff together or roll it back.
/// A waiting batch has no edits. Equal maps require no writes.
#[derive(Default)]
pub struct Batch {
    pub before: BTreeMap<Pos, u8>,
    pub after: BTreeMap<Pos, u8>,
    /// Count only when the corresponding diff commits.
    pub supplied: u64,
    pub returned: u64,
    pub waiting: bool,
}

#[derive(Default)]
struct Work {
    seeds: BTreeSet<Pos>,
    retries: u8,
}

#[derive(Default)]
pub struct Catchment {
    queue: VecDeque<Pos>,
    // A subset of the FIFO. Keep an active front moving even while
    // unrelated natural updates arrive across the rest of the world.
    moving: VecDeque<Pos>,
    work: BTreeMap<Pos, Work>,
}

fn tile(p: Pos) -> Pos {
    p.map(|v| v.div_euclid(TILE))
}

pub(crate) fn faces([x, y, z]: Pos) -> [Pos; 6] {
    [
        [x, y.saturating_sub(1), z],
        [x.saturating_sub(1), y, z],
        [x.saturating_add(1), y, z],
        [x, y, z.saturating_sub(1)],
        [x, y, z.saturating_add(1)],
        [x, y.saturating_add(1), z],
    ]
}

impl Catchment {
    /// Wake the water at or touching a block edit or scheduled water tick.
    /// False means a new tile could not fit. Keep vanilla refill suppressed,
    /// leave the blocks intact and retry the event later. A tile holds at
    /// most 64 different positions, including repeated activity at its edges.
    pub fn wake(&mut self, p: Pos) -> bool {
        let key = tile(p);
        if !self.work.contains_key(&key) {
            if self.queue.len() == MAX_TILES {
                return false;
            }
            self.queue.push_back(key);
        }
        let work = self.work.entry(key).or_default();
        work.seeds.insert(p);
        work.retries = 0;
        true
    }

    pub fn prioritize(&mut self, p: Pos) {
        let key = tile(p);
        if self.work.contains_key(&key) && !self.moving.contains(&key) {
            self.moving.push_back(key);
        }
    }

    /// Four active passes then one oldest-first pass. A five-pass cycle
    /// samples all four horizontal sweep phases under sustained load.
    fn next_tile(&mut self, phase: u64) -> Option<Pos> {
        if !phase.is_multiple_of(5)
            && let Some(next) = self.moving.pop_front()
        {
            let index = self
                .queue
                .iter()
                .position(|&k| k == next)
                .expect("active tile");
            self.queue.remove(index)
        } else {
            let key = self.queue.pop_front()?;
            if let Some(index) = self.moving.iter().position(|&k| k == key) {
                self.moving.remove(index);
            }
            Some(key)
        }
    }

    pub fn positions(&self) -> impl Iterator<Item = Pos> + '_ {
        self.work.values().flat_map(|w| w.seeds.iter().copied())
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Run one queued tile. Follow connected wet faces, stopping at dry land,
    /// protected cells, 12 face crossings or 512 unique reads. Up to two
    /// additional dry faces are checked within that budget for a spill.
    /// A cut face is sealed. Changed positions wake their own neighborhoods, so a
    /// stream can travel farther than one scan without loading ahead of it.
    pub fn advance(&mut self, phase: u64, read: impl FnMut(Pos) -> Cell) -> Batch {
        let Some(key) = self.next_tile(phase) else {
            return Batch::default();
        };
        let mut work = self.work.remove(&key).expect("queued catchment");
        let batch = scan(&work.seeds, phase, read);
        let changes = batch
            .before
            .keys()
            .chain(batch.after.keys())
            .copied()
            .filter(|p| batch.before.get(p) != batch.after.get(p))
            .collect::<BTreeSet<_>>();

        // Reserve all follow-ups before proposing any edits. A saturated
        // queue cannot commit half a movement or strand the other endpoint.
        let new_tiles = changes
            .iter()
            .copied()
            .map(tile)
            .filter(|k| !self.work.contains_key(k))
            .collect::<BTreeSet<_>>();
        if batch.waiting || self.pending() + new_tiles.len() > MAX_TILES {
            if work.retries < RETRIES {
                work.retries += 1;
                self.queue.push_back(key);
                self.work.insert(key, work);
            }
            // After bounded retries sleep until a fresh chunk or block event.
            return Batch {
                waiting: true,
                ..Batch::default()
            };
        }
        for p in changes {
            let admitted = self.wake(p);
            debug_assert!(admitted);
            self.prioritize(p);
        }
        batch
    }
}

fn scan(seeds: &BTreeSet<Pos>, phase: u64, mut read: impl FnMut(Pos) -> Cell) -> Batch {
    let mut seen = BTreeSet::new();
    let mut open = BTreeSet::new();
    let mut before = BTreeMap::new();
    let mut shore = BTreeSet::new();
    let mut frontier = VecDeque::new();
    for &p in seeds {
        frontier.push_back((p, 0));
    }
    // Start on both sides of an edited gate even if the edit itself is solid.
    for &p in seeds {
        frontier.extend(faces(p).map(|q| (q, 1)));
    }
    while let Some((p, distance)) = frontier.pop_front() {
        if seen.len() == MAX_READS {
            break;
        }
        if !seen.insert(p) {
            continue;
        }
        match read(p) {
            Cell::Air => {
                open.insert(p);
            }
            Cell::Water(n @ 1..=8) => {
                open.insert(p);
                before.insert(p, n);
                if distance < RADIUS {
                    frontier.extend(faces(p).map(|q| (q, distance + 1)));
                }
            }
            Cell::Ocean => {
                // Only the four surface neighbors may exchange water. Never
                // tunnel under a gate or through an unloaded boundary.
                shore.extend(faces(p)[1..5].iter().copied());
            }
            Cell::Missing => {
                return Batch {
                    waiting: true,
                    ..Batch::default()
                };
            }
            Cell::Solid | Cell::Protected | Cell::Water(_) => {}
        }
    }
    if before.is_empty() && shore.is_empty() {
        return Batch::default();
    }

    // Inspect only air for the lip and drop ahead of a spill. Never import
    // another body of water through an air gap. Keep this lookahead inside
    // the same read budget as the wet search.
    let air: Vec<_> = open
        .iter()
        .copied()
        .filter(|p| !before.contains_key(p))
        .collect();
    let mut dry = |p: Pos| {
        if seen.len() < MAX_READS && seen.insert(p) && read(p) == Cell::Air {
            open.insert(p);
        }
        open.contains(&p) && !before.contains_key(&p)
    };
    for &p in &air {
        dry(faces(p)[0]);
    }
    if before.values().any(|&n| n == 1) {
        for p in air {
            for &q in &faces(p)[1..5] {
                if dry(q) {
                    dry(faces(q)[0]);
                }
            }
        }
    }
    let mut batch = Batch {
        after: before.clone(),
        before,
        ..Batch::default()
    };
    hydraulics::step(&mut batch.after, &open, phase);
    // Two eighths per exposed face cell. Multiple inlets sharing a cell
    // cannot multiply its rate. Only draw back excess above a full column.
    for p in shore.intersection(&open) {
        let above = faces(*p)[5];
        let amount = batch.after.get(p).copied().unwrap_or_default();
        if let Some(excess) = batch.after.get(&above).copied() {
            if amount == 8 {
                let out = excess.min(2);
                if out == excess {
                    batch.after.remove(&above);
                } else {
                    batch.after.insert(above, excess - out);
                }
                batch.returned += u64::from(out);
            }
        } else if amount < 8 {
            let input = (8 - amount).min(2);
            batch.after.insert(*p, amount + input);
            batch.supplied += u64::from(input);
        }
    }
    batch
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(world: &mut BTreeMap<Pos, u8>, batch: Batch) {
        let volume = |map: &BTreeMap<Pos, u8>| map.values().copied().map(u64::from).sum::<u64>();
        assert_eq!(
            volume(&batch.before) + batch.supplied,
            volume(&batch.after) + batch.returned
        );
        for (p, old) in batch.before {
            assert_eq!(world.remove(&p), Some(old));
        }
        for (p, new) in batch.after {
            assert!((1..=8).contains(&new));
            assert_eq!(world.insert(p, new), None);
        }
    }

    #[test]
    fn a_dry_gate_can_open_to_the_ocean_and_close_on_a_finite_pond() {
        let gate = [1, 62, 0];
        let pond = [2, 62, 0];
        let mut sim = Catchment::default();
        let mut world = BTreeMap::new();
        let mut incoming = 0;
        for t in 0..20 {
            if t == 0 || t == 1 {
                sim.wake(gate);
            }
            let batch = sim.advance(t, |p| match p {
                [0, 62, 0] => Cell::Ocean,
                _ if p == gate && t == 0 => Cell::Solid,
                _ if p == gate || p == pond => {
                    world.get(&p).copied().map_or(Cell::Air, Cell::Water)
                }
                _ => Cell::Solid,
            });
            if t == 0 {
                assert_eq!(batch.supplied, 0);
            }
            if t == 1 {
                assert_eq!(batch.supplied, 2);
            }
            incoming += batch.supplied;
            apply(&mut world, batch);
        }
        assert!(world[&pond] >= 7);
        assert_eq!(
            incoming,
            world.values().copied().map(u64::from).sum::<u64>()
        );
        // Remove the gate's water independently, then install a solid dam.
        // A bucket taken inland after closure must not be replenished.
        world.remove(&gate);
        world.insert(pond, 3);
        sim.wake(gate);
        let closed = sim.advance(20, |p| match p {
            [0, 62, 0] => Cell::Ocean,
            _ if p == pond => Cell::Water(3),
            _ => Cell::Solid,
        });
        assert_eq!((closed.supplied, closed.returned), (0, 0));
        apply(&mut world, closed);
        assert_eq!(world, BTreeMap::from([(pond, 3)]));
    }

    #[test]
    fn the_ocean_only_accepts_excess_from_an_open_full_column() {
        let mut sim = Catchment::default();
        let mut world = BTreeMap::from([([1, 62, 0], 8), ([1, 63, 0], 3)]);
        sim.wake([1, 62, 0]);
        for (phase, expected) in [2, 1, 0].into_iter().enumerate() {
            let batch = sim.advance(phase as u64, |p| match p {
                [0, 62, 0] => Cell::Ocean,
                [1, 62..=63, 0] => world.get(&p).copied().map_or(Cell::Air, Cell::Water),
                _ => Cell::Solid,
            });
            assert_eq!((batch.supplied, batch.returned), (0, expected));
            apply(&mut world, batch);
        }
        assert_eq!(world, BTreeMap::from([([1, 62, 0], 8)]));
    }

    #[test]
    fn a_blocked_or_unloaded_sea_face_has_no_exchange() {
        for obstruction in [Cell::Solid, Cell::Protected, Cell::Missing] {
            let mut sim = Catchment::default();
            sim.wake([1, 62, 0]);
            let batch = sim.advance(0, |p| match p {
                [0, 62, 0] => Cell::Ocean,
                [1, 62, 0] => obstruction,
                [1, 63, 0] => Cell::Water(5),
                _ => Cell::Solid,
            });
            assert_eq!((batch.supplied, batch.returned), (0, 0));
            assert_eq!(batch.before, batch.after);
            assert_eq!(batch.waiting, obstruction == Cell::Missing);
        }
    }

    #[test]
    fn a_bucket_at_sea_level_cannot_create_a_permanent_supply() {
        let mut sim = Catchment::default();
        sim.wake([1, 62, 0]);
        let batch = sim.advance(0, |p| match p {
            [0, 62, 0] => Cell::Water(8),
            [1, 62, 0] => Cell::Air,
            _ => Cell::Solid,
        });
        assert_eq!((batch.supplied, batch.returned), (0, 0));
        assert_eq!(
            batch.after,
            BTreeMap::from([([0, 62, 0], 4), ([1, 62, 0], 4)])
        );
    }

    #[test]
    fn a_quiet_pool_sleeps_until_a_terrain_edit_opens_the_gate() {
        let mut sim = Catchment::default();
        let mut world = BTreeMap::from([([-2, 0, 7], 8), ([-1, 0, 7], 7)]);
        let channel = |p: Pos, world: &BTreeMap<Pos, u8>| {
            if p[1] == 0 && p[2] == 7 && (-2..=2).contains(&p[0]) {
                world.get(&p).copied().map_or(Cell::Air, Cell::Water)
            } else {
                Cell::Solid
            }
        };
        for _ in 0..1000 {
            assert!(sim.wake([-2, 0, 7]));
        }
        assert_eq!(sim.pending(), 1);
        let closed = sim.advance(0, |p| {
            if p == [0, 0, 7] {
                Cell::Solid
            } else {
                channel(p, &world)
            }
        });
        assert_eq!(closed.before, closed.after);
        assert_eq!(sim.pending(), 0);
        sim.advance(1, |_| panic!("idle simulation read the world"));

        assert!(sim.wake([0, 0, 7]));
        for phase in 2..50 {
            let batch = sim.advance(phase, |p| channel(p, &world));
            apply(&mut world, batch);
        }
        assert_eq!(
            world,
            (-2..=2).map(|x| ([x, 0, 7], 3)).collect::<BTreeMap<_, _>>()
        );
        assert_eq!(sim.pending(), 0);
    }

    #[test]
    fn a_long_drop_pauses_at_an_unloaded_gap_then_resumes_from_the_blocks() {
        let mut sim = Catchment::default();
        let top = [4, 28, 9];
        let mut world = BTreeMap::from([(top, 8)]);
        assert!(sim.wake(top));
        let shaft = |p: Pos, world: &BTreeMap<Pos, u8>| {
            if p[0] == 4 && p[2] == 9 && (-20..=28).contains(&p[1]) {
                world.get(&p).copied().map_or(Cell::Air, Cell::Water)
            } else {
                Cell::Solid
            }
        };
        let mut waits = 0;
        for phase in 0..100 {
            let batch = sim.advance(phase, |p| {
                if p == [4, 0, 9] {
                    Cell::Missing
                } else {
                    shaft(p, &world)
                }
            });
            if batch.waiting {
                waits += 1;
            }
            apply(&mut world, batch);
        }
        assert!(waits > 0);
        assert_eq!(sim.pending(), 0);
        assert_eq!(world, BTreeMap::from([([4, 1, 9], 8)]));
        // A bucket removed part of the water during the gap. Only the new
        // amount may continue, even though the previous pass had read eight.
        world.insert([4, 1, 9], 5);
        assert!(sim.wake([4, 0, 9]));
        for phase in 100..180 {
            let batch = sim.advance(phase, |p| shaft(p, &world));
            apply(&mut world, batch);
        }
        assert_eq!(world, BTreeMap::from([([4, -20, 9], 5)]));
        assert_eq!(sim.pending(), 0);
    }

    #[test]
    fn legacy_falls_and_sea_boundaries_are_never_donors_or_receivers() {
        let mut sim = Catchment::default();
        sim.wake([0, 0, 0]);
        let batch = sim.advance(0, |p| match p {
            [0, 0, 0] => Cell::Water(8),
            [-1, 0, 0] => Cell::Air,
            [1, 0, 0] | [0, -1, 0] => Cell::Protected,
            [2, 0, 0] | [0, -2, 0] => panic!("search crossed protected water"),
            _ => Cell::Solid,
        });
        assert_eq!(batch.before, BTreeMap::from([([0, 0, 0], 8)]));
        assert_eq!(
            batch.after,
            BTreeMap::from([([-1, 0, 0], 4), ([0, 0, 0], 4)])
        );
    }

    #[test]
    fn a_large_body_has_a_bounded_read_set_and_no_spurious_motion() {
        let mut sim = Catchment::default();
        sim.wake([0, 0, 0]);
        let mut seen = BTreeSet::new();
        let batch = sim.advance(0, |p| {
            assert!(seen.insert(p), "read the same cell twice");
            assert!(p.iter().map(|x| x.unsigned_abs()).sum::<u32>() <= u32::from(RADIUS));
            Cell::Water(8)
        });
        assert_eq!(seen.len(), MAX_READS);
        assert_eq!(batch.before, batch.after);
        assert_eq!(sim.pending(), 0);
    }

    #[test]
    fn busy_world_keeps_an_open_inlet_and_older_tiles_moving() {
        let mut sim = Catchment::default();
        let gate = [1, 62, 0];
        for x in 0..121 {
            sim.wake([100 + 8 * x, 62, 0]);
        }
        sim.wake(gate);
        sim.prioritize(gate);
        sim.prioritize(gate);
        let mut world = BTreeMap::new();
        let mut supplied = 0;
        let mut oldest = false;
        for phase in 1..=20 {
            let batch = sim.advance(phase, |p| {
                oldest |= p == [100, 62, 0];
                match p {
                    [0, 62, 0] => Cell::Ocean,
                    [1..=5, 62, 0] => world.get(&p).copied().map_or(Cell::Air, Cell::Water),
                    _ => Cell::Solid,
                }
            });
            supplied += batch.supplied;
            apply(&mut world, batch);
        }
        assert!(oldest && sim.pending() < 121);
        assert!(world.contains_key(&[5, 62, 0]));
        assert_eq!(
            world.values().copied().map(u64::from).sum::<u64>(),
            supplied
        );
        assert!(sim.moving.len() <= 2);
    }

    #[test]
    fn a_saturated_queue_defers_both_sides_of_a_cross_tile_spill() {
        let mut sim = Catchment::default();
        assert!(sim.wake([3, 0, 0]));
        for i in 1..MAX_TILES {
            assert!(sim.wake([32 + i as i32 * 8, 0, 0]));
        }
        assert!(!sim.wake([-1, 0, 0]));
        assert!(sim.wake([3, 0, 0]));
        let read = |p: Pos| match p {
            [3, 0, 0] => Cell::Water(8),
            [4, 0, 0] => Cell::Air,
            _ => Cell::Solid,
        };
        let deferred = sim.advance(0, read);
        assert!(deferred.waiting);
        assert!(deferred.before.is_empty() && deferred.after.is_empty());
        for i in 1..MAX_TILES {
            assert!(sim.advance(i as u64, read).before.is_empty());
        }
        let resumed = sim.advance(MAX_TILES as u64, read);
        assert_eq!(
            resumed.after,
            BTreeMap::from([([3, 0, 0], 4), ([4, 0, 0], 4)])
        );
    }
}
