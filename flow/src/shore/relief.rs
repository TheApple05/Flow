//! Last observed collision faces above the managed shore. Each bit
//! describes one block. A column of missing blocks is never assumed dry.
use super::{Pos, Shore};
use crate::surf::{H, MAX_BED, W};
use mod_api::*;
use std::collections::BTreeSet;

const TOP: i32 = 180;
pub(super) const ROWS: usize = (TOP - MAX_BED + 1) as usize * H;
const _: () = assert!(W == u32::BITS as usize);

#[derive(Clone)]
pub(super) struct Relief {
    rows: Vec<u32>,
    pending: BTreeSet<[i32; 2]>,
    pub ticks: u64,
}

fn chunk([x, _, z]: Pos) -> [i32; 2] {
    [x.div_euclid(16), z.div_euclid(16)]
}

fn passable(state: &str) -> bool {
    // Same block families as Palette::units, air and plants. A
    // waterlogged solid is still a barrier to a free-falling parcel.
    matches!(
        state.split('[').next().unwrap_or_default(),
        "minecraft:air"
            | "minecraft:cave_air"
            | "minecraft:void_air"
            | "minecraft:water"
            | "minecraft:kelp"
            | "minecraft:kelp_plant"
            | "minecraft:seagrass"
            | "minecraft:tall_seagrass"
    )
}

impl Relief {
    pub fn new([x, _, z]: Pos) -> Self {
        let mut pending = BTreeSet::new();
        for i in x.div_euclid(16)..=(x + W as i32 - 1).div_euclid(16) {
            for k in z.div_euclid(16)..=(z + H as i32 - 1).div_euclid(16) {
                pending.insert([i, k]);
            }
        }
        Self {
            rows: vec![0; ROWS],
            pending,
            ticks: 0,
        }
    }

    pub fn ready(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn invalidate(&mut self, p: Pos) {
        self.pending.insert(chunk(p));
    }

    /// Patch the last survey from the authoritative post-edit state. Return
    /// true when the roof over a shore cell might also need a fresh sample.
    /// An observed edit never stands in for an unobserved chunk.
    pub fn edit(&mut self, origin: Pos, p: Pos, state: Option<&str>) -> bool {
        let [x, y, z] = std::array::from_fn(|k| p[k].saturating_sub(origin[k]));
        if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&z) || y < MAX_BED {
            return false;
        }
        if y > TOP {
            return true;
        }
        let Some(key) = state else {
            self.invalidate(p);
            return true;
        };
        let flag = 1u32 << x;
        let word = &mut self.rows[(y - MAX_BED) as usize * H + z as usize];
        let before = *word;
        if passable(key) {
            *word &= !flag;
        } else {
            *word |= flag;
        }
        before != *word || self.pending.contains(&chunk(p))
    }

    pub fn solid(&self, [x, y, z]: Pos) -> bool {
        if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&z) {
            return true;
        }
        if !(MAX_BED..=TOP).contains(&y) {
            return false;
        }
        let i = (y - MAX_BED) as usize * H + z as usize;
        self.rows[i] & (1 << x) != 0
    }

    pub fn packed(&self) -> Option<&[u32]> {
        self.ready().then_some(&self.rows)
    }

    pub fn restore(&mut self, words: &[u8]) -> Option<()> {
        if words.len() != 4 * ROWS {
            return None;
        }
        for (dst, b) in self.rows.iter_mut().zip(words.chunks_exact(4)) {
            *dst = u32::from_le_bytes(b.try_into().ok()?);
        }
        self.pending.clear();
        Some(())
    }

    // Take one resident chunk per pass. The SDK reads in-place sections
    // without generating terrain or holding chunk tickets.
    pub fn observe(&mut self, h: &dyn ServerHost, level: LevelRef, origin: Pos) {
        let Some(&at) = self.pending.first() else {
            return;
        };
        if let Some(sections) = level.chunk_ref(h, at).and_then(|c| c.sections(h))
            && self.record(at, origin, &sections)
        {
            self.pending.remove(&at);
        }
    }

    fn record(&mut self, [cx, cz]: [i32; 2], [ox, oy, oz]: Pos, sections: &[SectionData]) -> bool {
        let first = (cx * 16 - ox).max(0);
        let end = (cx * 16 + 16 - ox).min(W as i32);
        let z0 = (cz * 16 - oz).max(0);
        let z1 = (cz * 16 + 16 - oz).min(H as i32);
        if first >= end || z0 >= z1 {
            return false;
        }
        let mask = ((1u32 << (end - first)) - 1) << first;
        let top = (319 - oy).min(TOP);
        for sy in (oy + MAX_BED).div_euclid(16)..=(oy + top).div_euclid(16) {
            let Some(s) = sections
                .iter()
                .find(|s| s.y == sy && s.blocks.len() == 4096)
            else {
                return false;
            };
            let blocked: Vec<_> = s.block_palette.iter().map(|key| !passable(key)).collect();
            let low = (sy * 16 - oy).max(MAX_BED);
            let high = (sy * 16 + 15 - oy).min(top);
            for y in low..=high {
                for z in z0..z1 {
                    let row = (y - MAX_BED) as usize * H + z as usize;
                    let mut word = self.rows[row] & !mask;
                    let base = ((y + oy - sy * 16) * 16 + (z + oz - cz * 16)) * 16;
                    if s.non_empty_blocks > 0 {
                        for x in first..end {
                            let state = s.blocks[(base + x + ox - cx * 16) as usize];
                            let Some(&solid) = blocked.get(state as usize) else {
                                return false;
                            };
                            word |= u32::from(solid) << x;
                        }
                    }
                    self.rows[row] = word;
                }
            }
        }
        true
    }
}

impl Shore {
    pub(super) fn can_run_away(&self) -> bool {
        self.active() && self.relief.ready() && self.dirty.is_empty()
    }

    /// There is only one server clock. This branch replaces the local
    /// tick. No writes to the level, packets, bodies or extension callbacks.
    pub(super) fn away(&mut self) {
        if !self.can_run_away() {
            return;
        }
        for c in &mut self.pool.cell {
            c.occupied = 0.;
        }
        for boat in self.pool.fleet.boats.values_mut() {
            boat.last = boat.last.saturating_add(1);
        }
        self.hulls.clear();
        self.requests = 0;
        self.pool.tick_with(|p| self.relief.solid(p));
        crate::film::advance(&mut self.pool, self.effects);
        self.relief.ticks = self.relief.ticks.saturating_add(1);
        if self.pool.error() != 0 {
            self.fault = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canopy_growth_and_a_player_shelf_keep_the_other_columns_mapped() {
        let o = [-35, 60, -6];
        let mut map = Relief::new(o);
        let wall = [-4, 122, -1];
        let west = [-5, 122, -1];
        assert!(map.edit(o, wall, Some("minecraft:oak_leaves")));
        assert!(map.packed().is_none());
        map.restore(&vec![0; 4 * ROWS]).unwrap();
        assert!(map.edit(o, west, Some("minecraft:oak_slab[waterlogged=true]")));
        assert!(map.edit(o, wall, Some("minecraft:stone")));
        assert!(!map.edit(o, wall, Some("minecraft:moss_block")));
        assert!(map.solid([31, 62, 5]) && map.solid([30, 62, 5]));
        assert!(map.edit(o, wall, Some("minecraft:water[level=8]")));
        assert!(!map.solid([31, 62, 5]) && map.solid([30, 62, 5]));
        assert!(map.edit(o, [-35, 60 + MAX_BED, -6], Some("minecraft:glass")));
        assert!(map.edit(o, [-35, 60 + TOP, -6], Some("minecraft:stone")));
        assert!(!map.edit(o, [-3, 122, -1], None));
        assert!(!map.edit(o, [-35, 60 + MAX_BED - 1, -6], None));
        assert!(map.edit(o, [-35, 60 + TOP + 1, -6], None));
        let bytes: Vec<_> = map
            .packed()
            .unwrap()
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mut back = Relief::new(o);
        back.restore(&bytes).unwrap();
        assert!(back.solid([0, TOP, 0]) && back.solid([0, MAX_BED, 0]));
        assert_eq!(map.packed(), back.packed());
        assert!(map.edit(o, wall, None));
        assert_eq!(map.pending, BTreeSet::from([[-1, -1]]));
        assert!(map.packed().is_none());
    }

    #[test]
    fn negative_chunk_at_the_edge_overwrites_only_its_own_bits() {
        let origin = [-35, 300, -6];
        let mut map = Relief::new(origin);
        assert!(map.pending.contains(&[-1, -1]));
        let mut cells = [SectionData {
            y: 19,
            non_empty_blocks: 2,
            fluid_cells: 1,
            block_palette: vec![
                "minecraft:air".into(),
                "minecraft:water[level=8]".into(),
                "minecraft:stone".into(),
            ],
            blocks: vec![0; 4096],
            biome_palette: vec![],
            biomes: vec![],
            block_light: None,
            sky_light: None,
        }];
        let i = (7 * 16 + 15) * 16 + 12; // global (-4, 311, -1), x bit 31
        cells[0].blocks[i - 1] = 1;
        cells[0].blocks[i] = 2;
        assert!(!map.record([-1, -1], origin, &[]));
        assert!(map.record([-1, -1], origin, &cells));
        assert!(map.solid([31, 11, 5]));
        assert!(!map.solid([30, 11, 5]));
        assert!(!map.solid([31, 11, 4]));
        assert!(map.record([-2, -1], origin, &cells));
        assert!(map.solid([31, 11, 5]));
        assert!(map.solid([15, 11, 5]));
        cells[0].blocks[i] = 7;
        assert!(!map.record([-1, -1], origin, &cells));
        assert!(map.packed().is_none());
        cells[0].blocks[i] = 0;
        assert!(map.record([-1, -1], origin, &cells));
        assert!(!map.solid([31, 11, 5]));
        assert!(map.solid([15, 11, 5]));
    }
}
