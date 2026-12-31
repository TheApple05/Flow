use super::{
    hydraulics::{self, Pos},
    region::Region,
};
use crate::{
    catchment::{Catchment, Cell},
    cycle,
};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Simulation {
    pub shore: Option<crate::shore::Shore>,
    pub region: Option<Region>,
    pub automatic: bool,
    pub paused: bool,
    pub catchment: Catchment,
    pub surges: crate::surge::Surges,
    pub hazards: crate::forces::Hazards,
    pub palette: Option<Palette>,
    pub clock: u64,
    pub reserve: crate::reserve::Reserve,
    pub reserve_dirty: bool,
    pub frost: crate::frost::Frost,
    pub coast_in: u64,
    pub coast_out: u64,
    pub snow: u16,
    pub groundwater: u16,
    pub precipitation: u64,
    pub skipped: u64,
    pub still: u8,
    pub slept: u64,
    pub ticks: u64,
    pub supplied: u64,
    pub returned: u64,
    pub last: BTreeMap<Pos, u8>,
    pub waiting: bool,
    pub fault: bool,
}

pub struct Palette {
    pub(crate) levels: Vec<BlockState>,
    pub(crate) air: [BlockKey; 2],
    pub(crate) plants: [BlockKey; 4],
    falling: Vec<BlockState>,
}
impl Palette {
    pub(crate) fn new(host: &dyn ServerHost) -> Option<Self> {
        let mut levels = vec![host.block_state_id("minecraft:air")?];
        let mut falling = Vec::new();
        for i in (0..=7).rev() {
            levels.push(host.block_state_id(&format!("minecraft:water[level={i}]"))?);
        }
        for i in 8..=15 {
            falling.push(host.block_state_id(&format!("minecraft:water[level={i}]"))?);
        }
        let air = [
            host.block_key("minecraft:void_air")?,
            host.block_key("minecraft:cave_air")?,
        ];
        let plants = [
            host.block_key("minecraft:seagrass")?,
            host.block_key("minecraft:tall_seagrass")?,
            host.block_key("minecraft:kelp")?,
            host.block_key("minecraft:kelp_plant")?,
        ];
        Some(Self {
            levels,
            falling,
            air,
            plants,
        })
    }
    pub(crate) fn units(&self, b: BlockState) -> Option<u8> {
        self.levels
            .iter()
            .position(|&s| s == b)
            .map(|v| v as u8)
            .or_else(|| self.falling.contains(&b).then_some(8))
    }
}

// Roll back both a failed block update and a failed reservoir save. No
// server-provided block other than a previously observed water or air state
// can be selected by either caller.
fn commit(
    h: &mut dyn ServerHost,
    level: LevelRef,
    palette: &Palette,
    states: impl IntoIterator<Item = (Pos, BlockState)>,
    water: &BTreeMap<Pos, u8>,
    mut exchange: Option<&mut cycle::Exchange>,
) -> bool {
    let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
    let mut written = Vec::new();
    for (p, old) in states {
        let new = palette.levels[water.get(&p).copied().unwrap_or(0) as usize];
        if old == new {
            continue;
        }
        if level.block_state(h, p) != Some(old)
            || !matches!(level.set_block(h, p, new, flags), Ok(true))
        {
            for (q, state) in written.into_iter().rev() {
                let _ = level.set_block(h, q, state, flags);
            }
            return false;
        }
        written.push((p, old));
    }
    if let Some(e) = exchange.as_mut()
        && e.commit(h).is_err()
    {
        for (q, state) in written.into_iter().rev() {
            let _ = level.set_block(h, q, state, flags);
        }
        return false;
    }
    true
}

impl Simulation {
    pub fn decode(data: &[u8]) -> Option<Self> {
        let (flags, bytes) = match data {
            [3, f @ 0..=2, body @ ..] => (*f, body),
            [1 | 2, ..] => (0, data),
            _ => return None,
        };
        let region = if bytes.is_empty() {
            None
        } else {
            Some(Region::decode(bytes)?)
        };
        Some(Self {
            region,
            automatic: flags == 1,
            paused: flags == 2,
            ..Default::default()
        })
    }

    pub fn mode(&mut self, h: &mut dyn ServerHost, automatic: bool, paused: bool) {
        if self.automatic && !automatic {
            if let Some(level) = h.level("minecraft:overworld")
                && let Some(fluid) = h.fluid_key("minecraft:water")
            {
                for p in self.catchment.positions() {
                    level.schedule_fluid_tick(h, p, fluid, 1);
                }
            }
            self.catchment = Catchment::default();
        }
        self.automatic = automatic;
        self.paused = paused;
    }

    pub fn touch(&mut self, pos: Pos) -> bool {
        if self
            .region
            .as_ref()
            .is_some_and(|r| r.enabled && r.contains(pos))
        {
            self.still = 0;
            return true;
        }
        if !self.automatic {
            return false;
        }
        if !self.catchment.wake(pos) {
            self.skipped += 1;
        }
        true
    }

    pub fn report(&self) -> String {
        let Some(r) = &self.region else {
            return format!(
                "Flow region inactive. reserve={} coast_in={} coast_out={} auto={} pending={} skipped={} fault={}",
                self.reserve.units(),
                self.coast_in,
                self.coast_out,
                self.automatic,
                self.catchment.pending(),
                self.skipped,
                self.fault
            );
        };
        let state = if self.fault {
            "write error"
        } else if !r.enabled {
            "disabled"
        } else if self.waiting {
            "waiting for chunks"
        } else {
            "active"
        };
        format!(
            "Flow {state} units={} supplied={} springs={} steps={} returned={} effects={} auto={} pending={} skipped={} snow={} groundwater={} precipitation={} slept={} frozen={} reserve={} coast_in={} coast_out={}",
            self.last.values().map(|&x| u64::from(x)).sum::<u64>(),
            self.supplied,
            r.sources.len(),
            self.ticks / 4,
            self.returned,
            r.effects,
            self.automatic,
            self.catchment.pending(),
            self.skipped,
            self.snow,
            self.groundwater,
            self.precipitation,
            self.slept,
            self.frost.frozen,
            self.reserve.units(),
            self.coast_in,
            self.coast_out
        )
    }
    pub fn replace(&mut self, h: &mut dyn ServerHost, next: Region) {
        // Wake previously cancelled vanilla ticks when releasing control.
        if let Some(old) = &self.region
            && old.enabled
            && let Some(level) = h.level("minecraft:overworld")
            && let Some(fluid) = h.fluid_key("minecraft:water")
        {
            for p in old.cells().filter(|&p| !next.enabled || !next.contains(p)) {
                if self.last.contains_key(&p) {
                    level.schedule_fluid_tick(h, p, fluid, 1);
                }
            }
        }
        if !self
            .region
            .as_ref()
            .is_some_and(|r| r.enabled && next.enabled && r.min == next.min && r.max == next.max)
        {
            *self = Self {
                automatic: self.automatic,
                paused: self.paused,
                catchment: std::mem::take(&mut self.catchment),
                palette: self.palette.take(),
                shore: self.shore.take(),
                clock: self.clock,
                reserve: std::mem::take(&mut self.reserve),
                reserve_dirty: self.reserve_dirty,
                coast_in: self.coast_in,
                coast_out: self.coast_out,
                skipped: self.skipped,
                ..Default::default()
            };
        }
        self.still = 0;
        self.region = Some(next);
    }
    pub fn update(&mut self, h: &mut dyn ServerHost, level: LevelRef) {
        if self.fault {
            return;
        }
        if let Some(shore) = &mut self.shore {
            if self.palette.is_none() {
                self.palette = Palette::new(h);
            }
            if let Some(palette) = &self.palette {
                shore.update(h, level, palette);
            } else {
                self.fault = true;
            }
            if self.fault || !self.region.as_ref().is_some_and(|r| r.enabled) {
                return;
            }
        }
        let region = self.region.as_ref().filter(|r| r.enabled);
        if region.is_some() {
            self.ticks += 1;
        }
        self.clock = self.clock.wrapping_add(1);
        let advance = self.automatic
            && (self.catchment.pending() > 0 || !self.reserve.empty())
            && self.clock.is_multiple_of(4);
        let region = region.filter(|_| self.ticks.is_multiple_of(4));
        if !advance && region.is_none() {
            return;
        }
        if self.palette.is_none() {
            self.palette = Palette::new(h);
        }
        let Some(palette) = self.palette.as_ref() else {
            self.fault = true;
            return;
        };
        if advance {
            if !self.reserve.empty() {
                let prior = self.reserve.units();
                self.reserve.settle(|p, n| {
                    if !(-64..320).contains(&p[1])
                        || self
                            .region
                            .as_ref()
                            .is_some_and(|r| r.enabled && r.contains(p))
                    {
                        return 0;
                    }
                    let Some(old) = level.block_state(h, p).and_then(|s| palette.units(s)) else {
                        return 0;
                    };
                    let added = n.min(8 - old);
                    if added == 0 || !self.catchment.wake(p) {
                        return 0;
                    }
                    let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
                    if matches!(
                        level.set_block(h, p, palette.levels[(old + added) as usize], flags),
                        Ok(true)
                    ) {
                        added
                    } else {
                        0
                    }
                });
                self.reserve_dirty |= prior != self.reserve.units();
            }
            let Ok(coast) = crate::coast::Coast::load(h) else {
                self.fault = true;
                return;
            };
            let batch = self.catchment.advance(self.clock / 4, |p| {
                if !(-64..320).contains(&p[1]) {
                    return Cell::Solid;
                }
                if self
                    .region
                    .as_ref()
                    .is_some_and(|r| r.enabled && r.contains(p))
                {
                    return Cell::Protected;
                }
                let Some(b) = level.block_state(h, p) else {
                    return Cell::Missing;
                };
                if palette.falling.contains(&b) {
                    return Cell::Protected;
                }
                match palette.units(b) {
                    Some(0) => Cell::Air,
                    Some(n) => coast.water(h, level, p, n),
                    None => Cell::Solid,
                }
            });
            if !batch.waiting && batch.before != batch.after {
                let changed = batch
                    .before
                    .keys()
                    .chain(batch.after.keys())
                    .copied()
                    .collect::<BTreeSet<_>>();
                let states = changed.into_iter().map(|p| {
                    (
                        p,
                        palette.levels[batch.before.get(&p).copied().unwrap_or(0) as usize],
                    )
                });
                if !commit(h, level, palette, states, &batch.after, None) {
                    self.fault = true;
                    return;
                }
                self.coast_in += batch.supplied;
                self.coast_out += batch.returned;
            }
        }
        let Some(r) = region else {
            return;
        };
        // Four unchanged phases cover every horizontal sweep order. Keep
        // entity checks running and rescan each second for chunk transitions.
        if self.still >= 4 && !self.ticks.is_multiple_of(20) && !self.waiting {
            self.slept += 1;
            crate::forces::apply(
                h,
                level,
                &self.last,
                &self.last,
                r.effects,
                &mut self.hazards,
            );
            return;
        }
        let mut open = BTreeSet::new();
        let mut water = BTreeMap::new();
        let mut states = BTreeMap::new();
        for p in r.cells() {
            let Some(state) = level.block_state(h, p) else {
                self.waiting = true;
                return;
            };
            if let Some(units) = palette.units(state) {
                open.insert(p);
                states.insert(p, state);
                if units > 0 {
                    water.insert(p, units);
                }
            }
        }
        self.waiting = false;
        // A bucket removes water into an air cell. A solid replacing a wet
        // cell displaces it locally instead, even if the fluid tick was skipped.
        let mut displaced = Vec::new();
        let mut iced = 0_u64;
        for (&p, &n) in &self.last {
            if !open.contains(&p) {
                if crate::frost::became_ice(h, level, p, n) {
                    iced += u64::from(n);
                } else {
                    displaced.push((p, n));
                }
            }
        }
        if r.effects & crate::surge::SURGE != 0 {
            self.surges.displacement(&displaced);
        }
        for (p, mut left) in displaced {
            let [x, y, z] = p;
            let mut frontier = std::collections::VecDeque::from([
                [x, y + 1, z],
                [x - 1, y, z],
                [x + 1, y, z],
                [x, y, z - 1],
                [x, y, z + 1],
                [x, y - 1, z],
            ]);
            let mut seen = BTreeSet::new();
            while let Some(q) = frontier.pop_front() {
                if !open.contains(&q) || !seen.insert(q) {
                    continue;
                }
                let cell = water.entry(q).or_insert(0);
                let added = (8 - *cell).min(left);
                *cell += added;
                left -= added;
                if left == 0 {
                    break;
                }
                let [a, b, c] = q;
                frontier.extend([
                    [a, b + 1, c],
                    [a - 1, b, c],
                    [a + 1, b, c],
                    [a, b, c - 1],
                    [a, b, c + 1],
                    [a, b - 1, c],
                ]);
            }
            if left > 0 {
                self.fault = true;
                return;
            }
        }
        let Ok(mut exchange) = cycle::plan(h, level, r, self.ticks, &open, &mut water) else {
            self.fault = true;
            return;
        };
        let mut supply = exchange.supplied;
        let mut outflow = exchange.returned;
        for (&p, &rate) in &r.sources {
            if rate == cycle::SEEP {
                continue;
            }
            if !open.contains(&p) {
                continue;
            }
            // Ocean boundaries hold the selected sea level. Exchange only
            // across this inlet, never drain through an obstruction above it.
            if rate == 0 {
                let [x, y, z] = p;
                let above = [x, y + 1, z];
                if water.get(&p) == Some(&8) && open.contains(&above) {
                    outflow += u64::from(water.remove(&above).unwrap_or_default());
                }
            }
            let n = water.entry(p).or_default();
            let added = (8 - *n).min(if rate == 0 { 8 } else { rate });
            *n += added;
            supply += u64::from(added);
        }
        hydraulics::step(&mut water, &open, self.ticks / 4);
        self.surges.advance(&mut water, &open, r.effects);
        if !commit(h, level, palette, states, &water, Some(&mut exchange)) {
            self.fault = true;
            return;
        }
        if self.ticks.is_multiple_of(20)
            && r.effects & (cycle::RAIN | cycle::SNOWMELT | cycle::GROUNDWATER | cycle::EVAPORATION)
                != 0
        {
            self.snow = exchange.snow;
            self.groundwater = exchange.groundwater;
            self.precipitation += exchange.precipitation;
        }
        self.frost.frozen += iced;
        self.frost
            .advance(h, level, r, self.ticks, &self.last, &mut water);
        crate::forces::apply(h, level, &water, &self.last, r.effects, &mut self.hazards);
        self.supplied += supply;
        self.returned += outflow;
        self.still =
            if self.last == water && r.sources.is_empty() && r.effects & crate::surge::SURGE == 0 {
                self.still.saturating_add(1)
            } else {
                0
            };
        self.last = water;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_and_pre_upgrade_world_load() {
        let mut region = Region::new([0, 10, 0], [1, 15, 1]).unwrap();
        region.sources.insert([0, 11, 1], cycle::SEEP);
        let old = region.encode();
        let mut s = Simulation::decode(&old).unwrap();
        assert!(!s.automatic);
        assert!(s.touch([1, 12, 1]));
        assert!(!s.touch([2, 12, 1]));
        assert_eq!(s.catchment.pending(), 0);
        let mut bytes = vec![3, 1];
        bytes.extend(old);
        let mut on = Simulation::decode(&bytes).unwrap();
        assert_eq!(on.region, Some(region));
        assert!(on.touch([2, 12, 1]));
        assert_eq!(on.catchment.pending(), 1);
        let mut off = Simulation::decode(&[3, 2]).unwrap();
        assert!(off.paused && !off.touch([3, 12, 1]));
        assert!(Simulation::decode(&[3, 3]).is_none());
        assert!(Simulation::decode(&bytes[..8]).is_none());
    }
}
