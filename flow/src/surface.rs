//! Visuals read only the local client's loaded chunks. Works without a Flow server.
use mod_api::*;
use std::sync::{LazyLock, Mutex};

const RADIUS: i32 = 8;
const SIDE: usize = (2 * RADIUS + 1) as usize;
const ID: &str = "flow:surface";

#[derive(Clone, Copy)]
struct Water {
    y: f64,
    light: u8,
}

struct Patch {
    corners: [[f64; 3]; 4],
    // Source columns sharing a corner use the same height and phase.
    movable: [bool; 4],
    uv: [[f32; 2]; 4],
    tint: u32,
}

#[derive(Clone, Copy)]
struct Ripple {
    center: [f64; 3],
    born: i64,
    strength: f64,
}

#[derive(Default)]
struct Scene {
    level: Option<LevelRef>,
    origin: [i32; 2],
    previous: Option<[f64; 3]>,
    clock: i64,
    style: u8,
    storm: f32,
    columns: Vec<(i32, i32)>,
    water: Vec<Option<Water>>,
    patches: Vec<Patch>,
    foam: Vec<[f64; 3]>,
    ripples: Vec<Ripple>,
    highlights: Vec<PipelineQuad>,
    crests: Vec<WorldQuad>,
}

#[derive(Default)]
struct Client {
    splash: Option<ParticleKey>,
    pipeline: Option<RenderPipelineRef>,
    scene: Scene,
}

static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(|| Mutex::new(Client::default()));

pub fn register(r: &mut dyn Registrar) {
    let splash = r.particle_key("minecraft:splash");
    if let Ok(mut client) = CLIENT.lock() {
        *client = Client {
            splash: Some(splash),
            ..Client::default()
        };
    }
}

pub fn pipelines(e: &mut RegisterRenderPipelinesEvent<'_>) {
    let id = Identifier::parse(ID).expect("valid Flow pipeline id");
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
        .optional(),
    );
}

pub fn resolve(host: &dyn ClientHost) {
    let id = Identifier::parse(ID).expect("valid Flow pipeline id");
    let pipeline = host.render_assets().render_pipeline(&id).ok();
    if let Ok(mut client) = CLIENT.lock() {
        client.pipeline = pipeline;
    }
}

impl Scene {
    fn sample(&self, x: i32, z: i32) -> Option<Water> {
        let dx = (x - self.origin[0]) as usize;
        let dz = (z - self.origin[1]) as usize;
        if dx >= SIDE || dz >= SIDE {
            return None;
        }
        self.water.get(dz * SIDE + dx).copied().flatten()
    }

    // Extract once per few client ticks. Frame submission only reads this cache.
    fn scan(&mut self, host: &dyn ClientHost, level: LevelRef, origin: [i32; 2]) {
        self.origin = origin;
        self.columns.clear();
        self.water.clear();
        self.patches.clear();
        self.foam.clear();
        let Some(water) = host.block_key("minecraft:water") else {
            return;
        };
        for z in origin[1]..=origin[1] + 2 * RADIUS {
            for x in origin[0]..=origin[0] + 2 * RADIUS {
                self.columns.push((x, z));
            }
        }
        let Ok(columns) = host.client_surface_columns(&self.columns, Heightmap::MotionBlocking)
        else {
            return;
        };
        let states = host.block_states();
        for column in columns {
            self.water
                .push(column.filter(|c| c.block.block() == water).and_then(|c| {
                    let n = c
                        .block
                        .property(&states, "level")
                        .ok()??
                        .parse::<u8>()
                        .ok()?;
                    // Falling water has a full-height column. Normal water has eight levels.
                    let height = if n >= 8 { 8 } else { 8 - n };
                    Some(Water {
                        y: f64::from(c.height - 1) + f64::from(height) / 9.0,
                        light: c.sky_light.max(c.block_light),
                    })
                }));
        }
        self.cache_patches();
        // A higher neighbouring surface is a waterfall only when the water
        // actually reaches this elevation. Reject pools separated by a wall.
        for &(x, z) in &self.columns {
            let Some(cell) = self.sample(x, z) else {
                continue;
            };
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if self
                    .sample(x + dx, z + dz)
                    .is_some_and(|p| p.y > cell.y + 1.1)
                    && level.block(host, [x + dx, cell.y.floor() as i32 + 1, z + dz]) == Some(water)
                {
                    self.foam.push([
                        f64::from(x) + 0.5 + 0.33 * f64::from(dx),
                        cell.y,
                        f64::from(z) + 0.5 + 0.33 * f64::from(dz),
                    ]);
                    break;
                }
            }
            if self.foam.len() == 12 {
                break;
            }
        }
    }

    fn pulse(&mut self, center: [f64; 3], strength: f64) {
        if self.ripples.len() < 32 {
            self.ripples.push(Ripple {
                center,
                born: self.clock,
                strength,
            });
        }
    }

    fn movement(&mut self, pos: [f64; 3], riding: bool) -> usize {
        let Some([px, py, pz]) = self.previous.replace(pos) else {
            return 0;
        };
        let [x, y, z] = pos;
        let Some(p) = self.sample(x.floor() as i32, z.floor() as i32) else {
            return 0;
        };
        let (dx, dz) = (x - px, z - pz);
        let speed = dx.hypot(dz);
        if speed > 2.0 || (py - y).abs() > 5.0 || y > p.y + 0.22 || y < p.y - 1.9 {
            return 0;
        }
        if py > p.y && y <= p.y && py - y > 0.13 {
            self.pulse([x, p.y, z], (py - y).clamp(0.6, 1.5));
            return 7;
        }
        if speed < 0.035 || self.clock % 3 != 0 {
            return 0;
        }
        let strength = (speed * 2.5).clamp(0.22, 0.8);
        if riding {
            for side in [-0.52, 0.52] {
                self.pulse(
                    [
                        x + (-0.48 * dx - side * dz) / speed,
                        p.y,
                        z + (-0.48 * dz + side * dx) / speed,
                    ],
                    strength,
                );
            }
        } else {
            self.pulse([x, p.y, z], strength);
        }
        usize::from(speed > 0.16)
    }
}

pub fn tick(host: &mut dyn ClientHost, style: u8) {
    let Ok(mut client) = CLIENT.lock() else {
        return;
    };
    let Client { splash, scene, .. } = &mut *client;
    let Some(player) = host.local_player().filter(|_| (1..=3).contains(&style)) else {
        if scene.level.is_some() {
            *scene = Scene::default();
        }
        return;
    };
    if host.is_paused() {
        return;
    }
    let entity = player.entity();
    let Some(level) = entity.level(host) else {
        *scene = Scene::default();
        return;
    };
    let vehicle = entity.vehicle(host);
    let Some(pos) = vehicle.unwrap_or(entity).position(host) else {
        return;
    };
    let Some(now) = level.game_time(host) else {
        return;
    };
    if scene.level != Some(level) || now < scene.clock || now.saturating_sub(scene.clock) > 20 {
        *scene = Scene {
            level: Some(level),
            ..Scene::default()
        };
    } else if now == scene.clock && style == scene.style {
        return;
    }
    scene.clock = now;
    scene.style = style;
    scene
        .ripples
        .retain(|wave| now.saturating_sub(wave.born) < if wave.strength < 0.2 { 9 } else { 20 });
    let [x, _, z] = pos;
    let origin = [x.floor() as i32 - RADIUS, z.floor() as i32 - RADIUS];
    if scene.columns.is_empty()
        || now % 4 == 0
        || origin[0].abs_diff(scene.origin[0]) > 1
        || origin[1].abs_diff(scene.origin[1]) > 1
    {
        scene.scan(host, level, origin);
    }
    let (rain, thunder) = level.weather(host).unwrap_or_default();
    scene.storm = (0.55 * rain + 0.45 * thunder).clamp(0.0, 1.0);
    let spray = scene.movement(pos, vehicle.is_some());
    let particles = host.graphics_options().particles != 2;
    let emit = |host: &mut dyn ClientHost, [x, y, z]: [f64; 3], seed: f64| {
        if let Some(key) = *splash
            && particles
        {
            let (s, c) = (seed * 2.399963).sin_cos();
            host.add_particle(
                &ParticleOptions::simple(key),
                [x + s * 0.15, y + 0.06, z + c * 0.15],
                [s * 0.06, 0.10 + 0.05 * c, c * 0.06],
            );
        }
    };
    if spray > 0
        && let Some(p) = scene.sample(x.floor() as i32, z.floor() as i32)
    {
        for i in 0..spray {
            emit(host, [x, p.y, z], now as f64 + i as f64);
        }
    }
    if !scene.foam.is_empty() {
        let point = scene.foam[now as usize % scene.foam.len()];
        if now % 2 == 0 {
            scene.pulse(point, 0.45);
        }
        emit(host, point, now as f64);
    }
    if rain > 0.2 && !scene.water.is_empty() {
        let seed = (now as usize).wrapping_mul(127);
        for i in 0..(rain * 3.0).ceil() as usize {
            let index = seed.wrapping_add(i * 79) % scene.water.len();
            let Some(w) = scene.water[index] else {
                continue;
            };
            let (x, z) = scene.columns[index];
            if level.precipitation_at(host, [x, w.y.ceil() as i32, z])
                == Some(BiomePrecipitation::Rain)
            {
                scene.pulse([f64::from(x) + 0.5, w.y, f64::from(z) + 0.5], 0.15);
            }
        }
    }
}

impl Scene {
    // Integrate heights at shared corners. Keep the cosmetic crest small near a bank
    // and taper the overlay into the ordinary water renderer at the sample boundary.
    fn corner(&self, x: i32, z: i32, base: f64) -> ([f64; 3], bool) {
        let mut count = 0;
        let mut total = 0.0;
        let mut weights = 0.0;
        for (dx, dz) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
            if let Some(w) = self
                .sample(x + dx, z + dz)
                .filter(|w| w.y.floor() == base.floor())
            {
                let weight = if w.y.fract() >= 0.8 { 10.0 } else { 1.0 };
                weights += weight;
                total += w.y * weight;
                count += 1;
            }
        }
        let y = if count > 0 { total / weights } else { base };
        ([f64::from(x), y + 0.004, f64::from(z)], count == 4)
    }

    fn cache_patches(&mut self) {
        for &(x, z) in &self.columns {
            let Some(w) = self.sample(x, z) else { continue };
            let edge = (x - self.origin[0] - RADIUS)
                .abs()
                .max((z - self.origin[1] - RADIUS).abs());
            let fade = ((RADIUS - edge) as f32 / 3.0).min(1.0);
            if fade <= 0.0 {
                continue;
            }
            let points =
                [(0, 0), (0, 1), (1, 1), (1, 0)].map(|(dx, dz)| self.corner(x + dx, z + dz, w.y));
            // World anchored, periodic over 256 blocks to retain precision far from spawn.
            let u = x.rem_euclid(256) as f32;
            let v = z.rem_euclid(256) as f32;
            let uv = [[u, v], [u, v + 1.0], [u + 1.0, v + 1.0], [u + 1.0, v]];
            let alpha = (fade * 255.0) as u32;
            self.patches.push(Patch {
                corners: points.map(|p| p.0),
                movable: points.map(|p| p.1),
                uv,
                tint: (alpha << 24) | (u32::from(w.light) * 17),
            });
        }
    }

    fn sheets(&mut self, time: f64) {
        self.highlights.clear();
        let realistic = if self.style == 2 { 255 } else { 0 };
        let wind = (self.storm * 255.0) as u32;
        let amplitude = if self.style == 2 { 0.033 } else { 0.014 };
        let height = amplitude + 0.05 * f64::from(self.storm);
        let mut crests = [0.0; SIDE * SIDE];
        for patch in &self.patches {
            let mut corners = patch.corners;
            for ([x, y, z], movable) in corners.iter_mut().zip(patch.movable) {
                if movable {
                    let dx = *x as i32 - self.origin[0];
                    let dz = *z as i32 - self.origin[1];
                    let lift = &mut crests[dz as usize * SIDE + dx as usize];
                    if *lift == 0.0 {
                        let a = 0.5 + 0.5 * (1.1 * *x + 0.44 * *z - time * 2.1).sin();
                        let b = 0.5 + 0.5 * (1.55 * *z - 0.62 * *x - time * 2.7).sin();
                        *lift = height * (a + 0.45 * b);
                    }
                    *y += *lift;
                }
            }
            let color = patch.tint | (realistic << 16) | (wind << 8);
            self.highlights
                .push(PipelineQuad::new(corners, patch.uv, color));
        }
    }

    fn rings(&mut self, partial: f32) {
        self.crests.clear();
        let angular_steps = match self.style {
            2 => 20,
            3 => 4,
            _ => 12,
        };
        let step = std::f64::consts::TAU / f64::from(angular_steps);
        let (sin, cos) = step.sin_cos();
        for ring in &self.ripples {
            let [x, y, z] = ring.center;
            let age = self.clock.saturating_sub(ring.born) as f64 + f64::from(partial);
            let life = if ring.strength < 0.2 { 9.0 } else { 20.0 };
            if age >= life {
                continue;
            }
            let decay = 1.0 - age / life;
            let radius = (0.07 + age * 0.095) * ring.strength.sqrt();
            let width = (0.012 + 0.065 * ring.strength) * decay.sqrt();
            let mut a = (if self.style == 3 {
                std::f64::consts::FRAC_PI_4
            } else {
                ring.born as f64
            })
            .sin_cos();
            for _ in 0..angular_steps {
                let b = (a.0 * cos + a.1 * sin, a.1 * cos - a.0 * sin);
                let mid_x = x + radius * (a.0 + b.0) * 0.5;
                let mid_z = z + radius * (a.1 + b.1) * 0.5;
                if let Some(w) = self.sample(mid_x.floor() as i32, mid_z.floor() as i32)
                    && (w.y - y).abs() < 0.18
                {
                    let alpha =
                        (decay * ring.strength.sqrt() * (42.0 + f64::from(w.light) * 6.0)) as u32;
                    let level = w.y + 0.012 + width * 0.45;
                    let point = |(dx, dz): (f64, f64), r: f64| [x + r * dx, level, z + r * dz];
                    self.crests.push(WorldQuad::new(
                        [
                            point(a, radius),
                            point(a, radius + width),
                            point(b, radius + width),
                            point(b, radius),
                        ],
                        (alpha << 24) | 0x00d4f7ff,
                        WorldDepth::Tested,
                    ));
                }
                a = b;
            }
        }
    }
}

pub fn draw(e: &mut SubmitCustomGeometryEvent<'_>) {
    let Ok(mut client) = CLIENT.try_lock() else {
        return;
    };
    let Client {
        scene, pipeline, ..
    } = &mut *client;
    if scene.style == 0 || (scene.ripples.is_empty() && scene.patches.is_empty()) {
        return;
    }
    let usage = e.draw.usage();
    let mut free = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    if free == 0 {
        return;
    }
    let partial = e.view.partial_tick;
    scene.rings(partial);
    let len = scene.crests.len().min(free);
    if len > 0 {
        let _ = e.draw.quads(&scene.crests[..len]);
        free -= len;
    }
    if scene.style != 3
        && let Some(handle) = *pipeline
        && free > 0
    {
        scene.sheets((scene.clock as f64 + f64::from(partial)) * 0.05);
        if !scene.highlights.is_empty() && scene.highlights.len() <= free {
            let _ = e.draw.pipeline_quads(handle, &scene.highlights);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pond() -> Scene {
        let mut scene = Scene {
            origin: [-RADIUS, -RADIUS],
            style: 1,
            ..Scene::default()
        };
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                scene.columns.push((x, z));
                scene.water.push(Some(Water { y: 0.89, light: 15 }));
            }
        }
        scene
    }

    #[test]
    fn moving_water_stays_joined_across_negative_chunk_boundary() {
        let mut s = pond();
        s.cache_patches();
        for time in [0.0, 0.33, 10.5] {
            s.sheets(time);
            let tile = |x: f64| {
                s.highlights
                    .iter()
                    .find(|q| q.corners[0][0] == x && q.corners[0][2] == 0.0)
                    .unwrap()
            };
            let (a, b) = (tile(-1.0), tile(0.0));
            assert_eq!(a.corners[2], b.corners[1]);
            assert_eq!(a.corners[3], b.corners[0]);
            assert_eq!(a.uv[3][0].rem_euclid(256.0), b.uv[0][0]);
        }
    }

    #[test]
    fn water_entry_makes_a_ring_that_stops_over_dry_ground() {
        let mut s = pond();
        assert_eq!(s.movement([0.5, 1.6, 0.5], false), 0);
        assert!(s.movement([0.5, 0.8, 0.5], false) > 0);
        s.rings(0.0);
        assert!(!s.crests.is_empty());
        s.water.fill(None);
        s.rings(0.5);
        assert!(s.crests.is_empty());
    }
}
