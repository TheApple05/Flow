//! Regional phase changes. Basin saves which ordinary ice blocks Flow
//! created. Only the sampling cursors and cumulative counts are transient.
use crate::{hydraulics::Pos, region::Region};
use mod_api::{BlockUpdateFlags, LevelRef, LightLayer, ServerHost};
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

pub const FREEZE: u16 = 16_384;
const BUDGET: usize = 8;
type Water = BTreeMap<Pos, u8>;

#[derive(Default)]
pub struct Frost {
    cursor: Option<Pos>,
    warming_cursor: Option<Pos>,
    pub thawed: u64,
    /// Eighths converted to ice since this activation, including stock freezes.
    pub frozen: u64,
}

/// Stock weather can turn a source into ice between Flow passes, even when
/// extra freezing is disabled. Do not also displace that water into a neighbor.
pub fn became_ice(h: &dyn ServerHost, level: LevelRef, p: Pos, units: u8) -> bool {
    units == 8
        && h.block_state_id("minecraft:ice")
            .is_some_and(|ice| level.block_state(h, p) == Some(ice))
}

fn cold_enough(temperature: f32, light: i32) -> bool {
    // Match Horizon's precipitation_info positional temperature and block light.
    temperature.is_finite() && temperature < 0.15 && (0..10).contains(&light)
}

fn exposed_edge(h: &dyn ServerHost, level: LevelRef, p: Pos) -> Option<bool> {
    let [x, y, z] = p;
    let above = [x, y + 1, z];
    let air = h.block_state_id("minecraft:air")?;
    if level.block_state(h, above)? != air
        || level.block_state(h, [x, y - 1, z])? == air
        || !level.can_see_sky(h, above)?
        || !cold_enough(
            level.temperature_at(h, p)?,
            level.brightness(h, LightLayer::Block, p)?,
        )
    {
        return Some(false);
    }
    // An edge must touch a dry bank or existing ice. Air beside a falling
    // sheet, a waterlogged block and a missing chunk cannot seed new ice.
    let mut bank = false;
    for q in [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]] {
        let state = level.block_state(h, q)?;
        if state != air && level.fluid_state(h, q)?.is_empty() {
            bank = true;
        }
    }
    Some(bank)
}

/// A gap between the cold and warm thresholds keeps a marginal pool
/// from alternating between liquid and solid on successive observations.
fn warm_enough(temperature: f32, light: i32, exposed: bool) -> bool {
    (12..=15).contains(&light) || (exposed && temperature.is_finite() && temperature >= 0.25)
}

enum Melt {
    Changed,
    Cold,
    Returned,
}

impl Frost {
    /// Called only after a complete, loaded scan commits. Mirror a thaw
    /// in the active water map once, without counting a new supply.
    pub fn thaw(
        &mut self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        ice: &mut crate::basin::Open,
        water: &mut Water,
        open: &mut crate::basin::Open,
    ) -> bool {
        let (Some(block), Some(source)) = (
            h.block_state_id("minecraft:ice"),
            h.block_state_id("minecraft:water[level=0]"),
        ) else {
            return false;
        };
        self.warming(ice, |p| {
            let Some(state) = level.block_state(h, p) else {
                return Melt::Cold;
            };
            if state != block {
                return Melt::Changed;
            }
            let [x, y, z] = p;
            let Some(light) = level.brightness(h, LightLayer::Block, p) else {
                return Melt::Cold;
            };
            let temperature = level.temperature_at(h, p).unwrap_or(f32::NAN);
            if !warm_enough(
                temperature,
                light,
                level.can_see_sky(h, [x, y + 1, z]) == Some(true),
            ) {
                return Melt::Cold;
            }
            let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
            if matches!(level.set_block(h, p, source, flags), Ok(true)) {
                water.insert(p, 8);
                open.insert(p);
                Melt::Returned
            } else {
                Melt::Cold
            }
        })
    }

    fn warming(
        &mut self,
        ice: &mut crate::basin::Open,
        mut visit: impl FnMut(Pos) -> Melt,
    ) -> bool {
        for _ in 0..BUDGET {
            let start = self.warming_cursor.map_or(Unbounded, Excluded);
            let Some(&p) = ice.range((start, Unbounded)).next() else {
                self.warming_cursor = None;
                return false;
            };
            self.warming_cursor = Some(p);
            match visit(p) {
                Melt::Cold => {}
                Melt::Changed => {
                    ice.remove(&p);
                }
                Melt::Returned => {
                    ice.remove(&p);
                    self.thawed += 8;
                    // A one-cell pool should still be visited next second.
                    if ice.last().is_none_or(|&q| q <= p) {
                        self.warming_cursor = None;
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Run after the regional block and reservoir transaction commits.
    /// Only a successful source-to-ice write retires the liquid entry.
    pub fn advance(
        &mut self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        region: &Region,
        ticks: u64,
        previous: &Water,
        water: &mut Water,
    ) -> Option<Pos> {
        if !region.enabled || region.effects & FREEZE == 0 || !ticks.is_multiple_of(20) {
            return None;
        }
        self.sweep(region, previous, water, |p| {
            if exposed_edge(h, level, p) != Some(true) {
                return false;
            }
            let (Some(source), Some(ice)) = (
                h.block_state_id("minecraft:water[level=0]"),
                h.block_state_id("minecraft:ice"),
            ) else {
                return false;
            };
            let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
            level.block_state(h, p) == Some(source)
                && matches!(level.set_block(h, p, ice, flags), Ok(true))
        })
    }

    fn sweep(
        &mut self,
        region: &Region,
        previous: &Water,
        water: &mut Water,
        mut freeze: impl FnMut(Pos) -> bool,
    ) -> Option<Pos> {
        // A deleted cursor is still a valid exclusive lower bound. Keep the
        // cost independent of region size and stop after one successful write.
        let start = self.cursor.map_or(Unbounded, Excluded);
        let mut candidates = water.range((start, Unbounded));
        for _ in 0..BUDGET {
            let Some((&p, &n)) = candidates.next() else {
                self.cursor = None;
                return None;
            };
            self.cursor = Some(p);
            if n == 8
                && previous.get(&p) == Some(&8)
                && !region.sources.contains_key(&p)
                && freeze(p)
            {
                water.remove(&p);
                self.frozen += 8;
                return Some(p);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thaw_waits_for_exposed_warmth_or_light_and_spends_each_block_once() {
        assert!(!warm_enough(0.19, 0, true));
        assert!(!warm_enough(0.65, 11, false));
        assert!(!warm_enough(f32::INFINITY, 7, true));
        assert!(warm_enough(0.25, 1, true));
        assert!(warm_enough(-0.5, 12, false));
        let mut frost = Frost::default();
        let mut ice = crate::basin::Open::from([[0, 1, 0], [1, 1, 0], [2, 1, 0], [3, 1, 0]]);
        assert!(frost.warming(&mut ice, |p| match p[0] {
            0 => Melt::Changed, // player took it
            1 => Melt::Cold,    // unloaded or write refused
            _ => Melt::Returned,
        }));
        assert_eq!(ice, crate::basin::Open::from([[1, 1, 0], [3, 1, 0]]));
        assert_eq!(frost.thawed, 8);
        assert!(frost.warming(&mut ice, |_| Melt::Returned));
        assert!(frost.warming(&mut ice, |_| Melt::Returned));
        assert!(!frost.warming(&mut ice, |_| panic!("already liquid")));
        assert_eq!(frost.thawed, 24);
    }

    #[test]
    fn thaw_stops_at_the_read_budget_and_resumes_on_the_next_second() {
        let mut frost = Frost::default();
        let mut ice = (0..=BUDGET as i32).map(|x| [x, 1, 0]).collect();
        let mut n = 0;
        assert!(!frost.warming(&mut ice, |_| {
            n += 1;
            Melt::Cold
        }));
        assert_eq!(n, BUDGET);
        assert!(frost.warming(&mut ice, |p| {
            assert_eq!(p[0], BUDGET as i32);
            Melt::Returned
        }));
    }

    #[test]
    fn warm_or_bright_water_stays_liquid() {
        assert!(cold_enough(0.149, 9));
        assert!(!cold_enough(0.15, 9));
        assert!(!cold_enough(-0.5, 10));
        assert!(!cold_enough(f32::NAN, 0));
    }

    #[test]
    fn skip_sources_new_and_partial_water_and_retain_failed_writes() {
        let mut region = Region::new([0, 1, 0], [4, 1, 0]).unwrap();
        region.sources.insert([0, 1, 0], 4);
        let mut water = Water::from([
            ([0, 1, 0], 8),
            ([1, 1, 0], 7),
            ([2, 1, 0], 8),
            ([3, 1, 0], 8),
            ([4, 1, 0], 8),
        ]);
        let mut previous = water.clone();
        previous.remove(&[2, 1, 0]);
        let mut frost = Frost::default();
        let mut attempts = Vec::new();
        let where_frozen = frost.sweep(&region, &previous, &mut water, |p| {
            attempts.push(p);
            p[0] == 4
        });
        assert_eq!(where_frozen, Some([4, 1, 0]));
        assert_eq!(attempts, [[3, 1, 0], [4, 1, 0]]);
        assert_eq!(water.get(&[3, 1, 0]), Some(&8));
        assert!(!water.contains_key(&[4, 1, 0]));
        assert_eq!(water.values().copied().sum::<u8>(), 31);
        assert_eq!(frost.frozen, 8);
    }

    #[test]
    fn budget_rotates_past_ineligible_cells_and_converts_at_most_one() {
        let region = Region::new([0, 0, 0], [12, 0, 0]).unwrap();
        let mut water: Water = region.cells().map(|p| (p, 8)).collect();
        let previous = water.clone();
        let mut frost = Frost::default();
        let mut calls = 0;
        let result = frost.sweep(&region, &previous, &mut water, |_| {
            calls += 1;
            false
        });
        assert_eq!(result, None);
        assert_eq!(calls, BUDGET);
        assert_eq!(water, previous);
        for x in 8..=9 {
            assert_eq!(
                frost.sweep(&region, &previous, &mut water, |_| true),
                Some([x, 0, 0])
            );
            assert!(!water.contains_key(&[x, 0, 0]));
        }
        assert_eq!(water.len(), 11);
        assert_eq!(frost.frozen, 16);
    }
}
