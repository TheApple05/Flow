//! Slow regional ice growth. Ice is an ordinary saved world block. Only
//! the sampling cursor and the cumulative conversion count are transient.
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

impl Frost {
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
    ) {
        if !region.enabled || region.effects & FREEZE == 0 || !ticks.is_multiple_of(20) {
            return;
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
        });
    }

    fn sweep(
        &mut self,
        region: &Region,
        previous: &Water,
        water: &mut Water,
        mut freeze: impl FnMut(Pos) -> bool,
    ) {
        // A deleted cursor is still a valid exclusive lower bound. Keep the
        // cost independent of region size and stop after one successful write.
        let start = self.cursor.map_or(Unbounded, Excluded);
        let mut candidates = water.range((start, Unbounded));
        for _ in 0..BUDGET {
            let Some((&p, &n)) = candidates.next() else {
                self.cursor = None;
                return;
            };
            self.cursor = Some(p);
            if n == 8
                && previous.get(&p) == Some(&8)
                && !region.sources.contains_key(&p)
                && freeze(p)
            {
                water.remove(&p);
                self.frozen += 8;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        frost.sweep(&region, &previous, &mut water, |p| {
            attempts.push(p);
            p[0] == 4
        });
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
        frost.sweep(&region, &previous, &mut water, |_| {
            calls += 1;
            false
        });
        assert_eq!(calls, BUDGET);
        assert_eq!(water, previous);
        for x in 8..=9 {
            frost.sweep(&region, &previous, &mut water, |_| true);
            assert!(!water.contains_key(&[x, 0, 0]));
        }
        assert_eq!(water.len(), 11);
        assert_eq!(frost.frozen, 16);
    }
}
