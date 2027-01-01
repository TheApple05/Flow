//! Water in an unloaded managed region. Only the server tick advances time.
//! The last loaded geometry is reused until the complete region is available.
//! The saved block map is a reference for reconciling later edits, never a
//! second water store. The player's blocks always win on return.
use crate::hydraulics::{Pos, step};
use crate::region::Region;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Water = BTreeMap<Pos, u8>;
pub type Open = BTreeSet<Pos>;

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Basin {
    pub open: Open,
    /// Cells converted by a successful Flow write. A natural or player
    /// ice block remains an ordinary barrier, including on old saves.
    pub ice: Open,
    pub openings: Vec<crate::aperture::Opening>,
    pub base: Option<Water>,
    pub steps: u64,
    pub asleep: u64,
    pub returns: u64,
    pub held: BTreeMap<Pos, u32>,
    pub ground: Vec<crate::runoff::Column>,
    pub balance: crate::runoff::Balance,
    pub idle: u8,
}
pub struct Restore {
    pub basin: Basin,
    pub current: Water,
    pub ticks: u64,
    pub supplied: u64,
    pub returned: u64,
}

fn adjacent([x, y, z]: Pos) -> [Pos; 6] {
    [
        [x, y + 1, z],
        [x - 1, y, z],
        [x + 1, y, z],
        [x, y, z - 1],
        [x, y, z + 1],
        [x, y - 1, z],
    ]
}

fn reachable(start: Pos, open: &Open, water: &mut Water, mut units: u32, fill: bool) -> u32 {
    let mut seen = BTreeSet::new();
    let mut frontier = VecDeque::from([start]);
    if !open.contains(&start) {
        frontier.extend(adjacent(start));
    }
    while let Some(p) = frontier.pop_front() {
        if units == 0 {
            break;
        }
        if !open.contains(&p) || !seen.insert(p) {
            continue;
        }
        let old = water.get(&p).copied().unwrap_or(0);
        let change = units.min(u32::from(if fill { 8 - old } else { old })) as u8;
        let amount = if fill { old + change } else { old - change };
        if amount > 0 {
            water.insert(p, amount);
        } else {
            water.remove(&p);
        }
        units -= u32::from(change);
        if units > 0 {
            frontier.extend(adjacent(p));
        }
    }
    units
}

/// Shared inlet law. An obstruction stops both directions. Only an open
/// neighboring cell above a full ocean inlet can return excess water.
pub fn exchange(region: &Region, open: &Open, water: &mut Water) -> (u64, u64) {
    let (mut incoming, mut outgoing) = (0, 0);
    for (&p, &rate) in &region.sources {
        if rate == crate::cycle::SEEP || !open.contains(&p) {
            continue;
        }
        if rate == 0 {
            let above = [p[0], p[1] + 1, p[2]];
            if water.get(&p) == Some(&8) && open.contains(&above) {
                outgoing += u64::from(water.remove(&above).unwrap_or(0));
            }
        }
        let n = water.entry(p).or_default();
        let base = crate::cycle::dry_rate(rate).unwrap_or(rate);
        let input = (8 - *n).min(if base == 0 { 8 } else { base });
        *n += input;
        incoming += u64::from(input);
    }
    (incoming, outgoing)
}

impl Basin {
    pub fn freeze(&mut self, p: Pos) {
        self.ice.insert(p);
        self.open.remove(&p);
        self.openings.retain(|link| {
            let sides = crate::aperture::adjacent(link.center);
            !link.sides.iter().any(|&i| sides[i as usize] == p)
        });
    }
    pub fn reserved(&self) -> u64 {
        self.held.values().map(|&x| u64::from(x)).sum()
    }
    pub fn pending(&self) -> bool {
        self.base.is_some() || !self.held.is_empty()
    }
    pub fn hold(&mut self, p: Pos, units: u32) {
        if units > 0 {
            *self.held.entry(p).or_default() += units;
        }
    }
    pub fn settle(&mut self, open: &Open, water: &mut Water) {
        self.held.retain(|&p, n| {
            *n = reachable(p, open, water, *n, true);
            *n > 0
        });
    }
    pub fn leave(&mut self, water: &Water) {
        if self.base.is_none() {
            self.base = Some(water.clone());
            self.idle = 0;
        }
    }

    pub fn advance(
        &mut self,
        region: &Region,
        water: &mut Water,
        phase: u64,
        weather: bool,
    ) -> (u64, u64) {
        self.steps += 1;
        if self.idle >= 4 && !weather {
            self.asleep += 1;
            return (0, 0);
        }
        let prior = water.clone();
        let counts = exchange(region, &self.open, water);
        step(water, &self.open, phase);
        crate::aperture::pass(&self.openings, water, phase);
        if !weather && counts == (0, 0) && prior == *water {
            self.idle = self.idle.saturating_add(1);
        } else {
            self.idle = 0;
        }
        counts
    }

    /// Apply player edits to the projected state once. The old blocks in
    /// the world did not already take part in the remote integration.
    pub fn rejoin(&mut self, open: &Open, physical: &Water, water: &mut Water) -> bool {
        let Some(base) = self.base.take() else {
            return true;
        };
        self.returns += 1;
        self.idle = 0;
        if physical == water && *open == self.open {
            return true;
        }
        let mut take = Vec::new();
        let affected = open.union(&self.open).copied().collect::<Vec<_>>();
        for p in &affected {
            if !open.contains(p) {
                if let Some(n) = water.remove(p) {
                    self.hold(*p, u32::from(n));
                }
                continue;
            }
            let was = base.get(p).copied().unwrap_or(0);
            let now = physical.get(p).copied().unwrap_or(0);
            if was > now {
                take.push((*p, u32::from(was - now)));
            }
            if now > was {
                self.hold(*p, u32::from(now - was));
            }
        }
        self.settle(open, water);
        for (p, n) in take {
            if reachable(p, open, water, n, false) > 0 {
                return false;
            }
        }
        true
    }

    pub fn encode(
        &self,
        r: &Region,
        now: &Water,
        ticks: u64,
        supplied: u64,
        returned: u64,
    ) -> Vec<u8> {
        let mut out = b"FBR\x02".to_vec();
        for v in r.min.into_iter().chain(r.max) {
            out.extend(v.to_le_bytes());
        }
        for v in [
            self.steps,
            self.asleep,
            self.returns,
            ticks,
            supplied,
            returned,
        ] {
            out.extend(v.to_le_bytes());
        }
        // Keep the old regional temperature slot for FBR1/2 readers.
        out.extend(i16::MIN.to_le_bytes());
        if !self.ground.is_empty() || self.balance != Default::default() || !self.ice.is_empty() {
            out[3] = if self.ice.is_empty() { 3 } else { 4 };
            for n in self.balance.counters() {
                out.extend(n.to_le_bytes());
            }
            out.extend((self.ground.len() as u16).to_le_bytes());
            for col in &self.ground {
                out.extend(col.encode());
            }
        }
        out.push(u8::from(self.base.is_some()));
        for p in r.cells() {
            let current = now.get(&p).copied().unwrap_or_default();
            let base = self
                .base
                .as_ref()
                .and_then(|map| map.get(&p))
                .copied()
                .unwrap_or_default();
            out.push(if self.open.contains(&p) {
                current
            } else if self.ice.contains(&p) {
                10
            } else {
                9
            });
            out.push(base);
            out.extend(self.held.get(&p).copied().unwrap_or_default().to_le_bytes());
        }
        // Each of the 4096 cells can join at most 15 different face pairs.
        out.extend((self.openings.len() as u16).to_le_bytes());
        let [_, ny, nz] = std::array::from_fn::<_, 3, _>(|i| r.max[i] - r.min[i] + 1);
        for link in &self.openings {
            let [x, y, z] = std::array::from_fn(|i| link.center[i] - r.min[i]);
            out.extend((((x * nz + z) * ny + y) as u16).to_le_bytes());
            out.extend(link.sides);
            out.extend(link.flux);
        }
        out
    }

    pub fn decode(bytes: &[u8], r: &Region) -> Option<Restore> {
        let mut data = bytes.strip_prefix(b"FBR")?;
        let version = part::<1>(&mut data)?[0];
        if !matches!(version, 1..=4) {
            return None;
        }
        fn part<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
            let (head, tail) = data.split_at_checked(N)?;
            *data = tail;
            head.try_into().ok()
        }
        for v in r.min.into_iter().chain(r.max) {
            if i32::from_le_bytes(part(&mut data)?) != v {
                return None;
            }
        }
        let mut counters = [0; 6];
        for c in &mut counters {
            *c = u64::from_le_bytes(part(&mut data)?);
            if *c >= 1 << 60 {
                return None;
            }
        }
        let [steps, asleep, returns, ticks, supplied, returned] = counters;
        let _legacy_temperature = part::<2>(&mut data)?;
        let mut balance = crate::runoff::Balance::default();
        let mut ground = Vec::new();
        if version >= 3 {
            let mut totals = [0; 7];
            for v in &mut totals {
                *v = u64::from_le_bytes(part(&mut data)?);
            }
            balance = crate::runoff::Balance::restore(totals)?;
            let n = usize::from(u16::from_le_bytes(part(&mut data)?));
            let cols = ((r.max[0] - r.min[0] + 1) * (r.max[2] - r.min[2] + 1)) as usize;
            if n != 0 && n != cols {
                return None;
            }
            for _ in 0..n {
                ground.push(crate::runoff::Column::decode(part(&mut data)?)?);
            }
        }
        let active = match part(&mut data)? {
            [1] => true,
            [0] => false,
            _ => return None,
        };
        let mut basin = Basin {
            steps,
            asleep,
            returns,
            balance,
            ground,
            ..Self::default()
        };
        let mut current = Water::new();
        let mut base = Water::new();
        for p in r.cells() {
            let [n, b] = part(&mut data)?;
            if n > 10 || (n == 10 && version < 4) || b > 8 || (!active || n >= 9) && b != 0 {
                return None;
            }
            if n == 10 {
                basin.ice.insert(p);
            } else if n < 9 {
                basin.open.insert(p);
                if n > 0 {
                    current.insert(p, n);
                }
                if b > 0 {
                    base.insert(p, b);
                }
            }
            let held = u32::from_le_bytes(part(&mut data)?);
            if held > 1 << 26 {
                return None;
            }
            basin.hold(p, held);
        }
        if version >= 2 {
            let count = usize::from(u16::from_le_bytes(part(&mut data)?));
            if data.len() != count * 12 {
                return None;
            }
            let cells = r.cells().collect::<Vec<_>>();
            let mut previous = None;
            for _ in 0..count {
                let index = u16::from_le_bytes(part(&mut data)?);
                let center = *cells.get(usize::from(index))?;
                let sides = part::<2>(&mut data)?;
                let flux = part::<8>(&mut data)?;
                let key = (index, sides);
                if sides[0] >= sides[1]
                    || sides[1] >= 6
                    || basin.open.contains(&center)
                    || basin.ice.contains(&center)
                    || previous.is_some_and(|p| p >= key)
                    || !(1..=4).contains(&flux[7])
                    || !flux.is_sorted()
                    || !sides.iter().all(|&s| {
                        basin
                            .open
                            .contains(&crate::aperture::adjacent(center)[s as usize])
                    })
                {
                    return None;
                }
                basin.openings.push(crate::aperture::Opening {
                    center,
                    sides,
                    flux,
                });
                previous = Some(key);
            }
        }
        if !data.is_empty() || asleep > steps || (active && basin.open.is_empty()) {
            return None;
        }
        if active {
            basin.base = Some(base);
        }
        Some(Restore {
            basin,
            current,
            ticks,
            supplied,
            returned,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn total(a: &Water) -> u64 {
        a.values().map(|&q| u64::from(q)).sum()
    }
    #[test]
    fn only_a_freeze_witness_can_resume_thawing_after_a_restart() {
        let r = Region::new([-4, 7, -6], [-2, 7, -6]).unwrap();
        let mut b = Basin {
            open: r.cells().collect(),
            ..Default::default()
        };
        let mut water = Water::from([(r.max, 8)]);
        b.freeze(r.min);
        assert!(!b.open.contains(&r.min));
        let mut data = b.encode(&r, &water, 40, 0, 0);
        assert_eq!(data[3], 4);
        let saved = Basin::decode(&data, &r).unwrap();
        assert_eq!(saved.basin, b);
        assert_eq!(saved.current, water);
        data[3] = 3;
        assert!(Basin::decode(&data, &r).is_none());
        b.leave(&water);
        for i in 0..19 {
            b.advance(&r, &mut water, i, false);
            assert!(!water.contains_key(&r.min));
        }
        let restored = Basin::decode(&b.encode(&r, &water, 120, 0, 0), &r).unwrap();
        assert_eq!(total(&restored.current), 8);
        assert_eq!(restored.basin.ice, Open::from([r.min]));
        b.ice.clear();
        let ordinary = b.encode(&r, &water, 120, 0, 0);
        assert_eq!(ordinary[3], 2);
        assert!(Basin::decode(&ordinary, &r).unwrap().basin.ice.is_empty());
    }

    #[test]
    fn saved_weather_respects_local_cover_and_rejects_invalid_columns() {
        use crate::runoff::{Balance, Column, Ground, Sky};
        let r = Region::new([0, 7, 0], [1, 7, 0]).unwrap();
        let b = Basin {
            open: Open::from([r.min, r.max]),
            balance: Balance {
                precipitation: 6,
                infiltrated: 4,
                drought_out: 1,
                ..Default::default()
            },
            ground: vec![
                Column::default(),
                Column {
                    soil: Ground::Clay,
                    sky: Sky::Snow,
                    temperature: -535,
                },
            ],
            ..Default::default()
        };
        let bytes = b.encode(&r, &Water::new(), 20, 2, 0);
        let restored = Basin::decode(&bytes, &r).unwrap();
        assert_eq!(restored.basin, b);
        for n in 0..bytes.len() {
            assert!(Basin::decode(&bytes[..n], &r).is_none());
        }
        let mut bad = b;
        bad.ground.pop();
        assert!(Basin::decode(&bad.encode(&r, &Water::new(), 20, 2, 0), &r).is_none());
    }
    #[test]
    fn a_partial_sill_keeps_its_profile_through_unload_restart_and_drain() {
        let r = Region::new([-4, 15, 0], [-2, 15, 0]).unwrap();
        let mut b = Basin {
            open: Open::from([r.min, r.max]),
            ..Default::default()
        };
        let mut water = Water::from([(r.min, 8)]);
        let mut old = b.encode(&r, &water, 0, 0, 0);
        old[3] = 1;
        old.truncate(old.len() - 2);
        assert_eq!(Basin::decode(&old, &r).unwrap().current, water);
        let center = [-3, 15, 0];
        crate::aperture::measure(
            center,
            &[[0., 0., 0., 1., 0.5, 1.]],
            &b.open,
            &mut b.openings,
        );
        let mut loaded = water.clone();
        b.leave(&water);
        for phase in 0..9 {
            step(&mut loaded, &b.open, phase);
            crate::aperture::pass(&b.openings, &mut loaded, phase);
            b.advance(&r, &mut water, phase, false);
            assert_eq!(water, loaded);
            if phase == 0 {
                let mut bytes = b.encode(&r, &water, phase, 0, 0);
                let saved = Basin::decode(&bytes, &r).unwrap();
                assert_eq!(saved.basin.openings, b.openings);
                b = saved.basin;
                water = saved.current;
                let n = bytes.len();
                bytes[n - 9] = 6;
                assert!(Basin::decode(&bytes, &r).is_none());
            }
        }
        assert_eq!(water, Water::from([(r.min, 4), (r.max, 4)]));
    }
    #[test]
    fn a_gate_opened_before_travel_balances_against_the_loaded_control() {
        let mut r = Region::new([0, 0, 0], [8, 3, 2]).unwrap();
        r.sources.insert([0, 3, 1], 2);
        let mut remote = Basin {
            open: r.cells().filter(|p| p[0] != 4 || p[1] == 0).collect(),
            ..Basin::default()
        };
        let start = Water::from([([0, 0, 1], 8), ([0, 1, 1], 8), ([0, 2, 1], 8)]);
        let mut current = start.clone();
        let mut loaded = start.clone();
        remote.leave(&current);
        let mut supply = 0;
        let mut first_arrival = [None; 2];
        // Three Minecraft days, four game ticks per hydraulic phase.
        for phase in 0..18_000 {
            supply += remote.advance(&r, &mut current, phase, false).0;
            exchange(&r, &remote.open, &mut loaded);
            step(&mut loaded, &remote.open, phase);
            for (arrival, water) in first_arrival.iter_mut().zip([&current, &loaded]) {
                if arrival.is_none() && water.keys().any(|p| p[0] > 5) {
                    *arrival = Some(phase);
                }
            }
            if phase % 6_000 == 5_999 {
                assert_eq!(current, loaded);
                assert_eq!(total(&current), total(&start) + supply);
            }
            if phase == 2 {
                assert!(!current.keys().any(|p| p[0] > 5));
            }
            if phase == 41 || phase == 7_401 {
                let saved = remote.encode(&r, &current, phase * 4, supply, 0);
                let resume = Basin::decode(&saved, &r).unwrap();
                assert_eq!(resume.supplied, supply);
                assert_eq!(resume.ticks, phase * 4);
                assert_eq!(resume.returned, 0);
                remote = resume.basin;
                current = resume.current;
            }
        }
        assert_eq!(current, loaded);
        assert!(first_arrival[0].is_some());
        assert_eq!(first_arrival[0], first_arrival[1]);
        assert!(current.keys().any(|p| p[0] > 5));
        assert_eq!(total(&current), total(&start) + supply);
        let cells = remote.open.clone();
        assert!(remote.rejoin(&cells, &start, &mut current));
        assert_eq!(current, loaded);
        assert!(remote.asleep > 100);
        assert!(!remote.pending());
    }
    #[test]
    fn displacement_remains_reserved_until_an_opening_returns() {
        let r = Region::new([1, 2, 3], [1, 2, 3]).unwrap();
        let p = r.min;
        let mut b = Basin::default();
        let mut water = Water::new();
        b.hold(p, 8);
        b.settle(&Open::new(), &mut water);
        assert_eq!(b.reserved(), 8);
        let data = b.encode(&r, &water, 0, 0, 0);
        assert!(Basin::decode(&data[..data.len() - 1], &r).is_none());
        let mut loaded = Basin::decode(&data, &r).unwrap().basin;
        loaded.settle(&Open::from([p]), &mut water);
        assert_eq!(loaded.reserved(), 0);
        assert_eq!(water.get(&p), Some(&8));
    }
    #[test]
    fn edited_live_cells_are_reconciled_once_on_return() {
        let mut b = Basin {
            open: Open::from([[1, 0, 0], [2, 0, 0], [3, 0, 0]]),
            ..Basin::default()
        };
        let original = Water::from([([1, 0, 0], 8)]);
        b.leave(&original);
        let mut current = Water::from([([1, 0, 0], 4), ([2, 0, 0], 4)]);
        let edits = Water::from([([1, 0, 0], 6), ([3, 0, 0], 1)]);
        let open = Open::from([[1, 0, 0], [3, 0, 0]]);
        assert!(b.rejoin(&open, &edits, &mut current));
        assert_eq!(total(&current) + b.reserved(), 7);
        assert!(b.rejoin(&open, &edits, &mut current));
        assert_eq!(total(&current) + b.reserved(), 7);
        assert!(!current.contains_key(&[2, 0, 0]));
    }
}
