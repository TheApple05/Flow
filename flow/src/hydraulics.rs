//! Conservative water transport on the active cells of one level.
//! A full cell holds eight units. Missing neighbors are sealed, including
//! unloaded chunks. The caller owns sources, drains and the active region.

use std::collections::{BTreeMap, BTreeSet};

pub type Pos = [i32; 3];
type Water = BTreeMap<Pos, u8>;
const FULL: u8 = 8;

fn amount(water: &Water, p: Pos) -> u8 {
    water.get(&p).copied().unwrap_or_default()
}

fn transfer(water: &mut Water, from: Pos, to: Pos, units: u8) {
    let left = amount(water, from) - units;
    if left == 0 {
        water.remove(&from);
    } else {
        water.insert(from, left);
    }
    *water.entry(to).or_default() += units;
}

fn below([x, y, z]: Pos) -> Pos {
    [x, y.saturating_sub(1), z]
}

fn above([x, y, z]: Pos) -> Pos {
    [x, y.saturating_add(1), z]
}

fn sides([x, y, z]: Pos, phase: u64) -> [Pos; 4] {
    let mut neighbors = [
        [x.saturating_add(1), y, z],
        [x, y, z.saturating_add(1)],
        [x.saturating_sub(1), y, z],
        [x, y, z.saturating_sub(1)],
    ];
    neighbors.rotate_left((phase & 3) as usize);
    neighbors
}

// A lone eighth can cross a one-block sill if it can spill immediately
// off the far edge. On a flat floor it stays put instead of oscillating.
fn spill(water: &Water, open: &BTreeSet<Pos>, p: Pos, phase: u64) -> Option<Pos> {
    let dry = |q: &Pos| open.contains(q) && !water.contains_key(q);
    let drop = |q: &Pos| {
        let down = below(*q);
        down != *q && open.contains(&down) && amount(water, down) < FULL
    };
    let mut exits = sides(p, phase).into_iter().filter(dry);
    exits
        .clone()
        .find(drop)
        .or_else(|| exits.find(|&q| sides(q, phase).into_iter().filter(dry).any(|r| drop(&r))))
}

// Head in eighths of a block. Use a signed wide accumulator for dimensions
// below sea level and for the entire range of block coordinates.
fn head(p: Pos, units: u8) -> i64 {
    i64::from(p[1]) * i64::from(FULL) + i64::from(units)
}

/// Advance one tick. The input contains only wet cells with amounts 1..=8.
/// A cell outside the active region is left untouched, even if it is wet.
pub fn step(water: &mut BTreeMap<Pos, u8>, open: &BTreeSet<Pos>, phase: u64) {
    transport(water, open, phase, |_, _, _| {});
}

/// Observe the actual face transfers without changing sweep order or volume.
/// A pressure correction may connect distant endpoints. It has no known
/// direction in the intervening cells, so report only adjacent endpoints.
pub fn transport(
    water: &mut Water,
    open: &BTreeSet<Pos>,
    phase: u64,
    mut observe: impl FnMut(Pos, Pos, u8),
) {
    // Array keys sort bottom first within each vertical column. A falling
    // parcel moves at most one block even when several cells above it follow.
    let mut active: Vec<_> = water.keys().copied().filter(|p| open.contains(p)).collect();
    for &p in &active {
        let down = below(p);
        if down != p && open.contains(&down) {
            let units = amount(water, p).min(FULL - amount(water, down));
            if units != 0 {
                transfer(water, p, down, units);
                observe(p, down, units);
            }
        }
    }

    // Only columns supported all the way down can transmit pressure. Freeze
    // the active front so newly flooded cells cannot relay water this tick.
    let mut wet = BTreeSet::new();
    for &p in water.keys() {
        let down = below(p);
        if open.contains(&p)
            && (down == p
                || !open.contains(&down)
                || (wet.contains(&down) && amount(water, down) == FULL))
        {
            wet.insert(p);
        }
    }
    active.clear();
    active.extend(wet.iter().copied());
    equalize_pressure(water, open, wet, phase, &mut observe);

    // Equalize locally across each exposed face. Alternate the sweep and
    // rotate outgoing faces so a symmetric spill has no permanent first side.
    if phase & 1 != 0 {
        active.reverse();
    }
    for p in active {
        let mut here = amount(water, p);
        for q in sides(p, phase) {
            if here < 2 {
                break;
            }
            if !open.contains(&q) {
                continue;
            }
            let there = amount(water, q);
            let units = (here.saturating_sub(there) / 2).min(2);
            if units != 0 {
                transfer(water, p, q, units);
                observe(p, q, units);
                here -= units;
            }
        }
        if here == 1
            && let Some(q) = spill(water, open, p, phase)
        {
            transfer(water, p, q, 1);
            observe(p, q, 1);
        }
    }
}

// Local face flux stalls at one-unit gradients and cannot push water up a
// pipe. Route one additional pulse per connected wet body, from its highest
// surface to its lowest available outlet. A dry face is a terminal, never
// part of the pressure path. A falling jet cannot pressurize the pool below.
fn equalize_pressure(
    water: &mut Water,
    open: &BTreeSet<Pos>,
    mut wet: BTreeSet<Pos>,
    phase: u64,
    observe: &mut impl FnMut(Pos, Pos, u8),
) {
    let mut stack = Vec::new();
    while let Some(start) = wet.pop_first() {
        let mut source = start;
        let mut high = i64::MIN;
        let mut low = i64::MAX;
        let mut outlet = None;
        stack.push(start);
        while let Some(p) = stack.pop() {
            let here = amount(water, p);
            if head(p, here) > high {
                source = p;
                high = head(p, here);
            }
            for q in sides(p, phase).into_iter().chain([below(p), above(p)]) {
                // Only a filled cell transmits pressure to the cell above.
                if (q[1] > p[1] && here != FULL) || !open.contains(&q) {
                    continue;
                }
                let there = amount(water, q);
                if there != 0 && wet.remove(&q) {
                    stack.push(q);
                }
                if there < FULL && head(q, there) < low {
                    low = head(q, there);
                    outlet = Some(q);
                }
            }
        }
        if let Some(to) = outlet {
            let mut send = |water: &mut Water, n| {
                transfer(water, source, to, n);
                if (0..3).map(|i| source[i].abs_diff(to[i])).sum::<u32>() == 1 {
                    observe(source, to, n);
                }
            };
            let difference = high - low;
            if difference >= 2 {
                // Half the head difference prevents overshoot. Never drain
                // more than half a block through a bottleneck per pulse.
                let units = (difference / 2).min(4) as u8;
                let units = units
                    .min(amount(water, source))
                    .min(FULL - amount(water, to));
                send(water, units);
            } else if difference == 1
                && !water.contains_key(&to)
                && spill(water, open, source, phase).is_none()
                && spill(water, open, to, phase).is_some()
            {
                // At a riser's rim the last eighth can advance level across
                // the pipe, provided it has a downhill exit on the far side.
                send(water, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(water: &Water) -> u32 {
        water.values().copied().map(u32::from).sum()
    }

    fn run(water: &mut Water, open: &BTreeSet<Pos>, ticks: u64) {
        let initial = volume(water);
        for t in 0..ticks {
            step(water, open, t);
            assert_eq!(volume(water), initial, "volume changed on tick {t}");
            assert!(water.values().all(|n| (1..=8).contains(n)));
            assert!(water.keys().all(|p| open.contains(p)));
        }
    }

    #[test]
    fn falling_column_drops_one_block_without_fanning_out_in_midair() {
        let open = (-1..=1)
            .flat_map(|x| (-5..=0).map(move |y| [x, y, 0]))
            .collect();
        let mut water = Water::from([([0, 0, 0], 3), ([0, -1, 0], 8)]);
        run(&mut water, &open, 1);
        assert_eq!(water, Water::from([([0, -1, 0], 3), ([0, -2, 0], 8)]));
    }

    #[test]
    fn opening_a_gate_equalizes_two_basins_and_fills_the_gate() {
        let mut open = BTreeSet::new();
        let mut water = Water::new();
        // Two 2x3 chambers, three deep. The narrow gate is submerged.
        for x in [-2, -1, 1, 2] {
            for z in -1..=1 {
                for y in 0..3 {
                    open.insert([x, y, z]);
                    if x < 0 {
                        water.insert([x, y, z], 8);
                    }
                }
            }
        }
        water.insert([2, 0, 0], 8);
        let right = |water: &Water| -> u32 {
            water
                .iter()
                .filter(|(p, _)| p[0] > 0)
                .map(|(_, n)| u32::from(*n))
                .sum()
        };
        run(&mut water, &open, 20);
        assert_eq!(right(&water), 8);
        open.insert([0, 0, 0]);
        run(&mut water, &open, 160);
        assert_eq!(water.get(&[0, 0, 0]), Some(&8));
        assert_eq!(right(&water), 72);
        for &p in &open {
            assert_eq!(amount(&water, p), [8, 4, 0][p[1] as usize], "{p:?}");
        }
    }

    #[test]
    fn a_submerged_u_pipe_lifts_water_to_equal_head() {
        // A four-block head at one end, initially dry at the opposite riser.
        let mut open = BTreeSet::new();
        let mut water = Water::new();
        for z in 0..=9 {
            open.insert([0, -4, z]);
            water.insert([0, -4, z], 8);
        }
        for y in -3..=1 {
            for z in [0, 9] {
                open.insert([0, y, z]);
            }
            if y <= 0 {
                water.insert([0, y, 0], 8);
            }
        }
        run(&mut water, &open, 32);
        for &p in &open {
            assert_eq!(amount(&water, p), if p[1] <= -2 { 8 } else { 0 }, "{p:?}");
        }
    }

    #[test]
    fn an_initially_dry_conduit_primes_without_creating_any_source_water() {
        let mut open = BTreeSet::new();
        let mut water = Water::new();
        for x in 0..=6 {
            open.insert([x, 0, -1]);
        }
        for y in 0..=9 {
            open.insert([0, y, -1]);
            water.insert([0, y, -1], 8);
            open.insert([6, y, -1]);
        }
        run(&mut water, &open, 100);
        for &p in &open {
            let expected = match p[1] {
                0 | 1 => 8,
                2 => 4,
                _ => 0,
            };
            assert_eq!(amount(&water, p), expected, "{p:?}");
        }
        let still = water.clone();
        for phase in 100..108 {
            step(&mut water, &open, phase);
            assert_eq!(water, still);
        }
    }

    #[test]
    fn a_pressure_fed_fountain_spills_until_the_head_reaches_the_rim() {
        // Fully primed pipe under a solid floor. The only way into the
        // catch basin is up the right riser and out at y=2.
        let mut open = BTreeSet::new();
        let mut water = Water::new();
        for x in 0..=5 {
            open.insert([x, 0, 0]);
            water.insert([x, 0, 0], 8);
        }
        for y in 1..=4 {
            open.insert([0, y, 0]);
            water.insert([0, y, 0], 8);
        }
        for y in 1..=6 {
            open.insert([5, y, 0]);
        }
        open.extend([[6, 2, 0], [7, 2, 0], [7, 1, 0], [7, 0, 0], [7, -1, 0]]);
        for t in 0..96 {
            step(&mut water, &open, t);
            assert_eq!(volume(&water), 80);
            assert!(water.keys().all(|p| p[1] <= 4));
        }
        for x in 0..=5 {
            assert_eq!(amount(&water, [x, 0, 0]), 8);
        }
        for x in [0, 5] {
            assert_eq!(amount(&water, [x, 1, 0]), 8);
            assert_eq!(amount(&water, [x, 2, 0]), 0);
        }
        assert_eq!(amount(&water, [7, -1, 0]), 8);
        assert_eq!(amount(&water, [7, 0, 0]), 8);
    }

    #[test]
    fn overtopping_a_weir_only_drains_the_excess() {
        let mut open = BTreeSet::new();
        for x in [0, 2] {
            for y in 0..4 {
                open.insert([x, y, 0]);
            }
        }
        open.insert([1, 2, 0]);
        let mut water = Water::from([([0, 0, 0], 8), ([0, 1, 0], 8)]);
        run(&mut water, &open, 12);
        assert_eq!(water.len(), 2);
        water.insert([0, 2, 0], 8);
        run(&mut water, &open, 48);
        assert_eq!(
            water,
            Water::from([([0, 0, 0], 8), ([0, 1, 0], 8), ([2, 0, 0], 8)])
        );
    }

    #[test]
    fn pressure_cannot_bridge_a_dry_ridge_or_an_inactive_cell() {
        let mut water = Water::from([([0, 0, 0], 8), ([0, 1, 0], 8), ([1, 0, 0], 6)]);
        let original = water.clone();
        let open = BTreeSet::from([[0, 0, 0], [0, 1, 0], [2, 0, 0], [2, 1, 0]]);
        for t in 0..24 {
            step(&mut water, &open, t);
        }
        assert_eq!(water, original);
    }
}
