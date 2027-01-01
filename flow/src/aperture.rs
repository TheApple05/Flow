//! Water can pass through a partially occupied block without replacing the
//! block or claiming its waterlogged fluid as a new spring. Probe the real
//! server collision boxes at 1/8-block intervals. No crossing through solids.
use crate::hydraulics::Pos;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub center: Pos,
    pub sides: [u8; 2],
    pub flux: [u8; 8],
}

pub fn adjacent([x, y, z]: Pos) -> [Pos; 6] {
    [
        [x - 1, y, z],
        [x + 1, y, z],
        [x, y, z - 1],
        [x, y, z + 1],
        [x, y - 1, z],
        [x, y + 1, z],
    ]
}
const FULL: u64 = u64::MAX;
const EAST: u64 = 0x8080808080808080;
const WEST: u64 = 0x0101010101010101;
fn voids(boxes: &[[f64; 6]]) -> [u64; 8] {
    let mut layers = [FULL; 8];
    if boxes.len() > 64 {
        return [0; 8];
    }
    for b in boxes {
        if !b.iter().all(|v| v.is_finite()) {
            return [0; 8];
        }
        let lo = |k: usize| (b[k] * 8.).floor().clamp(0., 8.) as usize;
        let hi = |k: usize| (b[k + 3] * 8.).ceil().clamp(0., 8.) as usize;
        if (0..3).any(|k| lo(k) >= hi(k)) {
            continue;
        }
        let row = ((1u64 << hi(0)) - 1) ^ ((1u64 << lo(0)) - 1);
        let mut slab = 0;
        for z in lo(2)..hi(2) {
            slab |= row << (z * 8);
        }
        for layer in &mut layers[lo(1)..hi(1)] {
            *layer &= !slab;
        }
    }
    layers
}
fn edges(mark: u64) -> u64 {
    ((mark & !WEST) >> 1) | ((mark & !EAST) << 1) | (mark << 8) | (mark >> 8)
}
/// Count the openings a connected pocket exposes at or below the donor
/// surface. Disconnected pockets on opposite sides cannot exchange water.
fn sections(mut free: [u64; 8], depth: usize, capacity: &mut [[u8; 6]; 6]) {
    free[depth..].fill(0);
    let mut frontier = Vec::with_capacity(32);
    for start in 0..depth {
        while free[start] != 0 {
            let p = 1u64 << free[start].trailing_zeros();
            free[start] &= !p;
            frontier.push((start, p));
            let mut area = [0u16; 6];
            while let Some((y, bits)) = frontier.pop() {
                let mut layer = bits;
                loop {
                    let add = edges(layer) & free[y];
                    if add == 0 {
                        break;
                    }
                    free[y] &= !add;
                    layer |= add;
                }
                for (a, mask) in area.iter_mut().zip([WEST, EAST, 0xff, 0xff00000000000000]) {
                    *a += (layer & mask).count_ones() as u16;
                }
                if y == 0 {
                    area[4] += layer.count_ones() as u16;
                }
                if y == 7 {
                    area[5] += layer.count_ones() as u16;
                }
                for next in [y.wrapping_sub(1), y + 1] {
                    if next < depth {
                        let add = layer & free[next];
                        if add != 0 {
                            free[next] &= !add;
                            frontier.push((next, add));
                        }
                    }
                }
            }
            for a in 0..6 {
                for b in a + 1..6 {
                    let n = area[a].min(area[b]) as u8;
                    capacity[a][b] = capacity[a][b].saturating_add(n);
                }
            }
        }
    }
}

pub fn measure(center: Pos, boxes: &[[f64; 6]], wet: &BTreeSet<Pos>, out: &mut Vec<Opening>) {
    let free = voids(boxes);
    if free == [0; 8] || boxes.is_empty() {
        return;
    }
    let neighbors = adjacent(center);
    let mut profiles = [[[0; 8]; 6]; 6];
    for level in 1..=8 {
        let mut capacity = [[0; 6]; 6];
        sections(free, level, &mut capacity);
        for a in 0..6 {
            for b in a + 1..6 {
                profiles[a][b][level - 1] = capacity[a][b].div_ceil(16).min(4);
            }
        }
    }
    for a in 0..6 {
        for b in a + 1..6 {
            let flux = profiles[a][b];
            if flux[7] > 0 && wet.contains(&neighbors[a]) && wet.contains(&neighbors[b]) {
                out.push(Opening {
                    center,
                    sides: [a as u8, b as u8],
                    flux,
                });
            }
        }
    }
}

pub fn pass(openings: &[Opening], water: &mut BTreeMap<Pos, u8>, phase: u64) {
    for i in 0..openings.len() {
        let gate = &openings[if phase & 1 == 0 {
            i
        } else {
            openings.len() - 1 - i
        }];
        let around = adjacent(gate.center);
        let [mut a, mut b] = gate.sides.map(|j| around[j as usize]);
        let mut left = water.get(&a).copied().unwrap_or(0);
        let mut right = water.get(&b).copied().unwrap_or(0);
        let diff = (a[1] - b[1]) * 8 + i32::from(left) - i32::from(right);
        if diff < 0 {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut left, &mut right);
        }
        if left == 0 || right == 8 || a[1] < gate.center[1] {
            continue;
        }
        let height = if a[1] > gate.center[1] { 8 } else { left };
        let capacity = gate.flux[height as usize - 1];
        let n = capacity
            .min(if a[1] > b[1] {
                left
            } else {
                (left - right) / 2
            })
            .min(8 - right);
        if n == 0 {
            continue;
        }
        if n == left {
            water.remove(&a);
        } else {
            water.insert(a, left - n);
        }
        water.insert(b, right + n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MID: Pos = [1, 1, 1];
    fn profile(boxes: &[[f64; 6]], sides: [usize; 2]) -> [u8; 8] {
        let open = sides.map(|i| adjacent(MID)[i]).into_iter().collect();
        let mut out = Vec::new();
        measure(MID, boxes, &open, &mut out);
        out.first().map_or([0; 8], |v| v.flux)
    }
    #[test]
    fn a_slab_has_a_sill_and_a_stair_turns_the_path() {
        let low = [0., 0., 0., 1., 0.5, 1.];
        let high = [0.50, 0.5, 0., 1., 1., 1.];
        assert_eq!(profile(&[low], [0, 1]), [0, 0, 0, 0, 1, 1, 2, 2]);
        assert_eq!(profile(&[low, high], [0, 1]), [0; 8]);
        assert_eq!(profile(&[low, high], [2, 3])[7], 1);
        assert_eq!(profile(&[low, high], [0, 5])[7], 2);
    }
    #[test]
    fn a_closed_trapdoor_and_an_upright_door_separate_different_faces() {
        let plate = [0., 0., 0., 1., 0.1875, 1.];
        let rotated = [0., 0., 0., 0.1875, 1., 1.];
        assert_eq!(profile(&[plate], [4, 5]), [0; 8]);
        assert!(profile(&[rotated], [4, 5])[7] > 0);
        assert_eq!(profile(&[rotated], [0, 1]), [0; 8]);
        assert!(profile(&[rotated], [2, 3])[7] > 0);
        assert_eq!(profile(&[[0.375, 0., 0., 0.5, 1., 1.]], [0, 1]), [0; 8]);
    }
    #[test]
    fn a_fence_conducts_around_its_post_without_owning_a_water_cell() {
        let [a, b, ..] = adjacent(MID);
        let mut out = Vec::new();
        let post = [0.375, 0., 0.375, 0.625, 1.5, 0.625];
        measure(MID, &[post], &[a, b].into_iter().collect(), &mut out);
        let mut wet = BTreeMap::from([(a, 8)]);
        for step in 0..128 {
            pass(&out, &mut wet, step);
        }
        assert_eq!(wet, BTreeMap::from([(a, 4), (b, 4)]));
        assert_eq!(profile(&[[0., 0., 0., 1., 1., 1.]], [0, 1]), [0; 8]);
    }
    #[test]
    fn release_stops_at_the_lip_and_downflow_is_conservative() {
        let [a, b, _, _, down, up] = adjacent(MID);
        let mut links = Vec::new();
        measure(
            MID,
            &[[0., 0., 0., 1., 0.5, 1.]],
            &[a, b].into_iter().collect(),
            &mut links,
        );
        let mut wet = BTreeMap::from([(a, 6)]);
        for step in 0..20 {
            pass(&links, &mut wet, step);
        }
        assert_eq!(wet[&a], 4);
        links.clear();
        measure(
            MID,
            &[[0., 0., 0., 0.25, 1., 1.]],
            &[up, down].into_iter().collect(),
            &mut links,
        );
        wet = BTreeMap::from([(up, 8)]);
        for step in 0..20 {
            pass(&links, &mut wet, step);
        }
        assert_eq!(wet, BTreeMap::from([(down, 8)]));
    }
}
