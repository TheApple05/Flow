use super::{
    hydraulics::{self, Pos},
    region::Region,
};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Simulation {
    pub region: Option<Region>,
    pub ticks: u64,
    pub supplied: u64,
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
            "Flow {state} units={} supplied={} springs={} steps={}",
            self.last.values().map(|&x| u64::from(x)).sum::<u64>(),
            self.supplied,
            r.sources.len(),
            self.ticks / 4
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
        let mut supply = 0;
        for (&p, &rate) in &r.sources {
            if !open.contains(&p) {
                continue;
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
        self.supplied += supply;
        self.last = water;
    }
}
