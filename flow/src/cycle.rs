//! Regional water cycle. Only the server samples weather. Snow water and
//! groundwater are level data, so thawing never removes a player's snow.
use crate::{hydraulics::Pos, region::Region};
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
    /// Atmospheric input including new snow and infiltration.
    pub precipitation: u64,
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

// Sample one column per second. Only exposed water and bare permeable soil
// catch precipitation. Neither a dry roof nor an enclosed cave is a source.
fn sample(
    h: &dyn ServerHost,
    level: LevelRef,
    r: &Region,
    index: u64,
    open: &BTreeSet<Pos>,
    water: &Water,
) -> Option<(Pos, Weather)> {
    let width = (r.max[0] - r.min[0] + 1) as u64;
    let x = r.min[0] + (index % width) as i32;
    let z = r.min[2] + (index / width) as i32;
    let y = (r.min[1]..=r.max[1])
        .rev()
        .find(|&y| water.contains_key(&[x, y, z]) || !open.contains(&[x, y, z]))
        .unwrap_or(r.min[1] - 1);
    let sky = [x, y + 1, z];
    if level.can_see_sky(h, sky) != Some(true) {
        return None;
    }
    let top = [x, y, z];
    let p = if water.contains_key(&top) {
        top
    } else {
        let soil = level.block_state(h, top)?.block();
        if !open.contains(&sky)
            || ![
                "minecraft:dirt",
                "minecraft:grass_block",
                "minecraft:sand",
                "minecraft:gravel",
            ]
            .iter()
            .any(|id| h.block_key(id) == Some(soil))
        {
            return None;
        }
        sky
    };
    let (rain, thunder) = level.weather(h)?;
    let weather = if rain > 0.2 {
        let n = if thunder > 0.5 { 2 } else { 1 };
        match level.precipitation_at(h, sky)? {
            BiomePrecipitation::Rain => Weather::Rain(n),
            BiomePrecipitation::Snow => Weather::Snow(n),
            _ => return None,
        }
    } else if (1000..11000).contains(&level.day_time(h)?.rem_euclid(24000)) {
        Weather::Sun(level.temperature_at(h, sky)?)
    } else {
        return None;
    };
    Some((p, weather))
}

/// Low-cost climate estimate for a distant region. Reuse the temperature and
/// exposure of its loaded center, and the current level's global weather.
/// No block, biome or height lookup may force a distant chunk into memory.
pub fn climate(h: &dyn ServerHost, level: LevelRef, r: &Region) -> Option<i16> {
    let p = [
        (r.min[0] + r.max[0]).div_euclid(2),
        (r.max[1] + 1).min(319),
        (r.min[2] + r.max[2]).div_euclid(2),
    ];
    if level.can_see_sky(h, p) != Some(true) {
        return None;
    }
    let t = level.temperature_at(h, p)?;
    if !t.is_finite() {
        return None;
    }
    Some((t.clamp(-12., 12.) * 1000.).round() as i16)
}
fn distant(
    h: &dyn ServerHost,
    level: LevelRef,
    r: &Region,
    index: u64,
    open: &BTreeSet<Pos>,
    water: &Water,
    temperature: i16,
) -> Option<(Pos, Weather)> {
    let width = (r.max[0] - r.min[0] + 1) as u64;
    let x = r.min[0] + (index % width) as i32;
    let z = r.min[2] + (index / width) as i32;
    let y = (r.min[1]..=r.max[1])
        .rev()
        .find(|&y| water.contains_key(&[x, y, z]) || !open.contains(&[x, y, z]))
        .unwrap_or(r.min[1] - 1);
    let p = if water.contains_key(&[x, y, z]) {
        [x, y, z]
    } else {
        [x, y + 1, z]
    };
    if !open.contains(&p) {
        return None;
    }
    let (rain, thunder) = level.weather(h)?;
    let t = f32::from(temperature) * 0.001;
    let w = if rain > 0.2 {
        let n = if thunder > 0.5 { 2 } else { 1 };
        if t < 0.15 {
            Weather::Snow(n)
        } else {
            Weather::Rain(n)
        }
    } else if (1000..11000).contains(&level.day_time(h)?.rem_euclid(24000)) {
        Weather::Sun(t)
    } else {
        return None;
    };
    Some((p, w))
}
pub enum Exposure {
    Local,
    Distant(Option<i16>),
}
pub fn plan(
    h: &mut dyn ServerHost,
    level: LevelRef,
    r: &Region,
    ticks: u64,
    open: &BTreeSet<Pos>,
    water: &mut Water,
    exposure: Exposure,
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
    let weather = match exposure {
        Exposure::Local => sample(h, level, r, index, open, water),
        Exposure::Distant(t) => t.and_then(|temp| distant(h, level, r, index, open, water, temp)),
    };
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
    weather: Option<(Pos, Weather)>,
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
    let evaporate = (second / columns + second % columns).is_multiple_of(30);
    if let Some((p, weather)) = weather {
        let wet = water.get(&p).copied().unwrap_or(0);
        let mut target = p;
        if wet == 8 {
            target[1] += 1;
        }
        let mut rain = 0;
        let mut melt = 0;
        match weather {
            Weather::Snow(n) if snow => {
                let caught = u16::from(n).min(cap - s.snow);
                s.snow += caught;
                flux.precipitation = u64::from(caught);
            }
            Weather::Rain(n) if r.effects & RAIN != 0 => rain = n,
            // Modest daytime solar warming can thaw near-freezing snow.
            Weather::Sun(t) if snow && t >= 0.05 && s.snow > 0 => melt = 1,
            Weather::Sun(t) if r.effects & EVAPORATION != 0 && t >= 0.8 && wet > 0 && evaporate => {
                if wet == 1 {
                    water.remove(&p);
                } else {
                    water.insert(p, wet - 1);
                }
                flux.returned = 1;
            }
            _ => {}
        }
        let delivered = if wet == 0 && groundwater {
            let n = u16::from(rain + melt).min(cap - s.groundwater);
            s.groundwater += n;
            n as u8
        } else if wet > 0 || melt > 0 {
            let n = add(water, open, target, rain + melt);
            flux.supplied += u64::from(n);
            n
        } else {
            0
        };
        if melt != 0 {
            s.snow -= u16::from(delivered);
        } else {
            flux.precipitation += u64::from(delivered);
        }
    }
    if groundwater {
        flux.supplied += discharge(r, second, open, water, &mut s.groundwater);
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
                Some((P, Weather::Sun(1.0))),
                &open,
                &mut water,
                &mut stores,
            );
            assert_eq!((f.precipitation, f.supplied, stores.groundwater), (0, 1, 0));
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
        let mut day = |weather| advance(&r, 1, Some((P, weather)), &open, &mut water, &mut s);
        let storm = day(Weather::Snow(2));
        assert_eq!((storm.precipitation, storm.supplied, storm.snow), (2, 0, 2));
        assert_eq!(day(Weather::Sun(-0.5)).snow, 2);
        let thaw = day(Weather::Sun(0.2));
        assert_eq!((thaw.precipitation, thaw.supplied, thaw.snow), (0, 1, 1));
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
            Some((P, Weather::Rain(2))),
            &open,
            &mut water,
            &mut s,
        );
        assert_eq!(
            (rain.precipitation, rain.supplied, rain.groundwater),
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
        let rain = Some((P, Weather::Rain(2)));
        assert_eq!(advance(&r, 1, rain, &open, &mut water, &mut s).supplied, 0);
        r.effects = RAIN | EVAPORATION;
        let storm = advance(
            &r,
            2,
            Some((P, Weather::Rain(2))),
            &open,
            &mut water,
            &mut s,
        );
        assert_eq!((storm.precipitation, storm.supplied, water[&P]), (1, 1, 8));
        let lost: u64 = (3..=270)
            .map(|t| {
                advance(
                    &r,
                    t,
                    Some((P, Weather::Sun(1.0))),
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
