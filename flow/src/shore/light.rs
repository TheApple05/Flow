//! Local height and radiance field for the water shader. Read only retained
//! columns, eight rows per tick. The low tiers skip this pass entirely.
use super::codec::{Picture, Sample};
use crate::surf::{N, W};
use mod_api::*;
use std::collections::HashMap;

const ID: &str = "flow:lagoon";
const SIDE: usize = 64;
const ROWS: usize = 8;
const BODIES: usize = 8;
const TIMBER: u32 = 0x976031;
const HEADER: usize = 5 + super::keel::STROKES + BODIES * 2;
const MATERIALS: usize = HEADER + SIDE * SIDE;
const ROW_BYTES: usize = 16 * SIDE;
const SLOPES: usize = MATERIALS + N + super::codec::SWATCHES;
const CONTACTS: usize = SLOPES + N;
const BREEZE: usize = CONTACTS + super::fringe::COUNT;
const EMISSION: usize = BREEZE + 1 + super::codec::SWATCHES / 4;
const SWELL: usize = EMISSION + N / 4;
const BYTES: u32 = (SWELL * 16 + super::view::SWELL_BYTES) as u32;
type Vec4 = [f32; 4];
fn encode(out: &mut Vec<u8>, v: Vec4) {
    for value in v {
        out.extend(value.to_le_bytes());
    }
}
// A roof and the submerged block may have different colors. Keep the
// existing 16-byte row. A negative fourth component encodes the integral
// floor level plus the two four-bit light readings. Every integer fits
// exactly in f32. Ordinary columns use the original fast path.
fn under_cover(
    cell: Sample,
    top: i32,
    crown: u32,
    sky: u8,
    lamp: u8,
    mut at: impl FnMut(i32) -> Option<u32>,
) -> Option<Vec4> {
    if cell.depth <= 0. || (top as f32) < cell.height + 0.75 {
        return None;
    }
    let floor = (cell.height - cell.depth).round() as i32;
    // Strong displacement can move the optical surface above the mass
    // sample. Try the adjacent lower block if the first is still liquid.
    for y in [floor, floor - 1] {
        if !(crate::surf::MIN_BED..=crate::surf::MAX_BED).contains(&y) {
            continue;
        }
        if let Some(tint) = at(y - 1) {
            let word = ((y + 32) << 8) | (i32::from(sky.min(15)) << 4) | i32::from(lamp.min(15));
            return Some([top as f32, crown as f32, tint as f32, -(word as f32) - 1.]);
        }
    }
    None
}

// Return the gradient of the measured water level, ignoring neighbours
// above a ledge or across an intervening wall. Never differentiate the
// column depth itself. Flat water over a stair must still reflect a flat sky.
fn gradient(cells: &[Sample], i: usize) -> [f32; 2] {
    let c = &cells[i];
    if c.depth <= 0. {
        return [0.; 2];
    }
    let slope = |stride, left, right| {
        let neighbour = |k: usize| {
            let a = &cells[k];
            (a.depth > 0. && c.touches(a)).then_some(a.height)
        };
        let lo = if left { neighbour(i - stride) } else { None };
        let hi = if right { neighbour(i + stride) } else { None };
        match (lo, hi) {
            (Some(a), Some(b)) => (b - a) * 0.5,
            (Some(a), None) => c.height - a,
            (None, Some(b)) => b - c.height,
            _ => 0.,
        }
    };
    [
        slope(1, !i.is_multiple_of(W), i % W + 1 < W),
        slope(W, i >= W, i + W < N),
    ]
}

fn slopes(out: &mut Vec<u8>, now: &[Sample], previous: Option<&[Sample]>) {
    for i in 0..N {
        let v = gradient(now, i);
        let u = previous
            .filter(|p| p[i].depth > 0. && now[i].depth > 0.)
            .map_or(v, |p| gradient(p, i));
        encode(out, [u[0], u[1], v[0], v[1]]);
    }
}

pub fn pipelines(e: &mut RegisterRenderPipelinesEvent<'_>) {
    let id = Identifier::parse(ID).unwrap();
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
        .reads_scene_depth()
        .reads_buffer("cove", BYTES)
        .writes_depth()
        .optional(),
    );
}

// Horizon stores its fog colour in display space. The water shader
// returns linear radiance and Horizon encodes it on the way out. Blend
// in linear light, then convert once at the fog boundary. Retain the
// engine's adaptation and blackout for a blind or darkened view.
pub(super) fn water_color(base: [f32; 3], body: [f32; 3]) -> [f32; 3] {
    let light = (base.into_iter().fold(0f32, f32::max) * 4.).clamp(0., 1.);
    std::array::from_fn(|i| {
        let background = base[i].max(0.).powf(2.2);
        (0.23 * background + 0.77 * body[i] * light)
            .max(0.)
            .powf(1. / 2.2)
    })
}

#[derive(Default)]
pub struct Field {
    medium: Option<([f64; 3], Vec4)>,
    pipeline: Option<RenderPipelineRef>,
    origin: Option<[i32; 3]>,
    row: usize,
    filled: bool,
    dirty: u8,
    stamp: Option<(u64, crate::surface::WaterEffects, bool, [u8; W])>,
    plankton: super::glow::Plankton,
    pub(super) luminous: usize,
    pub(super) fringe: super::fringe::Fringe,
    land: Vec<u8>,
    dye: Vec<u8>,
    swell: Vec<u8>,
    swell_stamp: Option<(u64, u32, u8, [u8; W])>,
    actors: Vec<[Vec4; 2]>,
    positions: Vec<(i32, i32)>,
    last: Option<i64>,
    biome: [f32; 3],
    pub(super) weather: f32,
    pub(super) sites: Vec<crate::surface::drift::Site>,
}
impl Field {
    pub fn resolve(&mut self, h: &dyn ClientHost) {
        self.pipeline = h
            .render_assets()
            .render_pipeline(&Identifier::parse(ID).unwrap())
            .ok();
        self.clear();
    }
    // Water colour is linear, FogData is display encoded. Only the
    // view whose fog was resolved may use it to shade the water ceiling.
    pub(super) fn immersed(&mut self, eye: [f64; 3], fog: [f32; 4], end: f32) {
        let [r, g, b, _] = fog;
        self.medium = Some((
            eye,
            [r.powf(2.2), g.powf(2.2), b.powf(2.2), end.max(1.).recip()],
        ));
    }
    fn medium_at(&mut self, eye: [f64; 3]) -> Vec4 {
        self.medium
            .take()
            .filter(|(origin, _)| *origin == eye)
            .map_or([0.; 4], |(_, v)| v)
    }
    pub fn clear(&mut self) {
        self.medium = None;
        self.origin = None;
        self.last = None;
        self.filled = false;
        self.row = 0;
        self.stamp = None;
        self.swell_stamp = None;
        self.fringe.samples.clear();
        self.plankton = Default::default();
        self.luminous = 0;
        self.sites.clear();
        self.actors.clear();
        self.dirty = 0;
    }
    fn actors(&mut self, h: &dyn ClientHost, level: LevelRef, origin: [i32; 3]) {
        self.actors.clear();
        let [x, y, z] = origin.map(f64::from);
        let Some(near) =
            level.entities_in(h, [x - 4., y - 2., z - 4.], [x + 36., y + 13., z + 44.])
        else {
            return;
        };
        for e in near.into_iter().take(32) {
            if e.spectator(h) == Some(true)
                || e.is_invisible(h) != Some(false)
                || e.is_passenger(h) == Some(true)
            {
                continue;
            }
            let (Some([a, b]), Some(k)) = (e.bounding_box(h), e.kind(h)) else {
                continue;
            };
            let id = k.id(h);
            let hull = id.ends_with("_boat") || id.ends_with("_raft");
            if !hull && h.living(e).is_none() {
                continue;
            }
            let tint = if hull {
                TIMBER
            } else if id == "minecraft:player" {
                0x32647d
            } else {
                0x726452
            };
            let center = std::array::from_fn::<_, 3, _>(|j| {
                ((a[j] + b[j]) * 0.5 - f64::from(origin[j])) as f32
            });
            let size = std::array::from_fn::<_, 3, _>(|j| ((b[j] - a[j]) * 0.5) as f32);
            if center.iter().all(|v| v.is_finite()) && size.iter().all(|v| (0.02..=12.).contains(v))
            {
                self.actors.push([
                    [center[0], center[1], center[2], tint as f32],
                    [size[0], size[1], size[2], 0.],
                ]);
                if self.actors.len() >= BODIES {
                    break;
                }
            }
        }
    }
    pub fn update(&mut self, h: &dyn ClientHost, scene: &Picture, q: u8) {
        if matches!(q, 1 | 4) || self.pipeline.is_none() {
            return;
        }
        let Some(player) = h.local_player().map(|p| p.entity()) else {
            return;
        };
        let (Some(level), Some(eye)) = (player.level(h), player.position(h)) else {
            return;
        };
        let [a, y, c] = scene.origin;
        if (eye[0] - f64::from(a + 16)).abs() > 130. || (eye[2] - f64::from(c + 20)).abs() > 130. {
            return;
        }
        if self.origin != Some(scene.origin) {
            self.clear();
            self.origin = Some(scene.origin);
            self.land.resize(SIDE * ROW_BYTES, 0);
            self.sites.resize(N, Default::default());
            self.biome = [0.12, 0.44, 0.69];
        }
        let Some(t) = level.game_time(h) else { return };
        if self.last == Some(t) {
            return;
        }
        self.last = Some(t);
        if t.rem_euclid(4) == 0 || self.fringe.samples.is_empty() {
            self.fringe.observe(h, level, scene);
            self.stamp = None;
            self.actors(h, level, scene.origin);
            let (rain, thunder) = level.weather(h).unwrap_or_default();
            self.weather = (rain + thunder).min(1.);
        }
        if self.filled && t.rem_euclid(if q == 5 { 2 } else { 4 }) != 0 {
            return;
        }
        self.positions.clear();
        for row in self.row..self.row + ROWS {
            for col in 0..SIDE {
                self.positions
                    .push((a + col as i32 - 16, c + row as i32 - 12));
            }
        }
        let Ok(columns) = h.client_surface_columns(&self.positions, Heightmap::OceanFloor) else {
            return;
        };
        if columns.len() != self.positions.len() {
            return;
        }
        if (self.row..self.row + ROWS).contains(&32)
            && let Some(column) = &columns[(32 - self.row) * SIDE + 32]
            && let Some(effects) = level.biome_effects(h, &column.biome)
        {
            let b = effects.water;
            self.biome = [(b >> 16) & 255, (b >> 8) & 255, b & 255].map(|v| v as f32 / 255.);
        }
        let states = h.block_states();
        let mut palette = HashMap::new();
        let mut floors = HashMap::new();
        let mut changed = false;
        for (k, column) in columns.into_iter().enumerate() {
            let (u, v) = self.positions[k];
            let at = crate::surf::cell_at((u - a) as f32, (v - c) as f32);
            let value = if let Some(p) = column {
                let (rgb, leaf) = *palette.entry(p.block).or_insert_with(|| {
                    let [r, g, b, _] = states
                        .map_color(p.block)
                        .and_then(|i| states.map_color_rgba((i << 2) | 2))
                        .unwrap_or([116, 117, 117, 255]);
                    let tint = (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
                    let leaf = h
                        .block_states()
                        .backend()
                        .block_metadata_name(p.block.block())
                        .ok()
                        .map_or(0, crate::surface::drift::foliage);
                    (tint, leaf)
                });
                let top = p.height - y;
                let covered = at.and_then(|i| {
                    self.sites[i] =
                        crate::surface::drift::Site::observe(leaf, &p.biome, top as f32);
                    under_cover(scene.cells[i], top, rgb, p.sky_light, p.block_light, |dy| {
                        let b = level.block_state(h, [u, y + dy, v])?;
                        *floors.entry(b).or_insert_with(|| {
                            if states.is_solid_render(b) != Some(true) {
                                return None;
                            }
                            let [r, g, b, _] = states
                                .map_color(b)
                                .and_then(|i| states.map_color_rgba((i << 2) | 2))?;
                            Some(u32::from_be_bytes([0, r, g, b]))
                        })
                    })
                });
                covered.unwrap_or([
                    top as f32,
                    rgb as f32,
                    f32::from(p.sky_light) / 15.,
                    f32::from(p.block_light) / 15.,
                ])
            } else {
                if let Some(i) = at {
                    self.sites[i] = Default::default();
                }
                [-512., 0., 0., 0.]
            };
            let start = (self.row * SIDE + k) * 16;
            for (out, v) in self.land[start..start + 16].chunks_exact_mut(4).zip(value) {
                let bytes = v.to_le_bytes();
                if *out != bytes {
                    out.copy_from_slice(&bytes);
                    changed = true;
                }
            }
        }
        if changed || !self.filled {
            self.dirty |= 1 << (self.row / ROWS);
        }
        self.row += ROWS;
        if self.row == SIDE {
            self.row = 0;
            self.filled = true;
        }
    }

    // Use the same sun path and cached cliff heights as the reflection
    // pass. Without sufficient samples, omit direct spray lighting.
    pub fn sunlit(&self, p: [f32; 3], sun: f32) -> bool {
        if !self.filled {
            return false;
        }
        let (dy, dx) = (sun * std::f32::consts::TAU).sin_cos();
        if dy < 0.065 {
            return false;
        }
        for k in 1..=32 {
            let distance = k as f32;
            let x = (p[0] + 16. + dx * distance).floor() as i32;
            let z = (p[2] + 12. - 0.105 * distance).floor() as i32;
            if !(0..SIDE as i32).contains(&x) || !(0..SIDE as i32).contains(&z) {
                return true;
            }
            let i = (z as usize * SIDE + x as usize) * 16;
            let h = f32::from_le_bytes(self.land[i..i + 4].try_into().unwrap());
            if h <= -511. || h > p[1] + dy * distance {
                return false;
            }
        }
        true
    }

    pub fn prepare(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        frame: &Picture,
        previous: Option<&Picture>,
        alpha: f32,
        optics: Option<&crate::api::Optics>,
        quality: u8,
        sun: f32,
        reach: [u8; W],
        contacts: &super::keel::Contacts,
        slopes_at_sea: impl FnOnce(&mut Vec<u8>),
    ) -> Option<RenderPipelineRef> {
        if !self.filled || matches!(quality, 1 | 4) || self.origin != Some(frame.origin) {
            return None;
        }
        let pipeline = self.pipeline?;
        let [x, y, z] =
            std::array::from_fn(|k| (e.view.camera[k] - f64::from(frame.origin[k])) as f32);
        let mut header = Vec::with_capacity(HEADER * 16);
        encode(
            &mut header,
            // 0..1 for balanced and 2..3 for high reflection sample counts.
            [
                x,
                y,
                z,
                alpha + if matches!(quality, 3 | 5) { 2. } else { 0. },
            ],
        );
        let [r, g, b] = self.biome;
        // Drawn keels update with the model, even between terrain surveys.
        // Use the fraction for the number of leading oriented sections.
        // A full eight fits in four bits. The integer total is unchanged.
        let medium = self.medium_at(e.view.camera);
        let boats = contacts.sections().take(BODIES);
        let count = boats.len();
        let actors = self
            .actors
            .iter()
            .copied()
            .filter(|pair| count == 0 || pair[0][3] != TIMBER as f32);
        let packed_count = header.len() + 12;
        encode(&mut header, [r, g, b, 0.]);
        let [r, g, b] = optics.map_or([1.; 3], |v| v.tint.map(|k| k.clamp(0., 2.)));
        let strokes = contacts.strokes(frame.origin);
        encode(&mut header, [r, g, b, strokes.len() as f32]);
        encode(
            &mut header,
            frame.mouth.map_or([0.; 4], |[x, y, z]| [x, y, z, 1.]),
        );
        encode(&mut header, medium);
        for dip in strokes {
            encode(&mut header, dip);
        }
        header.resize((5 + super::keel::STROKES) * 16, 0);
        let mut total = 0;
        for pair in boats.chain(actors).take(BODIES) {
            for p in pair {
                encode(&mut header, p);
            }
            total += 1;
        }
        let bodies = total as f32 + count as f32 / 16.;
        header[packed_count..packed_count + 4].copy_from_slice(&bodies.to_le_bytes());
        e.draw.write_pipeline_buffer(pipeline, 0, 0, &header).ok()?;
        let rows = ROWS * ROW_BYTES;
        for n in 0..SIDE / ROWS {
            let bit = 1u8 << n;
            if self.dirty & bit == 0 {
                continue;
            }
            let start = rows * n;
            e.draw
                .write_pipeline_buffer(
                    pipeline,
                    0,
                    (HEADER * 16 + start) as u32,
                    &self.land[start..start + rows],
                )
                .ok()?;
            self.dirty &= !bit;
        }
        let filters = crate::surface::water_effects()?;
        let dark = (sun * std::f32::consts::TAU).sin() < 0.09;
        if self.stamp != Some((frame.step, filters, dark, reach)) {
            self.dye.clear();
            for c in &frame.cells {
                encode(
                    &mut self.dye,
                    [
                        c.fresh,
                        if filters.sediment { c.mud } else { 0. },
                        c.velocity[0],
                        c.velocity[1],
                    ],
                );
            }
            for &[green, amber, stain, mineral] in &frame.color {
                encode(
                    &mut self.dye,
                    [
                        if filters.algae { green } else { 0. },
                        if filters.sediment { amber } else { 0. },
                        if filters.sediment { stain } else { 0. },
                        mineral,
                    ],
                );
            }
            slopes(
                &mut self.dye,
                &frame.cells,
                previous.map(|p| p.cells.as_slice()),
            );
            for (k, &sample) in self.fringe.samples.iter().enumerate() {
                let mut contact = sample;
                // Values above build height label the open sea extension.
                if k < W && reach[k] > 0 {
                    contact[0] = 512. + f32::from(reach[k]);
                }
                encode(&mut self.dye, contact);
            }
            // One incident vector and an 8 by 10 grid of exposure. The
            // third component distinguishes local wind from an older frame.
            if let Some(wind) = &frame.airflow {
                encode(&mut self.dye, [wind.base[0], wind.base[1], 1., 0.]);
                for &v in &wind.exposure {
                    self.dye
                        .extend_from_slice(&(f32::from(v) / 255.).to_le_bytes());
                }
            } else {
                self.dye.resize((EMISSION - MATERIALS) * 16, 0);
            }
            let glow = self
                .plankton
                .observe(frame, previous, dark && filters.algae);
            self.luminous = 0;
            if !glow.is_empty() {
                for cell in glow {
                    self.luminous += usize::from(*cell > 0.025);
                    self.dye.extend_from_slice(&cell.to_le_bytes());
                }
            } else if dark {
                self.dye.resize((SWELL - MATERIALS) * 16, 0);
            }
            e.draw
                .write_pipeline_buffer(pipeline, 0, (MATERIALS * 16) as u32, &self.dye)
                .ok()?;
            self.stamp = Some((frame.step, filters, dark, reach));
        }
        // Offshore heights blend between packets. The slope belongs to
        // this interpolated frame, unlike the two stored inland endpoints.
        let key = (frame.step, alpha.to_bits(), quality, reach);
        if self.swell_stamp != Some(key) {
            self.swell.clear();
            slopes_at_sea(&mut self.swell);
            if !self.swell.is_empty() {
                e.draw
                    .write_pipeline_buffer(pipeline, 0, (SWELL * 16) as u32, &self.swell)
                    .ok()?;
                self.swell_stamp = Some(key);
            }
        }
        Some(pipeline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_cliff_shadows_spray_at_dawn_but_not_at_noon() {
        let mut field = Field::default();
        let p = [16., 1., 10.];
        assert!(!field.sunlit(p, 0.08));
        field.filled = true;
        field.land = vec![0; SIDE * ROW_BYTES];
        for z in 0..SIDE {
            let i = (z * SIDE + 36) * 16;
            field.land[i..i + 4].copy_from_slice(&13f32.to_le_bytes());
        }
        assert!(!field.sunlit(p, 0.055));
        assert!(field.sunlit(p, 0.25));
        assert!(!field.sunlit(p, 0.75));
    }
    #[test]
    fn slope_follows_the_surface_over_a_stepped_bed_and_stops_at_a_bank() {
        let mut cells = vec![Sample::default(); N];
        for (i, c) in cells.iter_mut().enumerate() {
            c.depth = if i % 2 == 0 { 1. } else { 3. };
        }
        assert_eq!(gradient(&cells, W + 1), [0., 0.]);
        for (i, c) in cells.iter_mut().enumerate() {
            c.height = (i % W) as f32 * 0.125 - (i / W) as f32 * 0.0625;
        }
        for i in [0, W - 1, W + 1, N - W, N - 1] {
            assert_eq!(gradient(&cells, i), [0.125, -0.0625]);
        }
        let prev = cells.clone();
        cells[W + 2].height += 15.;
        cells[1].depth = 0.;
        assert_eq!(gradient(&cells, W + 1), [0.125, -0.0625]);
        assert_eq!(gradient(&cells, W + 2), [0., 0.]);
        assert_eq!(gradient(&cells, 1), [0., 0.]);
        cells[W].depth = 0.;
        let mut buffer = Vec::new();
        slopes(&mut buffer, &cells, Some(&prev));
        assert_eq!(buffer.len(), N * 16);
        let start = 16 * (W + 1);
        let v = |k: usize| {
            let at = start + 4 * k;
            f32::from_le_bytes(buffer[at..at + 4].try_into().unwrap())
        };
        assert_eq!([v(0), v(1), v(2), v(3)], [0.125, -0.0625, 0., -0.0625]);
    }

    #[test]
    fn an_overhang_has_a_reflected_crown_and_a_distinct_submerged_floor() {
        let c = Sample {
            height: 0.125,
            depth: 3.125,
            ..Default::default()
        };
        for (lamp, sky) in [(0, 0), (5, 14), (15, 15)] {
            let obs =
                under_cover(c, 4, 0xef8cbe, sky, lamp, |y| (y == -4).then_some(0xd5c996)).unwrap();
            assert_eq!(&obs[..3], &[4., 0xef8cbe as f32, 0xd5c996 as f32]);
            let packed = (-obs[3] - 1.) as i32;
            assert_eq!((packed >> 8) - 32, -3);
            assert_eq!(
                ((packed >> 4) & 15, packed & 15),
                (i32::from(sky), i32::from(lamp))
            );
        }
        let displaced = Sample { height: 0.83, ..c };
        assert!(under_cover(displaced, 4, 0, 0, 0, |y| (y == -4).then_some(0)).is_some());
        assert!(under_cover(c, 4, 0, 0, 0, |_| None).is_none());
        assert!(under_cover(c, 0, 0, 0, 0, |_| panic!("queried open water")).is_none());
        assert!(
            under_cover(Sample::default(), 9, 0, 0, 0, |_| panic!(
                "queried dry ground"
            ))
            .is_none()
        );
    }

    #[test]
    fn a_dive_and_a_turn_above_water_do_not_share_the_same_fog() {
        let mut field = Field::default();
        let eye = [1., 62.5, 17.];
        let clear = [0.014, 0.125, 0.205];
        let [r, g, b] = water_color(clear.map(|v: f32| v.powf(1. / 2.2)), clear);
        field.immersed(eye, [r, g, b, 1.], 32.);
        let result = field.medium_at(eye);
        for (a, b) in result.into_iter().zip(clear) {
            assert!((a - b).abs() < 1e-6);
        }
        assert_eq!(result[3], 1. / 32.);
        assert_eq!(field.medium_at(eye), [0.; 4]);
        field.immersed(eye, [r, g, b, 1.], 32.);
        assert_eq!(field.medium_at([1., 64., 17.]), [0.; 4]);
        assert_eq!(water_color([0.; 3], clear), [0.; 3]);
    }

    #[test]
    fn rows_and_tracer_planes_have_separate_aligned_writes() {
        assert_eq!(HEADER, 25);
        assert_eq!(MATERIALS, 4121);
        assert_eq!(MATERIALS + crate::surf::N, 5401);
        assert_eq!(SLOPES, 5481);
        assert_eq!(CONTACTS, 6761);
        assert_eq!(BREEZE, 6905);
        assert_eq!(EMISSION, 6926);
        assert_eq!(SWELL, 7246);
        assert_eq!(BYTES, 124128);
        assert_eq!(SIDE / ROWS, u8::BITS as usize);
        assert_eq!(ROW_BYTES * SIDE + HEADER * 16, MATERIALS * 16);
        let mut row = Vec::new();
        encode(&mut row, [0.5, 0.25, 1., -67.]);
        assert_eq!(f32::from_le_bytes(row[12..].try_into().unwrap()), -67.);
    }
}
