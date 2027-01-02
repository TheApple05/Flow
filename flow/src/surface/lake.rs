//! The local free surface stops a few blocks from the viewer. A broad,
//! level pool can still reflect the opposite bank. Keep the distant view
//! in the same buffer as the detailed water and invalidate it from the
//! client's chunk journal. No new chunks, water, or simulation cells.
use super::{Sediment, Substrate, Water, inland, motion::Reach};
use mod_api::*;
use std::collections::{HashMap, HashSet, VecDeque};

type Key = [i32; 2];
const HALF: i32 = 4;
const SIDE: i32 = 2 * HALF + 1;
const COUNT: usize = (SIDE * SIDE) as usize;
const STRIDE: usize = 256 + 16;
pub(super) const DIRECTORY: usize = 1 + COUNT.div_ceil(4);
pub(super) const CAPACITY: usize = COUNT * STRIDE;

fn address([x, z]: Key) -> usize {
    let slot = z.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE);
    inland::FIRST_TILE + slot as usize * STRIDE
}

fn nearby(a: Key, b: Key) -> bool {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])) <= HALF as u32
}

#[derive(Default)]
struct Tile {
    data: Vec<u8>,
    wet: usize,
    dirty: bool,
}

// The sign of the material separates a full source from a solid bank.
// Other water levels, roofed pools and missing columns have no mirror
// plane here. Each group has room for the enclosing heights too, so
// a ray can cross 4, 8 or 16 clear blocks with the same buffer read.
fn encode(cells: &[[f32; 4]; 256], level: f32) -> Tile {
    let mut data = Vec::with_capacity(STRIDE * 16);
    let mut wet = 0;
    let mut maxima = [-2048_f32; 16];
    for (i, &cell) in cells.iter().enumerate() {
        let k = (i / 64) * 4 + (i % 16) / 4;
        // On water the first word now carries the material of the bed.
        let height = if cell[1] < 0. { level } else { cell[0] };
        maxima[k] = maxima[k].max(height).max(cell[2]);
        wet += usize::from(cell[1] < 0.);
        inland::write(&mut data, cell);
    }
    let mut quarters = [-2048_f32; 4];
    let mut tile = -2048_f32;
    let quarter = |i: usize| (i / 8) * 2 + (i % 4) / 2;
    for (i, &h) in maxima.iter().enumerate() {
        let k = quarter(i);
        quarters[k] = quarters[k].max(h);
        tile = tile.max(h);
    }
    for (i, h) in maxima.into_iter().enumerate() {
        inland::write(&mut data, [h, quarters[quarter(i)], tile, 0.]);
    }
    Tile {
        data,
        wet,
        dirty: true,
    }
}

// A source already has a known height. Reuse its two slots for the
// same bed and light data on both sides of the detailed mesh. All
// integers through 2^24 are exactly representable in an f32, including
// the negative sign and unit offset that distinguish water from land.
fn rgb565(value: u32) -> u32 {
    ((value >> 8) & 0xf800) | ((value >> 5) & 0x07e0) | ((value >> 3) & 0x001f)
}

fn wet_material(
    layers: i32,
    bed: u32,
    light: [u8; 2],
    biome: u32,
    soil: Substrate,
    swamp: bool,
) -> [f32; 2] {
    let sky = u32::from(light[0].min(15));
    let lamp = u32::from(light[1].min(15));
    let rock = rgb565(bed) | (sky << 16) | (lamp << 20);
    let soil = match soil {
        Substrate::Other => 0,
        Substrate::Loose => 1,
        Substrate::Mud => 2,
    };
    let surface =
        layers.clamp(0, 31) as u32 | (soil << 5) | (u32::from(swamp) << 7) | (rgb565(biome) << 8);
    [rock as f32, -((surface + 1) as f32)]
}

fn sample(
    host: &dyn ClientHost,
    level: LevelRef,
    key: Key,
    y: i32,
    source: BlockState,
    soil: &Sediment,
) -> Option<Tile> {
    let points: Vec<_> = (0..256)
        .map(|i| (16 * key[0] + i % 16, 16 * key[1] + i / 16))
        .collect();
    let ground = host
        .client_surface_columns(&points, Heightmap::MotionBlockingNoLeaves)
        .ok()?;
    let crowns = host
        .client_surface_columns(&points, Heightmap::MotionBlocking)
        .ok()?;
    if ground.len() != 256 || crowns.len() != 256 || ground.iter().all(Option::is_none) {
        return None;
    }
    let wet: Vec<_> = ground
        .iter()
        .zip(&points)
        .filter_map(|(c, &p)| {
            let c = c.as_ref()?;
            (c.block == source && c.height == y + 1).then_some(p)
        })
        .collect();
    let beds = if wet.is_empty() {
        Vec::new()
    } else {
        host.client_surface_columns(&wet, Heightmap::OceanFloor)
            .ok()?
    };
    if beds.len() != wet.len() {
        return None;
    }
    let mut beds = beds.into_iter();
    let mut biomes = HashMap::new();
    let states = host.block_states();
    let mut colors = HashMap::new();
    let mut color = |b: BlockState| {
        *colors
            .entry(b)
            .or_insert_with(|| inland::map_color(&states, b))
    };
    let mut cells = [[-2048., 0., -2048., 0.]; 256];
    for (i, (bank, crown)) in ground.iter().zip(&crowns).enumerate() {
        let Some(b) = bank else { continue };
        let cell = &mut cells[i];
        cell[0] = b.height as f32;
        if b.block == source && b.height == y + 1 {
            cell[0] -= 1. / 9.;
            if let Some(bed) = beds.next().flatten() {
                let biome = *biomes.entry(b.biome.as_str()).or_insert_with(|| {
                    level
                        .biome_effects(host, &b.biome)
                        .map_or(0x3f76e4, |v| v.water)
                });
                cell[..2].copy_from_slice(&wet_material(
                    b.height - bed.height,
                    color(bed.block) as u32,
                    [b.sky_light, b.block_light],
                    biome,
                    soil.at(Some(&bed)),
                    b.biome.ends_with("swamp"),
                ));
            }
        } else {
            cell[1] = color(b.block);
        }
        if let Some(top) = crown
            && top.height > b.height
        {
            cell[2] = top.height as f32;
            cell[3] = color(top.block);
        }
    }
    Some(encode(&cells, y as f32 + 8. / 9.))
}

#[derive(Default)]
pub(super) struct Lake {
    y: Option<i32>,
    center: Option<Key>,
    cursor: Option<ChunkDeltaCursor>,
    loaded: HashSet<Key>,
    pending: VecDeque<Key>,
    tiles: HashMap<Key, Tile>,
    pub(super) submitted: bool,
}

impl Lake {
    pub(super) fn count(&self) -> usize {
        self.tiles.len()
    }

    pub(super) fn reset(&mut self) {
        if self.y.is_some() {
            *self = Self::default();
        }
    }

    pub(super) fn select(
        &mut self,
        water: &[Option<Water>],
        side: usize,
        shore: Option<crate::terrain::Area>,
        origin: Key,
    ) {
        // Require a sizeable area of still, deep water reaching the
        // edge of the detailed survey. A puddle never starts a survey.
        let mut levels = HashMap::<i32, (usize, usize, bool)>::new();
        for (i, w) in water.iter().enumerate() {
            let Some(w) = w else { continue };
            if w.falling || w.y.rem_euclid(1.) < 0.88 || w.motion.reach == Reach::Sea {
                continue;
            }
            let y = w.y.floor() as i32;
            let n = levels.entry(y).or_default();
            n.0 += 1;
            n.1 += usize::from(w.optics.depth > 2.);
            let (u, v) = (i % side, i / side);
            n.2 |= u == 0 || v == 0 || u + 1 == side || v + 1 == side;
        }
        let level = levels
            .into_iter()
            .filter(|&(y, (wet, deep, edge))| {
                edge && wet >= 64
                    && deep >= 20
                    && !shore.is_some_and(|a| {
                        // The managed shore has its own moving surface and
                        // independent handoff to open water.
                        let [x, z] = origin.map(|v| v + (side / 2) as i32);
                        (a.min[1]..=a.max[1]).contains(&y)
                            && (a.min[0] - 80..=a.max[0] + 80).contains(&x)
                            && (a.min[2] - 80..=a.max[2] + 80).contains(&z)
                    })
            })
            .max_by_key(|&(y, (wet, _, _))| (wet, y))
            .map(|(y, _)| y);
        if self.y != level {
            self.reset();
            self.y = level;
        }
    }

    fn change(&mut self, pos: Key, loaded: bool) -> bool {
        let resident = self.tiles.remove(&pos).is_some();
        if loaded {
            self.loaded.insert(pos);
        } else {
            self.loaded.remove(&pos);
        }
        resident && loaded
    }

    // Give two previously visible chunks their positions back immediately
    // (a wall across a chunk boundary is one edit). Always advance the
    // normal queue too, even if the same two chunks change every tick.
    fn work(&mut self, edits: [Option<Key>; 2]) -> [Option<Key>; 3] {
        let mut batch = [None; 3];
        let mut n = 0;
        for key in edits.into_iter().flatten() {
            if let Some(i) = self.pending.iter().position(|p| *p == key) {
                batch[n] = self.pending.remove(i);
                n += 1;
            }
        }
        for slot in &mut batch[n..(n + 1).max(2)] {
            *slot = self.pending.pop_front();
        }
        batch
    }

    fn schedule(&mut self, center: Key) {
        self.tiles.retain(|&p, _| nearby(p, center));
        self.pending
            .retain(|p| nearby(*p, center) && self.loaded.contains(p));
        let mut missing = Vec::new();
        for dz in -HALF..=HALF {
            for dx in -HALF..=HALF {
                let p = [center[0] + dx, center[1] + dz];
                if self.loaded.contains(&p)
                    && !self.tiles.contains_key(&p)
                    && !self.pending.contains(&p)
                {
                    missing.push(p);
                }
            }
        }
        let distance = |p: &Key| {
            let [x, z] = [p[0] - center[0], p[1] - center[1]];
            x * x + z * z
        };
        missing.sort_by_key(distance);
        self.pending.extend(missing);
        if self.center != Some(center) {
            self.pending.make_contiguous().sort_by_key(distance);
            self.center = Some(center);
        }
    }

    pub(super) fn tick(&mut self, host: &dyn ClientHost, level: LevelRef, center: Key) {
        let Some(y) = self.y else { return };
        let Some(delta) = host.level_chunk_deltas(level, self.cursor) else {
            self.reset();
            return;
        };
        self.cursor = Some(delta.cursor);
        let mut changed = delta.full || self.center != Some(center);
        if delta.full {
            self.loaded.clear();
            self.pending.clear();
            self.tiles.clear();
        }
        let mut edits = [None; 2];
        for c in delta.changes {
            let local = nearby(c.pos, center);
            if self.change(c.pos, c.loaded)
                && local
                && let Some(slot) = edits.iter_mut().find(|s| s.is_none())
            {
                *slot = Some(c.pos);
            }
            changed |= local;
        }
        if changed {
            self.schedule(center);
        }
        if self.pending.is_empty() {
            return;
        }
        let Some(source) = crate::terrain::source_water() else {
            return;
        };
        let soil = Sediment::lookup(host);
        for p in self.work(edits).into_iter().flatten() {
            if let Some(tile) = sample(host, level, p, y, source, &soil) {
                self.tiles.insert(p, tile);
            }
        }
    }

    pub(super) fn invalidate(&mut self) {
        for tile in self.tiles.values_mut() {
            tile.dirty = true;
        }
    }

    pub(super) fn prepare(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        handle: RenderPipelineRef,
        header: &mut Vec<u8>,
        origin: Key,
    ) -> Option<()> {
        let (Some(y), Some(center)) = (self.y, self.center) else {
            inland::write(header, [0.; 4]);
            return Some(());
        };
        let nw = center.map(|n| (n - HALF) * 16);
        inland::write(
            header,
            [
                (origin[0] - nw[0]) as f32,
                (origin[1] - nw[1]) as f32,
                y as f32 + 8. / 9.,
                (SIDE * 16) as f32,
            ],
        );
        let mut directory = [[0.; 4]; DIRECTORY - 1];
        for (&key, tile) in &mut self.tiles {
            let at = address(key);
            if tile.dirty {
                e.draw
                    .write_pipeline_buffer(handle, 0, (16 * at) as u32, &tile.data)
                    .ok()?;
                tile.dirty = false;
            }
            let [x, z] = [key[0] - center[0] + HALF, key[1] - center[1] + HALF];
            let i = (z * SIDE + x) as usize;
            directory[i / 4][i % 4] = at as f32;
        }
        // The last row has three unused components. Skip the edge
        // lookups altogether when all eighty-one chunks are available.
        directory[COUNT / 4][1] = u8::from(self.tiles.len() == COUNT) as f32;
        for row in directory {
            inland::write(header, row);
        }
        Some(())
    }

    pub(super) fn draw(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        handle: RenderPipelineRef,
        origin: Key,
        style: u8,
    ) {
        let (Some(y), Some(center)) = (self.y, self.center) else {
            return;
        };
        if e.view.camera[1] <= f64::from(y) + 8. / 9. || !self.tiles.values().any(|t| t.wet > 0) {
            return;
        }
        let [x, z] = center.map(|k| (k - HALF) * 16);
        let end = SIDE * 16;
        let h = f64::from(y) + 8. / 9. + 0.004;
        let corners = [[0, 0], [0, end], [end, end], [end, 0]];
        // A negative second coordinate selects the distant branch. Its
        // world phase agrees with the nearby surface at every transition.
        let quad = PipelineQuad::new(
            corners.map(|[i, j]| [f64::from(x + i), h, f64::from(z + j)]),
            corners.map(|[i, j]| {
                [
                    (x + i - origin[0] + origin[0].rem_euclid(256)) as f32,
                    (z + j - origin[1] + origin[1].rem_euclid(256)) as f32 - 1024.,
                ]
            }),
            match style {
                2 => 0xffff_0000,
                3 => 0xff00_ff00,
                _ => 0xff00_0000,
            },
        );
        self.submitted = e.draw.pipeline_quads(handle, &[quad]).is_ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_and_unloads_drop_old_reflections_before_the_next_upload() {
        let mut lake = Lake::default();
        let origin = [-3, 8];
        let other = [-2, 8];
        for pos in [origin, other, [-4, 9], [-10, 9]] {
            lake.change(pos, true);
        }
        lake.schedule(origin);
        assert_eq!(lake.pending.pop_front(), Some(origin));
        assert_eq!(lake.pending.pop_front(), Some(other));
        lake.tiles.insert(origin, Tile::default());
        lake.tiles.insert(other, Tile::default());
        lake.change(origin, true);
        lake.change(other, false);
        assert!(lake.tiles.is_empty());
        lake.schedule(origin);
        // An edit to a busy chunk must not starve the next bank.
        assert_eq!(lake.pending.pop_front(), Some([-4, 9]));
        assert_eq!(lake.pending.pop_front(), Some(origin));
        assert!(lake.pending.is_empty());
        lake.tiles.insert(origin, Tile::default());
        lake.schedule([-10, 9]);
        assert!(lake.tiles.is_empty());
        assert_eq!(lake.pending.pop_front(), Some([-10, 9]));
    }

    #[test]
    fn replace_both_halves_of_an_edited_bank_while_the_view_is_still_loading() {
        let mut lake = Lake::default();
        let left = [-1, 0];
        let right = [0, 0];
        for p in [left, right, [1, 0], [2, 0], [3, 0], [4, 0]] {
            lake.change(p, true);
        }
        lake.schedule(right);
        assert_eq!(lake.work([None; 2]), [Some(right), Some(left), None]);
        for p in [left, right] {
            lake.tiles.insert(p, Tile::default());
            assert!(lake.change(p, true));
        }
        lake.schedule(right);
        assert_eq!(
            lake.work([Some(left), Some(right)]),
            [Some(left), Some(right), Some([1, 0])]
        );
        assert_eq!(
            lake.work([Some([8, 1]), None]),
            [Some([2, 0]), Some([3, 0]), None]
        );
        assert_eq!(lake.work([None; 2]), [Some([4, 0]), None, None]);
        assert!(lake.pending.is_empty());
    }

    #[test]
    fn reflect_the_bed_not_the_water_map_color_even_in_a_deep_cell() {
        // Check the words read by the shader independently of the bit packer.
        let [rock, water] = wet_material(15, 0xff8000, [13, 9], 0x0080ff, Substrate::Mud, true);
        assert_eq!(rock as u32, 0x9d_fc00);
        assert_eq!((-water) as u32 - 1, 0x041f_cf);
        let [rock, water] = wet_material(72, 0xffffff, [15, 15], 0xffffff, Substrate::Loose, true);
        assert_eq!(rock as u32, 0xff_ffff);
        assert_eq!((-water) as u32 - 1, 0xffff_bf);
        let bare = wet_material(-2, 0, [0; 2], 0, Substrate::Other, false);
        assert_eq!(bare, [0., -1.]);
    }

    #[test]
    fn a_post_and_a_crown_survive_the_coarse_ray_step_at_their_true_height() {
        let [bed, wet] = wet_material(3, 0xffffff, [15, 15], 0x3f76e4, Substrate::Loose, false);
        let mut cells = [[bed, wet, -2048., 0.]; 256];
        cells[15] = [69., 0., -2048., 0.];
        // Only the post replaces water. Leave the water and depth
        // beneath the overhanging crown intact.
        cells[8 * 16 + 2][2..].copy_from_slice(&[79., 5.]);
        let tile = encode(&cells, 66.89);
        let bounds = |i: usize| -> [f32; 3] {
            std::array::from_fn(|k| {
                let off = (256 + i) * 16 + 4 * k;
                f32::from_le_bytes(tile.data[off..off + 4].try_into().unwrap())
            })
        };
        assert_eq!(tile.wet, 255);
        assert_eq!(tile.data.len(), 16 * STRIDE);
        // Group 2 is open until the post at the right edge of its
        // quarter. The other quarter contains only an overhanging leaf.
        assert_eq!(bounds(2), [66.89, 69., 79.]);
        assert_eq!(bounds(3), [69., 69., 79.]);
        assert_eq!(bounds(8), [79., 79., 79.]);
        assert_eq!(bounds(13), [66.89, 79., 79.]);
        assert_eq!(bounds(15), [66.89, 66.89, 79.]);
        for edge in [-1874999, -4, 0, 1874999] {
            let mut slots = HashSet::new();
            for dz in -HALF..=HALF {
                for dx in -HALF..=HALF {
                    let offset = address([edge + dx, -edge + dz]);
                    assert!(slots.insert(offset));
                    assert!(
                        offset >= inland::FIRST_TILE
                            && offset + STRIDE <= inland::FIRST_TILE + CAPACITY
                    );
                }
            }
        }
    }

    #[test]
    fn select_a_deep_level_only_while_it_continues_past_the_near_survey() {
        let wet = Water {
            motion: Default::default(),
            falling: false,
            y: -14. + 8. / 9.,
            light: 15,
            optics: super::super::Optics {
                depth: 4.,
                ..Default::default()
            },
        };
        let mut cells = vec![Some(wet); 17 * 17];
        let mut lake = Lake::default();
        lake.select(&cells, 17, None, [-33, 0]);
        assert_eq!(lake.y, Some(-14));
        lake.tiles.insert([0; 2], Tile::default());
        for i in 0..17 {
            for j in [i, 16 * 17 + i, i * 17, i * 17 + 16] {
                cells[j] = None;
            }
        }
        lake.select(&cells, 17, None, [-33, 0]);
        assert!(lake.y.is_none() && lake.tiles.is_empty());
        cells.fill(Some(Water {
            y: 65. + 1. / 9.,
            ..wet
        }));
        lake.select(&cells, 17, None, [-33, 0]);
        assert!(lake.y.is_none());
    }
}
