//! Analyze a copy of the loaded water graph. An outlet, a stream bed and a
//! finite receiving pool never become springs merely by touching a source.
use crate::{hydraulics::Pos, region::Region};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const FARM: u16 = 1;
pub const LIFT: u16 = 2;
pub const MACHINE: u16 = 4;
pub const DECOR: u16 = 8;
pub const GENERATOR: u16 = 16;
pub const OPEN_EDGE: u16 = 32;
pub const UNKNOWN_SUPPLY: u16 = 64;
pub const SEA: u16 = 128;
pub const COMPLEX: u16 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Dry,
    Source,
    Stream(u8),
    Fall,
    Coast,
    Build(u16),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Body {
    pub at: Pos,
    pub units: u32,
    pub flowing: usize,
    pub falling: usize,
    pub flags: u16,
    pub feeds: BTreeMap<Pos, u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Survey {
    pub bodies: Vec<Body>,
    pub proposals: BTreeMap<Pos, u8>,
    pub risks: u16,
    pub storage: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub at: Pos,
    pub parent: usize,
    pub units: u8,
    pub shared: bool,
}

pub fn around([x, y, z]: Pos) -> [Pos; 6] {
    [
        [x - 1, y, z],
        [x + 1, y, z],
        [x, y, z - 1],
        [x, y, z + 1],
        [x, y - 1, z],
        [x, y + 1, z],
    ]
}

pub fn labels(bits: u16) -> String {
    let names = [
        (FARM, "farm"),
        (LIFT, "elevator"),
        (MACHINE, "redstone"),
        (DECOR, "build"),
        (GENERATOR, "generator"),
        (OPEN_EDGE, "open edge"),
        (UNKNOWN_SUPPLY, "missing feed"),
        (SEA, "possible sea"),
        (COMPLEX, "multiple feeds"),
    ];
    if bits == 0 {
        return "clear".into();
    }
    names
        .into_iter()
        .filter_map(|(bit, name)| (bits & bit != 0).then_some(name))
        .collect::<Vec<_>>()
        .join(", ")
}

// A landing pool may have an outlet of its own. Mark the entire connected
// full surface below inflow, including an outlet several blocks from impact.
// Stop at a stream or gap, so a second tributary can enter the same valley.
fn receiving_pools(samples: &BTreeMap<Pos, Sample>) -> BTreeSet<Pos> {
    use Sample::*;
    let mut pools = BTreeSet::new();
    let mut queue = VecDeque::new();
    for (&[x, y, z], &cell) in samples {
        if cell == Source
            && matches!(
                samples.get(&[x, y + 1, z]),
                Some(Source | Coast | Stream(_) | Fall)
            )
        {
            queue.push_back([x, y, z]);
            pools.insert([x, y, z]);
        }
    }
    while let Some(p) = queue.pop_front() {
        for &q in &around(p)[..4] {
            if samples.get(&q) == Some(&Source) && pools.insert(q) {
                queue.push_back(q);
            }
        }
    }
    pools
}

// Trace from each head once. A stream may descend a step or spread
// horizontally, but a weak flow at a junction cannot feed a stronger
// incoming branch. An unaccounted arm must hold conversion for review.
fn downstream(
    samples: &BTreeMap<Pos, Sample>,
    heads: &BTreeMap<Pos, u8>,
    sources: impl IntoIterator<Item = Pos>,
    mut visit: impl FnMut(Pos, Pos),
) -> BTreeSet<Pos> {
    use Sample::*;
    let mut reached: BTreeSet<_> = sources.into_iter().collect();
    let mut queue: VecDeque<_> = reached.iter().copied().collect();
    while let Some(p) = queue.pop_front() {
        for q in around(p) {
            if q[1] > p[1] || reached.contains(&q) || heads.contains_key(&q) {
                continue;
            }
            let Some(&cell) = samples.get(&q) else {
                continue;
            };
            if matches!(cell, Build(_) | Dry | Coast) {
                continue;
            }
            if q[1] == p[1] {
                match (samples[&p], cell) {
                    (Stream(from), Stream(to)) if to > from => continue,
                    (Stream(_), Source) => continue,
                    _ => {}
                }
            }
            visit(p, q);
            reached.insert(q);
            queue.push_back(q);
        }
    }
    reached
}

impl Survey {
    pub fn map(region: &Region, samples: &BTreeMap<Pos, Sample>) -> Self {
        use Sample::*;
        let mut result = Self::default();
        let pools = receiving_pools(samples);
        let mut remaining = BTreeSet::new();
        for (&p, &cell) in samples {
            match cell {
                Build(mask) => result.risks |= mask,
                Dry => (),
                _ => {
                    remaining.insert(p);
                }
            }
        }
        while let Some(start) = remaining.pop_first() {
            let mut queue = VecDeque::from([start]);
            let mut body = Body {
                at: start,
                units: 0,
                flowing: 0,
                falling: 0,
                flags: 0,
                feeds: BTreeMap::new(),
            };
            let mut sources = Vec::new();
            let mut moving = Vec::new();
            while let Some(p) = queue.pop_front() {
                let water = samples[&p];
                body.units += match water {
                    Source => {
                        sources.push(p);
                        8
                    }
                    Coast => {
                        body.flags |= SEA;
                        8
                    }
                    Stream(n) => {
                        body.flowing += 1;
                        moving.push(p);
                        u32::from(n)
                    }
                    Fall => {
                        body.falling += 1;
                        moving.push(p);
                        8
                    }
                    _ => unreachable!(),
                };
                for other in around(p) {
                    if remaining.remove(&other) {
                        queue.push_back(other);
                    } else if let Some(Build(mask)) = samples.get(&other) {
                        body.flags |= mask;
                    }
                    // Water on the outside faces may be one part of a larger
                    // system. Owner must include the banks or choose explicitly.
                    if !region.contains(other) {
                        body.flags |= OPEN_EDGE;
                    }
                }
            }
            for &p in &sources {
                let full = |q: &Pos| matches!(samples.get(q), Some(Source));
                let side = around(p);
                if side[..4].iter().filter(|q| full(q)).count() >= 2 && sources.len() <= 4 {
                    body.flags |= GENERATOR;
                }
                if pools.contains(&p) || moving.is_empty() {
                    continue;
                }
                let mut rate = 0;
                for other in side {
                    if other[1] > p[1] {
                        continue;
                    }
                    rate += match samples.get(&other) {
                        Some(Fall) if other[1] < p[1] => 4,
                        Some(Stream(n)) if other[1] == p[1] && *n >= 5 => 2,
                        _ => 0,
                    };
                }
                if rate > 0 {
                    body.feeds.insert(p, rate.min(8));
                }
            }
            let covered = downstream(samples, &body.feeds, body.feeds.keys().copied(), |_, _| {});
            if moving.iter().any(|p| !covered.contains(p)) {
                body.flags |= UNKNOWN_SUPPLY;
            }
            if body.feeds.len() > 1 || result.proposals.len() + body.feeds.len() > 128 {
                body.flags |= COMPLEX;
            }
            result
                .proposals
                .extend(body.feeds.iter().map(|(&p, &rate)| (p, rate)));
            result.storage += body.units;
            result.risks |= body.flags;
            result.bodies.push(body);
        }
        result
    }

    /// A tree of possible downhill connections in this snapshot. Shared
    /// water has an independent route from at least one other proposed head.
    /// A still basin can have several such paths. Do not infer a velocity.
    pub fn trace(&self, samples: &BTreeMap<Pos, Sample>, index: usize) -> Option<Vec<Node>> {
        let &head = self.proposals.keys().nth(index.checked_sub(1)?)?;
        let others = self.proposals.keys().copied().filter(|p| *p != head);
        let shared = downstream(samples, &self.proposals, others, |_, _| {});
        let mut nodes = vec![Node {
            at: head,
            parent: 0,
            units: 8,
            shared: false,
        }];
        let mut indices = BTreeMap::from([(head, 0)]);
        downstream(samples, &self.proposals, [head], |from, at| {
            let parent = indices[&from];
            indices.insert(at, nodes.len());
            let units = match samples[&at] {
                Sample::Stream(n) => n,
                _ => 8,
            };
            nodes.push(Node {
                at,
                parent,
                units,
                shared: shared.contains(&at),
            });
        });
        Some(nodes)
    }

    pub fn can_confirm(&self) -> bool {
        self.risks == COMPLEX && (2..=128).contains(&self.proposals.len())
    }

    pub fn proposal(&self, index: usize) -> Option<String> {
        let (p, rate) = self.proposals.iter().nth(index.checked_sub(1)?)?;
        Some(format!(
            "Proposed feed {index}/{} {p:?} up to {rate}/8 per step. No changes",
            self.proposals.len()
        ))
    }

    pub fn summary(&self) -> String {
        let clear = self.risks == 0;
        format!(
            "Flow preview • {} {}, {} eighths, possible feeds {}. {}. No changes. /flow inspect 1 • {}",
            self.bodies.len(),
            if self.bodies.len() == 1 {
                "body"
            } else {
                "bodies"
            },
            self.storage,
            self.proposals.len(),
            labels(self.risks),
            if clear {
                "/flow adopt balanced on a backup"
            } else if self.can_confirm() {
                "review /flow proposal 1 and each feed before /flow adoptfeeds balanced or /flow keep"
            } else {
                "keep vanilla with /flow keep or review manually"
            }
        )
    }

    pub fn describe(&self, index: usize) -> Option<String> {
        let b = self.bodies.get(index.checked_sub(1)?)?;
        let path = if b.falling > 0 {
            "waterfall"
        } else if b.flowing > 0 {
            "stream"
        } else {
            "pool"
        };
        let supply = b.feeds.first_key_value().map_or_else(
            || "none".into(),
            |(p, rate)| format!("{p:?} at {rate}/8 per step"),
        );
        Some(format!(
            "{index}/{} {path} near {:?} • {} eighths • {} moving, {} falling • {} • feeds={} first={supply}",
            self.bodies.len(),
            b.at,
            b.units,
            b.flowing,
            b.falling,
            labels(b.flags),
            b.feeds.len()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Sample::*;
    fn valley() -> (Region, BTreeMap<Pos, Sample>) {
        let r = Region::new([-1, 0, -1], [7, 8, 2]).unwrap();
        let map = BTreeMap::from([
            ([0, 5, 0], Source),
            ([1, 5, 0], Stream(7)),
            ([2, 5, 0], Stream(6)),
            ([2, 4, 0], Fall),
            ([2, 3, 0], Fall),
            ([2, 2, 0], Fall),
            ([2, 1, 0], Source),
            ([3, 1, 0], Source),
            ([6, 1, 0], Source),
        ]);
        (r, map)
    }
    #[test]
    fn the_stream_head_is_the_only_supply_above_a_fall_and_two_pools() {
        let (r, map) = valley();
        let plan = Survey::map(&r, &map);
        assert_eq!(plan.risks, 0);
        assert_eq!(plan.proposals, BTreeMap::from([([0, 5, 0], 2)]));
        assert_eq!(plan.storage, 69);
        assert_eq!(plan.bodies.len(), 2);
        assert!(plan.describe(1).unwrap().contains("waterfall"));
        assert!(plan.describe(2).unwrap().contains("pool"));
        assert!(plan.describe(0).is_none());
        assert!(plan.describe(3).is_none());
        assert!(plan.summary().contains("balanced"));
    }
    #[test]
    fn hold_an_ambiguous_fountain_bubble_elevator_farm_and_piston() {
        let (r, mut map) = valley();
        for bits in [LIFT, DECOR, FARM, MACHINE] {
            map.insert([2, 2, 1], Build(bits));
            let saved = map.clone();
            let plan = Survey::map(&r, &map);
            assert_eq!(plan.risks, bits);
            assert_eq!(plan.bodies[0].flags, bits);
            assert!(plan.summary().contains("keep vanilla"));
            assert_eq!(map, saved);
        }
    }
    #[test]
    fn a_spring_cut_at_the_ceiling_may_have_an_unseen_upstream_source() {
        let (r, map) = valley();
        let cut = Region::new(r.min, [r.max[0], 5, r.max[2]]).unwrap();
        let plan = Survey::map(&cut, &map);
        assert_eq!(plan.risks, OPEN_EDGE);
        assert!(!plan.can_confirm());
    }

    #[test]
    fn a_truncated_fall_or_small_generator_needs_a_decision() {
        let (r, mut map) = valley();
        map.remove(&[0, 5, 0]);
        map.insert([4, 1, 0], Source);
        map.insert([7, 1, 0], Coast);
        let plan = Survey::map(&r, &map);
        assert_eq!(plan.risks, UNKNOWN_SUPPLY | GENERATOR | OPEN_EDGE | SEA);
        assert!(plan.proposals.is_empty());
    }
    fn tributaries() -> (Region, BTreeMap<Pos, Sample>) {
        let (r, mut map) = valley();
        // The second spring comes from a lower cave. Both reach the same
        // plunge pool. A downstream spill at [3,1,1] is fed by that pool.
        map.extend([
            ([6, 3, 0], Source),
            ([5, 3, 0], Stream(7)),
            ([4, 3, 0], Stream(6)),
            ([4, 2, 0], Fall),
            ([4, 1, 0], Source),
            ([3, 1, 1], Stream(7)),
        ]);
        (r, map)
    }

    #[test]
    fn a_lower_cave_spring_survives_a_junction_and_does_not_refill_the_receiving_pool() {
        let (r, mut map) = tributaries();
        let plan = Survey::map(&r, &map);
        assert_eq!(plan.risks, COMPLEX);
        assert!(plan.can_confirm());
        assert_eq!(
            plan.proposals,
            BTreeMap::from([([0, 5, 0], 2), ([6, 3, 0], 2)])
        );
        assert!(plan.proposal(1).unwrap().contains("[0, 5, 0]"));
        assert!(plan.proposal(2).unwrap().contains("[6, 3, 0]"));
        assert_eq!(plan.proposal(0), None);
        assert_eq!(plan.proposal(3), None);
        assert!(plan.summary().contains("adoptfeeds"));
        map.insert([5, 3, 1], Build(DECOR));
        assert!(!Survey::map(&r, &map).can_confirm());
    }

    #[test]
    fn downhill_paths_share_the_plunge_pool_and_never_climb_the_other_fall() {
        let (r, map) = tributaries();
        let plan = Survey::map(&r, &map);
        for (index, head, other) in [(1, [0, 5, 0], [4, 2, 0]), (2, [6, 3, 0], [2, 3, 0])] {
            let nodes = plan.trace(&map, index).unwrap();
            assert_eq!(nodes[0].at, head);
            assert!(!nodes.iter().any(|n| n.at == other || n.at == [6, 1, 0]));
            assert_eq!(nodes.iter().filter(|n| n.shared).count(), 4);
            assert!(
                nodes
                    .iter()
                    .any(|n| n.at == [3, 1, 1] && n.shared && n.units == 7)
            );
            for (i, n) in nodes.iter().enumerate().skip(1) {
                assert!(n.parent < i);
                let parent = nodes[n.parent].at;
                assert!(around(parent)[..5].contains(&n.at));
                assert_eq!(n.shared, n.at[1] == 1);
            }
        }
        assert!(plan.trace(&map, 0).is_none() && plan.trace(&map, 3).is_none());
    }
    #[test]
    fn a_missing_tributary_head_cannot_hide_behind_the_main_feed() {
        let (r, mut map) = tributaries();
        map.remove(&[6, 3, 0]);
        let plan = Survey::map(&r, &map);
        assert_ne!(plan.risks & UNKNOWN_SUPPLY, 0);
        assert!(!plan.can_confirm());
        assert_eq!(plan.proposals, BTreeMap::from([([0, 5, 0], 2)]));
    }

    #[test]
    fn a_pool_fed_from_above_does_not_grow_a_second_spring() {
        let (r, mut map) = valley();
        map.insert([4, 1, 0], Stream(7));
        assert_eq!(Survey::map(&r, &map).proposals.len(), 1);
        map.insert([1, 5, 1], Source);
        assert_ne!(Survey::map(&r, &map).risks & COMPLEX, 0);
        map.insert([1, 5, 1], Dry);
        map.insert([0, 5, 0], Dry);
        map.insert([2, 6, 0], Source);
        map.insert([2, 5, 0], Fall);
        map.insert([1, 5, 0], Dry);
        assert_eq!(Survey::map(&r, &map).proposals[&[2, 6, 0]], 4);
    }
}
