use super::{
    hydraulics::{self, Pos},
    region::Region,
};
use mod_api::*;
pub const RAIN: u16 = 32;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Simulation {
    pub region: Option<Region>,
    pub ticks: u64,
    pub supplied: u64,
    pub returned: u64,
    pub last: BTreeMap<Pos, u8>,
    pub waiting: bool,
    pub fault: bool,
}

struct Palette {
    levels: Vec<BlockState>,
    falling: Vec<BlockState>,
}
impl Palette {
    fn new(host: &dyn ServerHost) -> Option<Self> {
        let mut levels = vec![host.block_state_id("minecraft:air")?];
        let mut falling = Vec::new();
        for i in (0..=7).rev() {
            levels.push(host.block_state_id(&format!("minecraft:water[level={i}]"))?);
        }
        for i in 8..=15 {
            falling.push(host.block_state_id(&format!("minecraft:water[level={i}]"))?);
        }
        Some(Self { levels, falling })
    }
    fn units(&self, b: BlockState) -> Option<u8> {
        self.levels
            .iter()
            .position(|&s| s == b)
            .map(|v| v as u8)
            .or_else(|| self.falling.contains(&b).then_some(8))
    }
}

impl Simulation {
    pub fn report(&self) -> String {
        let Some(r) = &self.region else {
            return "Flow inactive. Select a region first.".into();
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
            "Flow {state} units={} supplied={} springs={} steps={} returned={} effects={}",
            self.last.values().map(|&x| u64::from(x)).sum::<u64>(),
            self.supplied,
            r.sources.len(),
            self.ticks / 4,
            self.returned,
            r.effects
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
            *self = Self::default();
        }
        self.region = Some(next);
    }
    pub fn update(&mut self, h: &mut dyn ServerHost, level: LevelRef) {
        let Some(r) = self.region.as_ref().filter(|r| r.enabled) else {
            return;
        };
        if self.fault {
            return;
        }
        self.ticks += 1;
        if !self.ticks.is_multiple_of(4) {
            return;
        }
        let Some(palette) = Palette::new(h) else {
            self.fault = true;
            return;
        };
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
        for (&p, &n) in &self.last {
            if !open.contains(&p) {
                displaced.push((p, n));
            }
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
        // Rain must hit an exposed, wet column. Sample one column at a time.
        let mut supply = 0;
        let mut outflow = 0;
        if r.effects & RAIN != 0
            && self.ticks.is_multiple_of(20)
            && let Some((rain, storm)) = level.weather(h)
            && rain > 0.1
        {
            let span = (r.max[0] - r.min[0] + 1) as u64;
            let depth = (r.max[2] - r.min[2] + 1) as u64;
            let i = (self.ticks / 20) % (span * depth);
            let x = r.min[0] + (i % span) as i32;
            let z = r.min[2] + (i / span) as i32;
            if let Some(y) = (r.min[1]..=r.max[1])
                .rev()
                .find(|y| water.contains_key(&[x, *y, z]))
            {
                let p = [x, y + i32::from(water[&[x, y, z]] == 8), z];
                if open.contains(&p)
                    && level.can_see_sky(h, p) == Some(true)
                    && level.precipitation_at(h, p) == Some(BiomePrecipitation::Rain)
                {
                    let n = water.entry(p).or_default();
                    let added = (8 - *n).min(if storm > 0.5 { 2 } else { 1 });
                    *n += added;
                    supply += u64::from(added);
                }
            }
        }
        for (&p, &rate) in &r.sources {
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
        let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
        let mut written = Vec::new();
        for (p, old) in states {
            let new = palette.levels[water.get(&p).copied().unwrap_or(0) as usize];
            if old == new {
                continue;
            }
            if !matches!(level.set_block(h, p, new, flags), Ok(true)) {
                for (q, state) in written.into_iter().rev() {
                    let _ = level.set_block(h, q, state, flags);
                }
                self.fault = true;
                return;
            }
            written.push((p, old));
        }
        crate::forces::apply(h, level, &water, &self.last, r.effects & 31);
        self.supplied += supply;
        self.returned += outflow;
        self.last = water;
    }
}
