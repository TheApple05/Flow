//! A scheduled water tick is not evidence that Flow owns a stream. Only
//! explicit new placements and water moved by the solver enter this set.
//! Amounts here are witnesses for existing blocks, never another water store.
use crate::{
    catchment::{Batch, Cell},
    hydraulics::Pos,
    reserve::Reserve,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const LIMIT: usize = 8192;

#[derive(Default)]
pub struct Managed {
    wet: BTreeMap<Pos, u8>,
    pub inlets: BTreeSet<Pos>,
    restored: VecDeque<Pos>,
}

impl Managed {
    pub fn len(&self) -> usize {
        self.wet.len()
    }
    pub fn restoring(&self) -> bool {
        !self.restored.is_empty()
    }
    pub fn owns(&self, p: Pos) -> bool {
        self.wet.contains_key(&p) || self.inlets.contains(&p)
    }
    pub fn connected(&self, p: Pos) -> bool {
        self.owns(p) || crate::catchment::faces(p).into_iter().any(|q| self.owns(q))
    }
    pub fn positions(&self) -> impl Iterator<Item = Pos> + '_ {
        self.wet.keys().chain(self.inlets.iter()).copied()
    }
    pub fn matches(&self, p: Pos, n: u8) -> bool {
        self.wet.get(&p) == Some(&n)
    }
    /// Normal water stays under its original rules. Only a verified inlet
    /// gets the ocean exception. The caller still checks the bed and biome.
    pub fn filter(&self, p: Pos, cell: Cell) -> Cell {
        match cell {
            Cell::Water(n) if !self.matches(p, n) => Cell::Protected,
            Cell::Ocean if !self.inlets.contains(&p) => Cell::Protected,
            other => other,
        }
    }
    pub fn release(&mut self, p: Pos) -> bool {
        self.wet.remove(&p).is_some()
    }
    pub fn room(&self, p: Pos) -> bool {
        !self.inlets.contains(&p) && (self.wet.len() < LIMIT || self.wet.contains_key(&p))
    }
    pub fn mark(&mut self, p: Pos, n: u8) -> bool {
        if !self.room(p) || !(1..=8).contains(&n) {
            return false;
        }
        self.wet.insert(p, n);
        true
    }
    /// Check storage space before the world transaction. Refusing
    /// a split at capacity leaves both endpoints where they were.
    pub fn fits(&self, batch: &Batch) -> bool {
        let released = batch
            .before
            .keys()
            .filter(|p| self.wet.contains_key(*p) && !batch.after.contains_key(*p))
            .count();
        let added = batch
            .after
            .keys()
            .filter(|p| !self.wet.contains_key(*p))
            .count();
        self.wet.len() + added <= LIMIT + released
            && batch.after.keys().all(|p| !self.inlets.contains(p))
    }
    pub fn committed(&mut self, batch: &Batch) {
        for p in batch.before.keys() {
            self.wet.remove(p);
        }
        self.wet.extend(batch.after.iter().map(|(&p, &n)| (p, n)));
        debug_assert!(self.wet.len() <= LIMIT);
    }

    /// Resume at most two records per pass. Return None for an unloaded
    /// chunk or busy queue. Only a matching, live block may be woken.
    pub fn resume(&mut self, mut wake: impl FnMut(Pos, u8) -> Option<bool>) -> bool {
        let mut dirty = false;
        for _ in 0..self.restored.len().min(2) {
            let p = self.restored.pop_front().unwrap();
            let Some(&n) = self.wet.get(&p) else { continue };
            match wake(p, n) {
                Some(true) => {}
                Some(false) => dirty |= self.release(p),
                None => self.restored.push_back(p),
            }
        }
        dirty
    }

    /// The displacement reserve and the set of materialized positions
    /// are saved in one write. Read legacy reserves with zero ownership.
    pub fn encode(&self, reserve: &Reserve) -> Vec<u8> {
        if self.wet.is_empty() {
            return reserve.encode();
        }
        let held = reserve.encode();
        let mut out = Vec::with_capacity(9 + held.len() + 13 * self.wet.len());
        out.push(2);
        out.extend((self.wet.len() as u32).to_le_bytes());
        out.extend((held.len() as u32).to_le_bytes());
        for (p, n) in &self.wet {
            for v in p {
                out.extend(v.to_le_bytes());
            }
            out.push(*n);
        }
        out.extend(held);
        out
    }
    pub fn decode(bytes: &[u8]) -> Option<(Self, Reserve)> {
        let mut result = Self::default();
        if bytes.first() == Some(&1) {
            return Some((result, Reserve::decode(bytes)?));
        }
        let [2, rest @ ..] = bytes else { return None };
        let count = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        if count > LIMIT {
            return None;
        }
        let end = 8 + 13 * count;
        let held = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
        if end.checked_add(held)? != rest.len() {
            return None;
        }
        for row in rest.get(8..end)?.chunks_exact(13) {
            let p: Pos = std::array::from_fn(|i| {
                i32::from_le_bytes(row[4 * i..4 * i + 4].try_into().unwrap())
            });
            if !(-64..320).contains(&p[1])
                || p[0].unsigned_abs() >= 30_000_000
                || p[2].unsigned_abs() >= 30_000_000
                || result.owns(p)
                || !result.mark(p, row[12])
            {
                return None;
            }
            result.restored.push_back(p);
        }
        Some((result, Reserve::decode(&rest[end..])?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catchment::Catchment;

    #[test]
    fn adjacent_legacy_stream_survives_a_new_channel_and_a_rejoin() {
        let mut managed = Managed::default();
        let mut work = Catchment::default();
        let spring = [-1, 65, 0];
        let fresh = [0, 65, 0];
        let bed = [0, 64, 0];
        assert!(managed.mark(fresh, 8));
        assert!(!managed.owns(spring));
        work.wake(fresh);
        let batch = work.advance(0, |p| {
            managed.filter(
                p,
                if p == spring || p == fresh {
                    Cell::Water(8)
                } else if p == bed {
                    Cell::Air
                } else {
                    Cell::Solid
                },
            )
        });
        assert_eq!(batch.before, BTreeMap::from([(fresh, 8)]));
        assert_eq!(batch.after, BTreeMap::from([(bed, 8)]));
        assert!(managed.fits(&batch));
        managed.committed(&batch);
        assert!(!managed.owns(fresh));
        let bytes = managed.encode(&Reserve::default());
        let (mut restored, held) = Managed::decode(&bytes).unwrap();
        assert!(held.empty());
        assert_eq!(restored.filter(spring, Cell::Water(8)), Cell::Protected);
        assert_eq!(restored.filter(bed, Cell::Water(8)), Cell::Water(8));
        assert_eq!(restored.filter(bed, Cell::Water(7)), Cell::Protected);
        assert!(!restored.resume(|_, _| None));
        assert!(restored.resume(|p, n| {
            assert_eq!((p, n), (bed, 8));
            Some(false)
        }));
        assert_eq!(restored.len(), 0);
    }

    #[test]
    fn an_inlet_can_supply_but_never_turns_the_tank_into_a_spring() {
        let mut m = Managed::default();
        let sea = [0, 62, 0];
        let tank = [1, 62, 0];
        assert_eq!(m.filter(sea, Cell::Ocean), Cell::Protected);
        m.inlets.insert(sea);
        assert!(m.connected(tank));
        assert_eq!(m.positions().count(), 1);
        assert_eq!(m.filter(sea, Cell::Ocean), Cell::Ocean);
        assert!(!m.mark(sea, 8));
        assert_eq!(m.filter(tank, Cell::Water(8)), Cell::Protected);
        assert!(m.mark(tank, 8));
        assert!(m.matches(tank, 8));
        m.inlets.clear();
        assert_eq!(m.filter(sea, Cell::Ocean), Cell::Protected);
        assert_eq!(m.filter(tank, Cell::Water(8)), Cell::Water(8));
    }

    #[test]
    fn truncated_or_duplicate_marks_never_claim_a_legacy_source() {
        let mut m = Managed::default();
        let mut held = Reserve::default();
        assert!(held.credit([5, 64, -2], 4));
        let (empty, reserve) = Managed::decode(&held.encode()).unwrap();
        assert_eq!(empty.len(), 0);
        assert_eq!(reserve.units(), 4);
        assert!(m.mark([0, 70, 0], 7));
        assert!(m.mark([1, 70, 0], 1));
        let mut bytes = m.encode(&held);
        let (new, held) = Managed::decode(&bytes).unwrap();
        assert_eq!(new.len(), 2);
        assert_eq!(held.units(), 4);
        for end in 0..bytes.len() {
            assert!(Managed::decode(&bytes[..end]).is_none());
        }
        bytes.copy_within(9..22, 22);
        assert!(Managed::decode(&bytes).is_none());
    }

    #[test]
    fn capacity_refuses_a_split_but_permits_a_whole_move() {
        let mut m = Managed::default();
        for i in 0..LIMIT {
            assert!(m.mark([i as i32, 70, 0], 8));
        }
        assert!(!m.mark([-1, 70, 0], 8));
        let mut batch = Batch {
            before: BTreeMap::from([([0, 70, 0], 8)]),
            after: BTreeMap::from([([0, 70, 0], 4), ([-1, 70, 0], 4)]),
            ..Default::default()
        };
        assert!(!m.fits(&batch));
        batch.after = BTreeMap::from([([-1, 70, 0], 8)]);
        assert!(m.fits(&batch));
        m.committed(&batch);
        assert!(m.matches([-1, 70, 0], 8));
        assert!(!m.owns([0, 70, 0]));
    }
}
