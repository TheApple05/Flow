//! Local banks, riverbeds and overhanging trees sampled from the loaded world.
//! Keep these presentation samples separate from server-owned water.
use super::{MAX_RADIUS, Water};
use mod_api::*;
use std::collections::HashMap;

const ID: &str = "flow:inland";
const WIDTH: usize = (2 * MAX_RADIUS + 1) as usize;
const HEADER: usize = 2;
const SIZE: u32 = (16 * (HEADER + 2 * WIDTH * WIDTH)) as u32;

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
    data: Vec<u8>,
    staging: Vec<u8>,
    foliage: Vec<(i32, i32)>,
    pub(super) sites: Vec<super::drift::Site>,
    dirty: bool,
    header: Vec<u8>,
}

fn color([r, g, b]: [u8; 3]) -> f32 {
    u32::from_be_bytes([0, r, g, b]) as f32
}
fn write(bytes: &mut Vec<u8>, value: [f32; 4]) {
    for v in value {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
}
fn bank(terrain: [f32; 4], leaves: Option<[f32; 2]>, water: Option<Water>) -> [[f32; 4]; 2] {
    let [height, rgb, sky, lamp] = terrain;
    let [crown, tint] = leaves.unwrap_or([-2048., 0.]);
    if let Some(w) = water {
        let bed = w.optics.bed.map_or(rgb, color);
        return [
            [w.y as f32 - w.optics.depth, bed, sky, lamp],
            [crown, tint, w.optics.depth.max(0.001), w.optics.turbidity],
        ];
    }
    [[height, rgb, sky, lamp], [crown, tint, 0., 0.]]
}

impl Field {
    pub(super) fn clear(&mut self) {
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
        let mut rgb = |b: BlockState| {
            *palette.entry(b).or_insert_with(|| {
                states
                    .map_color(b)
                    .and_then(|i| states.map_color_rgba((i << 2) | 2))
                    .filter(|v| v[3] > 0)
                    .map_or(color([97, 103, 95]), |[r, g, b, _]| color([r, g, b]))
            })
        };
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
        write(&mut self.header, sky);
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
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Optics;
    #[test]
    fn a_canopy_over_a_pool_leaves_the_original_bed_and_water_depth_intact() {
        let ground = [65., color([40, 90, 130]), 0.7, 0.04];
        let crown = [75., color([35, 90, 22])];
        let w = Water {
            motion: Default::default(),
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
        assert_eq!(SIZE as usize, 32 + WIDTH * WIDTH * 32);
    }
}
