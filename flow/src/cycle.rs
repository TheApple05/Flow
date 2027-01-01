//! Regional water cycle. Only the server samples weather. Snow water and
//! groundwater are level data, so thawing never removes a player's snow.
use crate::{
    hydraulics::Pos,
    region::Region,
    runoff::{Balance, Column, Ground, Sky},
};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, BiomePrecipitation, Compound, Holder,
    LevelRef, ServerHost, Tag,
};
use std::collections::{BTreeMap, BTreeSet};

pub const RAIN: u16 = 32;
pub const SNOWMELT: u16 = 2048;
pub const GROUNDWATER: u16 = 4096;
pub const EVAPORATION: u16 = 8192;
/// A finite groundwater outlet, distinct from the existing ocean and spring rates.
pub const SEEP: u8 = 9;
/// Rates 10..=16 reserve a dry supply of 1..=7 eighths per solver step.
/// Only the extra discharge is financed by the finite regional store.
pub const MAX_RECHARGE: u8 = SEEP + 7;

pub fn recharge(dry: u8) -> Option<u8> {
    (1..=7).contains(&dry).then(|| SEEP + dry)
}

pub fn dry_rate(code: u8) -> Option<u8> {
    (SEEP + 1..=MAX_RECHARGE)
        .contains(&code)
        .then(|| code - SEEP)
}

type Water = BTreeMap<Pos, u8>;
type Ledger = BTreeMap<(Pos, Pos), Stores>;
const MAX_REGIONS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stores {
    snow: u16,
    groundwater: u16,
}

// Bounds key each basin independently. Changing the selected region leaves
// the previous stores dormant and cannot move its water to the new region.
static LEDGER: AttachmentType<Ledger> = AttachmentType {
    namespace: "flow",
    name: "water_cycle",
    default: Ledger::new,
    copy_on_death: false,
    sync: false,
    codec: Some(AttachmentCodec {
        encode: |ledger| {
            if ledger.len() > MAX_REGIONS {
                return Err(AttachmentError::Encode);
            }
            let mut rows = Vec::with_capacity(ledger.len() * 8);
            for (&(min, max), s) in ledger {
                rows.extend(min);
                rows.extend(max);
                rows.extend([i32::from(s.snow), i32::from(s.groundwater)]);
            }
            Ok([("basins_v1".into(), Tag::IntArray(rows))].into())
        },
        decode,
    }),
};

fn decode(data: &Compound) -> Result<Ledger, AttachmentError> {
    let Some(Tag::IntArray(rows)) = data.get(&"basins_v1".into()) else {
        return Err(AttachmentError::Decode);
    };
    if rows.len() > MAX_REGIONS * 8 || !rows.len().is_multiple_of(8) {
        return Err(AttachmentError::Decode);
    }
    let mut ledger = Ledger::new();
    for row in rows.chunks_exact(8) {
        let min = [row[0], row[1], row[2]];
        let max = [row[3], row[4], row[5]];
        let region = Region::new(min, max).ok_or(AttachmentError::Decode)?;
        let s = Stores {
            snow: u16::try_from(row[6]).map_err(|_| AttachmentError::Decode)?,
            groundwater: u16::try_from(row[7]).map_err(|_| AttachmentError::Decode)?,
        };
        if region.min != min
            || s.snow > capacity(&region)
            || s.groundwater > capacity(&region)
            || ledger.insert((min, max), s).is_some()
        {
            return Err(AttachmentError::Decode);
        }
    }
    Ok(ledger)
}

fn capacity(r: &Region) -> u16 {
    // One block of water equivalent per column in each store. The region
    // limit of 4096 cells bounds this at 32768 eighths.
    ((r.max[0] - r.min[0] + 1) * (r.max[2] - r.min[2] + 1) * 8) as u16
}

#[derive(Default)]
pub struct Exchange {
    /// Surface accounting. Melt and spring discharge are internal transfers.
    pub supplied: u64,
    pub returned: u64,
    pub balance: Balance,
    pub snow: u16,
    pub groundwater: u16,
    next: Option<Ledger>,
}

impl Exchange {
    /// Call after successful block writes. If this fails, roll those writes back.
    pub fn commit(&mut self, h: &mut dyn ServerHost) -> Result<(), AttachmentError> {
        if let Some(next) = self.next.take() {
            LEDGER.set(h, Holder::Level, next)?;
        }
        Ok(())
    }
}

enum Weather {
    Rain(u8),
    Snow(u8),
    Sun(f32),
}

fn column(r: &Region, index: usize) -> (i32, i32) {
    let width = (r.max[0] - r.min[0] + 1) as usize;
    (
        r.min[0] + (index % width) as i32,
        r.min[2] + (index / width) as i32,
    )
}

// Only scan columns in a fully loaded region. The topmost solid divides
// open sky from the cave below. Nothing in the remote path queries chunks.
fn soil(
    h: &dyn ServerHost,
    level: LevelRef,
    r: &Region,
    index: usize,
    open: &BTreeSet<Pos>,
) -> Ground {
    let (x, z) = column(r, index);
    if level.can_see_sky(h, [x, (r.max[1] + 1).min(319), z]) != Some(true) {
        return Ground::Covered;
    }
    let y = (r.min[1]..=r.max[1])
        .rev()
        .find(|&y| !open.contains(&[x, y, z]))
        .unwrap_or(r.min[1] - 1);
    if y >= r.max[1] {
        return Ground::Covered;
    }
    let Some(state) = level.block_state(h, [x, y, z]) else {
        return Ground::Rock;
    };
    for (key, kind) in [
        ("minecraft:dirt", Ground::Earth),
        ("minecraft:grass_block", Ground::Earth),
        ("minecraft:clay", Ground::Clay),
        ("minecraft:mud", Ground::Clay),
        ("minecraft:sand", Ground::Sand),
        ("minecraft:red_sand", Ground::Sand),
        ("minecraft:gravel", Ground::Gravel),
    ] {
        if h.block_key(key) == Some(state.block()) {
            return kind;
        }
    }
    Ground::Rock
}

/// Bounded work amortized over the regional solver. Always include the
/// column used by this second's weather sample. On geometry changes or an
/// older save the cache starts empty, so unsurveyed caves cannot gain water.
pub fn survey(
    h: &dyn ServerHost,
    level: LevelRef,
    r: &Region,
    tick: u64,
    open: &BTreeSet<Pos>,
    water: &Water,
    cache: &mut Vec<Column>,
) {
    let count = usize::from(capacity(r) / 8);
    cache.resize(count, Column::default());
    let read = |i| {
        let soil = soil(h, level, r, i, open);
        let (_, sky) = recipient(r, i, open, water, soil)?;
        let t = level.temperature_at(h, sky)?;
        if !t.is_finite() {
            return None;
        }
        let sky = match level.precipitation_at(h, sky)? {
            BiomePrecipitation::Snow => Sky::Snow,
            BiomePrecipitation::Rain => Sky::Rain,
            _ => Sky::Dry,
        };
        Some(Column {
            soil,
            sky,
            temperature: (t.clamp(-12., 12.) * 1000.).round() as i16,
        })
    };
    let current = (tick / 20 % count as u64) as usize;
    let first = (current * 8 + (tick % 20 / 4) as usize * count.div_ceil(5)) % count;
    for offset in 0..count.min(8) {
        let i = (first + offset) % count;
        cache[i] = read(i).unwrap_or_default();
    }
    if tick.is_multiple_of(20) && (current + count - first) % count >= 8 {
        cache[current] = read(current).unwrap_or_default();
    }
}

fn recipient(
    r: &Region,
    index: usize,
    open: &BTreeSet<Pos>,
    water: &Water,
    ground: Ground,
) -> Option<(Pos, Pos)> {
    if ground == Ground::Covered {
        return None;
    }
    let (x, z) = column(r, index);
    let y = (r.min[1]..=r.max[1])
        .rev()
        .find(|&y| water.contains_key(&[x, y, z]) || !open.contains(&[x, y, z]))
        .unwrap_or(r.min[1] - 1);
    let sky = [x, y + 1, z];
    let p = if water.contains_key(&[x, y, z]) {
        [x, y, z]
    } else {
        sky
    };
    open.contains(&p).then_some((p, sky))
}

fn weather(col: Column, rain: f32, thunder: f32, time: i64) -> Option<Weather> {
    if col.soil == Ground::Covered {
        return None;
    }
    if rain > 0.2 {
        let n = if thunder > 0.5 { 2 } else { 1 };
        match col.sky {
            Sky::Rain => Some(Weather::Rain(n)),
            Sky::Snow => Some(Weather::Snow(n)),
            Sky::Dry => None,
        }
    } else if (1000..11000).contains(&time.rem_euclid(24000)) {
        Some(Weather::Sun(f32::from(col.temperature) * 0.001))
    } else {
        None
    }
}

/// Both paths use the recorded climate. No block, biome or height lookup
/// may force a distant chunk into memory.
fn sample(
    h: &dyn ServerHost,
    level: LevelRef,
    r: &Region,
    index: usize,
    open: &BTreeSet<Pos>,
    water: &Water,
    exposure: &[Column],
) -> Option<(Pos, Weather, Ground)> {
    let col = *exposure.get(index)?;
    let (p, _) = recipient(r, index, open, water, col.soil)?;
    let (rain, thunder) = level.weather(h)?;
    let w = weather(col, rain, thunder, level.day_time(h)?)?;
    Some((p, w, col.soil))
}
pub fn plan(
    h: &mut dyn ServerHost,
    level: LevelRef,
    r: &Region,
    ticks: u64,
    open: &BTreeSet<Pos>,
    water: &mut Water,
    exposure: &[Column],
) -> Result<Exchange, AttachmentError> {
    if !r.enabled
        || !ticks.is_multiple_of(20)
        || r.effects & (RAIN | GROUNDWATER | SNOWMELT | EVAPORATION) == 0
    {
        return Ok(Exchange::default());
    }
    let second = ticks / 20;
    let key = (r.min, r.max);
    let mut ledger = LEDGER.get_existing(h, Holder::Level)?.unwrap_or_default();
    let old = ledger.get(&key).copied().unwrap_or_default();
    let mut stores = old;
    let index = second % (u64::from(capacity(r)) / 8);
    let weather = sample(h, level, r, index as usize, open, water, exposure);
    let mut exchange = advance(r, second, weather, open, water, &mut stores);
    if old != stores {
        if stores == Stores::default() {
            ledger.remove(&key);
        } else {
            ledger.insert(key, stores);
        }
        exchange.next = Some(ledger);
    }
    Ok(exchange)
}

fn add(water: &mut Water, open: &BTreeSet<Pos>, p: Pos, n: u8) -> u8 {
    if !open.contains(&p) || n == 0 {
        return 0;
    }
    let current = water.entry(p).or_default();
    let added = n.min(8 - *current);
    *current += added;
    added
}

/// Deliver one eighth per outlet per round. A full aquifer can sustain
/// three rounds per second. At low head, even the last eighth gets a turn.
/// Leave room for the protected rate paid separately by basin::exchange.
fn discharge(
    r: &Region,
    second: u64,
    open: &BTreeSet<Pos>,
    water: &mut Water,
    stored: &mut u16,
) -> u64 {
    if *stored == 0 || r.sources.is_empty() {
        return 0;
    }
    let before = *stored;
    let rounds = (u32::from(before) * 3).div_ceil(u32::from(capacity(r))) as u8;
    let mut outlets = Vec::new();
    for (&p, &rate) in &r.sources {
        let (dry, budget) = match rate {
            SEEP if second.is_multiple_of(5) => (0, 1),
            code => match dry_rate(code) {
                Some(dry) => (dry, rounds),
                None => continue,
            },
        };
        let space = (8 - dry).saturating_sub(water.get(&p).copied().unwrap_or(0));
        if space > 0 && open.contains(&p) {
            outlets.push((p, budget.min(space)));
        }
    }
    if outlets.is_empty() {
        return 0;
    }
    // Rotate across eligible outlets, including on every fifth second when
    // the finite seeps join. Fixed and blocked feeds cannot take a turn.
    let start = ((second / 5 + second % 5) % outlets.len() as u64) as usize;
    outlets.rotate_left(start);
    for round in 0..rounds {
        for &(p, limit) in &outlets {
            if round < limit {
                *stored -= u16::from(add(water, open, p, 1));
                if *stored == 0 {
                    return u64::from(before);
                }
            }
        }
    }
    u64::from(before - *stored)
}

fn advance(
    r: &Region,
    second: u64,
    weather: Option<(Pos, Weather, Ground)>,
    open: &BTreeSet<Pos>,
    water: &mut Water,
    s: &mut Stores,
) -> Exchange {
    let mut flux = Exchange::default();
    let groundwater = r.effects & GROUNDWATER != 0;
    let snow = r.effects & SNOWMELT != 0;
    let cap = capacity(r);
    let columns = u64::from(cap) / 8;
    // Stagger evaporation over one visit in thirty per column. A fixed
    // timer alone would repeatedly select the same subset of columns.
    let visit = second / columns + second % columns;
    let rules = r.hydrology;
    if let Some((p, weather, ground)) = weather {
        let wet = water.get(&p).copied().unwrap_or(0);
        let mut target = p;
        if wet == 8 {
            target[1] += 1;
        }
        let mut rain = 0;
        let mut melt = 0;
        match weather {
            Weather::Snow(n) if snow => {
                let offered = u16::from(n * rules.intensity);
                let caught = offered.min(cap - s.snow);
                s.snow += caught;
                flux.balance.precipitation = u64::from(caught);
                flux.balance.curtailed = u64::from(offered - caught);
            }
            Weather::Rain(n) if r.effects & RAIN != 0 => rain = n * rules.intensity,
            Weather::Sun(t) if snow && t >= 0.05 && s.snow > 0 && rules.melt != 0 => {
                melt = u16::from(rules.melt).min(s.snow) as u8
            }
            Weather::Sun(t) if t >= 0.8 => {
                if r.effects & EVAPORATION != 0 && wet > 0 && visit.is_multiple_of(30) {
                    let lost = wet.min(rules.evaporation);
                    if lost == wet {
                        water.remove(&p);
                    } else {
                        water.insert(p, wet - lost);
                    }
                    flux.returned = u64::from(lost);
                    flux.balance.evaporated = flux.returned;
                }
                // Drought reduces the reserve, never a protected spring's base.
                if groundwater && rules.drought && s.groundwater > 0 && visit.is_multiple_of(10) {
                    s.groundwater -= 1;
                    flux.balance.drought_out = 1;
                }
            }
            _ => {}
        }
        let offered = rain + melt;
        let absorbed = if wet == 0 && groundwater {
            ground.absorb(rules, visit, offered, s.groundwater, cap)
        } else {
            0
        };
        s.groundwater += u16::from(absorbed);
        flux.balance.infiltrated = u64::from(absorbed);
        let reaches_surface = wet > 0 || rules.flooding || (melt > 0 && !groundwater);
        let surface = if reaches_surface {
            add(water, open, target, offered - absorbed)
        } else {
            0
        };
        if wet == 0 {
            flux.balance.runoff = u64::from(surface);
        }
        flux.supplied += u64::from(surface);
        let accepted = absorbed + surface;
        if melt != 0 {
            // Jammed outlets retain snow. There is no atmospheric input here.
            s.snow -= u16::from(accepted);
        } else {
            flux.balance.precipitation += u64::from(accepted);
            flux.balance.curtailed += u64::from(offered - accepted);
        }
    }
    if groundwater {
        flux.balance.discharged = discharge(r, second, open, water, &mut s.groundwater);
        flux.supplied += flux.balance.discharged;
    }
    flux.snow = s.snow;
    flux.groundwater = s.groundwater;
    flux
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Pos = [2, 70, -1];
    const Q: Pos = [3, 70, -1];
    #[test]
    fn shelter_and_biome_survive_the_same_storm() {
        let r = Region::new(P, [2, 74, -1]).unwrap();
        let mut open = BTreeSet::from_iter(r.cells());
        let water = Water::from([(P, 7)]);
        open.remove(&[2, 72, -1]);
        assert_eq!(recipient(&r, 0, &open, &water, Ground::Covered), None);
        // Rain may pool on the roof but never enters the water below it.
        assert_eq!(
            recipient(&r, 0, &open, &water, Ground::Rock).unwrap().0,
            [2, 73, -1]
        );
        let mut col = Column {
            soil: Ground::Earth,
            sky: Sky::Dry,
            temperature: 900,
        };
        assert!(weather(col, 1., 1., 6000).is_none());
        assert!(matches!(weather(col,0.,0.,6000),Some(Weather::Sun(t)) if t>0.89));
        col.sky = Sky::Snow;
        assert!(matches!(weather(col, 1., 1., 6000), Some(Weather::Snow(2))));
        col.sky = Sky::Rain;
        assert!(matches!(weather(col, 1., 0., 6000), Some(Weather::Rain(1))));
    }
    #[test]
    fn runoff_and_drought_are_independent_and_account_for_every_drop() {
        let mut r = Region::new(P, Q).unwrap();
        r.effects = GROUNDWATER | RAIN;
        let open = BTreeSet::from([P, Q]);
        for flooding in [false, true] {
            for drought in [false, true] {
                r.hydrology.flooding = flooding;
                r.hydrology.drought = drought;
                r.hydrology.intensity = 2;
                let mut s = Stores {
                    snow: 0,
                    groundwater: 15,
                };
                let mut water = Water::new();
                let f = advance(
                    &r,
                    1,
                    Some((P, Weather::Rain(2), Ground::Earth)),
                    &open,
                    &mut water,
                    &mut s,
                );
                assert_eq!(f.balance.infiltrated, 1);
                assert_eq!(f.balance.precipitation + f.balance.curtailed, 4);
                assert_eq!(f.balance.runoff, if flooding { 3 } else { 0 });
                let hot = advance(
                    &r,
                    19,
                    Some((Q, Weather::Sun(1.), Ground::Sand)),
                    &open,
                    &mut water,
                    &mut s,
                );
                assert_eq!(hot.balance.drought_out, u64::from(drought));
                let actual =
                    water.values().map(|&n| u64::from(n)).sum::<u64>() + u64::from(s.groundwater);
                assert_eq!(
                    actual + hot.balance.drought_out,
                    15 + f.balance.precipitation
                );
            }
        }
    }
    #[test]
    fn rain_melt_heat_and_inlets_reconcile_over_three_game_days() {
        let mut r = Region::new(P, Q).unwrap();
        r.effects = RAIN | EVAPORATION | GROUNDWATER | SNOWMELT;
        r.hydrology.flooding = true;
        r.hydrology.drought = true;
        r.hydrology.intensity = 2;
        r.sources.insert(P, recharge(2).unwrap());
        r.sources.insert(Q, SEEP);
        let mut water = Water::new();
        let mut s = Stores::default();
        let mut inflow = 0u64;
        let mut outflow = 0u64;
        let mut ledger = Balance::default();
        let open = BTreeSet::from([P, Q]);
        for second in 1..=3600 {
            let p = if second % 2 == 0 { P } else { Q };
            let w = match second % 113 {
                0..=9 => Weather::Snow(2),
                10..=35 => Weather::Rain(2),
                _ => Weather::Sun(1.),
            };
            let f = advance(
                &r,
                second,
                Some((p, w, Ground::Earth)),
                &open,
                &mut water,
                &mut s,
            );
            ledger.record(f.balance);
            for _ in 0..5 {
                let (base, _) = crate::basin::exchange(&r, &open, &mut water);
                inflow += base;
            }
            if second % 3 == 0 {
                outflow += u64::from(water.remove(&p).unwrap_or(0));
            }
            let actual = water.values().map(|&n| u64::from(n)).sum::<u64>()
                + u64::from(s.groundwater)
                + u64::from(s.snow);
            assert_eq!(
                actual + outflow + ledger.evaporated + ledger.drought_out,
                inflow + ledger.precipitation,
                "second {second}"
            );
        }
        assert!(
            ledger.discharged > 0 && ledger.runoff > 0 && ledger.curtailed > 0,
            "{ledger:?}"
        );
    }
    #[test]
    fn dry_floor_is_external_and_extra_discharge_conserves_storage() {
        let mut r = Region::new(P, Q).unwrap();
        r.sources.insert(P, recharge(2).unwrap());
        r.effects = GROUNDWATER;
        let open = BTreeSet::from([P]);
        let mut stores = Stores {
            snow: 0,
            groundwater: capacity(&r),
        };
        let mut total = 0;
        for second in 1..=20 {
            // Model an unimpeded drop. Collect every outflow in a lower pool.
            let mut water = Water::new();
            let f = advance(&r, second, None, &open, &mut water, &mut stores);
            let base = crate::basin::exchange(&r, &open, &mut water);
            assert_eq!(base, (2, 0));
            assert_eq!(u64::from(water[&P]), 2 + f.supplied);
            if second == 1 {
                assert_eq!(f.supplied, 3);
            }
            total += u16::from(water[&P]);
            assert_eq!(total + stores.groundwater, capacity(&r) + 2 * second as u16);
        }
        assert_eq!((total, stores.groundwater), (56, 0));
    }
    #[test]
    fn recharge_respects_a_clogged_nearly_full_or_paused_outlet() {
        let mut r = Region::new(P, Q).unwrap();
        r.sources.insert(P, recharge(2).unwrap());
        r.sources.insert(Q, 1);
        let mut stores = Stores {
            snow: 0,
            groundwater: 9,
        };
        let mut water = Water::new();
        let open = BTreeSet::from([P, Q]);
        assert_eq!(
            advance(&r, 1, None, &open, &mut water, &mut stores).supplied,
            0
        );
        assert_eq!(crate::basin::exchange(&r, &open, &mut water), (3, 0));
        r.effects = GROUNDWATER;
        let blocked = BTreeSet::from([Q]);
        assert_eq!(
            advance(&r, 2, None, &blocked, &mut water, &mut stores).supplied,
            0
        );
        water.insert(P, 6);
        assert_eq!(
            advance(&r, 3, None, &open, &mut water, &mut stores).supplied,
            0
        );
        water.insert(P, 5);
        assert_eq!(
            advance(&r, 4, None, &open, &mut water, &mut stores).supplied,
            1
        );
        assert_eq!(crate::basin::exchange(&r, &open, &mut water), (3, 0));
        assert_eq!((water[&P], water[&Q], stores.groundwater), (8, 2, 8));
    }
    #[test]
    fn intermittent_recharge_is_shared_with_seep_and_thaw() {
        let mut r = Region::new(P, Q).unwrap();
        r.sources.insert(P, recharge(1).unwrap());
        r.sources.insert(Q, SEEP);
        r.effects = SNOWMELT | GROUNDWATER;
        let mut stores = Stores {
            snow: 2,
            groundwater: 0,
        };
        let mut water = Water::new();
        let open = BTreeSet::from([P, Q]);
        for second in [5, 10] {
            let f = advance(
                &r,
                second,
                Some((P, Weather::Sun(1.0), Ground::Earth)),
                &open,
                &mut water,
                &mut stores,
            );
            assert_eq!(
                (f.balance.precipitation, f.supplied, stores.groundwater),
                (0, 1, 0)
            );
        }
        assert_eq!((water[&P], water[&Q], stores.snow), (1, 1, 0));
    }

    #[test]
    fn thaw_spends_only_captured_snow_and_keeps_backed_up_water() {
        let mut r = Region::new(P, P).unwrap();
        r.effects = SNOWMELT;
        let open = BTreeSet::from([P]);
        let mut water = Water::from([(P, 7)]);
        let mut s = Stores::default();
        let mut day = |weather| {
            advance(
                &r,
                1,
                Some((P, weather, Ground::Earth)),
                &open,
                &mut water,
                &mut s,
            )
        };
        let storm = day(Weather::Snow(2));
        assert_eq!(
            (storm.balance.precipitation, storm.supplied, storm.snow),
            (2, 0, 2)
        );
        assert_eq!(day(Weather::Sun(-0.5)).snow, 2);
        let thaw = day(Weather::Sun(0.2));
        assert_eq!(
            (thaw.balance.precipitation, thaw.supplied, thaw.snow),
            (0, 1, 1)
        );
        assert_eq!(day(Weather::Sun(0.2)).snow, 1);
        assert_eq!(water[&P], 8);
    }

    #[test]
    fn recharge_survives_a_blocked_seep_and_stops_when_exhausted() {
        let mut r = Region::new(P, Q).unwrap();
        r.effects = RAIN | GROUNDWATER;
        r.sources.insert(Q, SEEP);
        let mut open = BTreeSet::from([P]);
        let mut water = Water::new();
        let mut s = Stores::default();
        let rain = advance(
            &r,
            1,
            Some((P, Weather::Rain(2), Ground::Earth)),
            &open,
            &mut water,
            &mut s,
        );
        assert_eq!(
            (rain.balance.precipitation, rain.supplied, rain.groundwater),
            (2, 0, 2)
        );
        let blocked = advance(&r, 5, None, &open, &mut water, &mut s);
        assert_eq!((blocked.groundwater, blocked.supplied), (2, 0));
        open.insert(Q);
        for second in [10, 15, 20, 25] {
            advance(&r, second, None, &open, &mut water, &mut s);
        }
        assert_eq!(water, Water::from([(Q, 2)]));
        assert_eq!(s.groundwater, 0);
    }

    #[test]
    fn opted_in_rain_counts_only_accepted_input_and_evaporation_can_dry_a_pool() {
        let mut r = Region::new(P, P).unwrap();
        let mut water = Water::from([(P, 7)]);
        let open = BTreeSet::from([P]);
        let mut s = Stores::default();
        let rain = Some((P, Weather::Rain(2), Ground::Earth));
        assert_eq!(advance(&r, 1, rain, &open, &mut water, &mut s).supplied, 0);
        r.effects = RAIN | EVAPORATION;
        let storm = advance(
            &r,
            2,
            Some((P, Weather::Rain(2), Ground::Earth)),
            &open,
            &mut water,
            &mut s,
        );
        assert_eq!(
            (storm.balance.precipitation, storm.supplied, water[&P]),
            (1, 1, 8)
        );
        let lost: u64 = (3..=270)
            .map(|t| {
                advance(
                    &r,
                    t,
                    Some((P, Weather::Sun(1.0), Ground::Earth)),
                    &open,
                    &mut water,
                    &mut s,
                )
                .returned
            })
            .sum();
        assert_eq!(lost, 8);
        assert!(water.is_empty());
    }

    #[test]
    fn saved_basins_remain_distinct_and_invalid_reserves_are_refused() {
        let ledger = Ledger::from([
            (
                (P, P),
                Stores {
                    snow: 3,
                    groundwater: 1,
                },
            ),
            (
                (Q, Q),
                Stores {
                    snow: 2,
                    groundwater: 7,
                },
            ),
        ]);
        let codec = LEDGER.codec.as_ref().unwrap();
        let saved = (codec.encode)(&ledger).unwrap();
        assert_eq!((codec.decode)(&saved).unwrap(), ledger);
        for n in [-1, 9] {
            let invalid = [(
                "basins_v1".into(),
                Tag::IntArray(vec![2, 70, -1, 2, 70, -1, n, 1]),
            )]
            .into();
            assert!((codec.decode)(&invalid).is_err());
        }
    }
}
