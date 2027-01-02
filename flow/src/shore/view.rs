//! Turn the server's water samples into a continuous, depth-tested surface.
//! The client never owns water. It interpolates between whole observations.
#[cfg(test)]
use super::codec::Bead;
use super::codec::{Picture, Sample, picture};
use crate::menu::Moment as Instant;
use crate::profile::{Phase, Watch};
use crate::surf::{FREE, H, LANES, N, W};
use crate::surface::drift::{self, plane_at};
use mod_api::*;
use std::sync::{LazyLock, Mutex};

#[path = "banks.rs"]
mod banks;
#[path = "crests.rs"]
mod crests;
#[cfg(test)]
#[path = "frustum.rs"]
mod frustum;
#[path = "haze.rs"]
mod haze;
#[path = "mist.rs"]
mod mist;
#[path = "pendant.rs"]
mod pendant;
use crate::surface::visibility::Frustum;
#[path = "layout.rs"]
mod layout;
#[path = "offshore.rs"]
mod offshore;
pub(super) const SWELL_BYTES: usize = offshore::SLOPE_BYTES;

const ID: &str = "flow:shore";
const TRACK: usize = 256;
pub struct Receive;
struct Frame {
    now: Picture,
    prev: Option<Picture>,
    at: Instant,
    frozen: bool,
    layout: std::cell::OnceCell<layout::Layout>,
}
impl Frame {
    fn fresh(&self) -> bool {
        self.frozen || self.at.elapsed().as_secs_f32() <= 4.
    }
}

#[derive(Default)]
struct Client {
    frame: Option<Frame>,
    pipeline: Option<RenderPipelineRef>,
    light: super::light::Field,
    drift_pipeline: Option<RenderPipelineRef>,
    replacement: Option<RenderPipelineRef>,
    optics: Option<crate::api::Optics>,
    mesh: Mesh,
    terrain: Option<Support>,
    submitted: usize,
}
static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(|| Mutex::new(Client::default()));

impl IPayloadHandler for Receive {
    fn handle(
        &self,
        bytes: PayloadBytes,
        _: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let fail = || PayloadHandleError::Failed("Invalid Flow shore message".into());
        if bytes.0.starts_with(crate::dial::TAG) {
            let (ticket, reply, snapshot) =
                crate::dial::Snapshot::decode(&bytes.0).ok_or_else(fail)?;
            crate::menu::panel_reply(ticket, reply, snapshot);
            return Ok(());
        }
        if let Some(valid) = super::route::accept(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if let Some(valid) = crate::meter::accept(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if let Some(valid) = super::travel::accept(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if let Some(valid) = super::hulls::accept(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if let Some(valid) = crate::spill::consume(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if let Some(valid) = crate::wakes::consume(&bytes.0) {
            return valid.then_some(()).ok_or_else(fail);
        }
        if bytes.0 == [0] {
            clear();
            return Ok(());
        }
        if bytes.0 == b"FCOVE\x01" {
            crate::menu::field(true);
            return Ok(());
        }
        if bytes.0 == b"FCSTART" || bytes.0 == b"FCSTOP" {
            crate::menu::replay(bytes.0 == b"FCSTART");
            return Ok(());
        }
        let now = picture(&bytes.0).ok_or_else(fail)?;
        if now.distant {
            crate::soundscape::shore(Default::default());
        } else {
            acoustics(&now);
        }
        crate::menu::observe(
            bytes.0.len(),
            now.cells.iter().filter(|c| c.depth > 0.).count(),
            now.air.len(),
            // Live element bytes in the three transmitted vectors only. The
            // ledge tree, allocator slack and previous frame are out of scope.
            std::mem::size_of_val(now.cells.as_slice())
                + std::mem::size_of_val(now.air.as_slice())
                + std::mem::size_of_val(now.hanging.as_slice()),
            now.distant,
        );
        let mut c = CLIENT.lock().map_err(|_| fail())?;
        let prev = c.frame.take().map(|f| f.now).filter(|p| {
            p.origin == now.origin
                && now.step > p.step
                && now.step - p.step <= if p.distant || now.distant { 20 } else { 8 }
        });
        if !now.distant
            && let Ok(mut stream) = crate::terrain::CURRENT.lock()
        {
            let continuous = prev.is_some() && stream.origin == Some(now.origin);
            stream.origin = Some(now.origin);
            stream.width = W;
            stream.samples.resize(N, [0.; 4]);
            for (s, c) in stream.samples.iter_mut().zip(&now.cells) {
                let mut v = c.velocity;
                if continuous && s[1] > 0. && c.depth > 0. {
                    v[0] = lerp(s[2], v[0], 0.3);
                    v[1] = lerp(s[3], v[1], 0.3);
                }
                *s = [c.height, c.depth, v[0], v[1]];
            }
        }
        c.mesh.floor_key = None;
        c.mesh.banks.see(&now);
        c.frame = Some(Frame {
            now,
            prev,
            at: Instant::now(),
            frozen: false,
            layout: Default::default(),
        });
        Ok(())
    }
}
fn acoustics(p: &Picture) {
    use crate::soundscape::Emitter;
    let origin = p.origin.map(f64::from);
    let world = |v: [f32; 3]| std::array::from_fn(|k| origin[k] + f64::from(v[k]));
    let mut fall = Emitter::default();
    let mut spray = Emitter::default();
    let mut bubbles = Emitter::default();
    if let Some(mouth) = p.mouth
        && let Some(last) = p
            .air
            .iter()
            .filter(|d| d.lane != FREE)
            .max_by_key(|d| d.age)
    {
        let hit = p.impact.unwrap_or(last.pos);
        let h = (mouth[1] - hit[1]).max(0.);
        let power = ((h / 100.).sqrt() * [0.08, 0.28, 0.62, 1.][p.discharge as usize]).min(1.);
        let at = world(hit);
        fall = Emitter { at, power };
        let air = p.air.iter().filter(|d| d.lane == FREE).count() as f32;
        spray = Emitter {
            at,
            power: (power * air / 260.).min(1.),
        };
        bubbles = Emitter {
            at: [at[0], at[1] - 1., at[2]],
            power: (power * air / 200.).min(1.),
        };
    }
    // Follow the whitewater centroid in the exposed half of the patch.
    let mut sum = 0.;
    let mut center = [0.; 3];
    for (i, c) in p.cells.iter().enumerate().skip(N / 2) {
        if c.depth < 0.01 {
            continue;
        }
        let energy = c.foam + 0.08 * c.velocity[0].hypot(c.velocity[1]);
        sum += energy;
        center[0] += ((i % W) as f32 + 0.5) * energy;
        center[1] += c.height * energy;
        center[2] += ((i / W) as f32 + 0.5) * energy;
    }
    let surf = Emitter {
        at: world(center.map(|a| a / sum.max(0.001))),
        power: (sum / 76.).min(1.),
    };
    crate::soundscape::shore([fall, surf, spray, bubbles]);
}
pub fn clear() {
    crate::menu::leave_shore();
    super::hulls::clear();
    super::travel::clear();
    crate::soundscape::shore(Default::default());
    if let Ok(mut c) = CLIENT.lock() {
        c.frame = None;
        c.terrain = None;
        c.submitted = 0;
        c.mesh.bubbles = Default::default();
        c.mesh.sediment = Default::default();
        c.mesh.contacts = Default::default();
        c.mesh.sea.clear();
        c.mesh.banks = Default::default();
        c.mesh.drift = Default::default();
        if let Ok(mut stream) = crate::terrain::CURRENT.lock() {
            *stream = Default::default();
        }
        c.light.clear();
        c.replacement = None;
        c.optics = None;
    }
    let _ = crate::surface::shoreline(None);
}
pub fn pipelines(e: &mut RegisterRenderPipelinesEvent<'_>) {
    super::light::pipelines(e);
    let id = Identifier::parse(ID).expect("Flow shore id");
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
        .reads_scene_depth()
        .writes_depth()
        .optional(),
    );
}
pub fn resolve(host: &dyn ClientHost) {
    super::hulls::reset_models();
    let id = Identifier::parse(ID).expect("Flow shore id");
    if let Ok(mut c) = CLIENT.lock() {
        c.pipeline = host.render_assets().render_pipeline(&id).ok();
        c.light.resolve(host);
        c.drift_pipeline = drift::resolve(host);
        c.replacement = None;
        c.optics = None;
    }
}

pub fn status() -> String {
    let Ok(c) = CLIENT.try_lock() else {
        return "busy".into();
    };
    let Some(f) = c.frame.as_ref() else {
        return "idle".into();
    };
    if !f.fresh() {
        return "expired".into();
    }
    let stream = if !f.now.distant {
        "local"
    } else if c.terrain.is_some_and(|site| {
        site.visible(&f.now)
            || (site.needs_depth(&f.now) && c.replacement.is_none() && c.pipeline.is_some())
    }) {
        "ridge"
    } else {
        "pending"
    };
    let (drift, held, rings) = c.mesh.drift.counts();
    let hits = f.now.landings.map_or(0, |v| v.iter().flatten().count());
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    for hit in f.now.landings.iter().flatten().flatten() {
        let height = (hit.pos[1] * 100.).round() as i32;
        low = low.min(height);
        high = high.max(height);
    }
    let span = if hits > 0 { high - low } else { 0 };
    let motion = format!(
        "{} contacts={hits} drop_cm={span} plumes={} mist_quads={}",
        super::travel::display(),
        c.mesh.clouds,
        c.mesh.mist_quads
    );
    let coverage = c
        .terrain
        .filter(|_| f.now.distant)
        .map(|site| {
            let support = if site.needs_depth(&f.now) {
                "depth"
            } else if site.retained {
                "tile"
            } else {
                "surface"
            };
            format!(
                " pool_y={:?} crest_y={:?} support={support}",
                site.pool, site.crest
            )
        })
        .unwrap_or_default();
    format!(
        "{stream} step={} quads={} drift={drift} held={held} rings={rings} fog={} steam={} luminous={} offshore={} {motion}{coverage} beads={} icicles={} hull_cells={} grains={} dips={} blade_entries={} lagoon={}",
        f.now.step,
        c.submitted,
        c.mesh.veil.fog,
        c.mesh.veil.steam,
        c.mesh.luminous,
        c.mesh.sea.count,
        c.mesh.hanging[0],
        c.mesh.hanging[1],
        c.mesh.hull_cells,
        c.mesh.grains_drawn,
        c.mesh.contacts.strokes(f.now.origin).len(),
        c.mesh.contacts.entries,
        u8::from(c.mesh.lagoon)
    )
}

#[derive(Clone, Copy)]
struct Support {
    origin: super::Pos,
    step: u64,
    pool: Option<i32>,
    crest: Option<i32>,
    retained: bool,
}

impl Support {
    fn visible(self, p: &Picture) -> bool {
        let b = p.origin[1];
        self.origin == p.origin
            && self.pool.is_some_and(|y| y >= b - 20)
            && p.mouth
                .is_none_or(|[_, y, _]| self.crest.is_some_and(|h| h >= b + y as i32 - 16))
    }

    fn needs_depth(self, p: &Picture) -> bool {
        self.origin == p.origin
            && self.pool.is_some_and(|y| y >= p.origin[1] - 20)
            && p.mouth.is_some()
            && self.crest.is_none()
    }
}

// The CPU surface cache and the tile material runs have independent
// lifetimes. Consult the latter only when all crest samples were missing.
// Work in exact signed tile coordinates, including just west/north of zero.
fn retained_cell((x, z): (i32, i32), level: u8) -> ((i32, i32, u8), usize) {
    let u = x.div_euclid(1 << level);
    let v = z.div_euclid(1 << level);
    (
        (u.div_euclid(16), v.div_euclid(16), level),
        (v.rem_euclid(16) * 16 + u.rem_euclid(16)) as usize,
    )
}

fn retained_crest(h: &dyn ClientHost, banks: &[(i32, i32)]) -> Option<i32> {
    let mut cells = std::collections::BTreeMap::<_, Vec<usize>>::new();
    for &bank in banks {
        for level in 0..=4 {
            let (key, i) = retained_cell(bank, level);
            cells.entry(key).or_default().push(i);
        }
    }
    let keys: Vec<_> = cells.keys().copied().collect();
    let data = h.client_lod_columns(&keys).ok()?;
    // Prefer the finest available material. A stale coarse mountain
    // must not override a valley already resolved at a finer level.
    let mut best: Option<(u8, i32)> = None;
    for ((key, indices), tile) in cells.into_iter().zip(data) {
        let Some(tile) = tile else { continue };
        if tile.cell_width != 1 << key.2 {
            continue;
        }
        for i in indices {
            if let Some(Some(span)) = tile.columns.get(i) {
                let top = i32::from(span.top_y);
                best = Some(match best {
                    Some((level, y)) if level < key.2 => (level, y),
                    Some((level, y)) if level == key.2 => (level, y.max(top)),
                    _ => (key.2, top),
                });
            }
        }
    }
    best.map(|(_, y)| y)
}

// Far tiles can describe the unedited generator. Require a pool and a
// crest, and check both banks in case the reduced tile sampled the notch
// cut by the river. Never ask the client to load the missing chunks.
fn sites(p: &Picture) -> Vec<(i32, i32)> {
    let [a, _, c] = p.origin;
    let mut sites = vec![(a + 16, c + 20)];
    if let Some([x, _, z]) = p.mouth {
        let x = a + x.floor() as i32;
        let z = c + z.floor() as i32;
        for dz in [0, 2, 4, 8, 12] {
            for dx in [-3, 0, 3] {
                sites.push((x + dx, z - dz));
            }
        }
    }
    sites
}

fn covered(h: &dyn ClientHost, p: &Picture) -> Support {
    let sites = sites(p);
    let read = h
        .client_surface_columns(&sites, Heightmap::OceanFloor)
        .unwrap_or_default();
    let far = if read.len() != sites.len() || read.iter().any(Option::is_none) {
        h.client_far_surface(&sites).unwrap_or_default()
    } else {
        Vec::new()
    };
    let top = |i: usize| {
        read.get(i)
            .and_then(Option::as_ref)
            .map(|s| s.height)
            .or_else(|| {
                far.get(i)
                    .and_then(Option::as_ref)
                    .map(|s| s.height.max(s.water.unwrap_or(s.height)))
            })
    };
    let pool = top(0);
    let crest = (1..sites.len()).filter_map(top).max();
    let tile = if crest.is_none() && pool.is_some() && p.mouth.is_some() {
        retained_crest(h, &sites[1..])
    } else {
        None
    };
    Support {
        origin: p.origin,
        step: p.step,
        pool,
        crest: crest.or(tile),
        retained: tile.is_some(),
    }
}

pub fn extend(h: &mut dyn ClientHost) {
    super::travel::tick();
    super::hulls::prepare(h);
    use crate::api::{OPTICS, Optics};
    let Ok(mut client) = CLIENT.try_lock() else {
        return;
    };
    client.optics = None;
    client.replacement = None;
    let Client {
        frame,
        light,
        terrain,
        mesh,
        ..
    } = &mut *client;
    let Some(frame) = frame else {
        return;
    };
    frame.frozen = h.tick_rate().is_some_and(|r| r.frozen);
    if frame.now.distant {
        mesh.sea.clear();
        mesh.drift = Default::default();
        if !terrain
            .is_some_and(|site| site.origin == frame.now.origin && site.step == frame.now.step)
        {
            *terrain = Some(covered(h, &frame.now));
        }
        return;
    }
    *terrain = None;
    let Some((quality, density)) = crate::surface::live_quality() else {
        return;
    };
    if !frame.fresh() {
        return;
    }
    mesh.sea.observe(h, &frame.now);
    if !crate::surface::effect("optics") {
        return;
    }
    light.update(h, &frame.now, quality);
    let grid = drift::Grid {
        origin: frame.now.origin,
        step: frame.now.step,
        width: W,
        sample: |i: usize| {
            let c = frame.now.cells[i];
            drift::Sample {
                height: c.height,
                depth: c.depth,
                velocity: c.velocity,
                foam: c.foam,
                frost: c.frost,
            }
        },
    };
    mesh.drift
        .observe(grid, &light.sites, quality, density, light.weather);
    if !OPTICS.listened(h) {
        return;
    }
    let Some(frame) = &client.frame else { return };
    if !frame.fresh() {
        return;
    }
    let Some(p) = h.local_player().and_then(|p| p.entity().position(h)) else {
        return;
    };
    let [a, b, c] = frame.now.origin;
    let Some(i) = crate::surf::cell_at((p[0] - f64::from(a)) as f32, (p[2] - f64::from(c)) as f32)
    else {
        return;
    };
    let col = frame.now.cells[i];
    let mut input = Optics {
        pipeline: String::new(),
        center: p,
        wet: col.depth > 0. && p[1] < f64::from(b) + f64::from(col.height),
        fresh: col.fresh,
        air: col.foam,
        sediment: col.mud,
        reflection: 1.,
        clarity: 1.,
        foam: 1.,
        tint: [1.; 3],
        fog_distance: 1.,
    };
    drop(client);
    if OPTICS.post(h, &mut input).is_err() {
        return;
    }
    if ![
        input.reflection,
        input.clarity,
        input.foam,
        input.fog_distance,
    ]
    .into_iter()
    .chain(input.tint)
    .all(f32::is_finite)
    {
        return;
    }
    input.fog_distance = input.fog_distance.clamp(0.25, 3.);
    input.foam = input.foam.clamp(0., 2.);
    let mut replacement = None;
    if !input.pipeline.is_empty()
        && input.pipeline.len() <= 128
        && let Ok(id) = Identifier::parse(&input.pipeline)
    {
        replacement = h.render_assets().render_pipeline(&id).ok();
    }
    if let Ok(mut c) = CLIENT.try_lock() {
        c.replacement = replacement;
        c.optics = Some(input);
    }
}
fn blend_plane<const N: usize, const D: usize>(
    grid: &[[f32; D]; N],
    tile: usize,
    x: f32,
    z: f32,
) -> [f32; D] {
    let width = W / tile;
    let x = (x / tile as f32 - 0.5).clamp(0., (width - 1) as f32);
    let z = (z / tile as f32 - 0.5).clamp(0., (N / width - 1) as f32);
    let row = |i: usize, k: usize| {
        let v = &grid[i * width..(i + 1) * width];
        lerp(v[x.floor() as usize][k], v[x.ceil() as usize][k], x.fract())
    };
    std::array::from_fn(|k| {
        lerp(
            row(z.floor() as usize, k),
            row(z.ceil() as usize, k),
            z.fract(),
        )
    })
}

// Use the two triangles submitted for the last frame, including the
// horizontal lean of a crest. A point outside the patch has no owner.
fn sample_at(p: &Picture, camera: [f64; 3], top: Option<f32>) -> Option<(Sample, [f32; 3], bool)> {
    if p.distant {
        return None;
    }
    let [x, y, z] = std::array::from_fn(|k| (camera[k] - f64::from(p.origin[k])) as f32);
    // The offshore survey guarantees at least three blocks of water.
    // Below that band leave medium selection to the real block state.
    if z >= H as f32 && p.sea.is_some() && (0.0..W as f32).contains(&x) && z < H as f32 + 32. {
        let h = top?;
        return (-3.0..=h.max(0.) + 0.14).contains(&y).then_some((
            Sample {
                height: h,
                depth: h + 3.,
                ..Default::default()
            },
            [x, y, z],
            true,
        ));
    }
    let slot = crate::surf::cell_at(x, z)?;
    if !y.is_finite() {
        return None;
    }
    let shelf = p
        .ledges
        .get(&[x.floor() as i32, y.floor() as i32, z.floor() as i32]);
    let mut c = shelf.copied().unwrap_or(p.cells[slot]);
    let bottom = c.height - c.depth;
    if c.depth <= 0. || y < bottom - 0.0625 {
        return None;
    }
    if let Some(h) = top {
        c.height = h;
    }
    // Stock swimming proxies are rounded to an eighth. Correct a
    // crossing in that band, never unrelated water above the pool.
    if y > c.height.max(bottom + c.depth) + 0.14 {
        return None;
    }
    Some((c, [x, y, z], shelf.is_some()))
}

fn underwater(
    p: &Picture,
    camera: [f64; 3],
    effects: crate::surface::WaterEffects,
    top: Option<f32>,
) -> Option<([f32; 3], f32)> {
    let (c, [x, y, z], elevated) = sample_at(p, camera, top)?;
    let depth = c.height - y;
    if depth < 0. {
        return None;
    }
    // Elevated samples carry their own mud, foam and fresh fraction.
    // The coarser chemistry planes describe only the lower water.
    let ([a, b, q, m], [t]) = if elevated {
        ([0.; 4], [14.])
    } else {
        (
            blend_plane(&p.color, 4, x, z),
            blend_plane(&p.celsius.map(|v| [v]), 8, x, z),
        )
    };
    let silt = if effects.mud && effects.sediment {
        c.mud
    } else {
        0.
    };
    let green = if effects.algae { a } else { 0. };
    let (amber, waste) = if effects.sediment { (b, q) } else { (0., 0.) };
    let attenuation = if effects.depth {
        (-depth * 0.086).exp().max(0.19)
    } else {
        1.
    };
    let thermal = (t - 14.).max(0.) * 0.003;
    let current = c.velocity[0].hypot(c.velocity[1]);
    let turbidity = 2.6 * silt
        + green * 1.4
        + amber * 1.1
        + waste * 3.
        + 0.91 * c.foam
        + thermal
        + 0.045 * current;
    let sea = mix3([0.014, 0.125, 0.205], [0.033, 0.296, 0.269], c.fresh);
    let minerals = mix3(sea, [0.074, 0.39, 0.414], c.fresh * m * 0.85);
    let bog = mix3(minerals, [0.11, 0.069, 0.019], amber);
    let bloom = mix3(bog, [0.092, 0.19, 0.038], green);
    let cloud = mix3(bloom, [0.177, 0.098, 0.039], silt);
    let stained = mix3(cloud, [0.051, 0.066, 0.038], waste);
    let tint = mix3(stained, [0.31, 0.52, 0.56], c.foam * 0.62);
    let range = (attenuation.sqrt() * (1.01 + 0.12 * c.fresh) / (1. + turbidity)).clamp(0.11, 1.14);
    Some((tint.map(|v| v * attenuation), range))
}

// Draw the split view only when the mod owns the submitted water. A
// replacement shader may displace the sheet differently.
pub(crate) fn waterline(
    host: &dyn ClientHost,
    e: &mut RenderLevelStageEvent<'_>,
    handle: RenderPipelineRef,
    sun: f32,
    silt: bool,
) -> usize {
    let Ok(client) = CLIENT.try_lock() else {
        return 0;
    };
    if client.replacement.is_some() || client.submitted == 0 {
        return 0;
    }
    let Some(f) = client
        .frame
        .as_ref()
        .filter(|f| !f.now.distant && f.fresh())
    else {
        return 0;
    };
    let [x, _, z] = std::array::from_fn(|k| (e.view.camera[k] - f64::from(f.now.origin[k])) as f32);
    let mud = match crate::surf::cell_at(x, z) {
        Some(index) if silt => f.now.cells[index].mud,
        Some(_) => 0.,
        None if client.mesh.sea.height(x, z).is_some() => 0.,
        None => return 0,
    };
    crate::surface::lens::crossing(host, e, handle, sun, mud, |p| {
        client
            .mesh
            .at_eye(f, p)
            .map(|h| f64::from(f.now.origin[1]) + f64::from(h))
    })
}

/// Accept only stationary underwater motes in the managed sheet and its
/// connected swell. Keep other water, custom pipelines and stale views alone.
pub fn suspended_at(position: [f64; 3]) -> bool {
    if !crate::surface::water_effects().is_some_and(|e| e.underwater && e.sediment) {
        return false;
    }
    let Ok(mut c) = CLIENT.try_lock() else {
        return false;
    };
    if c.submitted == 0 || c.replacement.is_some() {
        return false;
    }
    let Client { frame, mesh, .. } = &mut *c;
    let Some(f) = frame.as_ref().filter(|f| f.fresh()) else {
        return false;
    };
    let local = std::array::from_fn(|k| (position[k] - f64::from(f.now.origin[k])) as f32);
    let sea = mesh.sea.column(local[0], local[2]);
    mesh.sediment.receive(&f.now, local, sea)
}

pub fn fog(e: &mut RenderFogEvent<'_>) -> bool {
    if e.fog_type != FogType::Water {
        return false;
    }
    let Some(effects) = crate::surface::water_effects().filter(|x| x.underwater) else {
        return false;
    };
    let Ok(mut client) = CLIENT.try_lock() else {
        return false;
    };
    let Some(frame) = client.frame.as_ref().filter(|f| f.fresh()) else {
        return false;
    };
    let top = client.mesh.at_eye(frame, e.camera);
    let Some((color, mut range)) = underwater(&frame.now, e.camera, effects, top) else {
        return false;
    };
    let [r, g, b, _] = e.fog.color;
    e.fog.color[..3].copy_from_slice(&super::light::water_color([r, g, b], color));
    if let Some(v) = &client.optics {
        for (dst, src) in e.fog.color.iter_mut().zip(v.tint) {
            *dst = (*dst * src.clamp(0., 2.)).clamp(0., 1.);
        }
        range *= v.fog_distance;
    }
    e.fog.environmental_start *= range;
    e.fog.environmental_end *= range;
    client
        .light
        .immersed(e.camera, e.fog.color, e.fog.environmental_end);
    true
}

pub fn submersion(e: &mut CameraSubmersionEvent<'_>) {
    if !matches!(*e.fog_type, FogType::Water | FogType::Atmospheric)
        || !crate::surface::water_effects().is_some_and(|v| v.underwater)
    {
        return;
    }
    let Ok(client) = CLIENT.try_lock() else {
        return;
    };
    let Some(f) = client.frame.as_ref().filter(|f| f.fresh()) else {
        return;
    };
    let top = client.mesh.at_eye(f, e.camera);
    if let Some((c, [_, y, _], _)) = sample_at(&f.now, e.camera, top) {
        *e.fog_type = if y <= c.height {
            FogType::Water
        } else {
            FogType::Atmospheric
        };
    }
}

// Move shared vertices up the measured slope. This is the horizontal
// part of a wave orbit: short peaks, longer troughs. A difference of
// bed height alone must never produce a wave. Each corner can travel
// less than 1/4 block per axis, keeping even opposing faces ordered.
#[inline]
fn crest_shift([a, b, c, d]: [&Sample; 4], drift: [f32; 2]) -> [f32; 2] {
    let wet = a.depth.min(b.depth).min(c.depth).min(d.depth).min(1.);
    let dx = (a.height - d.height) + (b.height - c.height);
    let dz = (a.height - b.height) + (d.height - c.height);
    let scale = 0.30 * wet;
    [
        (drift[0] + dx * scale).clamp(-0.24, 0.24),
        (drift[1] + dz * scale).clamp(-0.24, 0.24),
    ]
}

#[derive(Clone, Copy, Default)]
struct Rim {
    point: [f32; 3],
    air: f32,
}

// A curtain sample needs only its position and connection to the next
// segment. Keep the spill, spray and crest payloads in the packet.
#[derive(Clone, Copy)]
struct Thread {
    pos: [f32; 3],
    age: u16,
    jet: u8,
    linked: bool,
}

// The extra rim exists only where a falling strand has a free edge.
// Share both points between successive observations of the same strand.
#[derive(Clone, Copy)]
struct CurtainEdge {
    seam: [f32; 3],
    spray: Option<[f32; 3]>,
}

#[derive(Default)]
struct Mesh {
    observation: Option<([i32; 3], u64)>,
    alpha: f32,
    bubbles: super::bubbles::Cloud,
    sediment: super::bubbles::Sediment,
    grains_drawn: usize,
    contacts: super::keel::Contacts,
    hull_cells: usize,
    lagoon: bool,
    sea: offshore::Patch,
    drift: drift::Drift,
    veil: haze::Veil,
    luminous: usize,
    clouds: u8,
    mist_quads: u8,
    hanging: [usize; 2],
    banks: banks::Banks,
    sheet: usize,
    frustum: Option<Frustum>,
    rims: Vec<[Rim; 4]>,
    cell: Vec<Sample>,
    quads: Vec<PipelineQuad>,
    floor: Vec<PipelineQuad>,
    floor_key: Option<(Material, Option<Frustum>, usize)>,
    tracks: Vec<Option<Thread>>,
    filaments: Vec<PipelineQuad>,
    shelf: Vec<Rim>,
    connected: Vec<bool>,
}
// This UV field is constant through the entire draw, including the
// distant sheet, caustic receivers and each strand of the fall.
#[derive(Clone, Copy, PartialEq)]
struct Lighting {
    sun: f32,
    storm: f32,
    code: f32,
}
impl Lighting {
    fn new(sun: f32, storm: f32) -> Self {
        Self {
            sun,
            storm,
            code: (sun * 1023.).round() + 1024. * (storm * 7.).round(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Material {
    optics: bool,
    depth_guard: bool,
    builtin: bool,
    origin: [f64; 3],
    eye: [f64; 3],
    style: u8,
    quality: u8,
    effects: u8,
    lighting: Lighting,
    foam: f32,
    lit_mist: u8,
    flags: usize,
}
// Face the true eye position, including when looking straight down.
fn billboard(
    [x, y, z]: [f32; 3],
    [dx, dy, dz]: [f32; 3],
    flat: f32,
    distance: f32,
    radius: f32,
    aspect: f32,
) -> [[f32; 3]; 4] {
    let scale = radius * aspect / distance;
    let (right, up) = if flat < 0.0001 {
        ([radius, 0., 0.], [0., 0., -dy * scale])
    } else {
        (
            [dz / flat * radius, 0., -dx / flat * radius],
            [
                -dx * dy / flat * scale,
                flat * scale,
                -dz * dy / flat * scale,
            ],
        )
    };
    let corner = |a: f32, v: f32| std::array::from_fn(|i| [x, y, z][i] + right[i] * a + up[i] * v);
    [
        corner(-1., 1.),
        corner(-1., -1.),
        corner(1., -1.),
        corner(1., 1.),
    ]
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}
// The buffers store only small, unsigned channels. Truncation after an
// exact power-of-two scale preserves which side of a half step we are on.
// Adding 0.5 directly would round the predecessor of 0.5 up to one.
#[inline]
fn quantize(value: f32, max: u32) -> u32 {
    let halves = (value.clamp(0., max as f32) * 2.) as u32;
    (halves + 1) >> 1
}

#[inline]
fn shade(v: f32) -> u32 {
    quantize(v * 255., 255)
}

// Four shared air readings occupy the high five bits per corner.
// Reserve the low three bits for composition and horizontal motion.
fn water_color(air: [f32; 4], fresh: f32, mud: f32, velocity: [f32; 2]) -> u32 {
    let extra = [fresh * 7., mud * 7., velocity[0] + 3., velocity[1] + 3.];
    u32::from_be_bytes(std::array::from_fn(|k| {
        let foam = quantize(air[k] * 31., 31);
        ((foam << 3) | quantize(extra[k], 7)) as u8
    }))
}

// The low three bits per axis also serve the inexpensive material. Give
// the first code to a slow current instead of rounding everything below
// half a block per second to still water. The original values still go
// to extensions and the full lighting field. See shore.wgsl.
#[inline]
fn current_code(speed: f32) -> f32 {
    let u = speed.abs();
    let n = if u < 0.025 {
        0.
    } else if u < 0.32 {
        1.
    } else if u < 1.7 {
        2.
    } else if u < 3.8 {
        3.
    } else {
        4.
    };
    f32::copysign(n, speed)
}

impl Material {
    #[inline]
    fn pool_color(self, air: [f32; 4], c: Sample) -> u32 {
        let v = if self.builtin && self.optics && self.style != 3 {
            c.velocity.map(current_code)
        } else {
            c.velocity
        };
        water_color(air, c.fresh, c.mud, v)
    }

    fn quad(
        self,
        corners: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        kind: usize,
        params: [f32; 4],
    ) -> PipelineQuad {
        let [a, b, c, d] = params.map(shade);
        let color = (a << 24) | (b << 16) | (c << 8) | d;
        self.packed(corners, uv, kind, color)
    }

    // Water colors already hold four exact bytes. Avoid a round trip
    // through four normalized floats on the most frequent path.
    #[inline]
    fn packed(
        self,
        corners: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        kind: usize,
        color: u32,
    ) -> PipelineQuad {
        let vertex = corners.map(|p| std::array::from_fn(|k| self.origin[k] + f64::from(p[k])));
        // Style zero in a submitted quad means a geometry inspection.
        // A player who turns Flow off never submits any of these quads.
        let flags = 256 * kind
            + if self.optics {
                self.style as usize + 4 * self.effects as usize + 2048 * self.flags
            } else {
                0
            };
        let time = self.lighting.code + if self.depth_guard { 8192. } else { 0. };
        let tex = uv.map(|[u, v]| [u + 64. * flags as f32, v + 64. * time]);
        PipelineQuad::new(vertex, tex, color)
    }
}
const STRIDE: usize = W + 1;

// The low nibble marks wet neighbours in rim order. Bit (4 + k)
// connects neighbour k to (k + 1) % 4. Each shared face has two
// endpoints, but its vertical overlap only needs to be checked once.
// Re-evaluate from interpolated levels, including during a drain.
fn corner_masks(cells: &[Sample]) -> [u8; STRIDE * (H + 1)] {
    let mut corners = [0u8; STRIDE * (H + 1)];
    for (i, c) in cells.iter().enumerate() {
        if c.depth <= 0. {
            continue;
        }
        let p = i + i / W;
        let west = i % W != 0 && cells[i - 1].depth > 0. && c.touches(&cells[i - 1]);
        let north = i >= W && cells[i - W].depth > 0. && c.touches(&cells[i - W]);
        corners[p] |= 1 | (u8::from(west) << 7) | (u8::from(north) << 4);
        corners[p + STRIDE] |= 2 | (u8::from(west) << 5);
        corners[p + STRIDE + 1] |= 4;
        corners[p + 1] |= 8 | (u8::from(north) << 6);
    }
    corners
}

#[cfg(test)]
fn around_corner(x: usize, z: usize) -> impl Iterator<Item = usize> {
    (z.saturating_sub(1)..=z.min(H - 1))
        .flat_map(move |j| (x.saturating_sub(1)..=x.min(W - 1)).map(move |i| j * W + i))
}

impl Mesh {
    #[inline]
    fn hidden(&self, corners: &[[f32; 3]; 4]) -> bool {
        self.frustum.as_ref().is_some_and(|f| f.excludes(corners))
    }

    fn at_eye(&self, f: &Frame, camera: [f64; 3]) -> Option<f32> {
        if self.observation != Some((f.now.origin, f.now.step)) {
            return None;
        }
        let [x, y, z] = std::array::from_fn(|k| (camera[k] - f64::from(f.now.origin[k])) as f32);
        let Some(i) = crate::surf::cell_at(x, z) else {
            return self.sea.height(x, z);
        };
        let at = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
        if let Some(rim) = f.ledge_top(at, self.alpha) {
            return plane_at(rim.map(|v| v.point), x, z);
        }
        if self.cell.get(i)?.depth <= 0. {
            return None;
        }
        self.sheet_level(i, x, z)
    }

    fn sheet_level(&self, i: usize, x: f32, z: f32) -> Option<f32> {
        let height = |k: usize| self.contacts.level(k, self.rims[k].map(|v| v.point), x, z);
        if let Some(h) = height(i) {
            return Some(h);
        }
        // A steep face may lean through the eye's block boundary.
        // Test only neighbours that can reach this point, including
        // the diagonal at a fully connected four-way corner.
        for row in (z - 0.241) as usize..=((z + 0.241) as usize).min(H - 1) {
            for col in (x - 0.241) as usize..=((x + 0.241) as usize).min(W - 1) {
                let k = row * W + col;
                if k != i
                    && self.cell[k].depth > 0.
                    && self.cell[i].touches(&self.cell[k])
                    && let Some(h) = height(k)
                {
                    return Some(h);
                }
            }
        }
        None
    }
    // A wet ledge can be several blocks above a second sheet of water.
    // Share vertices only across a face with a common vertical interval.
    // A diagonal contact alone cannot carry water through a stone corner.
    fn join(&mut self, x: usize, z: usize, voxel: bool, mask: u8) {
        // A fully wet interior joint with four unit weights has no
        // disconnected component to search. Keep the exact traversal and
        // arithmetic order used below, including the horizontal lean.
        if mask == 0xff {
            let i = z * W + x;
            let ids = [i, i - W, i - W - 1, i - 1];
            let [a, b, c, d] = ids.map(|j| &self.cell[j]);
            if [a, b, c, d].iter().all(|v| v.depth >= 1.) {
                let mut y = (a.height + b.height + c.height + d.height) / 4.;
                let slope = if voxel {
                    y = (y * 16.).round() / 16.;
                    [0., 0.]
                } else {
                    let mut shallow = 0.;
                    for v in [a, b, c, d] {
                        shallow += (1. - v.depth / 3.).max(0.);
                    }
                    let lean = (shallow / 4.) * 0.058 / 4.;
                    let drift = [0, 1].map(|k| {
                        (a.velocity[k] + b.velocity[k] + c.velocity[k] + d.velocity[k]) * lean
                    });
                    crest_shift([a, b, c, d], drift)
                };
                let foam = a.foam + b.foam + c.foam + d.foam;
                let maximum = a.foam.max(b.foam).max(c.foam).max(d.foam);
                let rim = Rim {
                    point: [x as f32 + slope[0], y + 0.018, z as f32 + slope[1]],
                    air: 0.72 * foam / 4. + 0.28 * maximum,
                };
                for (k, j) in ids.into_iter().enumerate() {
                    self.rims[j][k] = rim;
                }
                return;
            }
        }
        let i = z * W + x;
        // Only the indices selected by the low four bits are accessed.
        let ids = [
            i,
            i.wrapping_sub(W),
            i.wrapping_sub(W + 1),
            i.wrapping_sub(1),
        ];
        let links = std::array::from_fn(|k| {
            let next = (k + 1) % 4;
            let prev = (k + 3) % 4;
            let forward = (mask >> (4 + k)) & 1;
            let back = (mask >> (4 + prev)) & 1;
            (forward << next) | (back << prev)
        });
        self.resolve_corner(x, z, voxel, ids, mask & 15, links);
    }

    // Direct four-neighbour search as an independent test oracle.
    #[cfg(test)]
    fn join_components(&mut self, x: usize, z: usize, voxel: bool) {
        let mut ids = [0usize; 4];
        let mut wet = 0u8;
        for i in around_corner(x, z) {
            if self.cell[i].depth <= 0. {
                continue;
            }
            let k = match (i % W < x, i / W < z) {
                (false, false) => 0,
                (false, true) => 1,
                (true, true) => 2,
                (true, false) => 3,
            };
            ids[k] = i;
            wet |= 1 << k;
        }
        let mut links = [0u8; 4];
        for k in 0..4 {
            let m = (k + 1) % 4;
            if wet & (1 << k) == 0 || wet & (1 << m) == 0 {
                continue;
            }
            if self.cell[ids[k]].touches(&self.cell[ids[m]]) {
                links[k] |= 1 << m;
                links[m] |= 1 << k;
            }
        }
        self.resolve_corner(x, z, voxel, ids, wet, links);
    }

    fn resolve_corner(
        &mut self,
        x: usize,
        z: usize,
        voxel: bool,
        ids: [usize; 4],
        mut wet: u8,
        links: [u8; 4],
    ) {
        while wet != 0 {
            let mut frontier = 1u8 << wet.trailing_zeros();
            let mut members = 0u8;
            let (mut level, mut weight, mut shallow, mut foam, mut maximum) =
                (0., 0., 0., 0., 0f32);
            let mut current = [0., 0.];
            while frontier != 0 {
                let k = frontier.trailing_zeros() as usize;
                let bit = 1 << k;
                wet &= !bit;
                members |= bit;
                frontier = (frontier | links[k]) & wet;
                let c = self.cell[ids[k]];
                let w = c.depth.clamp(0.1, 1.);
                weight += w;
                foam += w * c.foam;
                maximum = maximum.max(c.foam);
                level += w * c.height;
                current[0] += w * c.velocity[0];
                current[1] += w * c.velocity[1];
                shallow += w * (1. - c.depth / 3.).max(0.);
            }
            let mut y = level / weight;
            let lean = if !voxel && weight >= 3.5 {
                (shallow / weight) * 0.058 / weight
            } else {
                0.
            };
            if voxel {
                y = (y * 16.).round() / 16.;
            }
            let drift = current.map(|v| v * lean);
            let [dx, dz] = if !voxel && members == 15 && links.iter().all(|v| v.count_ones() == 2) {
                crest_shift(ids.map(|k| &self.cell[k]), drift)
            } else {
                drift.map(|v| v.clamp(-0.24, 0.24))
            };
            let rim = Rim {
                point: [x as f32 + dx, y + 0.018, z as f32 + dz],
                air: 0.72 * foam / weight + 0.28 * maximum,
            };
            while members != 0 {
                let k = members.trailing_zeros() as usize;
                members &= members - 1;
                self.rims[ids[k]][k] = rim;
            }
        }
    }

    fn footprint(&mut self, mat: Material, index: usize, c: Sample, pose: u16, scale: u8) {
        let size = f32::from(scale) / 6.;
        let inset = 0.208 * size;
        let centre = |n: u16| (f32::from(n & 31) / 31.).clamp(inset, 1. - inset);
        let x = (index % W) as f32 + centre(pose);
        let z = (index / W) as f32 + centre(pose >> 5);
        let yaw = f32::from(pose >> 10) * std::f32::consts::TAU / 64.;
        let (sin, cos) = yaw.sin_cos();
        let point = |u: f32, v: f32| {
            [
                x + size * (u * cos - v * sin),
                c.height + 0.008,
                z + size * (u * sin + v * cos),
            ]
        };
        // Rounded shoes read poorly against pixels at this scale. Leave a
        // narrow dry arch between a square heel and the wider forefoot.
        for (lo, hi, w) in [(-0.173, -0.071, 0.069), (-0.030, 0.179, 0.095)] {
            let v = [point(lo, -w), point(lo, w), point(hi, w), point(hi, -w)];
            if self.hidden(&v) {
                continue;
            }
            self.quads.push(mat.quad(
                v,
                v.map(|p| [p[0], p[2]]),
                3,
                [c.wet, c.substrate as f32 / 5., 0., 0.],
            ));
        }
    }

    // Continue the rim down (or up, in a trough) to the outside surface.
    // Both endpoints use the very same vertices as the last liquid cell.
    // These faces have no footprint and never change the swimming surface.
    fn close_seams(&mut self, mat: Material, samples: &[[f32; 4]]) {
        for (k, &[water, _, opacity, _]) in samples.iter().enumerate() {
            if opacity <= 0. || (k < W && self.sea.active[k] != 0) {
                continue;
            }
            let (i, side, _) = super::fringe::outside(k);
            let c = self.cell[i];
            if c.depth <= 0. || c.height - c.depth >= water {
                continue;
            }
            let a = self.rims[i][side].point;
            let b = self.rims[i][(side + 1) & 3].point;
            let p = [a, b, [b[0], water, b[2]], [a[0], water, a[2]]];
            if ((a[1] - water).abs() < 0.001 && (b[1] - water).abs() < 0.001) || self.hidden(&p) {
                continue;
            }
            // Give k a constant UV inside the shader's 64 by 64 atlas tile.
            let uv = [(k % W) as f32, (k / W) as f32];
            if (a[1] - water) * (b[1] - water) < 0. {
                // A wave crossing the outer level splits the side into two
                // triangles. One quad would fold over and overlap itself.
                let mut q = mix3(a, b, (water - a[1]) / (b[1] - a[1]));
                q[1] = water;
                for corners in [[a, q, q, p[3]], [q, b, p[2], q]] {
                    self.floor.push(mat.packed(corners, [uv; 4], 7, u32::MAX));
                }
            } else {
                self.floor.push(mat.packed(p, [uv; 4], 7, u32::MAX));
            }
        }
    }

    // Project onto the submerged block faces, including when the camera
    // is below the free surface. These optional tiles never take capacity
    // away from liquid boundaries or the moving spray.
    fn floor_light(&mut self, mat: Material, index: usize, sample: Sample) {
        if !(0.125..8.).contains(&sample.depth) || sample.frost > 0.65 {
            return;
        }
        let x = (index % W) as f32;
        let z = (index / W) as f32;
        // Depth is quantized in sixteenths. Occupation can temporarily
        // raise the surface, so reject a non-integral floor. The shader
        // also checks each fragment against the scene depth.
        let floor = sample.height - sample.depth;
        if (floor - floor.round()).abs() > 0.07 {
            return;
        }
        let y = floor.round() + 0.008;
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        let range = match mat.quality {
            5 => 46.,
            3 => 32.,
            _ => 20.,
        };
        let d2 = (eye[0] - x - 0.5).powi(2) + (eye[2] - z - 0.5).powi(2) + (eye[1] - y).powi(2);
        if eye[1] <= y || d2 > range * range {
            return;
        }
        let uv = [[x, z], [x, z + 1.], [x + 1., z + 1.], [x + 1., z]];
        // Bucket depth and air so a flat sunlit bed costs one strip per
        // row. The film and velocity still come from the full-resolution buffer.
        let params = [
            (sample.depth * 4.).round().max(1.) / 32.,
            (sample.foam * 4.).round() / 4.,
            0.,
            0.,
        ];
        let bed = uv.map(|[u, v]| [u, y, v]);
        // The floor can still be in view when all four surface points are above it.
        if self.hidden(&bed) {
            return;
        }
        let tile = mat.quad(bed, uv, 5, params);
        if let Some(left) = self.floor.last_mut()
            && left.color == tile.color
            && left.corners[3] == tile.corners[0]
            && left.corners[2] == tile.corners[1]
            && left.uv[3] == tile.uv[0]
            && left.uv[2] == tile.uv[1]
        {
            left.corners[2..].copy_from_slice(&tile.corners[2..]);
            left.uv[2..].copy_from_slice(&tile.uv[2..]);
        } else {
            self.floor.push(tile);
        }
    }

    // A one-block neighbour needs the same midpoint as a two-block face.
    // Move all four copies together, only when both edges lead to identical
    // endpoints. A dry or divided corner keeps its original geometry.
    fn align_ridge(&mut self) {
        for z in 1..H {
            for x in (1 + (z & 1)..W).step_by(2) {
                let i = z * W + x;
                let ids = [i, i - W, i - W - 1, i - 1];
                if ids.iter().any(|&j| self.cell[j].depth <= 0.) {
                    continue;
                }
                let pivot = self.rims[i][0].point;
                if !(1..4).all(|k| self.rims[ids[k]][k].point == pivot) {
                    continue;
                }
                // Horizontal edges cross corners 0/3 and 1/2. Vertical
                // edges cross corners 0/1 and 3/2.
                let flip = if x & 1 != 0 { 3 } else { 1 };
                let rim = |k: usize| self.rims[ids[k]][k ^ flip];
                let a = rim(0);
                let b = rim(flip);
                if a.point != rim(2 ^ flip).point || b.point != rim(2).point {
                    continue;
                }
                let mid = mix3(a.point, b.point, 0.5);
                if (0..3).any(|axis| (mid[axis] - pivot[axis]).abs() > 0.18) {
                    continue;
                }
                for (k, id) in ids.into_iter().enumerate() {
                    self.rims[id][k] = Rim {
                        point: mid,
                        air: 0.5 * (a.air + b.air),
                    };
                }
            }
        }
    }

    // Collapse only complete groups with matching outer edges. At a bank,
    // a thin stream, or a discontinuity retain the original one-block quads.
    fn distant_sheet(&mut self, mat: Material) {
        self.align_ridge();
        for z in (0..H).step_by(2) {
            for x in (0..W).step_by(2) {
                let i = z * W + x;
                let ids = [i, i + W, i + W + 1, i + 1];
                let all = ids.iter().all(|&k| self.cell[k].depth > 0.);
                let corners = std::array::from_fn(|k| self.rims[ids[k]][k]);
                let can_join = all
                    && (0..4).all(|k| {
                        let next = (k + 1) % 4;
                        let shared = self.rims[ids[k]][next].point;
                        let middle = mix3(corners[k].point, corners[next].point, 0.5);
                        let center = self.rims[ids[k]][(k + 2) % 4].point;
                        shared == self.rims[ids[next]][k].point
                            && center == self.rims[ids[0]][2].point
                            && (0..3).all(|axis| (middle[axis] - shared[axis]).abs() < 0.00001)
                            && (center[1] - 0.5 * (corners[0].point[1] + corners[2].point[1])).abs()
                                < 0.1
                    });
                for k in ids {
                    let c = self.cell[k];
                    if c.depth == 0. {
                        continue;
                    }
                    let rim = if can_join { corners } else { self.rims[k] };
                    let vs = rim.map(|q| q.point);
                    let uv = vs.map(|v| [v[0], v[2]]);
                    let packed = mat.pool_color(rim.map(|q| q.air), c);
                    self.quads.push(mat.packed(vs, uv, 0, packed));
                    if c.frost > 0. {
                        let ice = vs.map(|[x, y, z]| [x, y + 0.012, z]);
                        self.quads.push(mat.quad(ice, uv, 6, [c.frost, 0., 0., 0.]));
                    }
                    if can_join {
                        break;
                    }
                }
            }
        }
    }

    fn assemble(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        let mut watch = Watch::new();
        watch.held(alpha >= 1.);
        let identity = (frame.now.origin, frame.now.step);
        let same_picture = self.observation == Some(identity) && frame.layout.get().is_some();
        self.observation = Some(identity);
        self.alpha = alpha;
        let wet_edges = mat.optics && crate::surface::effect("wetness");
        self.quads.clear();
        self.hull_cells = 0;
        self.grains_drawn = 0;
        self.filaments.clear();
        self.connected.clear();
        let focus = !frame.now.distant
            && mat.optics
            && mat.effects & 16 != 0
            && !matches!(mat.quality, 1 | 4)
            && (0.014..0.486).contains(&mat.lighting.sun)
            && mat.lighting.storm < 0.92;
        // The caustic receivers are tied to this observation's fixed
        // bed and view. Interpolated water and the skirts are not. Strip
        // any skirts appended by close_seams before reusing the bed.
        let keep = self.floor_key.take().filter(|(m, f, n)| {
            focus && same_picture && *m == mat && *f == self.frustum && *n <= self.floor.len()
        });
        self.floor.truncate(keep.map_or(0, |(_, _, n)| n));
        let prepare_floor = focus && keep.is_none();
        self.rims.resize(N, [Rim::default(); 4]);
        self.cell.clear();
        let now = &frame.now;
        for (i, s) in now.cells.iter().enumerate() {
            let mut c = *s;
            if let Some(old) = &frame.prev {
                let p = old.cells[i];
                if p.depth > 0. && c.depth > 0. {
                    c.height = lerp(p.height, c.height, alpha);
                    c.depth = lerp(p.depth, c.depth, alpha);
                    c.foam = lerp(p.foam, c.foam, alpha);
                    c.fresh = lerp(p.fresh, c.fresh, alpha);
                    c.mud = lerp(p.mud, c.mud, alpha);
                    for k in 0..2 {
                        c.velocity[k] = lerp(p.velocity[k], c.velocity[k], alpha);
                    }
                }
            }
            c.foam = (c.foam * mat.foam).min(1.);
            self.cell.push(c);
        }
        // Geometry inspection hides the cloud without resetting the
        // history of rising bubbles on a held observation. A new origin
        // or a long gap is still invalidated by Cloud::observe.
        if !now.distant && mat.optics {
            self.observe_air(frame, mat, alpha);
        }
        // Only wet columns read these entries, and every one is replaced.
        let masks = corner_masks(&self.cell);
        for (p, mask) in masks.into_iter().enumerate() {
            if mask != 0 {
                self.join(p % STRIDE, p / STRIDE, mat.style == 3, mask);
            }
        }
        watch.split(Phase::Grid);
        if now.distant {
            self.distant_sheet(mat);
            watch.split(Phase::Surface);
            self.sheet = self.quads.len();
            self.fall(frame, mat, alpha);
            watch.split(Phase::Fall);
            return;
        }
        for i in 0..N {
            let c = self.cell[i];
            let x = i % W;
            let z = i / W;
            let vs = if c.depth > 0. {
                self.rims[i].map(|rim| rim.point)
            } else {
                [[x, z], [x, z + 1], [x + 1, z + 1], [x + 1, z]]
                    .map(|[a, b]| [a as f32, c.height, b as f32])
            };
            if c.frost > 0. {
                let ice = vs.map(|v| {
                    [
                        v[0],
                        if c.depth == 0. {
                            c.height + 0.014
                        } else {
                            v[1] + 0.012
                        },
                        v[2],
                    ]
                });
                if !self.hidden(&ice) {
                    self.quads.push(mat.quad(
                        ice,
                        ice.map(|p| [p[0], p[2]]),
                        6,
                        [c.frost, 0., 0., 0.],
                    ));
                }
            }
            if c.depth == 0. {
                if wet_edges && (c.wet > 0.08 || c.beads != [0; 4]) && c.height < 10. {
                    if let Some((pose, size)) = c.print {
                        self.footprint(mat, i, c, pose, size);
                        continue;
                    }
                    let v = [[x, z], [x, z + 1], [x + 1, z + 1], [x + 1, z]]
                        .map(|[a, b]| [a as f32, c.height + 0.007, b as f32]);
                    if self.hidden(&v) {
                        continue;
                    }
                    let [a, b, d, e] = c.beads;
                    self.quads.push(mat.quad(
                        v,
                        v.map(|p| [p[0], p[2]]),
                        3,
                        [
                            c.wet.max(0.10),
                            c.substrate as f32 / 5.,
                            (a | (b << 4)) as f32 / 255.,
                            (d | (e << 4)) as f32 / 255.,
                        ],
                    ));
                }
                continue;
            }
            if prepare_floor {
                self.floor_light(mat, i, now.cells[i]);
            }
            // Keep the simulation samples and all rim entries. Submersion,
            // foam, banks and the corner of a visible neighbour still use them.
            if self.hidden(&vs) {
                continue;
            }
            // The shader receives one colour per quad. Pack the four shared
            // corner values in its high bits and four readings of composition
            // and current in its low bits. This removes cell boundaries
            // without expanding the mesh or allocating a texture per frame.
            let uv = [[x, z], [x, z + 1], [x + 1, z + 1], [x + 1, z]].map(|p| p.map(|v| v as f32));
            let packed = mat.pool_color(self.rims[i].map(|v| v.air), c);
            if self.contacts.empty()
                || !self
                    .contacts
                    .refine(i, vs, |q, st| self.quads.push(mat.packed(q, st, 0, packed)))
            {
                self.quads.push(mat.packed(vs, uv, 0, packed));
            } else {
                self.hull_cells += 1;
            }
        }
        if focus {
            self.floor_key = Some((mat, self.frustum, self.floor.len()));
        }
        watch.split(Phase::Surface);
        self.sea
            .draw(frame, mat, &self.rims, alpha, self.frustum, &mut self.quads);
        self.crests(frame, mat, alpha);
        self.sheet = self.quads.len();
        watch.split(Phase::Sea);
        self.ledges(frame, mat, alpha, wet_edges);
        watch.split(Phase::Shelves);
        self.fall(frame, mat, alpha);
        watch.split(Phase::Fall);
        if mat.optics {
            self.air(mat, alpha);
            self.suspended(mat, alpha);
        }
        if wet_edges {
            self.banks
                .draw(&self.cell, &self.rims, mat, &mut self.quads);
        }
        self.hanging = self.pendants(&frame.now, mat);
        // Main water and real drops keep priority at a host draw limit.
        self.quads.append(&mut self.filaments);
        watch.split(Phase::Bank);
    }

    fn observe_air(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        let budget = if !crate::surface::effect("bubbles") || eye[1].abs() > 16. {
            0
        } else {
            match mat.quality {
                4 => 24,
                1 => 60,
                2 => 138,
                5 => 448,
                _ => 246,
            }
        };
        self.bubbles.observe(&frame.now, eye, budget);
        let grains = if mat.builtin
            && eye[1].abs() < 16.
            && crate::surface::water_effects().is_some_and(|e| e.underwater && e.sediment)
        {
            match mat.quality {
                4 => 12,
                1 => 24,
                2 => 48,
                5 => 144,
                _ => 88,
            }
        } else {
            0
        };
        self.sediment.observe(&frame.now, grains);
        if mat.effects & 1 != 0 {
            self.bubbles.deposit(&mut self.cell, alpha, mat.foam);
        }
    }

    fn suspended(&mut self, mat: Material, alpha: f32) {
        self.grains_drawn = 0;
        if self.sediment.grains.is_empty() {
            return;
        }
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        for grain in &self.sediment.grains {
            let [x, mut y, z] = mix3(grain.before, grain.p, alpha);
            let c = if let Some([rest, response]) = grain.swell {
                let Some(sea) = self.sea.column(x, z) else {
                    continue;
                };
                y += (sea.height - rest) * response;
                sea
            } else {
                let Some(i) = crate::surf::cell_at(x, z) else {
                    continue;
                };
                self.cell[i]
            };
            if c.depth <= 0. || !(c.height - c.depth..=c.height).contains(&y) {
                continue;
            }
            let [dx, dy, dz] = [eye[0] - x, eye[1] - y, eye[2] - z];
            let d2 = dx * dx + dy * dy + dz * dz;
            if !(0.04..196.).contains(&d2) {
                continue;
            }
            let d = d2.sqrt();
            let radius = ((0.009 + grain.seed * 0.019) * (1. + 0.35 * c.mud)).min(0.005 * d);
            let opacity = (grain.age * 5.).min(1.)
                * ((2.5 - grain.age) * 2.).clamp(0., 1.)
                * (1. - d / 14.)
                * (0.34 + 0.24 * c.mud);
            if opacity < 0.018 {
                continue;
            }
            let corners = billboard(
                [x, y, z],
                [dx, dy, dz],
                (dx * dx + dz * dz).sqrt(),
                d,
                radius,
                1.,
            );
            if self.hidden(&corners) {
                continue;
            }
            // The upper U interval selects the soft suspended-grain path.
            self.filaments.push(mat.quad(
                corners,
                [[2., 0.], [2., 1.], [3., 1.], [3., 0.]],
                7,
                [opacity, c.mud, c.fresh, grain.seed],
            ));
            self.grains_drawn += 1;
        }
    }

    fn air(&mut self, mat: Material, alpha: f32) {
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        for b in &self.bubbles.points {
            if b.burst >= 0.37 {
                continue;
            }
            let [x, y, z] = mix3(b.before, b.p, alpha);
            let dx = eye[0] - x;
            let dy = eye[1] - y;
            let dz = eye[2] - z;
            let flat = dx.hypot(dz);
            let distance = flat.hypot(dy);
            if distance < 0.105 || distance > 27. || b.radius / distance < 0.00085 {
                continue;
            }
            let fade = (b.age * 5. + 0.13).min(1.) * (1. - (distance - 17.).max(0.) * 0.1).max(0.);
            let (corners, ring) = if b.burst > 0. {
                let radius = b.radius * 1.45 + 0.38 * b.burst;
                (
                    [
                        [x - radius, y, z - radius],
                        [x - radius, y, z + radius],
                        [x + radius, y, z + radius],
                        [x + radius, y, z - radius],
                    ],
                    b.burst / 0.37,
                )
            } else {
                let aspect = 1.07 + 0.14 * (b.seed * 38. + b.age * 5.).sin();
                (
                    billboard([x, y, z], [dx, dy, dz], flat, distance, b.radius, aspect),
                    0.,
                )
            };
            if self.hidden(&corners) {
                continue;
            }
            self.quads.push(mat.quad(
                corners,
                [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
                7,
                [fade, ring, (b.radius * 10.).min(1.), b.seed],
            ));
        }
    }

    fn ledges(&mut self, frame: &Frame, mat: Material, alpha: f32, wet_edges: bool) {
        let plan = frame.layout();
        plan.sample(alpha, &mut self.shelf);
        for ((&[x, y, z], c), tile) in frame.now.ledges.iter().zip(&plan.tiles) {
            let rim = tile.corners.map(|i| self.shelf[i]);
            let top = rim.map(|v| v.point);
            let uv = top.map(|p| [p[0], p[2]]);
            if mat.optics && top.iter().all(|p| p[1] < y as f32 + 0.008) {
                // Fine films just darken their support. A distant damp
                // pixel must not displace a jet from the draw budget.
                let near = [x, y, z]
                    .into_iter()
                    .enumerate()
                    .all(|(k, v)| (mat.eye[k] - mat.origin[k] - f64::from(v)).abs() <= 48.);
                if wet_edges && near && !self.hidden(&top) {
                    let wet = (c.depth * 180.).clamp(0.20, 0.92);
                    self.quads.push(mat.quad(top, uv, 3, [wet, 0., 0., 0.]));
                }
                continue;
            }
            // Negative local V is unused by the built-in pool material.
            // Pass the sampled layer depth only when the eye is below
            // the support. The in-water and external UV contracts stay
            // unchanged. The packed time field allows V down to -8.
            let below = mat.builtin && mat.optics && mat.eye[1] < mat.origin[1] + f64::from(y);
            let film = |level: f32| -1. - 6. * (level - y as f32).clamp(0., 1.);
            let air = rim.map(|v| v.air * mat.foam);
            // Side faces extend below the exposed top and may still intersect the view.
            if !self.hidden(&top) {
                let pigment = mat.pool_color(air, *c);
                let uv = if below {
                    top.map(|p| [p[0], film(p[1])])
                } else {
                    uv
                };
                self.quads.push(mat.packed(top, uv, 0, pigment));
            }
            for (edge, [dx, _]) in super::codec::Spill::DIR.into_iter().enumerate() {
                if tile.inside[edge] {
                    continue;
                }
                let a = top[edge];
                let b = top[(edge + 1) % 4];
                let sides = [b, a, [a[0], y as f32, a[2]], [b[0], y as f32, b[2]]];
                if self.hidden(&sides) {
                    continue;
                }
                let foam = [air[(edge + 1) % 4], air[edge]];
                let side_uv = std::array::from_fn(|i| {
                    let p = sides[i];
                    // Both ends of a vertical edge have the same water column.
                    let v = if below {
                        film([b, a, a, b][i][1])
                    } else {
                        p[1] - y as f32
                    };
                    [if dx == 0 { p[0] } else { p[2] }, v]
                });
                self.quads.push(mat.packed(
                    sides,
                    side_uv,
                    0,
                    mat.pool_color([foam[0], foam[0], foam[1], foam[1]], *c),
                ));
            }
        }
    }

    // Samples immediately downstream of a wet edge share a sheet only
    // while they still form a continuous path. Reuse every vertex where
    // two segments meet. A stopped outlet leaves its last drops in flight.
    fn rivulets(&mut self, f: &Frame, mat: Material, alpha: f32) -> Vec<bool> {
        let trails = &f.layout().trails;
        if trails.is_empty() {
            return Vec::new();
        }
        let mut drawn = vec![false; f.now.air.len()];
        let mut start = 0;
        while start < trails.len() {
            let key = trails[start].0;
            let end = start + trails[start..].partition_point(|item| item.0 == key);
            let path = &trails[start..end];
            start = end;
            // The solver groups small spills into 6 or 12 step parcels.
            // A missing release, unlike an intermediate tick, breaks the jet.
            let limit = if f.now.air.len() + f.now.ledges.len() > crate::surf::MAX_AIR * 3 / 4 {
                12
            } else {
                6
            };
            let Some(wet) = f.now.ledges.get(&key.cell) else {
                continue;
            };
            let first = &f.now.air[path[0].2];
            if first.age >= limit
                || (path.len() == 1 && (first.jet < 2 || first.age == 0 || wet.depth < 0.025))
            {
                continue;
            }
            let Some(rim) = f.ledge_top(key.cell, alpha) else {
                continue;
            };
            let [dx, dz] = super::codec::Spill::DIR[key.face];
            let across = |[x, y, z]: [f32; 3], r: f32| {
                let side = [dz as f32 * r, -dx as f32 * r];
                [[x - side[0], y, z - side[1]], [x + side[0], y, z + side[1]]]
            };
            let width = |jet: u8| [0.024, 0.060, 0.128, 0.243][jet.min(3) as usize];
            let w = width(first.jet) * 1.35f32;
            let a = rim[key.face].point;
            let b = rim[(key.face + 1) % 4].point;
            let mut from = [mix3(a, b, 0.5 - w), mix3(a, b, 0.5 + w)];
            let mut last = key.lip();
            let mut age = 0;
            let mut count = 0;
            let mut radius = w;
            for &(_, tick, i) in path {
                let bead = f.now.air[i];
                if tick > age + limit || (count > 0 && tick <= age) {
                    break;
                }
                let to = bead.pos;
                let drift = (to[0] - last[0]).hypot(to[2] - last[2]);
                if drift > 0.12 + 0.33 * f32::from(tick - age)
                    || to[1] > last[1] + 0.018
                    || last[1] - to[1] > 0.22 + 0.9 * f32::from(tick - age)
                {
                    break;
                }
                if count == 0 && path.len() > 1 && path[1].1 > tick + limit {
                    break;
                }
                let r = width(bead.jet) / (1. + 0.54 * bead.speed[1].abs()).sqrt();
                // Reconstruct the arc between measured positions, preserving
                // acceleration even at the longest grouped release interval.
                let span = tick - age;
                let seconds = f32::from(span) * crate::surf::DT;
                let pieces = span.div_ceil(3).max(1);
                for part in 1..=pieces {
                    let t = f32::from(part) / f32::from(pieces);
                    let mut p = mix3(last, to, t);
                    p[1] += 0.5 * 9.81 * f.now.gravity * seconds * seconds * t * (1. - t);
                    let dest = across(p, lerp(radius, r, t));
                    let points = [from[0], dest[0], dest[1], from[1]];
                    // Walk through a hidden span. The first visible piece must start
                    // at its predecessor's true endpoint even if the lip is behind us.
                    from = dest;
                    if self.hidden(&points) {
                        continue;
                    }
                    let uv =
                        std::array::from_fn(|n| [if n < 2 { 2. } else { 3. }, points[n][1] * 0.25]);
                    self.quads.push(mat.quad(
                        points,
                        uv,
                        1,
                        [
                            1.,
                            f.now.gravity / 1.5,
                            0.19 + 0.19 * bead.jet as f32,
                            key.cell[1] as f32 / 176.,
                        ],
                    ));
                }
                radius = r;
                last = to;
                age = tick;
                count += 1;
                drawn[i] = true;
            }
        }
        drawn
    }

    fn fall(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        let now = &frame.now;
        self.tracks.clear();
        self.tracks.resize(TRACK * LANES, None);
        let previous = &frame.layout().previous;
        for d in &now.air {
            if d.lane == FREE {
                continue;
            }
            let key = d.lane as usize * TRACK + d.age as usize;
            let pos = match previous.get(key) {
                Some(Some(old)) => mix3(*old, d.pos, alpha),
                _ => d.pos,
            };
            self.tracks[key] = Some(Thread {
                pos,
                jet: d.jet,
                age: d.age,
                linked: d.linked,
            });
        }
        if let Some(p) = now.mouth {
            for lane in 0..LANES {
                let Some(first) = self.tracks[lane * TRACK + 1] else {
                    continue;
                };
                let pos = [first.pos[0], p[1], p[2]];
                self.tracks[lane * TRACK] = Some(Thread {
                    linked: true,
                    pos,
                    age: 0,
                    jet: first.jet,
                });
            }
        }
        // Stitch neighbouring jets along a common moving edge. After a rock
        // separates the paths, there is no neighbour and this seam tears.
        let phase = (now.step % 8192) as f32
            - (1. - alpha) * frame.prev.as_ref().map_or(0, |p| now.step - p.step) as f32;
        // The right side of one jet and the left side of the next
        // oscillate on the same seam. Reuse only the periodic offset.
        // Position, width, breaks and the impact hem remain independent.
        let fray = mat.optics
            && mat.builtin
            && mat.style == 2
            && mat.effects & 2 != 0
            && !now.distant
            && !matches!(mat.quality, 1 | 4);
        // A free edge reaches at most 1.46 * (0.55 + 0.56 + 0.32 * 1.64)
        // blocks from its centre, plus 1.46 * (0.72 + 0.23 * 1.64)
        // for a filament. A shared edge moves less. All keep the same Y.
        // The lip and the landing get their own exact quad tests below.
        let envelope = self
            .frustum
            .map(|f| f.expanded(if fray { 4.25 } else { 2.5 }, 0.));
        let mut previous = [(0u8, 0_f32); TRACK];
        let mut edge = |d: Thread, lane: usize, right: bool| {
            let other = if right {
                (lane + 1 < LANES).then_some(lane + 1)
            } else {
                lane.checked_sub(1)
            };
            let sign = if right { 1. } else { -1. };
            let seam = lane as f32 + if right { 1. } else { 0. };
            let age = d.age as f32;
            let spread = (age * 0.012).min(1.);
            let saved = &mut previous[d.age as usize];
            let f = if !right && saved.0 == lane as u8 + 1 {
                saved.1
            } else {
                let v = ((age - phase) * 0.21 + seam * 4.62).sin() * 0.42
                    + ((age - phase) * 0.067 + seam * 2.056).cos()
                    + ((age - phase) * 0.48 + seam * 1.35).cos() * 0.22;
                if right {
                    *saved = (lane as u8 + 2, v);
                }
                v
            };
            let mut pos = d.pos;
            let mut spray = None;
            if let Some(other) = other.and_then(|n| self.tracks[n * TRACK + d.age as usize])
                && (other.pos[0] - pos[0]).abs() < 2.55
                && (other.pos[2] - pos[2]).abs() < 2.7
            {
                pos = mix3(pos, other.pos, 0.5);
                // The shared edge joins the two paths horizontally. At
                // impact its neighbour still points to the last airborne
                // sample. Averaging that height used to lift the hem.
                pos[1] = d.pos[1];
                pos[0] += 0.21 * spread * f;
                pos[2] += 0.19 * spread * f;
            } else {
                let width = (d.jet as f32 / 8.).clamp(0.14, 1.46);
                let pinch = 1. / (1. + 0.014 * age).sqrt();
                pos[0] += sign * width * (0.55 * pinch + 0.56 * spread + 0.32 * spread * f);
                pos[2] += spread * f * 0.43 * width;
                // Follow the actual deflected path. The same moving fold
                // that widens the core carries a little water out of plane.
                if fray && d.age > 4 && width > 0.2 {
                    let radius = spread * width * (0.72 + 0.23 * f);
                    spray = Some([
                        pos[0] + sign * radius,
                        pos[1],
                        pos[2] + radius * (0.34 + 0.38 * f),
                    ]);
                }
            }
            if age == 0. {
                pos[2] -= 0.83 * (d.jet as f32 / 8.).min(1.);
            }
            CurtainEdge { seam: pos, spray }
        };
        let mut plume = None;
        for lane in 0..LANES {
            let path = &self.tracks[lane * TRACK..(lane + 1) * TRACK];
            let end = path.iter().rposition(Option::is_some).unwrap_or(0);
            if end == 0 || now.discharge == 0 {
                continue;
            }
            let u = lane as f32;
            // The built-in Realistic fall uses the otherwise constant alpha
            // byte for this thread's landing. Reserve 255 for missing data.
            let landing = if mat.optics && mat.builtin && mat.style == 2 {
                now.landings
                    .as_ref()
                    .and_then(|p| p[lane])
                    .map_or(1., |hit| ((hit.pos[1] + 16.) / 192.).clamp(0., 254. / 255.))
            } else {
                1.
            };
            let mut edges = |d| [edge(d, lane, false), edge(d, lane, true)];
            let mut segment = |top: [CurtainEdge; 2], bottom: [CurtainEdge; 2], jet: u8| {
                // Height is the vertical texture coordinate. Neighbours
                // use the same value even as the water accelerates.
                let params = [
                    landing,
                    now.gravity / 1.5,
                    jet as f32 / 15.,
                    now.mouth.map_or(1., |p| p[1] / 176.),
                ];
                let sheet = |v: [[f32; 3]; 4], x: f32| {
                    if self.frustum.as_ref().is_some_and(|f| f.excludes(&v)) {
                        return None;
                    }
                    let uv = std::array::from_fn(|k| [x + u8::from(k >= 2) as f32, v[k][1] * 0.25]);
                    Some(mat.quad(v, uv, 1, params))
                };
                let v = [top[0].seam, bottom[0].seam, bottom[1].seam, top[1].seam];
                if let Some(q) = sheet(v, u) {
                    self.quads.push(q);
                }
                if fray {
                    for side in 0..2 {
                        // Never carry a wisp across an obstruction, a
                        // shared edge, or the junction of two lanes.
                        if let (Some(a), Some(b)) = (top[side].spray, bottom[side].spray)
                            && self.filaments.len() < TRACK
                            && let Some(q) = sheet(
                                [top[side].seam, bottom[side].seam, b, a],
                                8. + u * 4. + side as f32 * 2.,
                            )
                        {
                            self.filaments.push(q);
                        }
                    }
                }
            };
            // The bottom edge of a segment becomes the exact top edge of
            // its successor. A disconnect starts a new strip immediately.
            let mut points = path[..=end].iter().flatten().copied();
            let Some(mut a) = points.next() else {
                continue;
            };
            let mut rim = None;
            if a.age == 0
                && let Some(p) = now.mouth
            {
                let mut lip = a;
                lip.pos[2] -= 1.72;
                lip.pos[1] = p[1] - 0.095;
                let next = edges(a);
                segment(edges(lip), next, a.jet);
                rim = Some(next);
            }
            for b in points {
                // Both ends must be outside the same enlarged plane.
                // On re-entry, reconstruct the last hidden endpoint so
                // the first visible segment still starts at its true rim.
                rim = if b.linked
                    && (now.distant || b.age == a.age + 1)
                    && !envelope.is_some_and(|f| f.excludes(&[a.pos, b.pos]))
                {
                    let top = rim.unwrap_or_else(|| edges(a));
                    let next = edges(b);
                    segment(top, next, b.jet);
                    Some(next)
                } else {
                    None
                };
                a = b;
            }
            if let Some(last) = path[end]
                && let Some(i) = crate::surf::cell_at(last.pos[0], last.pos[2])
            {
                // Terminate a thread at the first elevated pool it can
                // reach in one step. The lower pool can be far below it.
                let [x, y, z] = last.pos.map(|v| v.floor() as i32);
                let h = (y - 4..=y)
                    .rev()
                    .find_map(|k| now.ledges.get(&[x, k, z]))
                    .map_or(self.cell[i].height, |c| c.height);
                let reach = 0.22 + 0.05 * (1. + 9.81 * now.gravity * (last.age as f32 + 1.) * 0.05);
                if last.pos[1] - h < reach.min(4.1) && last.pos[1] + 1. >= h {
                    let mut end = last;
                    end.pos[1] = h - 0.09;
                    segment(rim.unwrap_or_else(|| edges(last)), edges(end), end.jet);
                    if lane == LANES / 2 {
                        plume = Some(end.pos);
                    }
                }
            }
        }
        let spray = !mat.optics || mat.effects & 2 != 0;
        self.clouds = 0;
        self.mist_quads = 0;
        if mat.optics && crate::surface::effect("mist") && now.discharge >= 2 {
            let low = matches!(mat.quality, 1 | 4);
            let time = phase * crate::surf::DT;
            for cloud in mist::locate(now, plume, low) {
                if cloud.layers == 0 || cloud.force < 0.035 {
                    continue;
                }
                self.clouds += 1;
                let [x, y, z] = cloud.at;
                let dx = mat.eye[0] - mat.origin[0] - f64::from(x);
                let dz = mat.eye[2] - mat.origin[2] - f64::from(z);
                let norm = dx.hypot(dz).max(0.001);
                let force = cloud.force;
                let drift = now.mouth.map_or(0., |p| (x - p[0]) * 0.15).clamp(-1.5, 1.5);
                let wind = now.airflow.as_ref().map_or([0.; 2], |w| w.over(x, z));
                for k in 0..cloud.layers {
                    let f = k as f32 + cloud.lane as f32 * 0.17;
                    let phase = time * 0.47 + f * 2.54;
                    // Rock sends a tighter plume upwards. As the haze
                    // rises, crosswind carries the upper wisps farther.
                    let lift = 0.93 + 0.57 * (f * 2.).sin() + 0.21 * phase.sin();
                    let age = lift * 0.15 * force;
                    let width = if cloud.rock { 0.72 } else { 1. };
                    let radius = force.sqrt() * width;
                    let px = x
                        + (f * 1.62).sin() * 3.45 * radius
                        + drift * (1.15 + 0.55 * phase.sin()) * force
                        + wind[0] * age;
                    let pz = z
                        + ((f * 2.54).cos() * 1.9 + 1.4 + 0.21 * phase.cos()) * radius
                        + wind[1] * age;
                    let py = y + lift * force / width;
                    let r = (1.63 + 0.27 * (f * 0.96).cos()) * radius.max(0.23);
                    let a = (dz / norm) as f32 * r * 1.64;
                    let b = (dx / norm) as f32 * r * 1.64;
                    let h = r * 1.15;
                    let strip = [
                        [px - a, py + h, pz + b],
                        [px - a, py - h, pz + b],
                        [px + a, py - h, pz - b],
                        [px + a, py + h, pz - b],
                    ];
                    if self.hidden(&strip) {
                        continue;
                    }
                    self.mist_quads += 1;
                    self.quads.push(mat.quad(
                        strip,
                        [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
                        5,
                        [
                            f / 8.,
                            if mat.lit_mist & (1 << cloud.lane) != 0 {
                                1.
                            } else {
                                0.
                            },
                            force.min(1.),
                            1.,
                        ],
                    ));
                }
            }
        }
        let skip = match mat.quality {
            4 => 5,
            1 => 3,
            2 => 2,
            _ => 1,
        };
        let lag = frame
            .prev
            .as_ref()
            .map_or(0., |p| (now.step - p.step) as f32 * 0.05);
        let joined = self.rivulets(frame, mat, alpha);
        for (i, d) in now.air.iter().enumerate() {
            if joined.get(i) == Some(&true) || self.connected.get(i) == Some(&true) {
                continue;
            }
            let trickle = d.lane != FREE && now.discharge == 0;
            if !trickle && (d.lane != FREE || (d.jet < 2 && (!spray || i % skip != 0))) {
                continue;
            }
            let dx = mat.eye[0] - mat.origin[0] - f64::from(d.pos[0]);
            let dz = mat.eye[2] - mat.origin[2] - f64::from(d.pos[2]);
            let norm = dx.hypot(dz).max(0.001);
            let jet = if trickle { 1 } else { d.jet.min(3) };
            let scale = [0.019, 0.049, 0.112, 0.184][jet as usize];
            let a = (dz / norm) as f32 * scale;
            let b = (dx / norm) as f32 * scale;
            // All detached parcels between two observations move together
            // with the curtain. Reverse just the last fraction of a step.
            let dt = (lag * (1. - alpha)).min(0.10);
            let speed = if trickle {
                [0., -1. - now.gravity * 9.81 * d.age as f32 * 0.05, 0.]
            } else {
                d.speed
            };
            let [x, y, z] = std::array::from_fn(|k| d.pos[k] - speed[k] * dt);
            let stretch = if jet >= 2 { 0.027 } else { 0.005 };
            let dir = if speed[1] > 0. { 1. } else { -1. };
            let [sx, sy, sz] = speed.map(|v| v * stretch * dir);
            let h = scale * 1.23 + sy;
            let corners = [
                [x - a + sx, y + h, z + b + sz],
                [x - a - sx, y - h, z + b - sz],
                [x + a - sx, y - h, z - b - sz],
                [x + a + sx, y + h, z - b + sz],
            ];
            if self.hidden(&corners) {
                continue;
            }
            self.quads.push(mat.quad(
                corners,
                [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
                2,
                [1., jet as f32 / 3., (speed[1].abs() / 32.).min(1.), 1.],
            ));
        }
    }
}
pub fn stage(host: &dyn ClientHost, e: &mut RenderLevelStageEvent<'_>) {
    if e.stage != RenderLevelStage::AfterOpaqueBlocks {
        return;
    }
    let Ok(mut c) = CLIENT.try_lock() else {
        return;
    };
    let Client {
        frame,
        pipeline,
        light,
        drift_pipeline,
        optics,
        replacement,
        mesh,
        terrain,
        submitted,
    } = &mut *c;
    *submitted = 0;
    mesh.veil.reset();
    mesh.luminous = 0;
    mesh.lagoon = false;
    let enabled = crate::surface::effect("optics");
    let shader = if enabled {
        replacement.or(*pipeline)
    } else {
        *pipeline
    };
    let (Some(f), Some(handle)) = (frame.as_ref(), shader) else {
        return;
    };
    let [x, y, z] = f.now.origin;
    let elapsed = f.at.elapsed().as_secs_f32();
    let eye = e.view.camera;
    let limit = if f.now.distant { 1088. } else { 300. };
    // Only the built-in shader implements the per-fragment terrain test.
    let depth_guard = f.now.distant
        && replacement.is_none()
        && terrain.is_some_and(|site| site.needs_depth(&f.now));
    if (!f.frozen && elapsed > 4.)
        || (eye[0] - f64::from(x)).abs() > limit
        || (eye[2] - f64::from(z)).abs() > limit
        || (f.now.distant && !depth_guard && !terrain.is_some_and(|site| site.visible(&f.now)))
    {
        let _ = crate::surface::shoreline(None);
        return;
    }
    // The fallback renderer shares the same vertices with optics off.
    // External materials keep their previous geometry contract.
    mesh.sea.active = if replacement.is_none() {
        mesh.sea.coverage(&f.now)
    } else {
        [0; W]
    };
    let Some((style, quality, effects, sun, storm)) =
        crate::surface::shoreline(Some(crate::terrain::Area {
            reach: mesh.sea.active,
            water_y: y - 1,
            min: [x, y + crate::surf::MIN_BED, z],
            max: [x + W as i32 - 1, y + crate::surf::MAX_BED, z + H as i32 - 1],
            lip: f
                .now
                .mouth
                .map(|p| std::array::from_fn(|i| f.now.origin[i] + p[i].floor() as i32)),
        }))
    else {
        return;
    };
    let usage = e.draw.usage();
    let capacity = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    if capacity == 0 {
        return;
    }
    let mat = Material {
        optics: enabled,
        depth_guard,
        builtin: replacement.is_none(),
        origin: f.now.origin.map(f64::from),
        foam: optics.as_ref().map_or(1., |m| m.foam),
        lit_mist: {
            let lit = |[x, y, z]: [f32; 3]| light.sunlit([x, y + 1.25, z], sun);
            if let Some(hits) = f.now.landings {
                hits.iter().enumerate().fold(0u8, |m, (k, hit)| {
                    m | (u8::from(hit.is_some_and(|v| lit(v.pos))) << k)
                })
            } else {
                u8::from(f.now.impact.is_some_and(lit))
            }
        },
        flags: optics.as_ref().map_or(0, |m| {
            let code = |f: f32| {
                if f < 0.25 {
                    1
                } else if f < 0.75 {
                    2
                } else if f > 1.25 {
                    3
                } else {
                    0
                }
            };
            code(m.reflection) + 4 * code(m.clarity)
        }),
        eye,
        style,
        quality,
        effects,
        lighting: Lighting::new(sun, storm),
    };
    let dt = f.prev.as_ref().map_or(1, |p| f.now.step - p.step);
    mesh.frustum = if replacement.is_none() && !f.now.distant {
        Frustum::current(host, &e.view, mat.origin)
    } else {
        None
    };
    mesh.contacts
        .observe(mat.origin, !f.now.distant && mat.builtin, &f.now.cells);
    mesh.assemble(f, mat, (elapsed * 20. / dt as f32).min(1.));
    let mut watch = Watch::new();
    let n = mesh.quads.len().min(capacity);
    if n > 0 {
        let mut start = 0;
        let boundary = mesh.sheet.min(n);
        if enabled
            && !f.now.distant
            && replacement.is_none()
            && boundary > 0
            && let Some(lit) = light.prepare(
                e,
                &f.now,
                f.prev.as_ref(),
                mesh.alpha,
                optics.as_ref(),
                quality,
                sun,
                mesh.sea.active,
                &mesh.contacts,
                |data| {
                    if style != 3 {
                        mesh.sea.slopes(data);
                    }
                },
            )
        {
            mesh.close_seams(mat, &light.fringe.samples);
            watch.split(Phase::Prepare);
            let remaining = mesh.floor.len().min(capacity - n);
            if remaining > 0 {
                let _ = e.draw.pipeline_quads(lit, &mesh.floor[..remaining]);
            }
            if e.draw.pipeline_quads(lit, &mesh.quads[..boundary]).is_ok() {
                start = boundary;
                *submitted += boundary;
                mesh.luminous = light.luminous;
                mesh.lagoon = true;
            }
        }
        if start < n && e.draw.pipeline_quads(handle, &mesh.quads[start..n]).is_ok() {
            *submitted += n - start;
        }
        watch.split(Phase::Submit);
        if enabled && !f.now.distant {
            let look = drift::Look {
                alpha: mesh.alpha,
                voxel: style == 3,
                rings: effects & 32 != 0,
                sun,
                storm,
            };
            mesh.drift.draw(e, *drift_pipeline, look, |x, z| {
                let index = crate::surf::cell_at(x, z)?;
                let c = mesh.cell[index];
                if c.depth <= 0. || c.frost > 0.45 {
                    return None;
                }
                mesh.contacts
                    .level(index, mesh.rims[index].map(|v| v.point), x, z)
            });
            if !matches!(quality, 1 | 4)
                && replacement.is_none()
                && let Some(handle) = *drift_pipeline
                && crate::surface::effect("mist")
                && mesh
                    .at_eye(f, eye)
                    .is_none_or(|h| eye[1] >= mat.origin[1] + f64::from(h))
            {
                let time = ((f.now.step % 72_000) as f32 - (1. - mesh.alpha) * dt as f32)
                    * crate::surf::DT;
                mesh.weather(e, handle, &f.now, mat, time);
            }
        }
        watch.split(Phase::Spray);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn perched_film_and_diagonal_water_do_not_pull_the_pool_up_a_wall() {
        let mut m = Mesh {
            rims: vec![[Rim::default(); 4]; N],
            cell: vec![Sample::default(); N],
            ..Mesh::default()
        };
        m.cell[0] = Sample {
            height: 0.,
            depth: 2.,
            ..Sample::default()
        };
        m.cell[1] = Sample {
            height: 4.002,
            depth: 0.0625,
            foam: 1.,
            ..Sample::default()
        };
        m.cell[W + 1] = Sample {
            height: 0.4,
            depth: 1.,
            ..Sample::default()
        };
        m.join(1, 1, false, corner_masks(&m.cell)[STRIDE + 1]);
        let pool = m.rims[0][2];
        let shelf = m.rims[1][1];
        let back = m.rims[W + 1][0];
        assert_eq!(pool.point, [1., 0.018, 1.]);
        assert_eq!(pool.air, 0.);
        assert!(shelf.point[1] > 4. && shelf.air > 0.99);
        assert!(back.point[1] > 0.4);
        // Flood the fourth cell. The pools now share the real corner.
        m.cell[W] = Sample {
            height: 0.12,
            depth: 2.,
            ..Sample::default()
        };
        m.join(1, 1, false, corner_masks(&m.cell)[STRIDE + 1]);
        assert_eq!(m.rims[0][2].point, m.rims[W + 1][0].point);
        assert_eq!(m.rims[0][2].point, m.rims[W][3].point);
        assert_eq!(m.rims[1][1].point, shelf.point);
        assert!(m.rims[0][2].point[1] < 0.3);
    }
    #[test]
    fn diving_through_a_plume_shortens_visibility_only_within_water() {
        let mut p = Picture {
            landings: None,
            airflow: None,
            hanging: Vec::new(),
            sea: None,
            distant: false,
            gravity: 1.,
            discharge: 3,
            origin: [-16, 63, -12],
            step: 0,
            cells: vec![
                Sample {
                    depth: 4.,
                    fresh: 1.,
                    ..Default::default()
                };
                N
            ],
            color: [[0.; 4]; super::super::codec::SWATCHES],
            celsius: [5.; super::super::codec::TEMPERATURES],
            vapor: [0; super::super::codec::SWATCHES],
            air: Vec::new(),
            ledges: Default::default(),
            mouth: None,
            impact: None,
        };
        let mut fx = crate::surface::WaterEffects {
            underwater: true,
            depth: true,
            algae: true,
            sediment: true,
            mud: true,
        };
        let pos = [-14., 62., -10.];
        let plane = [[2., 0., 2.], [2., 0., 3.], [3., 1., 3.], [3., 1., 2.]];
        let h = plane_at(plane, 2.25, 2.8);
        assert_eq!(h, Some(0.25));
        assert_eq!(plane_at(plane, 2.75, 2.2), Some(0.75));
        assert_eq!(plane_at(plane, 1.99, 2.5), None);
        let eye = [-13.75, 63.18, -9.2];
        assert!(underwater(&p, eye, fx, None).is_none());
        assert!(underwater(&p, eye, fx, h).is_some());
        assert!(underwater(&p, [-13.75, 63.26, -9.2], fx, h).is_none());
        let clear = underwater(&p, pos, fx, None).unwrap();
        let high = [-13.75, 126.15, -9.25];
        p.ledges.insert(
            [2, 63, 2],
            Sample {
                depth: 0.5,
                height: 63.5,
                fresh: 1.,
                mud: 0.5,
                ..Default::default()
            },
        );
        let shelf = underwater(&p, high, fx, None).unwrap();
        assert!(shelf.1 < clear.1);
        for y in [100., 125.99, 126.51, f64::NAN] {
            assert!(underwater(&p, [high[0], y, high[2]], fx, None).is_none());
        }
        p.color[0] = [1., 0., 0., 0.];
        let bloom = underwater(&p, pos, fx, None).unwrap();
        assert!(bloom.1 < clear.1 / 2. && bloom.0[2] < clear.0[2]);
        fx.algae = false;
        assert_eq!(underwater(&p, pos, fx, None), Some(clear));
        p.celsius[0] = 45.;
        assert_eq!(underwater(&p, high, fx, None), Some(shelf));
        assert!(underwater(&p, pos, fx, None).unwrap().1 < clear.1);
        for outside in [[-17., 62., -10.], [-14., 58., -10.], [-14., 64., -10.]] {
            assert!(underwater(&p, outside, fx, None).is_none());
        }
    }
    #[test]
    fn shared_faces_match_direct_search_at_every_corner_including_dry_borders() {
        let mut m = Mesh {
            cell: vec![Sample::default(); N],
            rims: vec![[Rim::default(); 4]; N],
            ..Mesh::default()
        };
        let mut seed = 31337u32;
        for level in [0, 1, 3, 7, 9] {
            for c in &mut m.cell {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *c = Sample {
                    height: ((seed >> 16) & 31) as f32 * 0.125,
                    depth: if (seed & 7) < level {
                        0.
                    } else {
                        ((seed >> 8) & 63) as f32 / 16.
                    },
                    velocity: [((seed >> 14) & 7) as f32 - 2., -0.75],
                    foam: (seed >> 24) as f32 / 255.,
                    ..Default::default()
                };
            }
            let masks = corner_masks(&m.cell);
            for voxel in [false, true] {
                m.rims.fill([Rim::default(); 4]);
                for (p, mask) in masks.into_iter().enumerate() {
                    if mask != 0 {
                        m.join(p % STRIDE, p / STRIDE, voxel, mask);
                    }
                }
                let fast = m.rims.clone();
                m.rims.fill([Rim::default(); 4]);
                for z in 0..=H {
                    for x in 0..=W {
                        m.join_components(x, z, voxel);
                    }
                }
                for (a, b) in fast.iter().flatten().zip(m.rims.iter().flatten()) {
                    assert_eq!(a.point, b.point);
                    assert_eq!(a.air, b.air);
                }
            }
        }
    }

    #[test]
    fn wet_crest_narrows_but_the_eye_never_drops_through_a_leaning_face() {
        let mut mesh = Mesh {
            cell: vec![Sample::default(); N],
            rims: vec![[Rim::default(); 4]; N],
            ..Mesh::default()
        };
        for z in 1..=3 {
            for x in 2..=6 {
                let c = &mut mesh.cell[z * W + x];
                c.height = if x == 4 { 0.54 } else { 0. };
                c.depth = c.height + 2.;
            }
        }
        for voxel in [false, true] {
            for (k, mask) in corner_masks(&mesh.cell).into_iter().enumerate() {
                if mask != 0 {
                    mesh.join(k % STRIDE, k / STRIDE, voxel, mask);
                }
            }
            let i = 2 * W + 4;
            let left = mesh.rims[i][0].point;
            let right = mesh.rims[i][3].point;
            assert_eq!(left, mesh.rims[i - 1][3].point);
            assert_eq!(right, mesh.rims[i + 1][0].point);
            if voxel {
                assert_eq!((left[0], right[0]), (4., 5.));
            } else {
                assert!(right[0] - left[0] < 0.76 && left[0] < 4.25 && right[0] > 4.75);
                assert!((left[1] - 0.288).abs() < 1e-5);
            }
            let mut last: Option<f32> = None;
            for j in 0..=300 {
                let x = 3. + j as f32 / 100.;
                let h = mesh.sheet_level(2 * W + x as usize, x, 2.5).unwrap();
                if let Some(prev) = last {
                    assert!((h - prev).abs() < 0.01);
                }
                last = Some(h);
            }
        }
        for c in &mut mesh.cell {
            c.height = 0.;
        }
        mesh.join(4, 2, false, 0xff);
        assert_eq!(mesh.rims[2 * W + 4][0].point, [4., 0.018, 2.]);
    }

    #[test]
    fn small_currents_survive_both_signs_without_changing_extension_data() {
        let (_, mat) = water_scene();
        let air = [0., 0.125, 0.75, 1.];
        let c = Sample {
            velocity: [0.04, -0.04],
            mud: 0.7,
            fresh: 0.25,
            ..Sample::default()
        };
        let old = water_color(air, c.fresh, c.mud, c.velocity);
        let new = mat.pool_color(air, c);
        assert_eq!(new & 0x0707, 0x0402);
        assert_eq!(new & !0x0707, old & !0x0707);
        for m in [
            Material {
                builtin: false,
                ..mat
            },
            Material {
                optics: false,
                ..mat
            },
            Material { style: 3, ..mat },
        ] {
            assert_eq!(m.pool_color(air, c), old);
        }
        let still = Sample {
            velocity: [0.019, -0.019],
            ..c
        };
        assert_eq!(mat.pool_color(air, still) & 0x0707, 0x0303);
    }

    #[test]
    fn joined_interior_matches_the_component_solver_and_color_wire() {
        let mut mesh = Mesh {
            rims: vec![[Rim::default(); 4]; N],
            cell: vec![Sample::default(); N],
            ..Mesh::default()
        };
        let ids = [W + 1, 1, 0, W];
        for step in 0..256 {
            for (k, &id) in ids.iter().enumerate() {
                let n = (step * (k + 2) + k * 17) as f32;
                mesh.cell[id] = Sample {
                    height: (n % 384.) / 512.,
                    depth: 1. + (n % 57.) / 16.,
                    velocity: [(n - 113.) * 0.05, (n % 210.) * -0.06],
                    foam: (n % 256.) / 255.,
                    ..Default::default()
                };
            }
            for voxel in [true, false] {
                mesh.join(1, 1, voxel, corner_masks(&mesh.cell)[STRIDE + 1]);
                let expected = mesh.rims[W + 1][0];
                mesh.join_components(1, 1, voxel);
                for (k, &id) in ids.iter().enumerate() {
                    let v = mesh.rims[id][k];
                    assert_eq!(v.point, expected.point);
                    assert_eq!(v.air, expected.air);
                }
            }
            let air = ((step >> 3) as f32) / 31.;
            let mix = (step & 7) as f32;
            let packed = water_color([air; 4], mix / 7., mix / 7., [mix - 3.; 2]);
            assert_eq!(packed.to_be_bytes(), [step as u8; 4]);
        }
    }

    // A deterministic, solver-fed CPU benchmark. Compare the entire emitted
    // stream before comparing duration. No engine drawing or frame cap here.
    #[test]
    #[ignore = "run in an optimized build on an idle machine with --nocapture"]
    fn profile_water_mesh() {
        use crate::surf::{Column, Pool, UNIT};
        use std::hash::{DefaultHasher, Hash, Hasher};
        use std::hint::black_box;

        let bed = (0..N).map(|i| {
            let x = i % W;
            let z = i / W;
            let bottom = if (x < 3 || x >= W - 3) && z < H / 2 {
                (i % 4) as i32
            } else {
                -3 - (z / 11) as i32
            };
            Column {
                bed: bottom,
                mass: (-bottom).max(0) * UNIT,
                ..Default::default()
            }
        });
        let mut pool = Pool::new(bed.collect());
        pool.feed = Some([16, 112, 1]);
        let mut state = super::super::Shore::new([-16, 63, -12], pool);
        let (mut frame, mut mat) = water_scene();
        let mut mesh = Mesh::default();
        mat.eye = [8.5, 65., 18.5];
        for step in 1..=480 {
            state.pool.tick_with(|[x, y, z]| {
                (225..=410).contains(&step)
                    && (11..=21).contains(&x)
                    && (61..=62).contains(&y)
                    && (2..=10).contains(&z)
            });
            assert_eq!(state.pool.error(), 0);
            if ![222, 225, 405, 408, 477, 480].contains(&step) {
                continue;
            }
            let next = picture(&super::super::codec::snapshot(&state)).unwrap();
            frame.prev = Some(std::mem::replace(&mut frame.now, next));
            frame.layout.take();
            if ![225, 408, 480].contains(&step) {
                continue;
            }
            let mut hash = DefaultHasher::new();
            let mut count = 0usize;
            for pass in 0..3 {
                mat.style = 1 + pass;
                mat.optics = pass != 1;
                for n in 0..=16 {
                    mesh.assemble(&frame, mat, n as f32 / 16.);
                    for batch in [&mesh.floor, &mesh.quads] {
                        batch.len().hash(&mut hash);
                        count += batch.len();
                        for q in batch {
                            q.color.hash(&mut hash);
                            for v in q.uv.iter().flatten() {
                                v.to_bits().hash(&mut hash);
                            }
                            for v in q.corners.iter().flatten() {
                                v.to_bits().hash(&mut hash);
                            }
                        }
                    }
                    mesh.sheet.hash(&mut hash);
                }
            }
            mat.style = 1;
            mat.optics = true;
            // Exercise both one draw per packet and a typical sequence
            // of eight interpolated draws. Include layout construction.
            for refresh in [1, 8, 0] {
                let start = std::time::Instant::now();
                for i in 0..512 {
                    if refresh != 0 && i % refresh == 0 {
                        frame.layout.take();
                    }
                    let alpha = ((i * 19) % 64) as f32 / 63.;
                    mesh.assemble(black_box(&frame), mat, alpha);
                    black_box(&mesh);
                }
                println!(
                    "Cove step={step} quads={count} digest={:016x} mean_ns={} refresh={refresh}",
                    hash.finish(),
                    start.elapsed().as_nanos() / 512
                );
            }
        }
    }

    pub(super) fn water_scene() -> (Frame, Material) {
        let make = |y: f32| Picture {
            landings: None,
            airflow: None,
            hanging: Vec::new(),
            sea: None,
            distant: false,
            gravity: 1.,
            discharge: 3,
            origin: [-16, 63, -12],
            step: 30,
            color: [[0.; 4]; super::super::codec::SWATCHES],
            celsius: [15.; super::super::codec::TEMPERATURES],
            vapor: [0; super::super::codec::SWATCHES],
            cells: vec![
                Sample {
                    height: y,
                    depth: 1.,
                    ..Default::default()
                };
                N
            ],
            air: vec![],
            ledges: Default::default(),
            mouth: None,
            impact: None,
        };
        let f = Frame {
            now: make(0.),
            prev: Some(make(-0.5)),
            at: Instant::now(),
            frozen: false,
            layout: Default::default(),
        };
        let mat = Material {
            optics: true,
            depth_guard: false,
            builtin: true,
            origin: f.now.origin.map(f64::from),
            eye: [3., 70., 2.],
            style: 1,
            quality: 0,
            effects: 63,
            lighting: Lighting::new(0.24, 0.),
            foam: 1.,
            flags: 0,
            lit_mist: 0,
        };
        (f, mat)
    }
    #[test]
    fn a_wave_crossing_the_exterior_level_has_no_folded_face_or_dry_skirt() {
        let (f, mat) = water_scene();
        let mut m = Mesh::default();
        m.assemble(&f, mat, 1.);
        m.floor.clear();
        let mut contact = [[0.; 4]; super::super::fringe::COUNT];
        let i = N - W;
        let base = m.cell[i].height;
        contact[0] = [-0.125, 0., 0.5, 0.7];
        m.close_seams(mat, &contact);
        assert_eq!(m.floor.len(), 1);
        let p = m.floor[0].corners;
        assert!(p.iter().all(|v| v[2] == mat.origin[2] + H as f64));
        assert_eq!(p[2][1], mat.origin[1] - 0.125);
        m.floor.clear();
        m.rims[i][1].point[1] = -0.25;
        m.rims[i][2].point[1] = 0.;
        m.close_seams(mat, &contact);
        assert_eq!(m.floor.len(), 2);
        assert_eq!(m.floor[0].corners[1], m.floor[1].corners[0]);
        assert_eq!(m.floor[1].corners[0][0], mat.origin[0] + 0.5);
        assert_eq!(m.cell[i].height, base);
        m.cell[i].depth = 0.;
        m.floor.clear();
        m.close_seams(mat, &contact);
        assert!(m.floor.is_empty());
    }

    #[test]
    fn the_lip_uses_live_positions_without_optics_and_tears_across_a_missing_step() {
        let (mut f, mut mat) = water_scene();
        mat.optics = false;
        f.prev = None;
        let mut mesh = Mesh::default();
        for row in 10..12 {
            for (age, y) in [(1, 0.1), (2, 0.17), (4, 0.25)] {
                f.now.air.push(Bead {
                    age,
                    pos: [11. + age as f32 * 0.14, y, row as f32 + 0.5],
                    crest: Some(crate::breaker::Front {
                        cell: row * W + 10,
                        face: 2,
                    }),
                    lane: FREE,
                    spill: None,
                    speed: [2.8, 0., 0.],
                    jet: 2,
                    linked: true,
                });
            }
        }
        mesh.assemble(&f, mat, 1.);
        assert_eq!(mesh.sheet, N + 4);
        assert_eq!(mesh.connected, [true, true, false, true, true, false]);
        let wave = &mesh.quads[N..mesh.sheet];
        assert_eq!(wave[0].corners[3], wave[2].corners[2]);
        assert_eq!(wave[1].corners[3], wave[3].corners[2]);
        assert!((wave[1].corners[2][1] - mat.origin[1] - 0.17).abs() < 0.0001);
        f.now.air.clear();
        mesh.assemble(&f, mat, 1.);
        assert_eq!(mesh.sheet, N);
        assert!(mesh.connected.is_empty());
    }

    #[test]
    fn heel_and_toe_stay_on_their_block_at_every_heading() {
        let (_, mat) = water_scene();
        let mut m = Mesh::default();
        let c = Sample {
            height: 1.,
            wet: 0.9,
            ..Default::default()
        };
        for dir in 0..64 {
            for pos in [0, 31, 31 << 5, 1023] {
                m.quads.clear();
                m.footprint(mat, 2 * W + 1, c, (dir << 10) | pos, 12);
                assert_eq!(m.quads.len(), 2);
                for q in &m.quads {
                    for p in q.corners {
                        assert!((1.0..2.0).contains(&(p[0] - mat.origin[0])));
                        assert!((2.0..3.0).contains(&(p[2] - mat.origin[2])));
                        assert!((p[1] - mat.origin[1] - 1.008).abs() < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn grouped_outflow_reaches_the_mesh_and_detaches_when_the_shelf_breaks() {
        use crate::surf::{Column, Pool, UNIT};
        let mut pool = Pool::new(vec![
            Column {
                bed: -3,
                mass: 3 * UNIT,
                ..Default::default()
            };
            N
        ]);
        pool.feed = Some([16, 112, 1]);
        let mut state = super::super::Shore::new([-16, 63, -12], pool);
        let (mut f, mat) = water_scene();
        let mut mesh = Mesh::default();
        let mut wet = 0;
        for step in 1..=460 {
            state.pool.tick_with(|[x, y, z]| {
                step <= 400
                    && (11..=21).contains(&x)
                    && (61..=62).contains(&y)
                    && (2..=10).contains(&z)
            });
            assert_eq!(state.pool.error(), 0);
            if step < 290 || step % 3 != 0 {
                continue;
            }
            let packet = super::super::codec::snapshot(&state);
            assert!(packet.len() < 18000);
            f.now = picture(&packet).unwrap();
            f.layout.take();
            mesh.quads.clear();
            let joined = mesh.rivulets(&f, mat, 1.);
            let arcs = joined.iter().filter(|b| **b).count();
            assert!(mesh.quads.len() <= arcs * 4);
            if step <= 400 {
                wet += usize::from(arcs > 0);
            } else {
                assert_eq!(arcs, 0, "a sheet hung from the missing shelf");
            }
        }
        // A saturated surface emits groups up to twelve steps apart.
        // Counting only consecutive particles misses the actual jet.
        assert!(
            wet >= 30,
            "connected overflow in only {wet} of 37 observations"
        );
    }

    #[test]
    fn fine_spray_follows_free_edges_without_filling_gaps_or_changing_the_sheet() {
        let (mut f, mut mat) = water_scene();
        f.now.mouth = Some([8., 64., 8.]);
        for lane in 1..=2 {
            for age in [22, 23, 24, 27, 28] {
                f.now.air.push(Bead {
                    linked: true,
                    pos: [7. + f32::from(lane), 60. - f32::from(age), 9.],
                    age,
                    jet: 8,
                    speed: [0.; 3],
                    lane,
                    spill: None,
                    crest: None,
                });
            }
        }
        let draw = |m| {
            let mut mesh = Mesh::default();
            mesh.cell.clone_from(&f.now.cells);
            mesh.fall(&f, m, 1.);
            mesh
        };
        let plain = draw(mat);
        assert_eq!(plain.quads.len(), 6);
        assert!(plain.filaments.is_empty());
        mat.style = 2;
        let lit = draw(mat);
        assert_eq!(lit.filaments.len(), 6);
        for (k, (a, b)) in plain.quads.iter().zip(&lit.quads).enumerate() {
            assert_eq!(a.corners, b.corners);
            let rim = &lit.filaments[k].corners;
            let (start, end) = if k < 3 { (0, 1) } else { (3, 2) };
            assert_eq!(rim[0], b.corners[start]);
            assert_eq!(rim[1], b.corners[end]);
            assert_eq!(rim[0][1] - rim[1][1], 1.);
            if k % 3 == 0 {
                assert_eq!(rim[2], lit.filaments[k + 1].corners[3]);
            }
        }
        for off in [
            Material {
                effects: mat.effects & !2,
                ..mat
            },
            Material { quality: 4, ..mat },
            Material {
                builtin: false,
                ..mat
            },
            Material {
                optics: false,
                ..mat
            },
            Material { style: 3, ..mat },
        ] {
            let scene = draw(off);
            assert!(scene.filaments.is_empty());
            assert_eq!(scene.quads.len(), plain.quads.len());
        }
    }

    #[test]
    fn geometry_inspection_keeps_the_accumulated_bubbles_when_smooth_returns() {
        let (mut f, mat) = water_scene();
        f.now.impact = Some([16., 0., 12.]);
        let mut mesh = Mesh::default();
        for step in 30..36 {
            f.now.step = step;
            mesh.assemble(&f, mat, 1.);
        }
        let positions = |m: &Mesh| {
            m.bubbles
                .points
                .iter()
                .map(|b| (b.p, b.age, b.burst))
                .collect::<Vec<_>>()
        };
        let cloud = positions(&mesh);
        assert!(cloud.iter().any(|(_, age, _)| *age > 0.));
        let before = mesh.quads.clone();
        mesh.assemble(
            &f,
            Material {
                optics: false,
                ..mat
            },
            1.,
        );
        assert_eq!(positions(&mesh), cloud);
        assert!(mesh.quads.len() < before.len());
        mesh.assemble(&f, mat, 1.);
        assert_eq!(positions(&mesh), cloud);
        assert_eq!(mesh.quads.len(), before.len());
        for (a, b) in mesh.quads.iter().zip(&before) {
            assert_eq!(a.corners, b.corners);
            assert_eq!(a.uv, b.uv);
            assert_eq!(a.color, b.color);
        }
    }

    #[test]
    fn only_builtin_realistic_receives_the_height_of_each_landing() {
        let (mut frame, mut mat) = water_scene();
        frame.now.mouth = Some([8., 64., 8.]);
        frame.now.discharge = 1;
        mat.style = 2;
        mat.effects = 0;
        mat.optics = true;
        mat.builtin = true;
        let mut hits = [None; LANES];
        for (lane, y) in [(0, 17.25), (1, 0.5), (2, -3.4)] {
            hits[lane] = Some(crate::surf::Landing {
                pos: [7.5 + lane as f32, y, 8.5],
                force: 48,
                rock: lane == 0,
            });
        }
        frame.now.landings = Some(hits);
        for lane in 0..4 {
            for age in [5, 6] {
                frame.now.air.push(Bead {
                    linked: true,
                    pos: [7.5 + lane as f32, 63. - f32::from(age), 8.5],
                    age,
                    jet: 8,
                    speed: [0.; 3],
                    lane,
                    spill: None,
                    crest: None,
                });
            }
        }
        let mut mesh = Mesh::default();
        mesh.cell.clone_from(&frame.now.cells);
        for material in [
            mat,
            Material {
                builtin: false,
                ..mat
            },
            Material { style: 1, ..mat },
            Material {
                optics: false,
                ..mat
            },
        ] {
            mesh.quads.clear();
            mesh.fall(&frame, material, 1.);
            assert_eq!(mesh.quads.len(), 4);
            for (q, hit) in mesh.quads.iter().zip(hits) {
                let encoded = q.color >> 24;
                if material == mat
                    && let Some(h) = hit
                {
                    let y = 192. * encoded as f32 / 255. - 16.;
                    assert!((y - h.pos[1]).abs() < 0.38);
                } else {
                    assert_eq!(encoded, 255);
                }
            }
        }
    }

    #[test]
    fn neighbouring_curtains_reach_the_pool_across_the_full_width() {
        let (mut f, mut material) = water_scene();
        material.optics = false;
        f.now.mouth = Some([8., 32., 8.]);
        f.now.impact = Some([8., 22.3, 8.]);
        let mut mesh = Mesh::default();
        mesh.cell.clone_from(&f.now.cells);
        for lane in 0..3 {
            let x = 7 + lane;
            f.now.ledges.insert(
                [x, 22, 8],
                Sample {
                    height: 22.35,
                    depth: 0.35,
                    ..Default::default()
                },
            );
            f.now.air.push(Bead {
                linked: true,
                pos: [x as f32 + 0.5, 23., 8.5],
                age: 27,
                jet: 9,
                speed: [0.; 3],
                lane: lane as u8,
                spill: None,
                crest: None,
            });
        }
        mesh.fall(&f, material, 1.);
        assert_eq!(mesh.quads.len(), 3);
        for segment in &mesh.quads {
            for k in [1, 2] {
                let y = segment.corners[k][1] - material.origin[1];
                assert!((22.0..22.35).contains(&y), "gap at {y}");
            }
        }
    }

    #[test]
    fn consecutive_spill_samples_share_a_rim_and_do_not_bridge_an_empty_channel() {
        let (mut f, mat) = water_scene();
        let key = super::super::codec::Spill {
            cell: [5, 22, 9],
            face: 2,
        };
        f.now.ledges.insert(
            key.cell,
            Sample {
                height: 22.45,
                depth: 0.45,
                ..Default::default()
            },
        );
        f.now.air = (0..5)
            .map(|i| Bead {
                linked: true,
                age: i,
                lane: FREE,
                jet: 2,
                pos: [6.06 + 0.03 * i as f32, 22.035 - 0.06 * i as f32, 9.5],
                speed: [0.6, -0.17 - 0.49 * i as f32, 0.],
                spill: Some(key),
                crest: None,
            })
            .collect();
        let mut mesh = Mesh::default();
        let joined = mesh.rivulets(&f, mat, 1.);
        assert_eq!(joined, vec![true; 5]);
        assert_eq!(mesh.quads[0].corners[0][0], 6. + mat.origin[0]);
        for pair in mesh.quads.windows(2) {
            assert_eq!(pair[0].corners[1], pair[1].corners[0]);
            assert_eq!(pair[0].corners[2], pair[1].corners[3]);
        }
        f.now.air[3].pos[0] += 2.;
        assert_eq!(
            mesh.rivulets(&f, mat, 1.),
            vec![true, true, true, false, false]
        );
        f.now.air.drain(1..4);
        f.layout.take();
        f.now.air[1].age = 13;
        assert_eq!(mesh.rivulets(&f, mat, 1.), vec![false; 2]);
        f.now.ledges.clear();
        f.layout.take();
        assert_eq!(mesh.rivulets(&f, mat, 1.), vec![false; 2]);
    }

    #[test]
    fn channel_codes_match_rounding_at_every_encoding_boundary() {
        // The Windows GNU build lowers even a widened round() here to
        // roundf. Use exact code boundaries, independent of that routine
        // and of the renderer's integer shift. Ties select the upper code.
        let thresholds: [f32; 255] = std::array::from_fn(|i| i as f32 + 0.5);
        let nearest = |v: f32, upper: u32| {
            thresholds[..upper as usize].partition_point(|&edge| edge <= v) as u32
        };
        assert_eq!(nearest(0.5f32.next_down(), 7), 0);
        assert_eq!(nearest(0.5, 7), 1);
        for max in [7u32, 31, 255] {
            for n in 0..=max {
                let half = n as f32 + 0.5;
                for value in [half.next_down(), half, half.next_up(), n as f32, -half] {
                    assert_eq!(
                        quantize(value, max),
                        nearest(value, max),
                        "value={value:?} limit={max}"
                    );
                }
            }
            for value in [f32::NEG_INFINITY, -0., 0., f32::INFINITY, f32::NAN] {
                assert_eq!(quantize(value, max), nearest(value, max));
            }
        }
        for n in 0..=65535 {
            let v = n as f32 / 65535.;
            assert_eq!(shade(v), nearest(v * 255., 255));
            let air = [v, 1. - v, v * 0.25, v * 1.1];
            let velocity = [v * 12. - 6., 6. - v * 12.];
            let expected = u32::from_be_bytes(std::array::from_fn(|i| {
                let foam = nearest(air[i].clamp(0., 1.) * 31., 31) as u8;
                let extra = [v * 7., (1. - v) * 7., velocity[0] + 3., velocity[1] + 3.][i];
                foam << 3 | nearest(extra, 7) as u8
            }));
            assert_eq!(water_color(air, v, 1. - v, velocity), expected);
        }
    }

    #[test]
    fn retained_tile_and_guard_do_not_alias_negative_cells_or_weather() {
        assert_eq!(retained_cell((-1, -1), 0), ((-1, -1, 0), 255));
        assert_eq!(retained_cell((-33, 31), 1), ((-2, 0, 1), 255));
        assert_eq!(retained_cell((256, -256), 4), ((1, -1, 4), 0));
        let (_, mut mat) = water_scene();
        mat.lighting = Lighting::new(1., 1.);
        let packet = |m: Material| m.packed([[0.; 3]; 4], [[1., 3.]; 4], 0, 0).uv[0][1] as u32;
        let base = packet(mat);
        mat.depth_guard = true;
        assert_eq!(base, 8191 * 64 + 3);
        assert_eq!(packet(mat), base | (8192 * 64));
    }

    #[test]
    fn distant_water_needs_the_actual_bay_and_a_crest_close_to_the_mouth() {
        let (mut f, _) = water_scene();
        f.now.origin = [-16, 63, -12];
        f.now.mouth = Some([16.5, 112., 1.5]);
        let samples = sites(&f.now);
        assert_eq!(samples.len(), 16);
        assert_eq!(samples[0], (0, 8));
        assert!(samples.contains(&(-3, -23)) && samples.contains(&(3, -11)));
        let mut site = Support {
            origin: f.now.origin,
            step: 1,
            pool: None,
            crest: Some(175),
            retained: false,
        };
        assert!(!site.visible(&f.now));
        site.pool = Some(63);
        assert!(site.visible(&f.now));
        site.crest = Some(158);
        assert!(!site.visible(&f.now));
        assert!(!site.needs_depth(&f.now));
        site.crest = None;
        assert!(!site.visible(&f.now));
        assert!(site.needs_depth(&f.now));
        site.origin[2] += 1;
        assert!(!site.needs_depth(&f.now));
        site.origin[2] -= 1;
        site.pool = None;
        assert!(!site.needs_depth(&f.now));
        site.pool = Some(63);
        f.now.mouth = None;
        assert!(!site.needs_depth(&f.now));
        assert_eq!(sites(&f.now), vec![(0, 8)]);
        assert!(site.visible(&f.now));
        site.origin[0] += 1;
        assert!(!site.visible(&f.now));
    }

    #[test]
    fn distant_mesh_keeps_one_cell_channels_and_the_end_of_an_interrupted_fall() {
        let (mut f, mut mat) = water_scene();
        mat.optics = false;
        f.now.distant = true;
        f.prev = None;
        let mut m = Mesh::default();
        m.assemble(&f, mat, 1.);
        assert_eq!(m.sheet, N / 4);
        for (i, c) in f.now.cells.iter_mut().enumerate() {
            c.depth = if i % W == 2 { 1. } else { 0. };
        }
        f.now.mouth = Some([2.5, 105., 1.5]);
        f.now.air = [1, 4, 8, 12]
            .into_iter()
            .map(|age| Bead {
                age,
                pos: [2.5, 105. - age as f32, 1.5],
                lane: 2,
                linked: age != 8,
                speed: [0.; 3],
                jet: 8,
                spill: None,
                crest: None,
            })
            .collect();
        m.assemble(&f, mat, 1.);
        assert_eq!(m.sheet, H);
        assert_eq!(m.quads.len(), H + 4, "lip, launch, two intact segments");
        assert!(m.quads[..H].iter().all(|q| {
            q.corners
                .iter()
                .all(|v| (2.0..=3.0).contains(&(v[0] - mat.origin[0])))
        }));
        assert!(
            sample_at(
                &f.now,
                [
                    mat.origin[0] + 2.5,
                    mat.origin[1] - 0.1,
                    mat.origin[2] + 0.5
                ],
                None
            )
            .is_none()
        );
    }

    #[test]
    fn aligned_ridge_faces_share_the_edge_with_unmerged_neighbours() {
        let (mut f, mat) = water_scene();
        f.now.distant = true;
        f.prev = None;
        let mut mesh = Mesh::default();
        let k = 4 * W + 4;
        f.now.cells[k].height = 0.12;
        f.now.cells[k + 3].depth = 0.;
        f.now.cells[k + 3 + W].depth = 0.;
        mesh.assemble(&f, mat, 1.);
        let a = mesh.rims[k + 1][3].point;
        let b = mesh.rims[k + 1 + W][2].point;
        let mid = mix3(a, b, 0.5);
        assert_eq!(mid, mesh.rims[k + 2][1].point);
        assert_eq!(mid, mesh.rims[k + 2 + W][0].point);
        assert_eq!(mid, mesh.rims[k + 1][2].point);
        assert_eq!(mid, mesh.rims[k + 1 + W][3].point);
        assert_eq!(mesh.sheet, N / 4 + 1);
    }

    #[test]
    fn a_clipped_shelf_keeps_visible_walls_when_its_top_is_above_the_view() {
        let (mut f, mat) = water_scene();
        for z in [8, 14] {
            f.now.ledges.insert(
                [4, 22, z],
                Sample {
                    depth: 0.96,
                    height: 22.96,
                    fresh: 1.,
                    ..Default::default()
                },
            );
        }
        // Narrow vertical FOV. The eye is above the bottom of the near shelf,
        // looking towards -Z. The second shelf is entirely behind the eye.
        let view = [
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
        ];
        let projection = [
            0.5, 0., 0., 0., 0., 10., 0., 0., 0., 0., 0., -1., 0., 0., 0.05, 0.,
        ];
        let frustum = Frustum::new(view, projection, [-4.5, -22.1, -10.]).unwrap();
        let mut mesh = Mesh::default();
        mesh.ledges(&f, mat, 1., true);
        assert_eq!(mesh.quads.len(), 10);
        let expected = mesh
            .quads
            .iter()
            .filter(|q| {
                let relative = q
                    .corners
                    .map(|p| std::array::from_fn(|k| (p[k] - mat.origin[k]) as f32));
                !frustum.excludes(&relative)
            })
            .map(|q| (q.corners, q.uv, q.color))
            .collect::<Vec<_>>();
        assert_eq!(expected.len(), 4);
        mesh.quads.clear();
        mesh.frustum = Some(frustum);
        mesh.ledges(&f, mat, 1., true);
        let actual = mesh
            .quads
            .iter()
            .map(|q| (q.corners, q.uv, q.color))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }

    #[test]
    fn looking_up_at_a_wet_branch_from_air_carries_the_actual_film_thickness() {
        let (mut frame, mut mat) = water_scene();
        frame.now.ledges.insert(
            [6, 22, 10],
            Sample {
                height: 22.0625,
                depth: 0.0625,
                fresh: 1.,
                ..Default::default()
            },
        );
        let mut m = Mesh::default();
        mat.flags = 15;
        mat.lighting = Lighting::new(1., 1.);
        m.ledges(&frame, mat, 1., true);
        assert_eq!(m.quads.len(), 5);
        let y = |v: f32| v - ((v + 8.) / 64.).floor() * 64.;
        let mut below = Vec::new();
        for face in &m.quads {
            below.push(face.corners);
            for uv in face.uv {
                assert_eq!(y(uv[1]), -1.375);
                assert_eq!(((uv[1] + 8.) / 64.).floor(), 8191.);
            }
        }

        // Looking down, sitting in the pool, disabling optics or
        // substituting an external material keeps the old coordinate space.
        for (eye, optics, builtin) in [
            (87., true, true),
            (85.02, true, true),
            (70., false, true),
            (70., true, false),
        ] {
            mat.eye[1] = eye;
            mat.optics = optics;
            mat.builtin = builtin;
            m.quads.clear();
            m.ledges(&frame, mat, 1., true);
            assert_eq!(m.quads.len(), below.len());
            for (face, expected) in m.quads.iter().zip(&below) {
                assert_eq!(&face.corners, expected);
                assert!(face.uv.iter().all(|uv| y(uv[1]) >= 0.));
            }
        }
    }

    #[test]
    fn shelf_and_sea_use_the_same_optics_with_shared_foam_at_a_step() {
        let (mut f, mat) = water_scene();
        for (x, depth, foam) in [(4, 0.25, 0.), (5, 0.75, 1.)] {
            f.now.ledges.insert(
                [x, 22, 9],
                Sample {
                    height: 22. + depth,
                    depth,
                    foam,
                    fresh: 1.,
                    ..Default::default()
                },
            );
        }
        let mut mesh = Mesh::default();
        mesh.ledges(&f, mat, 1., true);
        // Two tops, six outside faces. No internal wall or bright curl.
        assert_eq!(mesh.quads.len(), 8);
        let (a, b) = (&mesh.quads[0], &mesh.quads[4]);
        assert_eq!(a.corners[3], b.corners[0]);
        assert_eq!(a.corners[2], b.corners[1]);
        assert_eq!(a.corners[3][1], 85.5);
        assert_eq!(a.color.to_be_bytes()[3] >> 3, b.color.to_be_bytes()[0] >> 3);
        assert_eq!(a.color.to_be_bytes()[0] & 7, 7);
        assert_eq!(a.color.to_be_bytes()[3] & 7, 3);
        assert!(
            mesh.quads
                .iter()
                .all(|q| ((q.uv[0][0] as u32 / 64) >> 8) & 7 == 0)
        );
        f.now.ledges.clear();
        f.layout.take();
        f.now.ledges.insert(
            [4, 22, 9],
            Sample {
                height: 22.0005,
                depth: 0.0005,
                ..Default::default()
            },
        );
        mesh.quads.clear();
        mesh.ledges(&f, mat, 1., true);
        assert_eq!(mesh.quads.len(), 1);
        assert_eq!(((mesh.quads[0].uv[0][0] as u32 / 64) >> 8) & 7, 3);
        mesh.quads.clear();
        mesh.ledges(&f, mat, 1., false);
        assert!(mesh.quads.is_empty());
    }
    #[test]
    fn bed_reuse_drops_moving_skirts_and_tracks_camera_and_survey() {
        let (mut f, mut mat) = water_scene();
        let mut mesh = Mesh::default();
        mesh.assemble(&f, mat, 0.25);
        let original = mesh.floor.len();
        assert!(original > 0);
        mesh.close_seams(mat, &[[-0.1, 0., 1., 1.]]);
        assert!(mesh.floor.len() > original);
        mesh.assemble(&f, mat, 0.75);
        assert_eq!(mesh.floor.len(), original);
        let eye = mat.eye;
        mat.eye[1] = 120.;
        mesh.assemble(&f, mat, 0.75);
        assert!(mesh.floor.is_empty());
        mat.eye = eye;
        mesh.assemble(&f, mat, 1.);
        assert_eq!(mesh.floor.len(), original);
        f.now.step += 1;
        f.now.cells.fill(Sample::default());
        mesh.assemble(&f, mat, 1.);
        assert!(mesh.floor.is_empty());
    }

    #[test]
    fn joined_surface_uses_signed_world_coordinates_and_previous_levels() {
        let (f, mat) = water_scene();
        let mut mesh = Mesh::default();
        mesh.assemble(&f, mat, 0.5);
        assert_eq!(mesh.quads.len(), N);
        assert!(!mesh.floor.is_empty());
        assert!(mesh.floor.len() <= H);
        assert!(
            mesh.floor
                .iter()
                .all(|q| q.corners.iter().all(|v| (v[1] - 62.008).abs() < 0.0001))
        );
        mesh.assemble(
            &f,
            Material {
                effects: mat.effects & !16,
                ..mat
            },
            0.5,
        );
        assert!(mesh.floor.is_empty());
        mesh.assemble(&f, Material { quality: 4, ..mat }, 0.5);
        assert!(mesh.floor.is_empty());
        mesh.assemble(
            &f,
            Material {
                lighting: Lighting::new(0.75, mat.lighting.storm),
                ..mat
            },
            0.5,
        );
        assert!(mesh.floor.is_empty());
        mesh.assemble(&f, mat, 0.5);
        let q = &mesh.quads[15];
        assert_eq!(q.corners[3], mesh.quads[16].corners[0]);
        assert_eq!(q.corners[1], mesh.quads[15 + W].corners[0]);
        assert_eq!(q.corners[0][0], -1.);
        assert!((q.corners[0][1] - 62.768).abs() < 0.0001);
        let vertices: Vec<_> = mesh.quads.iter().map(|q| q.corners).collect();
        mesh.assemble(
            &f,
            Material {
                optics: false,
                ..mat
            },
            0.5,
        );
        assert_eq!(
            vertices,
            mesh.quads.iter().map(|q| q.corners).collect::<Vec<_>>()
        );
    }
}
