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
    pub policy: crate::policy::Policy,
    pub review: Option<crate::policy::Review>,
    pub pending_mode: Option<(Option<EntityRef>, crate::policy::Mode)>,
    // The showcase has two independent experiments. Either may be visited
    // while the other continues at a distance, sharing only the server clock.
    pub other: Option<Box<Simulation>>,
    pub basin: crate::basin::Basin,
    pub basin_persisted: bool,
    pub geometry: Option<Vec<(Pos, BlockState)>>,
    missing: Option<Pos>,
    pub shore: Option<crate::shore::Shore>,
    pub region: Option<Region>,
    pub automatic: bool,
    pub paused: bool,
    pub catchment: Catchment,
    pub managed: crate::automatic::Managed,
    pub surges: crate::surge::Surges,
    pub hazards: crate::forces::Hazards,
    pub palette: Option<Palette>,
    pub clock: u64,
    // Host callbacks can also run while the server is processing packets
    // for a frozen world. This stamp belongs to the live world, not a region.
    last_tick: Option<i64>,
    pub reserve: crate::reserve::Reserve,
    pub reserve_dirty: bool,
    pub meter_dirty: bool,
    pub frost: crate::frost::Frost,
    pub coast_in: u64,
    pub coast_out: u64,
    pub snow: u16,
    pub groundwater: u16,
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
    pub(crate) falling: Vec<BlockState>,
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
    pub fn begin_tick(&mut self, time: Option<i64>) -> bool {
        // /tick step keeps isFrozen true. The world's simulation time
        // advances once for each allowed step, independent of daylight.
        if time.is_some() && time == self.last_tick {
            return false;
        }
        self.last_tick = time;
        true
    }

    pub fn decode(data: &[u8]) -> Option<Self> {
        let (policy, data) = crate::policy::Policy::decode(data)?;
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
        if region.as_ref().is_some_and(|r| policy.overlaps(r))
            || (!policy.mode.physical()
                && (flags != 0 || region.as_ref().is_some_and(|r| r.enabled)))
        {
            return None;
        }
        Some(Self {
            policy,
            region,
            automatic: flags == 1,
            paused: flags == 2,
            ..Default::default()
        })
    }

    // Frontier exploration, restored records, inlets and displaced water
    // must all respect the detailed pond's block projection. Only the
    // projected layers are reserved. A separate high stream remains free.
    pub(crate) fn shore_free(&self, origin: Pos) -> bool {
        self.managed
            .positions()
            .chain(self.reserve.positions())
            .all(|p| crate::shore::Shore::index(origin, p).is_none())
    }

    pub fn read_inlets(&mut self, h: &mut dyn ServerHost) {
        match crate::coast::Coast::load(h) {
            Ok(coast) => {
                for p in &coast.points {
                    self.reserve_dirty |= self.managed.release(*p);
                    self.catchment.wake(*p);
                }
                self.managed.inlets = coast.points;
            }
            Err(_) => self.fault = true,
        }
    }

    pub fn mode(&mut self, h: &mut dyn ServerHost, automatic: bool, paused: bool) {
        if !self.automatic && automatic {
            self.read_inlets(h);
        }
        if self.automatic && !automatic {
            if let Some(level) = h.level("minecraft:overworld")
                && let Some(fluid) = h.fluid_key("minecraft:water")
            {
                for p in self.catchment.positions().chain(self.managed.positions()) {
                    level.schedule_fluid_tick(h, p, fluid, 1);
                }
            }
            self.reserve_dirty |= self.managed.len() != 0;
            self.managed = crate::automatic::Managed::default();
            self.catchment = Catchment::default();
        }
        self.automatic = automatic;
        self.paused = paused;
    }

    pub fn water_tick(&mut self, pos: Pos) -> bool {
        // A gate edit next to a managed column should wake it, but a
        // neighbour's own water tick must remain with its original owner.
        if self.automatic
            && !self.managed.owns(pos)
            && !self
                .region
                .as_ref()
                .is_some_and(|r| r.enabled && r.contains(pos))
        {
            return false;
        }
        self.touch(pos)
    }

    pub fn touch(&mut self, pos: Pos) -> bool {
        if self.policy.protected(pos) {
            return false;
        }
        if self.other.as_mut().is_some_and(|s| s.touch(pos)) {
            return true;
        }
        if self
            .region
            .as_ref()
            .is_some_and(|r| r.enabled && r.contains(pos))
        {
            self.still = 0;
            return true;
        }
        if !self.automatic || !self.managed.connected(pos) {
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
                "Flow region inactive. reserve={} coast_in={} coast_out={} auto={} pending={} skipped={} fault={} managed={}",
                self.reserve.units(),
                self.coast_in,
                self.coast_out,
                self.automatic,
                self.catchment.pending(),
                self.skipped,
                self.fault,
                self.managed.len()
            );
        };
        let state = if self.fault {
            "write error"
        } else if !r.enabled {
            "disabled"
        } else if self.basin.base.is_some() {
            "distant"
        } else if self.waiting {
            "waiting for chunks"
        } else {
            "active"
        };
        format!(
            "Flow {state} units={} supplied={} springs={} steps={} returned={} effects={} auto={} pending={} skipped={} snow={} groundwater={} precipitation={} slept={} frozen={} reserve={} coast_in={} coast_out={} sealed={} far={} far_sleep={} reunions={} managed={} ice={} thawed={}",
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
            self.basin.balance.precipitation,
            self.slept,
            self.frost.frozen,
            self.reserve.units(),
            self.coast_in,
            self.coast_out,
            self.basin.reserved(),
            self.basin.steps,
            self.basin.asleep,
            self.basin.returns,
            self.managed.len(),
            self.basin.ice.len() * 8,
            self.frost.thawed,
        )
    }
    pub fn leaving_pending(&self, next: Option<&Region>) -> bool {
        self.basin.pending()
            && !matches!((&self.region,next),(Some(r),Some(n)) if r.min==n.min && r.max==n.max)
    }
    pub fn gate_target(&self, at: Pos) -> Option<&Self> {
        if self.region.as_ref().is_some_and(|r| r.min == at) {
            Some(self)
        } else {
            self.other
                .as_deref()
                .filter(|s| s.region.as_ref().is_some_and(|r| r.min == at))
        }
    }
    pub fn select_gate(&mut self, next: &Region) {
        if !self
            .region
            .as_ref()
            .is_some_and(|r| r.min != next.min && crate::showcase::fixture(r))
        {
            return;
        }
        let other = self.other.get_or_insert_with(Default::default);
        macro_rules! swap {
            ($($field:ident),+)=>{ $(std::mem::swap(&mut self.$field,&mut other.$field);)+ };
        }
        swap!(
            region,
            basin,
            geometry,
            missing,
            surges,
            hazards,
            frost,
            snow,
            groundwater,
            still,
            slept,
            ticks,
            supplied,
            returned,
            last,
            waiting
        );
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
        if !self.region.as_ref().is_some_and(|r| {
            (r.enabled && next.enabled || self.basin.pending())
                && r.min == next.min
                && r.max == next.max
        }) {
            *self = Self {
                policy: std::mem::take(&mut self.policy),
                other: self.other.take(),
                automatic: self.automatic,
                paused: self.paused,
                basin_persisted: self.basin_persisted,
                catchment: std::mem::take(&mut self.catchment),
                managed: std::mem::take(&mut self.managed),
                palette: self.palette.take(),
                shore: self.shore.take(),
                clock: self.clock,
                last_tick: self.last_tick,
                reserve: std::mem::take(&mut self.reserve),
                reserve_dirty: self.reserve_dirty,
                meter_dirty: self.meter_dirty,
                coast_in: self.coast_in,
                coast_out: self.coast_out,
                skipped: self.skipped,
                ..Default::default()
            };
        }
        self.still = 0;
        self.basin.idle = 0;
        if self.managed.len() != 0 && next.enabled {
            for p in next.cells() {
                self.reserve_dirty |= self.managed.release(p);
            }
        }
        self.region = Some(next);
    }
    pub fn update(&mut self, h: &mut dyn ServerHost, level: LevelRef) {
        if self.fault {
            return;
        }
        if let Some(secondary) = &mut self.other {
            secondary.update(h, level);
            if secondary.fault {
                self.fault = true;
                return;
            }
        }
        if let Some(shore) = &mut self.shore {
            if self.palette.is_none() {
                self.palette = Palette::new(h);
            }
            if let Some(palette) = &self.palette {
                shore.update(h, level, palette, self.policy.extensions);
            } else {
                self.fault = true;
            }
            if self.fault || (!self.automatic && !self.region.as_ref().is_some_and(|r| r.enabled)) {
                return;
            }
        }
        let region = self.region.as_ref().filter(|r| r.enabled);
        if region.is_some() {
            self.ticks += 1;
        }
        self.clock = self.clock.wrapping_add(1);
        let advance = self.automatic
            && (self.catchment.pending() > 0 || !self.reserve.empty() || self.managed.restoring())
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
            let protected = |p| {
                self.policy.protected(p)
                    || self
                        .region
                        .as_ref()
                        .is_some_and(|r| r.enabled && r.contains(p))
                    || self.shore.as_ref().is_some_and(|s| s.local(p).is_some())
            };
            self.reserve_dirty |= self.managed.resume(|p, n| {
                if protected(p) {
                    return Some(false);
                }
                let b = level.block_state(h, p)?;
                if palette.falling.contains(&b) || palette.units(b) != Some(n) {
                    return Some(false);
                }
                self.catchment.wake(p).then_some(true)
            });
            if !self.reserve.empty() {
                let prior = self.reserve.units();
                self.reserve.settle(|p, n| {
                    if !(-64..320).contains(&p[1]) || protected(p) {
                        return 0;
                    }
                    let Some(old) = level
                        .block_state(h, p)
                        .filter(|s| !palette.falling.contains(s))
                        .and_then(|s| palette.units(s))
                    else {
                        return 0;
                    };
                    if !self.managed.room(p) || old > 0 && !self.managed.matches(p, old) {
                        return 0;
                    }
                    let added = n.min(8 - old);
                    if added == 0 || !self.catchment.wake(p) {
                        return 0;
                    }
                    let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
                    if matches!(
                        level.set_block(h, p, palette.levels[(old + added) as usize], flags),
                        Ok(true)
                    ) {
                        self.managed.mark(p, old + added);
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
                if protected(p) {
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
                    Some(n) => self.managed.filter(p, coast.water(h, level, p, n)),
                    None => Cell::Solid,
                }
            });
            if !self.managed.fits(&batch) {
                self.skipped += 1;
            } else if !batch.waiting && batch.before != batch.after {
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
                self.managed.committed(&batch);
                self.reserve_dirty = true;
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
                &crate::forces::Currents::default(),
                r.effects,
                &mut self.hazards,
            );
            return;
        }
        if self
            .missing
            .is_some_and(|p| level.block_state(h, p).is_none())
        {
            self.advance_distant(h, level);
            return;
        }
        self.missing = None;
        let mut open = BTreeSet::new();
        let mut barriers = Vec::new();
        let mut water = BTreeMap::new();
        let mut states = BTreeMap::new();
        for p in r.cells() {
            let Some(state) = level.block_state(h, p) else {
                self.waiting = true;
                self.missing = Some(p);
                self.advance_distant(h, level);
                return;
            };
            if let Some(units) = palette.units(state) {
                open.insert(p);
                states.insert(p, state);
                if units > 0 {
                    water.insert(p, units);
                }
            } else {
                barriers.push((p, state));
            }
        }
        self.waiting = false;
        let returning = self.basin.base.is_some();
        // Cache only solid-state geometry. Moving water changes constantly
        // and must never cause a collision query per block per step.
        let mut replacement = None;
        if returning || self.geometry.as_ref() != Some(&barriers) {
            let mut links = Vec::new();
            let water_key = h.fluid_key("minecraft:water");
            for &(p, state) in &barriers {
                if crate::aperture::adjacent(p)
                    .iter()
                    .filter(|q| open.contains(*q))
                    .take(2)
                    .count()
                    != 2
                    || h.block_states().is_solid_render(state) == Some(true)
                    || !h
                        .state_fluid_state(state)
                        .is_some_and(|f| f.is_empty() || Some(f.fluid) == water_key)
                {
                    continue;
                }
                if let Some(boxes) = level.block_shape(h, state, p, BlockShapeKind::Collision) {
                    crate::aperture::measure(p, &boxes, &open, &mut links);
                }
            }
            replacement = Some(links);
            self.basin.ground.clear();
        }
        if r.effects & (cycle::RAIN | cycle::SNOWMELT | cycle::GROUNDWATER | cycle::EVAPORATION)
            != 0
        {
            cycle::survey(
                h,
                level,
                r,
                self.ticks,
                &open,
                &water,
                &mut self.basin.ground,
            );
        } else {
            self.basin.ground.clear();
        }
        let mut basin = if returning {
            self.basin.clone()
        } else {
            crate::basin::Basin {
                held: self.basin.held.clone(),
                ..Default::default()
            }
        };
        if returning {
            let mut projected = self.last.clone();
            if !basin.rejoin(&open, &water, &mut projected) {
                self.fault = true;
                return;
            }
            water = projected;
        }
        // A bucket removes water into an air cell. A solid replacing a wet
        // cell displaces it locally instead, even if the fluid tick was skipped.
        let mut displaced = Vec::new();
        let mut iced = 0_u64;
        for (&p, &n) in &self.last {
            if !returning && !open.contains(&p) {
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
        for (p, n) in displaced {
            basin.hold(p, u32::from(n));
        }
        basin.settle(&open, &mut water);
        let Ok(mut exchange) = cycle::plan(
            h,
            level,
            r,
            self.ticks,
            &open,
            &mut water,
            &self.basin.ground,
        ) else {
            self.fault = true;
            return;
        };
        let (source_in, source_out) = crate::basin::exchange(r, &open, &mut water);
        let supply = exchange.supplied + source_in;
        let outflow = exchange.returned + source_out;
        let mut currents = crate::forces::Currents::new(r);
        let mut drops = crate::spill::Drops::default();
        hydraulics::transport(&mut water, &open, self.ticks / 4, |a, b, n| {
            currents.observe(a, b, n);
            drops.observe(a, b, n);
        });
        crate::aperture::pass(
            replacement.as_deref().unwrap_or(&self.basin.openings),
            &mut water,
            self.ticks / 4,
        );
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
        }
        if returning {
            self.basin = basin;
        } else {
            self.basin.held = basin.held;
        }
        self.basin.balance.record(exchange.balance);
        self.basin.open = open;
        if let Some(links) = replacement {
            self.basin.openings = links;
            self.geometry = Some(barriers);
        }
        self.frost.frozen += iced;
        let thaw = !self.basin.ice.is_empty()
            && self.ticks.is_multiple_of(20)
            && r.effects & crate::frost::FREEZE != 0
            && self.frost.thaw(
                h,
                level,
                &mut self.basin.ice,
                &mut water,
                &mut self.basin.open,
            );
        if thaw {
            self.geometry = None;
        } else if let Some(p) = self
            .frost
            .advance(h, level, r, self.ticks, &self.last, &mut water)
        {
            self.basin.freeze(p);
            self.geometry = None;
        }
        drops.share(h, level, self.ticks / 4, &self.basin.open, &water);
        crate::forces::apply(
            h,
            level,
            &water,
            &self.last,
            &currents,
            r.effects,
            &mut self.hazards,
        );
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

    fn advance_distant(&mut self, h: &mut dyn ServerHost, level: LevelRef) {
        let Some(r) = self.region.as_ref().filter(|r| r.enabled) else {
            return;
        };
        if self.basin.open.is_empty() {
            return;
        }
        self.basin.leave(&self.last);
        let exposed = self.ticks.is_multiple_of(20)
            && r.effects
                & (cycle::RAIN | cycle::SNOWMELT | cycle::GROUNDWATER | cycle::EVAPORATION)
                != 0;
        if exposed {
            let mut water = self.last.clone();
            let Ok(mut weather) = cycle::plan(
                h,
                level,
                r,
                self.ticks,
                &self.basin.open,
                &mut water,
                &self.basin.ground,
            ) else {
                self.fault = true;
                return;
            };
            if weather.commit(h).is_err() {
                self.fault = true;
                return;
            }
            self.last = water;
            self.supplied += weather.supplied;
            self.returned += weather.returned;
            self.basin.balance.record(weather.balance);
            self.snow = weather.snow;
            self.groundwater = weather.groundwater;
        }
        let (input, output) = self
            .basin
            .advance(r, &mut self.last, self.ticks / 4, exposed);
        self.supplied += input;
        self.returned += output;
        self.still = 0;
    }
    fn snapshot(&self) -> Option<Vec<u8>> {
        let r = self.region.as_ref()?;
        if self.basin.open.is_empty() && !self.basin.pending() && self.basin.ice.is_empty() {
            return Some(Vec::new());
        }
        Some(
            self.basin
                .encode(r, &self.last, self.ticks, self.supplied, self.returned),
        )
    }
    fn restore_snapshot(&mut self, bytes: &[u8]) -> Option<()> {
        if bytes.is_empty() {
            return Some(());
        }
        let saved = crate::basin::Basin::decode(bytes, self.region.as_ref()?)?;
        self.last = saved.current;
        self.ticks = saved.ticks;
        self.supplied = saved.supplied;
        self.returned = saved.returned;
        self.basin = saved.basin;
        Some(())
    }
    fn stores(&self) -> Option<Vec<u8>> {
        if self.region.is_none() {
            return Some(vec![0]);
        }
        let primary = self.snapshot()?;
        let mut data = b"FBW\x01".to_vec();
        data.extend((primary.len() as u32).to_le_bytes());
        data.extend(primary);
        if let Some(other) = &self.other {
            let config = other.region.as_ref()?.encode();
            data.extend((config.len() as u16).to_le_bytes());
            data.extend(config);
            data.extend(other.snapshot()?);
        }
        Some(data)
    }
    fn restore_stores(&mut self, bytes: &[u8], showcase: bool) -> Option<()> {
        let bytes = bytes.strip_prefix(b"FBW\x01")?;
        let (len, body) = bytes.split_at_checked(4)?;
        let primary = u32::from_le_bytes(len.try_into().ok()?) as usize;
        let (active, body) = body.split_at_checked(primary)?;
        self.restore_snapshot(active)?;
        if !body.is_empty() {
            let current = self.region.as_ref()?;
            if !showcase || !crate::showcase::fixture(current) {
                return None;
            }
            let (len, body) = body.split_at_checked(2)?;
            let (config, saved) =
                body.split_at_checked(u16::from_le_bytes(len.try_into().ok()?) as usize)?;
            let r = Region::decode(config)?;
            if !crate::showcase::fixture(&r)
                || r.min == current.min
                || self.policy.overlaps(&r)
                || !self.policy.mode.physical()
            {
                return None;
            }
            let mut other = Box::new(Self {
                region: Some(r),
                ..Self::default()
            });
            other.restore_snapshot(saved)?;
            self.other = Some(other);
        }
        Some(())
    }
    pub fn save_basin(&mut self, h: &dyn ServerHost) {
        if self.fault || (self.region.is_none() && !self.basin_persisted) {
            return;
        }
        let Some(data) = self.stores() else {
            self.fault = true;
            return;
        };
        if h.world_data_files().write(&basin_path(), &data).is_err() {
            self.fault = true;
        } else {
            self.basin_persisted = data != [0];
        }
    }
    pub fn load_basin(&mut self, h: &dyn ServerHost, showcase: bool) {
        match h.world_data_files().read(&basin_path()) {
            Err(ConfigFileError::NotFound) => {}
            Ok(bytes) if bytes == [0] => {}
            Ok(bytes) => {
                self.basin_persisted = true;
                if self.restore_stores(&bytes, showcase).is_none() {
                    self.fault = true;
                }
            }
            _ => self.fault = true,
        }
    }
}

fn basin_path() -> ConfigPath {
    ConfigPath::new("basin.bin").expect("managed water store")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_supply_and_displacement_do_not_overlap_a_detailed_shore() {
        let mut s = Simulation::default();
        let origin = [-16, 180, -20];
        let edge = [15, 179, 19];
        assert!(s.shore_free(origin));
        for outside in [
            [16, 179, 0],
            [0, 179, 20],
            [-17, 179, 0],
            [0, 179, -21],
            [0, 191, 0],
            [0, 171, 0],
        ] {
            assert!(s.managed.mark(outside, 6));
        }
        assert!(s.shore_free(origin));
        assert!(s.managed.mark(edge, 4));
        assert!(!s.shore_free(origin));
        let data = s.policy.encode(true, false, None);
        let mut restored = Simulation::decode(&data).unwrap();
        (restored.managed, restored.reserve) =
            crate::automatic::Managed::decode(&s.managed.encode(&s.reserve)).unwrap();
        assert!(restored.automatic && restored.managed.restoring());
        assert!(!restored.shore_free(origin));
        assert!(restored.managed.release(edge));
        assert!(restored.shore_free(origin));
        restored.managed.inlets.insert([-16, 172, -20]);
        assert!(!restored.shore_free(origin));
        restored.managed.inlets.clear();
        assert!(restored.reserve.credit([0, 190, 0], 1));
        assert!(!restored.shore_free(origin));
        assert!(restored.shore_free([i32::MIN, i32::MAX, i32::MAX]));
    }

    #[test]
    fn an_old_stream_next_to_a_new_gate_keeps_its_ticks() {
        let mut s = Simulation {
            automatic: true,
            ..Default::default()
        };
        let gate = [12, 70, 0];
        let old = [13, 70, 0];
        assert!(!s.water_tick(old));
        assert_eq!(s.catchment.pending(), 0);
        assert!(s.managed.mark(gate, 8));
        assert!(!s.water_tick(old));
        assert!(s.touch(old));
        assert!(s.water_tick(gate));
        assert_eq!(s.catchment.pending(), 1);
        s.region = Region::new([22, 70, 0], [26, 72, 1]);
        assert!(s.water_tick([23, 70, 1]));
        assert!(!s.water_tick([23, 71, 2]));
    }

    #[test]
    fn the_lab_and_dam_keep_independent_displacement_and_remote_storage() {
        let a = Region::new([-110, 65, 10], [-82, 72, 26]).unwrap();
        let b = Region::new([99, 71, 16], [109, 78, 20]).unwrap();
        let mut s = Simulation {
            region: Some(a.clone()),
            ..Default::default()
        };
        s.basin.hold(a.min, 4);
        s.basin.open.insert(a.min);
        s.last.insert(a.min, 6);
        s.basin.leave(&s.last);
        s.last.insert(a.min, 7);
        s.select_gate(&b);
        assert!(s.region.is_none());
        s.region = Some(b.clone());
        s.basin.hold(b.min, 3);
        s.select_gate(&a);
        assert_eq!(s.basin.reserved(), 4);
        let blob = s.stores().unwrap();
        let mut restored = Simulation {
            region: Some(a.clone()),
            ..Default::default()
        };
        assert!(restored.restore_stores(&blob, false).is_none());
        assert!(
            restored
                .restore_stores(&blob[..blob.len() - 1], true)
                .is_none()
        );
        restored.restore_stores(&blob, true).unwrap();
        assert_eq!(restored.last.get(&a.min), Some(&7));
        assert_eq!(restored.basin.base.as_ref().unwrap().get(&a.min), Some(&6));
        restored.select_gate(&b);
        assert_eq!(restored.basin.reserved(), 3);
        assert_eq!(restored.region, Some(b));
    }
    #[test]
    fn repeated_network_ticks_do_not_charge_water_or_replay_steps() {
        let mut world = Simulation::default();
        assert!(world.begin_tick(Some(813)));
        for _ in 0..42 {
            assert!(!world.begin_tick(Some(813)));
        }
        let mut counted = 0;
        for tick in 814..820 {
            counted += usize::from(world.begin_tick(Some(tick)));
            counted += usize::from(world.begin_tick(Some(tick)));
        }
        assert_eq!(counted, 6);
        assert!(world.begin_tick(Some(3)));
        assert!(world.begin_tick(None));
        assert!(world.begin_tick(None));
    }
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
        assert!(on.automatic);
        assert!(on.water_tick([1, 12, 1]));
        // Version 3 did not record automatic ownership. A neighbouring
        // stream stays with Horizon until an explicit claim is made.
        let adjacent = [2, 12, 1];
        assert!(!on.water_tick(adjacent));
        assert!(!on.touch(adjacent));
        assert_eq!(on.catchment.pending(), 0);
        assert!(on.managed.mark(adjacent, 8));
        assert!(on.water_tick(adjacent));
        assert_eq!(on.catchment.pending(), 1);
        let mut off = Simulation::decode(&[3, 2]).unwrap();
        assert!(off.paused && !off.touch([3, 12, 1]));
        assert!(Simulation::decode(&[3, 3]).is_none());
        assert!(Simulation::decode(&bytes[..8]).is_none());
    }
}
