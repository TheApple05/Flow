//! A managed near-shore patch. The server sends read-only samples to nearby
//! players. Stock water blocks are the coarse collision and swimming proxy.
//! The authoritative fractional state (including airborne water) is saved
//! separately. No preset or graphics state is read by this code.
mod bubbles;
mod codec;
mod fringe;
mod glow;
pub mod hulls;
mod keel;
mod light;
mod rail;
mod relief;
pub(crate) mod route;
pub(crate) mod travel;
pub mod view;

use crate::surf::{Column, H, MAX_BED, MIN_BED, N, Pool, UNIT, W, cell_at};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Pos = [i32; 3];
pub(crate) fn channel() -> PayloadId {
    PayloadId("flow:shore".into())
}
pub(crate) fn path() -> ConfigPath {
    ConfigPath::new("shore.bin").expect("constant shore data path")
}
pub fn register(r: &mut dyn Registrar, underwater: &std::sync::OnceLock<ParticleKey>) {
    let _ = underwater.set(r.particle_key("minecraft:underwater"));
    r.payload_handlers()
        .registrar("1")
        .play_to_client(channel(), Some(Arc::new(view::Receive)));
}

#[derive(Clone)]
pub struct Shore {
    pub origin: Pos,
    pub pool: Pool,
    enabled: bool,
    dirty: BTreeSet<usize>,
    // Only cells traced by falling water, rebuilt from loaded blocks on restore.
    obstacles: BTreeMap<Pos, bool>,
    relief: relief::Relief,
    swimmers: travel::Swimmers,
    pub(crate) paddlers: crate::craft::Paddlers,
    /// Next column on first visit to a pre-vegetation save. N means complete.
    growth: Option<usize>,
    offset: usize,
    waiting: Option<Pos>,
    fault: bool,
    writes: u64,
    bytes: u64,
    last_water: Vec<i32>,
    rails: rail::Rails,
    pub effects: u16,
    pub(crate) hulls: Vec<crate::api::Body>,
    pub(crate) requests: u8,
    wake: u64,
    last_sent: u64,
    last_ridge: u64,
    ridge_bytes: u64,
    ridge_updates: u64,
}

fn valid([x, y, z]: Pos) -> bool {
    x.unsigned_abs() <= 29_999_900 && z.unsigned_abs() <= 29_999_900 && (-54..=301).contains(&y)
}

impl Shore {
    fn new(origin: Pos, pool: Pool) -> Self {
        let last_water = pool
            .cell
            .iter()
            .map(|c| (c.bed * 8 + (c.mass + UNIT / 16) / (UNIT / 8)).min(MAX_BED * 8))
            .collect();
        Self {
            origin,
            pool,
            enabled: true,
            dirty: BTreeSet::new(),
            obstacles: BTreeMap::new(),
            relief: relief::Relief::new(origin),
            swimmers: Default::default(),
            paddlers: Default::default(),
            growth: None,
            waiting: None,
            fault: false,
            writes: 0,
            bytes: 0,
            last_water,
            rails: Default::default(),
            offset: 0,
            effects: 15 | crate::cycle::RAIN | crate::surge::SURGE,
            hulls: Vec::new(),
            requests: 0,
            wake: 0,
            last_sent: 0,
            last_ridge: 0,
            ridge_bytes: 0,
            ridge_updates: 0,
        }
    }
    pub fn active(&self) -> bool {
        self.enabled && !self.fault
    }
    pub fn overlaps(&self, r: &crate::region::Region) -> bool {
        let [x, y, z] = self.origin;
        let min = [x, y + MIN_BED, z];
        let max = [x + W as i32 - 1, y + MAX_BED, z + H as i32 - 1];
        (0..3).all(|k| r.min[k] <= max[k] && min[k] <= r.max[k])
    }
    pub fn showcase(h: &dyn ServerHost) -> Result<Self, &'static str> {
        let mut s = Self::sample(h, [-16, 63, -12])?;
        for c in &mut s.pool.cell {
            c.fresh = 0;
            crate::composition::initial(c);
        }
        s.pool.ocean = true;
        s.pool.swell = 1.;
        s.pool.feed = Some([16, 112, 1]);
        if !s.write(h) {
            return Err("Cannot persist Cascade Cove");
        }
        Ok(s)
    }
    pub(crate) fn index([a, b, c]: Pos, [x, y, z]: Pos) -> Option<usize> {
        let dy = y.checked_sub(b)?;
        if !(MIN_BED..=MAX_BED).contains(&dy) {
            return None;
        }
        cell_at(x.checked_sub(a)? as f32, z.checked_sub(c)? as f32)
    }
    pub(crate) fn local(&self, p: Pos) -> Option<usize> {
        Self::index(self.origin, p)
    }
    pub fn contains(&self, p: Pos) -> bool {
        self.active() && self.local(p).is_some()
    }
    // Sampling a high pool must not suppress ordinary block ticks in
    // the air, builds or water between it and the lower shore.
    pub(crate) fn sample_column(&self, p: Pos) -> Option<(Column, i32)> {
        if !self.active() {
            return None;
        }
        if let Some(i) = self.local(p) {
            return Some((self.pool.cell[i], self.origin[1]));
        }
        let delta = |k: usize| p[k].checked_sub(self.origin[k]);
        let at = [delta(0)?, delta(1)?, delta(2)?];
        self.pool.ledges.get(&at).map(|&c| (c, p[1]))
    }
    pub(crate) fn available(&self) -> bool {
        self.active() && self.waiting.is_none() && self.dirty.is_empty()
    }
    pub fn touch(&mut self, p: Pos) {
        if let Some(i) = self.local(p) {
            self.dirty.insert(i);
        }
    }
    pub fn overhead<'a>(&mut self, p: Pos, state: impl FnOnce() -> Option<&'a str>) {
        if p[1] >= self.origin[1] + MAX_BED
            && let Some(i) = self.local([p[0], self.origin[1], p[2]])
        {
            self.obstacles.remove(&p);
            // Column sampling also checks exposure to precipitation. Only
            // resample it if an overhead edit can change that exposure.
            if self.relief.edit(self.origin, p, state()) {
                self.dirty.insert(i);
            }
        }
    }
    fn column(
        h: &dyn ServerHost,
        level: LevelRef,
        origin: Pos,
        i: usize,
        palette: &crate::world::Palette,
    ) -> Result<Column, Pos> {
        let [a, y, c] = origin;
        let mut result = Column {
            bed: MIN_BED,
            ..Column::default()
        };
        let x = a + (i % W) as i32;
        let z = c + (i / W) as i32;
        let mut has_floor = false;
        let mut floor = None;
        // Stop at the air above the first continuous floor or liquid.
        // This leaves a bridge, cave roof or tree canopy alone.
        for j in MIN_BED..MAX_BED {
            let pos = [x, y + j, z];
            let b = level.block_state(h, pos).ok_or(pos)?;
            match palette.units(b) {
                Some(0) => {
                    if has_floor || j >= 0 {
                        break;
                    }
                    result.bed = j + 1;
                }
                Some(n) => {
                    result.mass += i32::from(n) * UNIT / 8;
                    has_floor = true;
                }
                None if palette.air.contains(&b.block()) => {
                    if has_floor || j >= 0 {
                        break;
                    }
                    result.bed = j + 1;
                }
                None if palette.plants.contains(&b.block()) => {
                    if result.bed + i32::from(result.film.canopy) == j {
                        result.film.canopy += 1;
                    }
                    result.mass += UNIT;
                    has_floor = true;
                }
                _ => {
                    result.mass = 0;
                    result.film.canopy = 0;
                    result.bed = j + 1;
                    floor = Some(b);
                    has_floor = true;
                }
            }
        }
        if let Some(name) = floor.and_then(|b| {
            h.block_states()
                .backend()
                .block_metadata_name(b.block())
                .ok()
        }) {
            result.film.kind = crate::film::kind(name);
        }
        let top = y + result.bed + (result.mass + UNIT - 1) / UNIT;
        let pos = [x, top, z];
        result.film.cold = level.temperature_at(h, pos).is_some_and(|v| v < 0.15);
        result.film.arid = !matches!(
            level.precipitation_at(h, pos),
            Some(BiomePrecipitation::Rain | BiomePrecipitation::Snow)
        );
        if level.can_see_sky(h, pos) != Some(true) {
            result.film.roof = 255;
            for height in top..=(top + 12).min(319) {
                let Some(b) = level.block_state(h, [x, height, z]) else {
                    break;
                };
                if palette.units(b).is_none()
                    && !palette.air.contains(&b.block())
                    && !palette.plants.contains(&b.block())
                {
                    result.film.roof = (height - y - result.bed).max(1) as u8;
                    break;
                }
            }
        }
        result.fresh = result.mass;
        crate::composition::initial(&mut result);
        Ok(result)
    }
    fn sample(h: &dyn ServerHost, origin: Pos) -> Result<Self, &'static str> {
        if !valid(origin) {
            return Err("Choose an Overworld shore between Y -54 and 301");
        }
        let level = h
            .level("minecraft:overworld")
            .ok_or("Overworld unavailable")?;
        let palette = crate::world::Palette::new(h).ok_or("Missing water states")?;
        let cells = (0..N)
            .map(|i| Self::column(h, level, origin, i, &palette))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Move closer until the entire 32 by 40 shore is loaded")?;
        if cells.iter().filter(|c| c.mass > 0).count() < 12 {
            return Err("Shore needs a body of water at this elevation");
        }
        let mut s = Self::new(origin, Pool::new(cells));
        s.growth = Some(N);
        // A new patch is closed until an operator designates the seaward edge.
        s.pool.ocean = false;
        Ok(s)
    }
    fn report(&self) -> String {
        let p = &self.pool;
        let f = &p.flow;
        let occupied = p.cell.iter().filter(|c| c.mass > 0).count();
        // A bead of rain on top of a cliff is not a ten metre wave.
        // Compare the water surface over the original submerged bed.
        let top = p
            .cell
            .iter()
            .filter(|c| c.mass > 0 && c.bed < 0)
            .map(|c| c.altitude())
            .fold(0f32, f32::max);
        let phase = if self.fault {
            "error"
        } else if !self.enabled {
            "paused"
        } else if self.waiting.is_some() && self.can_run_away() {
            "distant"
        } else if self.waiting.is_some() {
            "waiting"
        } else {
            "active"
        };
        format!(
            "Shore {phase} step={} stored={} start={} feed={} in={} out={} rain={} evap={} edits={} error={} air={} splashes={} joined={} impacts={} cells={} crest_mm={} writes={} bytes={} pushes={} ocean={} waves={} fall={:?} wait={:?} dirty={} held={} impact={:?} body_ml={} shelves={} perched={} remote_steps={} mapped={} ridge_bytes={} ridge_updates={} coating={} strides={} strokes={} drips={} prints={} breaking={} breaking_units={} plants={} surveyed={} fish_wakes={} turns={}",
            p.step,
            p.stored(),
            f.start,
            f.supplied,
            f.received,
            f.returned,
            f.rain,
            f.evaporated,
            f.edits,
            p.error(),
            p.air.len(),
            f.launched,
            f.landed,
            f.impacts,
            occupied,
            (top * 1000.) as i32,
            self.writes,
            self.bytes,
            self.wake,
            u8::from(p.ocean),
            p.swell,
            p.feed,
            self.waiting,
            self.dirty.len(),
            p.held.iter().map(|v| i64::from(v.1)).sum::<i64>(),
            p.impact.map(|v| (v * 100.).round() as i32),
            (p.cell.iter().map(|c| c.occupied).sum::<f32>() * 1_000_000.).round() as u32,
            p.ledges.len(),
            p.perched(),
            self.relief.ticks,
            u8::from(self.relief.ready()),
            self.ridge_bytes,
            self.ridge_updates,
            p.trails.stored(),
            p.trails.steps,
            p.trails.strokes,
            p.trails.drops,
            p.trails.prints,
            p.air.iter().filter(|d| d.breaking()).count(),
            p.air
                .iter()
                .filter(|d| d.breaking())
                .map(|d| d.mass)
                .sum::<i32>(),
            p.cell
                .iter()
                .map(|c| usize::from(c.film.canopy))
                .sum::<usize>(),
            self.growth.unwrap_or(0),
            p.school.wakes,
            p.school.turns
        )
    }
    pub(crate) fn write(&self, h: &dyn ServerHost) -> bool {
        h.world_data_files()
            .write(&path(), &codec::save(self))
            .is_ok()
    }
    pub fn load(h: &dyn ServerHost) -> Result<Option<Self>, ()> {
        let data = match h.world_data_files().read(&path()) {
            Ok(data) => data,
            Err(ConfigFileError::NotFound) => return Ok(None),
            Err(_) => return Err(()),
        };
        if data == [0] {
            return Ok(None);
        }
        codec::restore(&data).map(Some).ok_or(())
    }
    pub fn save(&mut self, h: &dyn ServerHost) {
        if !self.write(h) {
            self.fault = true;
        }
    }
    pub fn pause(&mut self, h: &mut dyn ServerHost, paused: bool) -> Result<(), &'static str> {
        let before = self.enabled;
        self.enabled = !paused;
        if !self.write(h) {
            self.enabled = before;
            return Err("Cannot persist shore mode");
        }
        if paused {
            self.swimmers.clear();
            self.clear_view(h);
        } else {
            self.dirty.extend(0..N);
        }
        Ok(())
    }
    fn clear_view(&self, h: &mut dyn ServerHost) {
        let players = h.players().server_players();
        if !players.is_empty() {
            let _ = h.send_payload_to_players(&players, &channel(), PayloadBytes(vec![0]));
        }
    }
    fn panel(
        &mut self,
        h: &mut dyn ServerHost,
        cmd: &CommandInvocation,
        edit: bool,
    ) -> Result<String, &'static str> {
        use crate::dial::{NAMES, Reply, Snapshot};
        let p = h
            .players()
            .acting_player()
            .ok_or("Open the panel in game")?;
        if cmd.entity != Some(p.entity())
            || p.permission_level(h).unwrap_or_default() < 2
            || p.entity().level(h) != h.level("minecraft:overworld")
        {
            return Err("Use the panel as an operator in the Overworld");
        }
        let integer = |key: &str| match cmd.argument(key) {
            Some(CommandArgumentValue::Integer(n)) => Ok(*n),
            _ => Err("Missing panel value"),
        };
        let ticket = integer("ticket")?;
        if ticket <= 0 {
            return Err("Invalid panel request");
        }
        let mut reply = Reply::Read;
        if edit {
            let Some(CommandArgumentValue::String(key)) = cmd.argument("name") else {
                return Err("Missing field");
            };
            let index = NAMES
                .iter()
                .position(|x| x.0 == key)
                .ok_or("Unknown field")?;
            if crate::point(cmd, "origin") != Some(self.origin)
                || integer("before")? != i32::from(self.pool.tuning.words()[index])
            {
                reply = Reply::Changed;
            } else {
                let mut updated = self.clone();
                updated
                    .pool
                    .tuning
                    .set(key, integer("value")?)
                    .map_err(|_| "Invalid panel value")?;
                if !updated.write(h) {
                    return Err("Cannot save shore settings");
                }
                *self = updated;
                reply = Reply::Saved;
            }
        }
        let snapshot = Snapshot {
            origin: self.origin,
            values: self.pool.tuning.words().first_chunk().copied().unwrap(),
        };
        let sent = h.send_payload_to_players(
            &[p],
            &channel(),
            PayloadBytes(snapshot.encode(ticket, reply)),
        );
        if !sent.first().is_some_and(Result::is_ok) {
            return Err(if reply == Reply::Saved {
                "Change saved. Check /flow physics"
            } else {
                "Cannot deliver panel"
            });
        }
        Ok(match reply {
            Reply::Read => "Shore controls loaded",
            Reply::Saved => "Shore change saved",
            Reply::Changed => "Shore changed. Refreshed without saving",
        }
        .into())
    }
    pub fn command(
        slot: &mut Option<Shore>,
        h: &mut dyn ServerHost,
        cmd: &CommandInvocation,
        action: &str,
    ) -> Result<String, &'static str> {
        if action == "shore" {
            if slot.is_some() {
                return Err("Release the current patch first with /flow unshore");
            }
            let s = Self::sample(h, crate::point(cmd, "origin").ok_or("Missing origin")?)?;
            if !s.write(h) {
                return Err("Cannot save shore");
            }
            let report = s.report();
            *slot = Some(s);
            return Ok(report);
        }
        if matches!(action, "panel" | "adjust") {
            return slot
                .as_mut()
                .ok_or("Select a shore before opening its controls")?
                .panel(h, cmd, action == "adjust");
        }
        let old = slot
            .as_ref()
            .ok_or("Select the north-west corner with /flow shore <x> <sea level> <z>")?;
        if matches!(action, "surf" | "status") {
            return Ok(old.report());
        }
        if action == "physics" {
            return Ok(old.pool.tuning.describe());
        }
        if action == "shelf" {
            let corner = |key| {
                let [x, y, z] = crate::point(cmd, key)?;
                Some([
                    x.checked_sub(old.origin[0])?,
                    y.checked_sub(old.origin[1])?,
                    z.checked_sub(old.origin[2])?,
                ])
            };
            let lo = corner("min").ok_or("Missing or invalid lower corner")?;
            let hi = corner("max").ok_or("Missing or invalid upper corner")?;
            if !crate::ledge::valid(lo) || !crate::ledge::valid(hi) || (0..3).any(|i| lo[i] > hi[i])
            {
                return Err("Select an ordered box above the lower shore within the patch");
            }
            let (cells, units, fresh) = old.pool.shelf_volume(lo, hi);
            return Ok(format!(
                "Flow shelf cells={cells} units={units} fresh={fresh} step={} (4096 per block)",
                old.pool.step
            ));
        }
        if action == "hull" {
            let i = old
                .local(crate::point(cmd, "pos").ok_or("Missing berth")?)
                .ok_or("Choose a position in this shore")?;
            let fleet = &old.pool.fleet;
            let key = fleet.closest(i).ok_or("No hull within four blocks")?;
            return Ok(fleet.describe(key, old.pool.step));
        }
        if action == "phases" {
            let mut sum = [0i64; 8];
            for cell in &old.pool.cell {
                let f = cell.film;
                sum[0] += f.corners.into_iter().map(i64::from).sum::<i64>();
                for (total, n) in sum[1..].iter_mut().zip([
                    f.soil,
                    f.groundwater,
                    f.snow,
                    f.slush,
                    f.ice,
                    f.vapor,
                    f.pendant,
                ]) {
                    *total += i64::from(n);
                }
            }
            let [film, soil, ground, snow, slush, ice, vapor, pendant] = sum;
            return Ok(format!(
                "Shore phases (4096 per block) film={film} soil={soil} groundwater={ground} snow={snow} slush={slush} ice={ice} vapor={vapor} pendant={pendant} effects={}",
                old.effects
            ));
        }
        if action == "unshore" {
            if old.pool.fleet.stored() > 0 {
                return Err("Turn off flooding and allow the boats to drain first");
            }
            if !old.pool.ledges.is_empty() {
                return Err(
                    "Stop the feed and drain the elevated pools or remove their floors first",
                );
            }
            if old.pool.trails.stored() > 0 {
                return Err("Step out and let the water drain from wet bodies first");
            }
            if !old.pool.held.is_empty() {
                return Err("Release retained water before ending simulation");
            }
            if !old.pool.air.is_empty() || old.pool.feed.is_some() {
                return Err("Use /flow dryfall and /flow waves 0 and let all droplets land first");
            }
            h.world_data_files()
                .write(&path(), &[0])
                .map_err(|_| "Cannot release shore")?;
            old.relinquish(h);
            old.clear_view(h);
            *slot = None;
            return Ok("Shore released to Horizon at block precision".to_string());
        }
        let mut s = old.clone();
        match action {
            "tune" => {
                let Some(CommandArgumentValue::String(key)) = cmd.argument("name") else {
                    return Err("Missing physics control");
                };
                let Some(CommandArgumentValue::Integer(value)) = cmd.argument("value") else {
                    return Err("Missing tuning value");
                };
                if let Err(reason) = s.pool.tuning.set(key, *value) {
                    return Ok(reason);
                }
            }
            "event" => {
                let Some(CommandArgumentValue::String(key)) = cmd.argument("type") else {
                    return Err("Missing event type");
                };
                let n = |k: &str| match cmd.argument(k) {
                    Some(CommandArgumentValue::Integer(v)) => Ok(*v),
                    _ => Err("Missing event argument"),
                };
                let pos = crate::point(cmd, "pos").ok_or("Missing event center")?;
                let i = s.local(pos).ok_or("Choose a location inside this shore")?;
                s.pool
                    .tuning
                    .start(key, i, n("radius")?, n("strength")?, n("duration")?)?;
            }
            "calm" => s.pool.tuning.pulse = Default::default(),
            "disable" | "enable" => {
                s.pause(h, action == "disable")?;
                if !s.enabled {
                    s.relinquish(h);
                }
                let result = s.report();
                *slot = Some(s);
                return Ok(result);
            }
            "effect" | "shoreeffect" => {
                let Some(CommandArgumentValue::String(name)) = cmd.argument("name") else {
                    return Err("Missing effect name");
                };
                let Some(CommandArgumentValue::Boolean(on)) = cmd.argument("enabled") else {
                    return Err("Expected true or false");
                };
                if matches!(name.as_str(), "trails" | "drag") {
                    let inverse = if name == "trails" {
                        crate::waders::NO_TRAILS
                    } else {
                        crate::waders::NO_DRAG
                    };
                    if *on {
                        s.effects &= !inverse;
                    } else {
                        s.effects |= inverse;
                    }
                } else if !s.pool.fleet.switch(name, *on) {
                    let bit = match name.as_str() {
                        "rain" => crate::cycle::RAIN,
                        "blast" => crate::surge::SURGE,
                        "groundwater" => crate::cycle::GROUNDWATER,
                        "snowmelt" => crate::cycle::SNOWMELT,
                        "freeze" => crate::frost::FREEZE,
                        "evaporation" => crate::cycle::EVAPORATION,
                        "gear" => crate::waders::GEAR,
                        "currents" => crate::forces::CURRENTS,
                        "boats" => crate::forces::BOATS,
                        "float" => crate::forces::FLOAT,
                        "sink" => crate::forces::SINK,
                        _ => {
                            return Err(
                                "Choose currents, drag, gear, trails, boats, rocking, capsize, flooding, sinking, float, sink, rain, evaporation, groundwater, snowmelt, blast or freeze",
                            );
                        }
                    };
                    if *on {
                        s.effects |= bit;
                    } else {
                        s.effects &= !bit;
                    }
                }
            }
            "fall" => {
                let p = crate::point(cmd, "pos").ok_or("Missing fall position")?;
                if !valid(p) {
                    return Err("Invalid fall");
                }
                let [x, y, z] = std::array::from_fn(|i| p[i] - s.origin[i]);
                if !(4..W as i32 - 4).contains(&x)
                    || !(1..H as i32 - 5).contains(&z)
                    || !(3..=176).contains(&y)
                {
                    return Err("Choose a source 3 to 176 blocks up inside the shore");
                }
                s.pool.feed = Some([x, y, z]);
            }
            "dryfall" => s.pool.feed = None,
            "tide" => {
                let Some(CommandArgumentValue::Boolean(on)) = cmd.argument("enabled") else {
                    return Err("Expected true or false");
                };
                s.pool.ocean = *on;
            }
            "waves" => {
                let Some(CommandArgumentValue::Integer(n)) = cmd.argument("percent") else {
                    return Err("Use a percentage");
                };
                if !(0..=250).contains(n) {
                    return Err("Use 0 to 250 percent");
                }
                s.pool.swell = *n as f32 / 100.;
            }
            "splash" => {
                let pos = crate::point(cmd, "pos").ok_or("Missing splash position")?;
                let i = s.local(pos).ok_or("Choose a location in this shore")?;
                s.pool.disturb(i, 3., [0., 0.]);
            }
            _ => return Err("Unknown shore command"),
        }
        if !s.write(h) {
            return Err("Cannot save shore settings");
        }
        let result = if matches!(action, "tune" | "event" | "calm") {
            s.pool.tuning.describe()
        } else {
            s.report()
        };
        *slot = Some(s);
        Ok(result)
    }

    // Reading a stock block projection as new liquid would destroy saved
    // fractional levels. Only observe the roots and stop at the first gap.
    fn observe_plants(&mut self, mut plant: impl FnMut(Pos) -> Option<bool>) {
        let [x, y, z] = self.origin;
        let start = self.growth.unwrap_or(0);
        for i in start..(start + W).min(N) {
            let c = &mut self.pool.cell[i];
            let mut stems = 0;
            for row in c.bed..MAX_BED {
                match plant([x + (i % W) as i32, y + row, z + (i / W) as i32]) {
                    Some(true) => stems += 1,
                    Some(false) => break,
                    None => return,
                }
            }
            c.film.canopy = stems;
            self.growth = Some(i + 1);
        }
    }
    fn rescan(
        &mut self,
        h: &dyn ServerHost,
        level: LevelRef,
        palette: &crate::world::Palette,
    ) -> Result<(), Pos> {
        if self.dirty.is_empty() {
            return Ok(());
        }
        // Validate all columns before applying an edit. One unavailable chunk
        // must never turn a retry into a second mass transfer.
        let updates = self
            .dirty
            .iter()
            .map(|&i| Self::column(h, level, self.origin, i, palette).map(|c| (i, c)))
            .collect::<Result<Vec<_>, _>>()?;
        self.dirty.clear();
        for (i, column) in updates {
            self.pool.cell[i].film.replace_surface(column.film);
            // Only edits against an unchanged floor are explicit water
            // transfers. A newly placed rock displaces its former contents.
            let proxy = column.bed * 8 + column.mass / (UNIT / 8);
            if column.bed != self.pool.cell[i].bed {
                self.pool.set_bed(i, column.bed);
            } else if self.last_water[i] != proxy {
                let old = self.pool.cell[i];
                let new = (old.mass + (proxy - self.last_water[i]) * UNIT / 8)
                    .clamp(0, (MAX_BED - old.bed) * UNIT);
                let c = &mut self.pool.cell[i];
                self.pool.flow.edits += i64::from(new - old.mass);
                if new > old.mass {
                    c.add(new - old.mass, new - old.mass, 0., 0.);
                } else {
                    c.take(old.mass - new);
                }
            }
            self.last_water[i] = proxy;
        }
        Ok(())
    }
    // Project the lowest full eighths back into actual water cells. A
    // still patch writes nothing. Never replace solids or aquatic plants.
    fn project(
        &mut self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        palette: &crate::world::Palette,
    ) {
        let mut budget = 36;
        // A rider needs wave contact now, even if the normal scan has
        // not yet reached the boat. Keep half the budget for that scan.
        let mut urgent = 0..self.rails.priority.len().min(budget / 2);
        while budget > 0 {
            let priority = urgent.next();
            let i = if let Some(k) = priority {
                self.rails.priority[k]
            } else {
                let i = self.offset;
                self.offset = (self.offset + 1) % N;
                i
            };
            let old = self.last_water[i];
            if let Some(next) = self.rails.target(i, &self.pool.cell[i], old) {
                let row = if next > old {
                    old.div_euclid(8)
                } else {
                    (old - 1).div_euclid(8)
                };
                let [x, y, z] = self.origin;
                let p = [x + (i % W) as i32, y + row, z + (i / W) as i32];
                let Some(state) = level.block_state(h, p) else {
                    self.waiting = Some(p);
                    return;
                };
                let target = (next - row * 8).clamp(0, 8) as usize;
                if palette.units(state).is_some() {
                    if state != palette.levels[target] {
                        let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
                        if !matches!(
                            level.set_block(h, p, palette.levels[target], flags),
                            Ok(true)
                        ) {
                            self.dirty.insert(i);
                            return;
                        }
                        self.writes += 1;
                        budget -= 1;
                    }
                    self.last_water[i] = row * 8 + target as i32;
                    if self.last_water[i] == next {
                        self.rails.settled(i);
                    }
                }
            } else {
                self.rails.settled(i);
            }
            if priority.is_none() && self.offset == 0 {
                break;
            }
        }
    }
    fn entities(&mut self, h: &mut dyn ServerHost, level: LevelRef) {
        for c in &mut self.pool.cell {
            c.occupied = 0.;
        }
        let [x, y, z] = self.origin.map(f64::from);
        let mut highest = y + f64::from(self.pool.high_water());
        if self.pool.trails.stored() > 0 {
            highest = highest.max(y + f64::from(MAX_BED + 2));
        }
        let Some(list) =
            level.entities_in(h, [x, y - 8., z], [x + W as f64, highest, z + H as f64])
        else {
            return;
        };
        for e in list.into_iter().take(128) {
            if e.is_passenger(h) == Some(true)
                || e.no_physics(h) == Some(true)
                || e.spectator(h) == Some(true)
            {
                continue;
            }
            let (Some([lo, hi]), Some(v), Some(kind)) =
                (e.bounding_box(h), e.velocity(h), e.kind(h))
            else {
                continue;
            };
            if !lo.into_iter().chain(hi).chain(v).all(f64::is_finite) {
                continue;
            }
            let id = kind.id(h);
            let boat = id.ends_with("_boat") || id.ends_with("_raft");
            let drop = h.item_entity(e).is_some();
            if !boat && !drop && h.living(e).is_none() {
                continue;
            }
            let x0 = (lo[0] + hi[0]) * 0.5 - x;
            let z0 = (lo[2] + hi[2]) * 0.5 - z;
            let Some(i) = cell_at(x0 as f32, z0 as f32) else {
                continue;
            };
            let local = |p: [f64; 3]| [(p[0] - x) as f32, (p[1] - y) as f32, (p[2] - z) as f32];
            let feet = local(lo);
            let at = [x0.floor() as i32, feet[1].floor() as i32, z0.floor() as i32];
            let vel = v.map(|v| v.clamp(-8., 8.) as f32);
            let currents = self.effects & crate::forces::CURRENTS != 0;
            let hit = self.pool.curtain_contact(feet, local(hi), vel);
            let mut push = if currents { hit } else { [0.; 3] };
            let shelf = self.pool.ledges.get(&at).copied();
            let c = shelf.unwrap_or(self.pool.cell[i]);
            let bottom = if shelf.is_some() {
                y + f64::from(at[1])
            } else {
                y
            };
            let depth = bottom + f64::from(c.altitude()) - lo[1];
            let submerged =
                c.mass >= UNIT / 32 && depth >= -0.1 && hi[1] >= bottom + f64::from(c.bed);
            let area = ((hi[0] - lo[0]) * (hi[2] - lo[2])).clamp(0.05, 6.);
            let height = (hi[1] - lo[1]).clamp(0.05, 8.) as f32;
            let fish = crate::school::fish(&id);
            let mut load = 0.;
            if !fish
                && !boat
                && !drop
                && shelf.is_none()
                && id != "minecraft:armor_stand"
                && (submerged || self.pool.trails.active(e.id()))
                && let Some(living) = h.living(e)
                && !living
                    .player(h)
                    .and_then(|p| p.abilities(h))
                    .is_some_and(|a| a.flying)
            {
                if self.effects & crate::waders::GEAR != 0 {
                    use EquipmentSlot::{Body, Chest, Feet, Head, Legs};
                    for (slot, scale) in [
                        (Feet, 0.14),
                        (Legs, 0.27),
                        (Chest, 0.42),
                        (Head, 0.17),
                        (Body, 0.66),
                    ] {
                        if let Some(item) = living.equipment(h, slot) {
                            load += crate::waders::weight(&item.item().id(h)) * scale;
                        }
                    }
                    load = load.min(1.5);
                }
                if self.effects & crate::waders::NO_TRAILS == 0 {
                    self.pool.wade(crate::waders::Contact {
                        key: e.id(),
                        pos: [x0 as f32, feet[1], z0 as f32],
                        velocity: vel,
                        height,
                        area: area as f32,
                        depth: if submerged { depth as f32 } else { 0. },
                        load,
                        grounded: e.on_ground(h).unwrap_or(false),
                    });
                }
                if submerged && (self.effects & crate::waders::NO_DRAG == 0 || load > 0.) {
                    let dragging = self.effects & crate::waders::NO_DRAG == 0;
                    if id == "minecraft:player" {
                        let sample =
                            travel::Resistance::sample(depth as f32, height, load, dragging);
                        if sample != travel::Resistance::default() {
                            self.swimmers.insert(e.id(), sample);
                        }
                    } else {
                        let delta = crate::waders::drag(
                            if dragging { vel } else { [0.; 3] },
                            if dragging && currents {
                                c.velocity()
                            } else {
                                [0.; 2]
                            },
                            depth as f32,
                            height,
                            load,
                        );
                        for (value, delta) in push.iter_mut().zip(delta) {
                            *value += delta;
                        }
                    }
                }
            }
            let occupants = if boat {
                e.passengers(h).map_or(0, |v| v.len().min(4))
            } else {
                0
            };
            let motion = if boat
                && self.effects & crate::forces::BOATS != 0
                && shelf.is_none()
                && hulls::kind(&id).is_some()
            {
                crate::craft::drive(
                    &mut self.pool,
                    h,
                    e,
                    crate::craft::Hull {
                        at: [x0 as f32, feet[1], z0 as f32],
                        motion: vel,
                        center: i,
                        submerged,
                        chest: id.contains("_chest_"),
                        riders: occupants as u8,
                        currents,
                    },
                    &self.paddlers,
                )
            } else {
                None
            };
            if let Some(drive) = motion {
                if drive.support_driver {
                    self.rails.cover(feet, local(hi));
                }
                for (value, delta) in push.iter_mut().zip(drive.push) {
                    *value += delta;
                }
            }
            if !submerged {
                if let Some(drive) = motion {
                    // Displacement uses the actual volume intersecting each
                    // column. Even with a dry center, a rail can be in water.
                    self.pool.occupy(feet, local(hi), drive.shape);
                    push = push.map(|v| v.clamp(-0.055, 0.055));
                }
                if push.iter().any(|d| d.abs() > 0.0005) && e.push(h, push) {
                    self.wake += 1;
                }
                continue;
            }
            if fish && shelf.is_none() {
                if self.effects & crate::waders::NO_TRAILS == 0 {
                    self.pool
                        .tail(e.id(), i, feet[1], depth as f32, vel, area as f32);
                }
                if currents {
                    let [dx, dz] =
                        self.pool
                            .school
                            .turn(&self.pool.cell, self.pool.step, e.id(), i);
                    push[0] += f64::from(dx);
                    push[2] += f64::from(dz);
                }
            }
            let velocity = c.velocity();
            let shape = if boat {
                motion.map_or(0.49 + occupants as f32 * 0.085, |m| m.shape)
            } else if drop {
                0.29
            } else {
                0.39 + 0.072 * load
            };
            let moved = if shelf.is_some() {
                self.pool.stir_ledge(at, vel, area as f32);
                0.
            } else {
                self.pool.occupy(feet, local(hi), shape)
            };
            if moved > 0. && v[1] < -0.15 && depth < (hi[1] - lo[1]).max(0.22) {
                self.pool
                    .impact_spray(i, (-v[1]) as f32, area as f32 * (1. + load * 0.5));
            }
            // The server does not store horizontal velocity on a guest's
            // boat. Apply its measured travel to this water impulse only.
            let [vx, vz] = motion
                .map(|m| m.travel.map(f64::from))
                .filter(|[x, z]| x.hypot(*z) > v[0].hypot(v[2]))
                .unwrap_or([v[0], v[2]]);
            let speed = (vx.hypot(vz) + 0.7 * v[1].abs()).min(1.);
            if !fish && shelf.is_none() && speed > 0.035 && self.pool.step.is_multiple_of(2) {
                self.pool.disturb(
                    i,
                    (speed * area * 1.65) as f32,
                    [vx as f32 * 3., vz as f32 * 3.],
                );
            }
            if currents {
                push[0] += (f64::from(velocity[0]) * 0.009).clamp(-0.035, 0.035);
                push[2] += (f64::from(velocity[1]) * 0.009).clamp(-0.035, 0.035);
            }
            if boat && self.effects & crate::forces::BOATS != 0 && shelf.is_some() {
                let draft = 0.19 + occupants as f64 * 0.04;
                push[1] += ((depth - draft) * 0.12 - v[1] * 0.14).clamp(-0.028, 0.036);
            } else if drop {
                if let Some(item) = h.item_entity(e).and_then(|o| o.stack(h)) {
                    let density = crate::forces::density(&item.item().id(h));
                    if density > 1. && self.effects & crate::forces::SINK != 0 {
                        push[1] -= 0.024;
                    }
                    if density < 1. && self.effects & crate::forces::FLOAT != 0 {
                        push[1] += 0.012;
                    }
                }
            } else if motion.is_none() && currents && depth < 1.1 {
                let projected = if shelf.is_some() {
                    0.
                } else {
                    self.last_water[i] as f32 / 8.
                };
                push[1] += (f64::from(c.altitude() - projected) * 0.035).clamp(-0.028, 0.03);
            }
            push = push.map(|v| v.clamp(-0.055, 0.055));
            if push.iter().any(|d| d.abs() > 0.0005) {
                if e.push(h, push) {
                    self.wake += 1;
                }
            }
        }
    }
    pub(crate) fn relinquish(&self, h: &mut dyn ServerHost) {
        if let Some(level) = h.level("minecraft:overworld")
            && let Some(water) = h.fluid_key("minecraft:water")
        {
            let [a, b, c] = self.origin;
            for (i, top) in self.last_water.iter().enumerate() {
                if *top <= self.pool.cell[i].bed * 8 {
                    continue;
                }
                let pos = [
                    a + (i % W) as i32,
                    b + (top - 1).div_euclid(8),
                    c + (i / W) as i32,
                ];
                if level.block_state(h, pos).is_some() {
                    level.schedule_fluid_tick(h, pos, water, 1);
                }
            }
        }
    }
    pub fn update(
        &mut self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        palette: &crate::world::Palette,
        extensions: bool,
    ) {
        let previous = std::mem::take(&mut self.swimmers);
        if self.active() {
            self.advance(h, level, palette, extensions);
        }
        if !self.active() || self.waiting.is_some() {
            self.swimmers.clear();
        }
        self.bytes += travel::publish(h, &previous, &self.swimmers, self.pool.step);
    }
    fn advance(
        &mut self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        palette: &crate::world::Palette,
        extensions: bool,
    ) {
        let [a, b, c] = self.origin;
        self.pool.rain = if self.effects & crate::cycle::RAIN != 0 {
            level.weather(h).map_or(0., |v| v.0)
        } else {
            0.
        };
        self.pool.evaporation = if self.effects & crate::cycle::EVAPORATION != 0 {
            1. - self.pool.rain
        } else {
            0.
        };
        // An unloaded edge forbids live interaction and block writes.
        // Only a complete saved shore can keep flowing on its own.
        let now = level.game_time(h).unwrap_or(0).max(0) as u64;
        for dx in [0, 15, 31] {
            for dz in [0, 15, 31, 39] {
                if level.block_state(h, [a + dx, b, c + dz]).is_none() {
                    self.waiting = Some([a + dx, b, c + dz]);
                    self.away();
                    if self.can_run_away() {
                        self.broadcast(h, level, now, false);
                    }
                    return;
                }
            }
        }
        if let Err(pos) = self.rescan(h, level, palette) {
            self.waiting = Some(pos);
            return;
        }
        if self.growth != Some(N) {
            self.observe_plants(|pos| {
                level
                    .block_state(h, pos)
                    .map(|b| palette.plants.contains(&b.block()))
            });
        }
        if self.waiting.take().is_some() {
            self.obstacles.clear();
        }
        if (self.pool.step.is_multiple_of(4) || self.pool.step == 1) && !self.relief.ready() {
            self.relief.observe(h, level, self.origin);
        }
        self.rails.begin();
        self.entities(h, level);
        self.pool.leave_boats();
        self.requests = 0;
        if extensions {
            crate::integrations::advance(self, h);
        } else {
            self.hulls.clear();
        }
        if self.obstacles.len() > 4096 {
            self.obstacles.clear();
        }
        let obstacles = &mut self.obstacles;
        self.pool.tick_with(|[x, y, z]| {
            let pos = [a + x, b + y, c + z];
            if let Some(solid) = obstacles.get(&pos) {
                return *solid;
            }
            let Some(block) = level.block_state(h, pos) else {
                return true;
            };
            let solid = palette.units(block).is_none()
                && !palette.air.contains(&block.block())
                && !palette.plants.contains(&block.block());
            obstacles.insert(pos, solid);
            solid
        });
        crate::film::advance(&mut self.pool, self.effects);
        if self.pool.error() != 0 {
            self.fault = true;
            return;
        }
        self.project(h, level, palette);
        self.broadcast(h, level, now, true);
    }

    fn broadcast(&mut self, h: &mut dyn ServerHost, level: LevelRef, now: u64, resident: bool) {
        let due = |last: u64, interval| now < last || now - last >= interval;
        let detail = resident && due(self.last_sent, 3);
        let distant = due(self.last_ridge, 10);
        if !detail && !distant {
            return;
        }
        if detail {
            self.last_sent = now;
        }
        if distant {
            self.last_ridge = now;
        }
        let [a, _, c] = self.origin;
        let mut players = Vec::new();
        let mut observers = Vec::new();
        for player in h.players().server_players() {
            if player.entity().level(h) != Some(level) {
                continue;
            }
            let Some([x, _, z]) = player.entity().position(h) else {
                continue;
            };
            let radius = (x - f64::from(a + 16))
                .abs()
                .max((z - f64::from(c + 20)).abs());
            if resident && radius < 240. {
                if detail {
                    players.push(player);
                }
            } else if distant && radius < 1024. {
                observers.push(player);
            }
        }
        if !observers.is_empty() {
            let packet = codec::overview(self);
            let length = packet.len() as u64;
            let sent = h.send_payload_to_players(&observers, &channel(), PayloadBytes(packet));
            let total = length * sent.iter().filter(|r| r.is_ok()).count() as u64;
            self.bytes += total;
            self.ridge_bytes += total;
            self.ridge_updates += u64::from(total > 0);
        }
        if players.is_empty() {
            return;
        }
        let packet = codec::observation(self);
        let length = packet.len() as u64;
        let sent = h.send_payload_to_players(&players, &channel(), PayloadBytes(packet));
        self.bytes += length * sent.iter().filter(|r| r.is_ok()).count() as u64;
        if let Some(packet) = hulls::message(
            &mut self.pool.fleet,
            self.effects & crate::forces::BOATS != 0,
        ) {
            let length = packet.0.len() as u64;
            let sent = h.send_payload_to_players(&players, &channel(), packet);
            self.bytes += length * sent.iter().filter(|r| r.is_ok()).count() as u64;
        }
    }
}
