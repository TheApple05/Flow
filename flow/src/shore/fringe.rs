//! Match the free edge to visible Horizon water. Only full, loaded water
//! columns participate. This is a render contact, never a source or a sink.
use super::codec::Picture;
use crate::surf::{H, N, W};
use mod_api::*;
use std::collections::BTreeMap;

pub(super) const COUNT: usize = (W + H) * 2;

/// Index of a boundary cell, edge of its rim and neighbouring column.
/// Rim order is NW, SW, SE, NE. The shared coordinate is relative to the pool.
pub(super) fn outside(k: usize) -> (usize, usize, (i32, i32)) {
    if k < W {
        (N - W + k, 1, (k as i32, H as i32))
    } else if k < 2 * W {
        let x = k - W;
        (x, 3, (x as i32, -1))
    } else if k < 2 * W + H {
        let z = k - 2 * W;
        (z * W, 0, (-1, z as i32))
    } else {
        let z = k - 2 * W - H;
        (z * W + W - 1, 2, (W as i32, z as i32))
    }
}

#[derive(Default)]
pub(super) struct Fringe {
    pub(super) samples: Vec<[f32; 4]>,
    positions: Vec<(i32, i32)>,
    indices: Vec<usize>,
}

impl Fringe {
    pub(super) fn observe(&mut self, h: &dyn ClientHost, level: LevelRef, p: &Picture) {
        self.samples.clear();
        self.samples.resize(COUNT, [0.; 4]);
        self.positions.clear();
        self.indices.clear();
        let [x, y, z] = p.origin;
        for k in 0..COUNT {
            let (i, _, (u, v)) = outside(k);
            if p.cells[i].depth > 0. {
                self.positions.push((x + u, z + v));
                self.indices.push(k);
            }
        }
        if self.positions.is_empty() {
            return;
        }
        let Some(water) = h.block_key("minecraft:water") else {
            return;
        };
        let Ok(columns) = h.client_surface_columns(&self.positions, Heightmap::WorldSurface) else {
            return;
        };
        let Ok(beds) = h.client_surface_columns(&self.positions, Heightmap::OceanFloor) else {
            return;
        };
        let states = h.block_states();
        let mut source = None;
        let mut biomes = BTreeMap::new();
        for ((&k, column), bed) in self.indices.iter().zip(&columns).zip(&beds) {
            let (Some(c), Some(b)) = (column, bed) else {
                continue;
            };
            if c.block.block() != water || b.height >= c.height {
                continue;
            }
            if Some(c.block) != source {
                if c.block.property(&states, "level").ok().flatten().as_deref() != Some("0") {
                    continue;
                }
                source = Some(c.block);
            }
            let height = (c.height - y) as f32 - 1. / 9.;
            let (i, _, _) = outside(k);
            let local = p.cells[i];
            if !meets(local.height, local.depth, height, (b.height - y) as f32) {
                continue;
            }
            let biome = *biomes.entry(c.biome.as_str()).or_insert_with_key(|name| {
                level.biome_effects(h, name).map_or(0x3f76e4, |b| b.water)
            });
            let color = crate::terrain::tint(biome, (c.height - b.height).min(8) as u32, false);
            self.samples[k] = [
                height,
                (color & 0xffffff) as f32,
                (color >> 24) as f32 / 255.,
                f32::from(c.sky_light.max(c.block_light)) / 15.,
            ];
        }
    }
}

fn meets(top: f32, depth: f32, level: f32, bottom: f32) -> bool {
    (top - level).abs() < 1.5 && top > bottom && top - depth < level
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_contact_is_across_a_face_of_the_right_boundary_cell() {
        let mut seen = std::collections::BTreeSet::new();
        for k in 0..COUNT {
            let (i, side, (x, z)) = outside(k);
            assert!(i < N && seen.insert((x, z)));
            let (u, v) = [(-1, 0), (0, 1), (1, 0), (0, -1)][side];
            assert_eq!((x, z), ((i % W) as i32 + u, (i / W) as i32 + v));
            assert!(x < 0 || z < 0 || x >= W as i32 || z >= H as i32);
        }
        assert!(meets(0.35, 2., -1. / 9., -3.));
        assert!(!meets(0.35, 0.2, -1. / 9., -3.));
        assert!(!meets(-0.2, 1., 0.9, 0.));
        assert!(!meets(3., 5., 0., -6.));
    }
}
