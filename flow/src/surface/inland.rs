//! Local banks, riverbeds and overhanging trees sampled from the loaded world.
//! Keep these presentation samples separate from server-owned water.
use super::{MAX_RADIUS, Water, lake};
use mod_api::*;
use std::collections::HashMap;

const ID: &str = "flow:inland";
const WIDTH: usize = (2 * MAX_RADIUS + 1) as usize;
const HEADER: usize = 2 + lake::DIRECTORY;
const NEAR: usize = HEADER + 2 * WIDTH * WIDTH;
const FOAM: usize = (WIDTH * WIDTH).div_ceil(4);
pub(super) const FIRST_TILE: usize = NEAR + FOAM;
const SIZE: u32 = (16 * (FIRST_TILE + lake::CAPACITY)) as u32;

pub(super) fn register(e: &mut RegisterRenderPipelinesEvent<'_>) {
    let id = Identifier::parse(ID).unwrap();
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
        // Sample the opaque bed at this pixel. Leave depth untouched so
        // the original translucency and submerged entities remain visible.
        .reads_scene_depth()
        .reads_buffer("banks", SIZE)
        .optional(),
    );
}
pub(super) fn resolve(h: &dyn ClientHost) -> Option<RenderPipelineRef> {
    h.render_assets()
        .render_pipeline(&Identifier::parse(ID).unwrap())
        .ok()
}

#[derive(Default)]
pub(super) struct Field {
    pub(super) lake: lake::Lake,
    data: Vec<u8>,
    staging: Vec<u8>,
    foam: Vec<u8>,
    foam_dirty: bool,
    foliage: Vec<(i32, i32)>,
    pub(super) sites: Vec<super::drift::Site>,
    dirty: bool,
    header: Vec<u8>,
}

fn color([r, g, b]: [u8; 3]) -> f32 {
    u32::from_be_bytes([0, r, g, b]) as f32
}
pub(super) fn map_color(states: &BlockStates<'_>, b: BlockState) -> f32 {
    states
        .map_color(b)
        .and_then(|i| states.map_color_rgba((i << 2) | 2))
        .filter(|v| v[3] > 0)
        .map_or(color([97, 103, 95]), |[r, g, b, _]| color([r, g, b]))
}
pub(super) fn write(bytes: &mut Vec<u8>, value: [f32; 4]) {
    for v in value {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
}
// The outer swell ends on Horizon's resting sheet. Let the nearby
// reflection approach that same sheet from the other side. Walk through
// loaded water only. A rock, a cave pool or another elevation breaks the
// connection. One dry border also prevents wraparound at the survey edge.
pub(super) fn join(
    area: crate::terrain::Area,
    columns: &[(i32, i32)],
    side: usize,
    water: &mut [Option<Water>],
) {
    if side == 0 || side > WIDTH || !area.reach.iter().any(|&r| r > 0) {
        return;
    }
    let stride = side + 2;
    let index = |i: usize| stride + 1 + i + 2 * (i / side);
    let mut distance = [0u8; (WIDTH + 2) * (WIDTH + 2)];
    // 0 dry, 1 outside the transition, 7 in the surveyed sea.
    for (i, (&(x, z), w)) in columns.iter().zip(water.iter()).enumerate() {
        if w.is_some_and(|w| w.y.floor() as i32 == area.water_y) {
            distance[index(i)] = if area.excludes([x, area.water_y, z]) {
                7
            } else {
                1
            };
        }
    }
    for level in (3..=7).rev() {
        let mut changed = false;
        for r in 1..=side {
            for k in r * stride + 1..=r * stride + side {
                if distance[k] != level {
                    continue;
                }
                for j in [k - 1, k + 1, k - stride, k + stride] {
                    if distance[j] == 1 {
                        distance[j] = level - 1;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    // The fifth step covers a corner whose nearest wet neighbour
    // lies diagonally across it. Ignore a diagonal behind two dry faces.
    for (i, w) in water.iter_mut().enumerate() {
        let k = index(i);
        if (2..=6).contains(&distance[k])
            && let Some(w) = w
        {
            w.optics.seam = [
                (k - 1, k - stride),
                (k - 1, k + stride),
                (k + 1, k + stride),
                (k + 1, k - stride),
            ]
            .map(|(a, b)| {
                let sides = distance[a].max(distance[b]);
                let diagonal = if sides > 0 { distance[a + b - k] } else { 0 };
                distance[k].max(sides).max(diagonal).saturating_sub(3)
            });
        }
    }
}

// Three bits per corner in the integer part, with the original turbidity
// in the low interval. No additional samples or buffer space per column.
fn material(optics: super::Optics) -> f32 {
    let corners = optics
        .seam
        .into_iter()
        .rev()
        .fold(0u16, |bits, c| (bits << 3) | u16::from(c));
    f32::from(corners) * 2. + optics.turbidity
}

// Two signed six-bit components above the existing skylight fraction.
// Zero current keeps the original word. At maximum flow the remaining
// precision still resolves all sixteen light levels.
fn lit_current(sky: f32, current: [f32; 2]) -> f32 {
    let [x, z] = current.map(|v| ((v.clamp(-1., 1.) * 31.).round() as i32 & 63) as u16);
    sky + 2. * f32::from(x | (z << 6))
}

fn bank(terrain: [f32; 4], leaves: Option<[f32; 2]>, water: Option<Water>) -> [[f32; 4]; 2] {
    let [height, rgb, sky, lamp] = terrain;
    let [crown, tint] = leaves.unwrap_or([-2048., 0.]);
    if let Some(w) = water {
        let bed = w.optics.bed.map_or(rgb, color);
        let sky = lit_current(sky, w.motion.current);
        return [
            [w.y as f32 - w.optics.depth, bed, sky, lamp],
            [crown, tint, w.optics.depth.max(0.001), material(w.optics)],
        ];
    }
    [[height, rgb, sky, lamp], [crown, tint, 0., 0.]]
}

impl Field {
    pub(super) fn detailed(&self) -> bool {
        !self.data.is_empty()
    }
    pub(super) fn clear(&mut self) {
        self.lake.reset();
        self.foam.clear();
        self.data.clear();
        self.sites.clear();
        self.dirty = false;
    }
    pub(super) fn scan(
        &mut self,
        host: &dyn ClientHost,
        origin: [i32; 2],
        side: usize,
        columns: &[Option<SurfaceColumn>],
        water: &[Option<Water>],
    ) {
        if side > WIDTH
            || side == 0
            || columns.len() != side * side
            || water.len() != columns.len()
            || !water.iter().any(Option::is_some)
        {
            self.clear();
            return;
        }
        // Surface sampling ignores leaves so streams beneath trees remain
        // visible. The second, lower resolution pass only records the canopy.
        self.foliage.clear();
        for z in (0..side).step_by(2) {
            for x in (0..side).step_by(2) {
                self.foliage
                    .push((origin[0] + x as i32, origin[1] + z as i32));
            }
        }
        let canopy = host
            .client_surface_columns(&self.foliage, Heightmap::MotionBlocking)
            .unwrap_or_default();
        let states = host.block_states();
        let mut palette = HashMap::new();
        let mut rgb = |b: BlockState| *palette.entry(b).or_insert_with(|| map_color(&states, b));
        self.sites.clear();
        self.sites.reserve(columns.len());
        let mut foliage = HashMap::new();
        self.staging.clear();
        self.staging.reserve(columns.len() * 32);
        for (i, c) in columns.iter().enumerate() {
            let x = i % side;
            let z = i / side;
            let idx = (z / 2) * side.div_ceil(2) + x / 2;
            let reference = (z & !1) * side + (x & !1);
            let top = canopy.get(idx).and_then(Option::as_ref);
            let leaves = match (top, &columns[reference]) {
                (Some(t), Some(r)) if t.height > r.height => Some([t.height as f32, rgb(t.block)]),
                _ => None,
            };
            let site = match (water[i], c, top) {
                (Some(_), Some(surface), Some(cover)) => {
                    let leaf = if leaves.is_some() {
                        *foliage.entry(cover.block).or_insert_with(|| {
                            host.block_states()
                                .backend()
                                .block_metadata_name(cover.block.block())
                                .ok()
                                .map_or(0, super::drift::foliage)
                        })
                    } else {
                        0
                    };
                    let y = if leaves.is_some() {
                        cover.height as f32
                    } else {
                        -2048.
                    };
                    super::drift::Site::observe(leaf, &surface.biome, y)
                }
                _ => Default::default(),
            };
            self.sites.push(site);
            let terrain = c.as_ref().map_or([-2048., 0., 0., 0.], |v| {
                [
                    v.height as f32,
                    rgb(v.block),
                    f32::from(v.sky_light) / 15.,
                    f32::from(v.block_light) / 15.,
                ]
            });
            for plane in bank(terrain, leaves, water[i]) {
                write(&mut self.staging, plane);
            }
        }
        if self.data != self.staging {
            std::mem::swap(&mut self.data, &mut self.staging);
            self.dirty = true;
        }
    }
    // Keep the height in ninths so the shader can reject a neighbour
    // above a drop. The fractional part is the amount of entrained air.
    // Stop uploading this short tail altogether once the last wake fades.
    pub(super) fn aeration(&mut self, water: &[Option<Water>], waves: &[super::Wave]) {
        self.foam.clear();
        self.foam_dirty = false;
        if waves.len() != water.len()
            || waves.len() > WIDTH * WIDTH
            || !waves.iter().any(|v| v.foam >= 1. / 1024.)
        {
            return;
        }
        for (w, wave) in water.iter().zip(waves) {
            let packed = w.map_or(-65536., |w| {
                (w.y * 9.).round() as f32 + 0.5 * wave.foam.clamp(0., 1.)
            });
            self.foam.extend_from_slice(&packed.to_le_bytes());
        }
        self.foam.resize(self.foam.len().next_multiple_of(16), 0);
        self.foam_dirty = true;
    }

    pub(super) fn prepare(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        handle: RenderPipelineRef,
        origin: [i32; 2],
        side: usize,
        sky: [f32; 4],
    ) -> Option<RenderPipelineRef> {
        if self.data.is_empty() || self.data.len() != 32 * side * side {
            return None;
        }
        self.header.clear();
        let [x, y, z] = e.view.camera;
        write(
            &mut self.header,
            [
                (x - f64::from(origin[0])) as f32,
                y as f32,
                (z - f64::from(origin[1])) as f32,
                side as f32,
            ],
        );
        let mut sky = sky;
        if !self.foam.is_empty() {
            sky[2] += 8.;
            if self.foam_dirty {
                e.draw
                    .write_pipeline_buffer(handle, 0, (NEAR * 16) as u32, &self.foam)
                    .ok()?;
                self.foam_dirty = false;
            }
        }
        write(&mut self.header, sky);
        self.lake.prepare(e, handle, &mut self.header, origin)?;
        if self.dirty {
            e.draw
                .write_pipeline_buffer(handle, 0, (HEADER * 16) as u32, &self.data)
                .ok()?;
            self.dirty = false;
        }
        e.draw
            .write_pipeline_buffer(handle, 0, 0, &self.header)
            .ok()?;
        Some(handle)
    }
    pub(super) fn invalidate(&mut self) {
        self.lake.invalidate();
        self.foam_dirty = true;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Optics;
    #[test]
    fn edge_samples_preserve_the_direction_and_silt_in_the_existing_bank_word() {
        for seam in [[4, 4, 3, 3], [4, 3, 2, 3], [0; 4], [4; 4]] {
            for turbidity in [0., 0.13, 0.782, 1.] {
                let v = material(Optics {
                    seam,
                    turbidity,
                    ..Optics::default()
                });
                let tag = (v * 0.5) as u32;
                assert_eq!([0, 3, 6, 9].map(|n| ((tag >> n) & 7u32) as u8), seam);
                assert!((v - 2. * tag as f32 - turbidity).abs() < 0.0003);
            }
        }
    }

    #[test]
    fn a_wake_keeps_its_height_across_zero_and_stops_uploading_when_it_settles() {
        let wet = |y| {
            Some(Water {
                motion: Default::default(),
                falling: false,
                y,
                light: 12,
                optics: Optics::default(),
            })
        };
        let water = [wet(-1. / 9.), None, wet(140. + 5. / 9.)];
        let mut field = Field::default();
        let mut waves = [super::super::Wave::default(); 3];
        waves[0].foam = 0.75;
        waves[1].foam = 1.;
        field.aeration(&water, &waves);
        assert!(field.foam_dirty);
        assert_eq!(field.foam.len(), 16);
        let get = |i: usize| f32::from_le_bytes(field.foam[i..i + 4].try_into().unwrap());
        let low = get(0);
        assert_eq!(low.floor(), -1.);
        assert_eq!((low - low.floor()) * 2., 0.75);
        assert!(get(4) < -60000.);
        assert_eq!(get(8), 1265.);
        waves.fill(super::super::Wave::default());
        field.aeration(&water, &waves);
        assert!(field.foam.is_empty() && !field.foam_dirty);
    }

    #[test]
    fn current_can_cross_zero_without_changing_the_bed_light() {
        for level in 0..=15 {
            let sky = level as f32 / 15.;
            for [x, z] in [[0, 0], [-31, 31], [31, -31], [-1, -1], [0, 1]] {
                let value = lit_current(sky, [x as f32 / 31., z as f32 / 31.]);
                let word = (value * 0.5).floor() as i32;
                let signed = |v: i32| ((v + 32) & 63) - 32;
                assert_eq!([signed(word), signed(word >> 6)], [x, z]);
                assert_eq!(((value % 2.) * 15.).round() as i32, level);
            }
        }
    }

    #[test]
    fn a_canopy_over_a_pool_leaves_the_original_bed_and_water_depth_intact() {
        let ground = [65., color([40, 90, 130]), 0.7, 0.04];
        let crown = [75., color([35, 90, 22])];
        let w = Water {
            motion: Default::default(),
            falling: false,
            y: 64.875,
            light: 10,
            optics: Optics {
                bed: Some([180, 125, 53]),
                depth: 2.875,
                turbidity: 0.25,
                ..Optics::default()
            },
        };
        let [rock, tree] = bank(ground, Some(crown), Some(w));
        assert_eq!(rock, [62., color([180, 125, 53]), 0.7, 0.04]);
        assert_eq!(tree, [75., crown[1], 2.875, 0.25]);
        assert_eq!(bank(ground, None, None)[0], ground);
        assert_eq!(bank(ground, None, None)[1][2], 0.);
        assert_eq!(HEADER, 24); // The start of the detailed bank data in inland.wgsl.
        assert_eq!(SIZE as usize, 16 * (2202 + FOAM + lake::CAPACITY));
    }
}
