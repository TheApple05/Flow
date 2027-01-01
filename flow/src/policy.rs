//! Operators inspect the actual water in loaded chunks before choosing a
//! policy. Every adoption repeats the scan. An edit invalidates the preview.
use crate::survey::{self, Sample, Survey};
use crate::{
    cycle, forces, frost,
    hydraulics::Pos,
    point,
    region::Region,
    surge,
    world::{Palette, Simulation},
};
use mod_api::*;
use std::collections::BTreeMap;

type ResultOf<T> = Result<T, &'static str>;
const MAX_KEEP: usize = 32;
mod meter;
use meter::Record;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    Visual,
    Enhanced,
    #[default]
    Balanced,
    Realistic,
    Simulation,
    Custom,
}
impl Mode {
    fn parse(cmd: &CommandInvocation) -> ResultOf<Self> {
        let name = match cmd.argument("mode") {
            Some(CommandArgumentValue::String(s)) => s.as_str(),
            _ => "",
        };
        match name {
            "visual" => Ok(Self::Visual),
            "enhanced" => Ok(Self::Enhanced),
            "balanced" => Ok(Self::Balanced),
            "realistic" => Ok(Self::Realistic),
            "simulation" => Ok(Self::Simulation),
            "custom" => Ok(Self::Custom),
            _ => Err("Choose visual, enhanced, balanced, realistic, simulation or custom"),
        }
    }
    pub fn physical(self) -> bool {
        !matches!(self, Self::Visual | Self::Enhanced)
    }
    fn describe(self) -> &'static str {
        match self {
            Self::Visual => "Client presentation over normal water and movement",
            Self::Enhanced => "Normal block levels and movement with wakes triggered by the server",
            Self::Balanced => {
                "Finite water, currents, hull movement and protected feeds. No capsize or survival penalties"
            }
            Self::Realistic => {
                "Also rain, snow, groundwater, evaporation, freezing, surges and undertow"
            }
            Self::Simulation => "Realistic plus capsize, drowning and pressure hazards",
            Self::Custom => "Keep existing effects and set each independently with /flow effect",
        }
    }
    fn mask(self, previous: u16) -> u16 {
        let balanced = forces::CURRENTS
            | forces::BOATS
            | forces::FLOAT
            | forces::SINK
            | forces::ROCKING
            | surge::SURGE;
        let realistic = balanced
            | cycle::RAIN
            | cycle::SNOWMELT
            | cycle::GROUNDWATER
            | cycle::EVAPORATION
            | frost::FREEZE
            | forces::UNDERTOW;
        match self {
            Self::Visual | Self::Enhanced | Self::Custom => previous,
            Self::Balanced => balanced,
            Self::Realistic => realistic,
            Self::Simulation => realistic | forces::CAPSIZE | forces::DROWNING | forces::PRESSURE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Policy {
    pub mode: Mode,
    pub extensions: bool,
    keep: Vec<Region>,
    // The lifetime tally survives release. A new protection starts at zero.
    meters: BTreeMap<Pos, Record>,
    lifetime: Record,
}
pub fn intersects(a: &Region, b: &Region) -> bool {
    (0..3).all(|i| a.min[i] <= b.max[i] && b.min[i] <= a.max[i])
}
impl Policy {
    pub fn protected(&self, p: Pos) -> bool {
        self.keep.iter().any(|r| r.contains(p))
    }
    pub fn overlaps(&self, r: &Region) -> bool {
        self.keep.iter().any(|range| intersects(range, r))
    }
    pub fn blocks_shore(&self, origin: Pos) -> bool {
        self.keep.iter().any(|r| {
            let [x, y, z] = origin;
            let min = [x, y.saturating_add(crate::surf::MIN_BED), z];
            let max = [
                x.saturating_add(crate::surf::W as i32 - 1),
                y.saturating_add(crate::surf::MAX_BED),
                z.saturating_add(crate::surf::H as i32 - 1),
            ];
            (0..3).all(|i| r.min[i] <= max[i] && min[i] <= r.max[i])
        })
    }
    pub fn encode(&self, automatic: bool, paused: bool, r: Option<&Region>) -> Vec<u8> {
        // Length covers the optional region and every spring. Without it,
        // losing exactly one source entry could still look like a valid save.
        let measured = self.lifetime != Record::default();
        let mut out = vec![
            if measured { 6 } else { 5 },
            0,
            0,
            self.mode as u8 | (u8::from(self.extensions) << 7),
            self.keep.len() as u8,
        ];
        if measured {
            self.lifetime.encode(&mut out)
        }
        for region in &self.keep {
            for coord in region.min.into_iter().chain(region.max) {
                out.extend(coord.to_le_bytes());
            }
            if measured {
                self.meters
                    .get(&region.min)
                    .copied()
                    .unwrap_or_default()
                    .encode(&mut out);
            }
        }
        out.extend([3, u8::from(automatic) | (u8::from(paused) << 1)]);
        if let Some(r) = r {
            out.extend(r.encode());
        }
        let len = u16::try_from(out.len()).expect("bounded policy and 128 sources");
        out[1..3].copy_from_slice(&len.to_le_bytes());
        out
    }
    pub fn decode(bytes: &[u8]) -> Option<(Self, &[u8])> {
        let body = match bytes {
            [5 | 6, lo, hi, rest @ ..]
                if usize::from(u16::from_le_bytes([*lo, *hi])) == bytes.len() =>
            {
                rest
            }
            [4, rest @ ..] => rest,
            [1..=3, ..] => return Some((Self::default(), bytes)),
            _ => return None,
        };
        let [mode, count, body @ ..] = body else {
            return None;
        };
        if *count as usize > MAX_KEEP {
            return None;
        }
        let extensions = mode & 128 != 0;
        let mode = *[
            Mode::Visual,
            Mode::Enhanced,
            Mode::Balanced,
            Mode::Realistic,
            Mode::Simulation,
            Mode::Custom,
        ]
        .get((mode & 127) as usize)?;
        let measured = bytes[0] == 6;
        let (lifetime, body) = if measured {
            let (total, rest) = body.split_at_checked(meter::SIZE)?;
            (Record::decode(total)?, rest)
        } else {
            (Record::default(), body)
        };
        let length = 24 + if measured { meter::SIZE } else { 0 };
        let (ranges, rest) = body.split_at_checked(*count as usize * length)?;
        if !matches!(rest, [3, 0..=2, ..]) {
            return None;
        }
        let mut policy = Self {
            mode,
            extensions,
            lifetime,
            ..Default::default()
        };
        let mut left = lifetime;
        for b in ranges.chunks_exact(length) {
            let pos = |i: usize| {
                std::array::from_fn(|n| {
                    i32::from_le_bytes(b[i + n * 4..i + n * 4 + 4].try_into().unwrap())
                })
            };
            let r = Region::new(pos(0), pos(12))?;
            if r.min != pos(0) || policy.overlaps(&r) {
                return None;
            }
            if measured {
                let record = Record::decode(&b[24..])?;
                left.subtract(record)?;
                if record != Record::default() {
                    policy.meters.insert(r.min, record);
                }
            }
            policy.keep.push(r);
        }
        Some((policy, rest))
    }
}

pub struct Review {
    owner: Option<EntityRef>,
    range: Region,
    states: Vec<BlockState>,
    samples: BTreeMap<Pos, Sample>,
    plan: Survey,
}

fn read(host: &dyn ServerHost, range: Region, owner: Option<EntityRef>) -> ResultOf<Review> {
    let level = host.level("minecraft:overworld").ok_or("No Overworld")?;
    let palette = Palette::new(host).ok_or("Water states unavailable")?;
    let mut samples = BTreeMap::new();
    let mut states = Vec::new();
    let sea = level.sea_level(host);
    let groups: &[(u16, &[&str])] = &[
        (survey::LIFT, &["bubble_column", "soul_sand", "magma_block"]),
        (
            survey::FARM,
            &[
                "farmland",
                "wheat",
                "sugar_cane",
                "potatoes",
                "carrots",
                "beetroots",
                "melon_stem",
                "pumpkin_stem",
                "bamboo",
                "cactus",
                "cocoa",
            ],
        ),
        (
            survey::MACHINE,
            &[
                "redstone_wire",
                "observer",
                "dispenser",
                "dropper",
                "piston",
                "sticky_piston",
                "moving_piston",
                "repeater",
                "comparator",
                "hopper",
                "lever",
                "target",
                "redstone_torch",
                "note_block",
                "daylight_detector",
                "tripwire",
                "tripwire_hook",
                "tnt",
                "iron_door",
                "iron_trapdoor",
            ],
        ),
        (
            survey::DECOR,
            &[
                "glass",
                "glass_pane",
                "stone_bricks",
                "quartz_block",
                "prismarine",
                "bricks",
                "sea_lantern",
                "lantern",
                "chain",
                "copper_block",
                "oak_fence",
                "oak_planks",
                "oak_trapdoor",
                "oak_door",
                "iron_bars",
                "polished_andesite",
                "smooth_stone",
                "water_cauldron",
                "cauldron",
                "chest",
                "barrel",
                "cobblestone_wall",
                "stone_brick_slab",
                "quartz_stairs",
            ],
        ),
    ];
    let mut indicators = Vec::new();
    for &(bit, names) in groups {
        for name in names.iter() {
            if let Some(key) = host.block_key(&format!("minecraft:{name}")) {
                indicators.push((key, bit));
            }
        }
    }
    for p in range.cells() {
        let b = level
            .block_state(host, p)
            .ok_or("Preview stopped. Load all selected chunks first")?;
        states.push(b);
        let cell = match palette.units(b) {
            Some(0) => Sample::Dry,
            Some(8) if palette.falling.contains(&b) => Sample::Fall,
            Some(8)
                if p[1] + 1 == sea.unwrap_or(i32::MIN)
                    && level.biome_at(host, p).is_some_and(|id| {
                        level.biome_in_tag(host, &id, "minecraft:is_ocean") == Some(true)
                    }) =>
            {
                Sample::Coast
            }
            Some(8) => Sample::Source,
            Some(n) => Sample::Stream(n),
            None => indicators
                .iter()
                .find(|(k, _)| *k == b.block())
                .map_or(Sample::Dry, |&(_, mask)| Sample::Build(mask)),
        };
        if cell != Sample::Dry {
            samples.insert(p, cell);
        }
    }
    let plan = Survey::map(&range, &samples);
    Ok(Review {
        owner,
        range,
        states,
        samples,
        plan,
    })
}

fn index(cmd: &CommandInvocation) -> ResultOf<usize> {
    match cmd.argument("index") {
        Some(CommandArgumentValue::Integer(n)) if *n > 0 => Ok(*n as usize),
        _ => Err("Enter a positive index"),
    }
}
impl Simulation {
    fn reviewed(&self, cmd: &CommandInvocation) -> ResultOf<&Review> {
        self.review
            .as_ref()
            .filter(|r| r.owner == cmd.entity)
            .ok_or("Use /flow preview <min> <max> yourself first")
    }
    fn revalidate(&self, host: &dyn ServerHost, cmd: &CommandInvocation) -> ResultOf<&Review> {
        let r = self.reviewed(cmd)?;
        let now = read(host, r.range.clone(), cmd.entity)?;
        if r.states != now.states || r.samples != now.samples || r.plan != now.plan {
            return Err("This site changed. Preview it again before applying");
        }
        Ok(r)
    }
    pub fn survey(
        &mut self,
        h: &mut dyn ServerHost,
        cmd: &CommandInvocation,
        action: &str,
    ) -> ResultOf<String> {
        match action {
            "preview" => {
                self.review = None;
                let range = Region::new(
                    point(cmd, "min").ok_or("Invalid start")?,
                    point(cmd, "max").ok_or("Invalid end")?,
                )
                .ok_or("Include the banks and bed. Preview up to 4096 cells per site")?;
                let r = read(h, range, cmd.entity)?;
                let report = r.plan.summary();
                self.review = Some(r);
                Ok(report)
            }
            "inspect" => self
                .reviewed(cmd)?
                .plan
                .describe(index(cmd)?)
                .ok_or("Outside the preview body list"),
            "proposal" => self
                .reviewed(cmd)?
                .plan
                .proposal(index(cmd)?)
                .ok_or("Outside the proposed feed list"),
            "route" => {
                if matches!(
                    cmd.argument("index"),
                    Some(CommandArgumentValue::Integer(0))
                ) {
                    return crate::shore::route::send(h, cmd, &[]);
                }
                let reviewed = self.revalidate(h, cmd)?;
                let path = reviewed
                    .plan
                    .trace(&reviewed.samples, index(cmd)?)
                    .ok_or("Outside the proposed feed list")?;
                crate::shore::route::send(h, cmd, &path)
            }
            "feed" => {
                let r = self.region.as_ref().ok_or("Select a region first")?;
                let (p, n) = r
                    .sources
                    .iter()
                    .nth(index(cmd)? - 1)
                    .ok_or("Outside the active feed list")?;
                let kind = match *n {
                    0 => "ocean".into(),
                    cycle::SEEP => "groundwater".into(),
                    code if let Some(dry) = cycle::dry_rate(code) => {
                        let state = if r.effects & cycle::GROUNDWATER != 0 {
                            "active"
                        } else {
                            "paused"
                        };
                        format!("{dry}/8 protected per step plus recharge ({state})")
                    }
                    n => format!("{n}/8 maximum each step"),
                };
                Ok(format!(
                    "Flow {p:?} {kind}. Adjust /flow rate, /flow recharge or /flow remove"
                ))
            }
            "mode" => {
                let mode = Mode::parse(cmd)?;
                self.pending_mode = Some((cmd.entity, mode));
                Ok(format!(
                    "Current {:?}. {}. Applies to the selected basin. A flood cannot be undone. /flow apply {}",
                    self.policy.mode,
                    mode.describe(),
                    format!("{mode:?}").to_ascii_lowercase()
                ))
            }
            "rules" => Ok(format!(
                "Flow {:?}. {}. {} protected areas. Extensions={}. All protections including released sites {}. /flow kept 1",
                self.policy.mode,
                self.policy.mode.describe(),
                self.policy.keep.len(),
                self.policy.extensions,
                self.policy.lifetime.report()
            )),
            "kept" => {
                let site = self
                    .policy
                    .keep
                    .get(index(cmd)? - 1)
                    .ok_or("Outside the protection list")?;
                Ok(format!(
                    "Vanilla rules {:?} through {:?}. {}. /flow release <pos> to release",
                    site.min,
                    site.max,
                    self.policy
                        .meters
                        .get(&site.min)
                        .copied()
                        .unwrap_or_default()
                        .report()
                ))
            }
            "keep" | "release" => {
                let mut next = self.policy.clone();
                let feedback = if action == "keep" {
                    let r = self.revalidate(h, cmd)?.range.clone();
                    if next.keep.len() >= MAX_KEEP || next.overlaps(&r) {
                        return Err("Overlapping protection or 32-site limit");
                    }
                    if self.region.as_ref().is_some_and(|b| intersects(b, &r))
                        || self
                            .other
                            .as_ref()
                            .and_then(|v| v.region.as_ref())
                            .is_some_and(|b| intersects(b, &r))
                        || self.shore.as_ref().is_some_and(|a| a.overlaps(&r))
                    {
                        return Err("Select a site outside the active basins and shoreline");
                    }
                    next.keep.push(r);
                    "This site keeps normal Horizon water rules"
                } else {
                    let p = point(cmd, "pos").ok_or("Missing position")?;
                    let index = next
                        .keep
                        .iter()
                        .position(|r| r.contains(p))
                        .ok_or("No protection here")?;
                    let removed = next.keep.remove(index);
                    next.meters.remove(&removed.min);
                    "Site released. Review it before converting"
                };
                h.world_data_files()
                    .write(
                        &crate::settings(),
                        &next.encode(self.automatic, self.paused, self.region.as_ref()),
                    )
                    .map_err(|_| "Could not store compatibility exception")?;
                if action == "keep"
                    && self.automatic
                    && let Some(r) = next.keep.last()
                    && let Some(level) = h.level("minecraft:overworld")
                    && let Some(water) = h.fluid_key("minecraft:water")
                    && let Some(block) = h.block_key("minecraft:water")
                {
                    for p in r.cells() {
                        self.reserve_dirty |= self.managed.release(p);
                        if level.block_state(h, p).is_some_and(|b| b.block() == block) {
                            level.schedule_fluid_tick(h, p, water, 1);
                        }
                    }
                }
                self.review = None;
                self.policy = next;
                Ok(feedback.into())
            }
            _ => Err("Unknown review command"),
        }
    }
    pub fn adopt(
        &self,
        host: &dyn ServerHost,
        cmd: &CommandInvocation,
        confirm_feeds: bool,
    ) -> ResultOf<(Mode, Region)> {
        let review = self.revalidate(host, cmd)?;
        let mode = Mode::parse(cmd)?;
        if !mode.physical() {
            return Err("Use /flow keep for vanilla water here");
        }
        if confirm_feeds {
            if mode == Mode::Custom || !review.plan.can_confirm() {
                return Err(
                    "Confirm only a multiple-feed preview without other warnings. Use balanced, realistic or simulation",
                );
            }
        } else if review.plan.can_confirm() && mode != Mode::Custom {
            return Err(
                "Several possible feeds. Review each /flow proposal <index> before /flow adoptfeeds <mode> or /flow keep",
            );
        } else if review.plan.risks != 0 && mode != Mode::Custom {
            return Err(
                "Uncertain supply or build. /flow keep preserves it. After owner review /flow adopt custom starts finite with no automatic feeds",
            );
        }
        let mut r = review.range.clone();
        if mode != Mode::Custom {
            r.sources = review.plan.proposals.clone();
        }
        r.effects = mode.mask(r.effects);
        if r.effects & cycle::GROUNDWATER != 0 {
            for rate in r.sources.values_mut() {
                *rate = cycle::recharge(*rate).unwrap_or(*rate);
            }
        }
        Ok((mode, r))
    }
    pub fn apply_mode(&self, cmd: &CommandInvocation) -> ResultOf<(Mode, Option<Region>)> {
        let mode = Mode::parse(cmd)?;
        if self.pending_mode != Some((cmd.entity, mode)) {
            return Err("Read the consequences first with /flow mode <mode>");
        }
        if self.shore.is_some() || self.other.is_some() {
            return Err("Use the showcase master switch or a separate basin for mode changes");
        }
        if mode.physical() && self.region.is_none() {
            return Err("Begin with /flow preview and /flow adopt");
        }
        let mut r = self.region.clone();
        if let Some(r) = &mut r {
            r.effects = mode.mask(r.effects);
            r.enabled = mode.physical();
        }
        Ok((mode, r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_recharge_feed_keeps_its_protected_rate_through_a_full_save() {
        let mut r = Region::new([0; 3], [1; 3]).unwrap();
        r.effects = cycle::GROUNDWATER;
        r.sources.insert(r.min, cycle::recharge(3).unwrap());
        let p = Policy {
            mode: Mode::Realistic,
            ..Default::default()
        };
        let bytes = p.encode(false, false, Some(&r));
        assert_eq!(Simulation::decode(&bytes).unwrap().region, Some(r));
    }
    #[test]
    fn a_saved_protection_cannot_be_dropped_or_extended_by_bad_lengths() {
        let p = Policy {
            mode: Mode::Simulation,
            extensions: true,
            keep: vec![Region::new([0, 0, 0], [2, 1, 2]).unwrap()],
            ..Default::default()
        };
        let mut r = Region::new([12, 0, 0], [13, 2, 1]).unwrap();
        r.sources.insert(r.min, 2);
        r.sources.insert(r.max, 8);
        let bytes = p.encode(false, false, Some(&r));
        let (q, tail) = Policy::decode(&bytes).unwrap();
        assert_eq!(p, q);
        assert_eq!(Simulation::decode(&bytes).unwrap().region, Some(r));
        assert!(q.protected([2, 1, 2]));
        assert!(!q.protected([3, 1, 2]));
        assert_eq!(&tail[..2], &[3, 0]);
        for len in 0..bytes.len() {
            assert!(Policy::decode(&bytes[..len]).is_none());
            assert!(Simulation::decode(&bytes[..len]).is_none());
        }
        let mut old = vec![4];
        old.extend_from_slice(&bytes[3..]);
        assert_eq!(Policy::decode(&old).unwrap().0, p);
        assert!(Policy::decode(&old[..28]).is_none());
        assert!(Simulation::decode(&old).is_some());
        let mut padded = bytes.clone();
        padded.push(0);
        assert!(Policy::decode(&padded).is_none());
        let mut corrupt = bytes;
        corrupt[3] = 255;
        assert!(Policy::decode(&corrupt).is_none());
    }
    #[test]
    fn a_regionless_save_still_needs_a_complete_mode_and_flags() {
        let p = Policy::default();
        let mut bytes = p.encode(false, true, None);
        let s = Simulation::decode(&bytes).unwrap();
        assert!(s.region.is_none() && s.paused);
        *bytes.last_mut().unwrap() = 3;
        assert!(Policy::decode(&bytes).is_none());
    }
    #[test]
    fn presets_separate_forces_and_survival_risk() {
        let dangers = forces::CAPSIZE | forces::DROWNING | forces::PRESSURE;
        assert_eq!(Mode::Balanced.mask(0) & dangers, 0);
        assert_eq!(Mode::Realistic.mask(0) & dangers, 0);
        assert_eq!(Mode::Simulation.mask(0) & dangers, dangers);
        assert_eq!(Mode::Custom.mask(81), 81);
        assert!(!Mode::Visual.physical() && !Mode::Enhanced.physical());
    }
}
