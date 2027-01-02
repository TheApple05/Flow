//! Visuals read only the local client's loaded chunks. Works without a Flow server.
pub(crate) mod controls;
pub(crate) mod drift;
mod inland;
mod lake;
pub(crate) mod lens;
pub(crate) mod visibility;
use visibility::Frustum;
mod motion;
use mod_api::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

const MAX_RADIUS: i32 = 16;
const NEIGHBORS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const ID: &str = "flow:surface";

const STYLES: [&str; 4] = ["off", "smooth", "realistic", "voxel"];
const QUALITIES: [&str; 6] = ["auto", "low", "balanced", "high", "potato", "cinematic"];
const EFFECTS: [&str; 18] = [
    "biome",
    "depth",
    "transparency",
    "refraction",
    "underwater",
    "caustics",
    "sediment",
    "mud",
    "algae",
    "storms",
    "foam",
    "ripples",
    "spray",
    "bubbles",
    "mist",
    "wetness",
    "optics",
    "droplets",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Settings {
    style: u8,
    quality: u8,
    target: u8,
    radius: u8,
    drift: u8,
    effects: [bool; EFFECTS.len()],
    volume: [u8; crate::soundscape::NAMES.len()],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            style: 1,
            quality: 0,
            target: 60,
            radius: 0,
            drift: 75,
            effects: EFFECTS.map(|name| name != "droplets"),
            volume: [60, 55, 45, 30, 40, 25],
        }
    }
}

impl Settings {
    fn enabled(self, name: &str) -> bool {
        EFFECTS
            .iter()
            .position(|&n| n == name)
            .is_some_and(|i| self.effects[i])
    }
    fn set(&mut self, key: &str, value: &str) -> Option<()> {
        match key {
            "style" => self.style = STYLES.iter().position(|&s| s == value)? as u8,
            "quality" => {
                self.quality = QUALITIES
                    .iter()
                    .position(|&s| s == if value == "medium" { "balanced" } else { value })?
                    as u8
            }
            "target" => self.target = value.parse().ok().filter(|n| (20..=240).contains(n))?,
            "drift" => self.drift = value.parse().ok().filter(|&n| n <= 100)?,
            "radius" => self.radius = value.parse().ok().filter(|n| *n <= MAX_RADIUS as u8)?,
            _ if key.starts_with("level.") => {
                let ix = crate::soundscape::NAMES
                    .iter()
                    .position(|&s| s == &key[6..])?;
                self.volume[ix] = value.parse::<u8>().ok().filter(|&v| v <= 100)?;
            }
            _ => self.effects[EFFECTS.iter().position(|&s| s == key)?] = value.parse().ok()?,
        }
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 2048 {
            return None;
        }
        let mut settings = Self::default();
        for line in std::str::from_utf8(bytes).ok()?.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=')?;
            settings.set(name.trim(), value.trim())?;
        }
        Some(settings)
    }
    fn preset(bytes: &[u8]) -> Option<Self> {
        // Import only known local options, once each. Parse the whole file
        // before publishing anything, never as commands or world settings.
        let s = Self::parse(bytes)?;
        let mut names = std::collections::BTreeSet::new();
        for line in std::str::from_utf8(bytes).ok()?.lines().map(str::trim) {
            if !line.is_empty()
                && !line.starts_with('#')
                && !names.insert(line.split_once('=')?.0.trim())
            {
                return None;
            }
        }
        (!names.is_empty()).then_some(s)
    }
    fn text(self) -> String {
        use std::fmt::Write as _;
        let mut out = format!(
            "style={}\nquality={}\n",
            STYLES[self.style as usize], QUALITIES[self.quality as usize]
        );
        let _ = writeln!(out, "target={}\nradius={}", self.target, self.radius);
        let _ = writeln!(out, "drift={}", self.drift);
        for (name, on) in EFFECTS.into_iter().zip(self.effects) {
            let _ = writeln!(out, "{name}={on}");
        }
        for (name, gain) in crate::soundscape::NAMES.into_iter().zip(self.volume) {
            let _ = writeln!(out, "level.{name}={gain}");
        }
        out
    }
    fn radius(self, render_distance: i32, smooth: bool, particles: u8) -> i32 {
        if self.radius != 0 {
            return i32::from(self.radius);
        }
        match self.quality {
            1 => 8,
            2 => 12,
            3 | 5 => MAX_RADIUS,
            4 => 5,
            _ if self.style == 3 || render_distance <= 5 || particles == 2 => 8,
            _ if render_distance >= 12 && smooth && self.style == 2 => MAX_RADIUS,
            _ => 12,
        }
    }
}

fn config_path() -> ConfigPath {
    ConfigPath::new("flow/surface.cfg").expect("valid Flow settings path")
}
fn settings(client: &mut Client, h: &dyn ClientHost) -> Settings {
    *client.settings.get_or_insert_with(|| controls::load(h))
}

pub fn commands(e: &mut RegisterClientCommandsEvent<'_>) {
    for usage in [
        "flowstyle smooth",
        "flowstyle realistic",
        "flowstyle voxel",
        "flowstyle off",
        "flowstyle quality auto",
        "flowstyle quality low",
        "flowstyle quality medium",
        "flowstyle quality high",
        "flowstyle quality balanced",
        "flowstyle quality potato",
        "flowstyle quality cinematic",
        "flowstyle effect",
        "flowstyle effect <name:word> <enabled:boolean>",
        "flowstyle volume <name:word> <percent:integer>",
        "flowstyle drift <percent:integer>",
        "flowstyle status",
        "flowstyle terrain",
        "flowstyle graph",
        "flowstyle profile",
        "flowstyle profile start",
        "flowstyle export",
        "flowstyle import",
        "flowstyle reset",
    ] {
        e.commands.push(Command::new(usage));
    }
}

fn edit(client: &mut Client, host: &dyn ClientHost, cmd: &CommandInvocation) -> String {
    let mut options = settings(client, host);
    let message = match cmd.literals.as_slice() {
        [_, a, b] if a == "profile" && b == "start" => return crate::profile::start(),
        [_, s] if s == "profile" => return crate::profile::status(),
        [_, s] if s == "graph" => return crate::menu::server_status(),
        [_, s] if s == "terrain" => {
            let [inland, simple] = client.scene.submitted;
            let [wet, matched, open] = client.scene.falls.validated;
            let lake_tiles = client.scene.banks.lake.count();
            let mirror = u8::from(client.scene.banks.lake.submitted);
            return format!(
                "{} inland={inland} simple={simple} beads={} exits={} line={} falling={} fall_near={} fall_faces={} spill_faces={} surface_pipeline={} fall_water={wet} fall_kind={matched} fall_open={open} lake_tiles={lake_tiles} mirror={mirror}",
                crate::terrain::report(),
                client.scene.lens.visible,
                client.scene.lens.exits,
                client.scene.waterline_tiles,
                client.scene.falls.submitted,
                client.scene.falls.nearby,
                client.scene.falls.faces.len(),
                client.scene.falls.pours,
                u8::from(client.pipeline.is_some())
            );
        }
        [_, s] if s == "export" || s == "import" => {
            return controls::share(client, host, s == "export");
        }
        [_, s] if s == "status" => {
            let disabled = EFFECTS
                .into_iter()
                .filter(|n| !options.enabled(n))
                .collect::<Vec<_>>();
            let off = if disabled.is_empty() {
                "none".to_string()
            } else {
                disabled.join(", ")
            };
            let pipeline = if client.pipeline.is_some() {
                "available"
            } else {
                "unavailable"
            };
            let (leaves, snags, rings) = client.scene.drift.counts();
            return format!(
                "Flow · {} · quality {} ({} block radius) · shader {} · shore {} · stream={leaves} snags={snags} circles={rings} · disabled effects {}",
                STYLES[options.style as usize],
                QUALITIES[options.quality as usize],
                client.scene.side / 2,
                pipeline,
                crate::shore::view::status(),
                off
            );
        }
        [_, s] if s == "reset" => {
            options = Settings::default();
            "Restored Flow's default appearance".to_owned()
        }
        [_, s] if s == "drift" => {
            let Some(CommandArgumentValue::Integer(percent)) = cmd.argument("percent") else {
                return "Choose a local drift density from 0 to 100".into();
            };
            if options.set("drift", &percent.to_string()).is_none() {
                return "Choose a local drift density from 0 to 100".into();
            }
            format!("Flow · drifting leaves and insects {percent}%")
        }
        [_, s] if s == "volume" => {
            let (Some(CommandArgumentValue::String(name)), Some(CommandArgumentValue::Integer(v))) =
                (cmd.argument("name"), cmd.argument("percent"))
            else {
                return "Choose an audio category and 0–100".into();
            };
            if options
                .set(&format!("level.{name}"), &v.to_string())
                .is_none()
            {
                return "Choose fall, surf, creek, spray, bubbles or rainfall and 0–100".into();
            }
            format!("Flow · {name} {v}%")
        }
        [_, s] if s == "effect" => {
            let (Some(CommandArgumentValue::String(name)), Some(CommandArgumentValue::Boolean(on))) =
                (cmd.argument("name"), cmd.argument("enabled"))
            else {
                return format!(
                    "/flowstyle effect <name> true|false · {}",
                    EFFECTS.join(", ")
                );
            };
            if !EFFECTS.contains(&name.as_str()) {
                return format!("Choose {}", EFFECTS.join(", "));
            }
            options.set(name, if *on { "true" } else { "false" });
            format!("Flow · {name} {}", if *on { "on" } else { "off" })
        }
        [_, s] if options.set("style", s).is_some() => format!("Flow · style {s}"),
        [_, q, v] if q == "quality" && options.set("quality", v).is_some() => {
            format!("Flow · quality {v}")
        }
        _ => {
            return "Choose smooth, realistic, voxel, off, quality, effect, status or reset".into();
        }
    };
    store_settings(client, host, options, message)
}

fn apply(client: &mut Client, options: Settings) {
    let old = client.settings.replace(options).unwrap_or_default();
    // Sliders should not erase a travelling wake or force remeshing.
    if old.style != options.style
        || old.quality != options.quality
        || old.effects != options.effects
        || old.radius != options.radius
    {
        client.scene.dirty = true;
        if options.style == 0 {
            client.scene = WaterScene::default();
        }
    }
    if !options.enabled("droplets") {
        client.scene.lens = lens::Lens::default();
    }
    client.scene.options = options;
    ENABLED.store(options.style != 0, Ordering::Relaxed);
}

pub fn frame_target() -> Option<u8> {
    let setting = CLIENT.try_lock().ok()?.settings?;
    (setting.style != 0 && setting.quality == 0).then_some(setting.target)
}

fn store_settings(
    client: &mut Client,
    host: &dyn ClientHost,
    options: Settings,
    message: String,
) -> String {
    let old = settings(client, host);
    options.sync(host, old);
    apply(client, options);
    match host
        .config_files()
        .write(&config_path(), options.text().as_bytes())
    {
        Ok(()) => message,
        Err(_) => format!("{message} (session only, settings write failed)"),
    }
}

pub fn selection() -> (&'static str, &'static str) {
    let s = CLIENT
        .try_lock()
        .ok()
        .and_then(|c| c.settings)
        .unwrap_or_default();
    (STYLES[s.style as usize], QUALITIES[s.quality as usize])
}
pub fn change(host: &dyn ClientHost, key: &str, value: &str) -> Option<String> {
    let mut client = CLIENT.try_lock().ok()?;
    let mut s = settings(&mut client, host);
    if key == "preset" && matches!(value, "export" | "import") {
        return Some(controls::share(&mut client, host, value == "export"));
    }
    if key == "volume" {
        let ix = crate::soundscape::NAMES
            .iter()
            .position(|&name| name == value)?;
        let next = (s.volume[ix] / 20 + 1) % 6 * 20;
        s.volume[ix] = next;
        return Some(store_settings(
            &mut client,
            host,
            s,
            format!("{value}  {next}%"),
        ));
    }
    if key == "toggle" {
        let on = !s.enabled(value);
        s.set(value, if on { "true" } else { "false" })?;
        return Some(store_settings(
            &mut client,
            host,
            s,
            format!("{value} {}", if on { "on" } else { "off" }),
        ));
    }
    if key == "reset" {
        s = Settings::default();
    } else {
        s.set(key, value)?;
    }
    Some(store_settings(
        &mut client,
        host,
        s,
        format!(
            "{} · {}",
            STYLES[s.style as usize], QUALITIES[s.quality as usize]
        ),
    ))
}
pub fn volume(key: &str) -> u8 {
    let s = CLIENT
        .try_lock()
        .ok()
        .and_then(|c| c.settings)
        .unwrap_or_default();
    crate::soundscape::NAMES
        .iter()
        .position(|&name| name == key)
        .map_or(0, |i| s.volume[i])
}
pub fn live_quality() -> Option<(u8, u8)> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let c = CLIENT.try_lock().ok()?;
    (c.scene.style != 0).then_some((
        c.scene.options.quality,
        c.settings.unwrap_or_default().drift,
    ))
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaterEffects {
    pub underwater: bool,
    pub sediment: bool,
    pub algae: bool,
    pub mud: bool,
    pub depth: bool,
}
pub(crate) fn water_effects() -> Option<WaterEffects> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let client = CLIENT.try_lock().ok()?;
    let scene = &client.scene;
    let on = |s| scene.options.enabled(s);
    (scene.style > 0).then(|| WaterEffects {
        underwater: on("underwater") && on("optics"),
        sediment: on("sediment"),
        algae: on("algae"),
        mud: on("mud"),
        depth: on("depth"),
    })
}
pub fn effect(key: &str) -> bool {
    CLIENT
        .try_lock()
        .ok()
        .and_then(|c| c.settings)
        .unwrap_or_default()
        .enabled(key)
}

pub fn command(h: &mut dyn ClientHost, e: &mut CommandEvent<'_>) -> Flow {
    let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
        return Flow::Continue;
    };
    if cmd.literals.first().map(String::as_str) != Some("flowstyle") {
        return Flow::Continue;
    }
    let message = match CLIENT.lock() {
        Ok(mut client) => edit(&mut client, h, &cmd),
        Err(_) => "Flow visual settings unavailable".into(),
    };
    let _ = h.chat_line_tagged("surface", Text::literal(message));
    Flow::Cancel
}

#[derive(Clone, Copy)]
struct Water {
    motion: motion::Motion,
    falling: bool,
    y: f64,
    light: u8,
    optics: Optics,
}

impl Water {
    // Linear shallow-water characteristic speed squared, in blocks
    // per game tick squared. Cap the participating depth at eight
    // blocks. Max Courant number sqrt(9.81 * 8) / 20 = 0.443.
    // An unknown bed uses the old open-water estimate, not zero depth.
    fn travel2(self) -> f32 {
        if self.optics.depth > 0. {
            (9.81 / 400.) * self.optics.depth.clamp(0.25, 8.)
        } else {
            0.1156
        }
    }

    fn coupling(self, other: Self) -> f32 {
        let (a, b) = (self.travel2(), other.travel2());
        // One face flux for both cells. A thin flooded shelf limits
        // transport even when the adjacent cell has a deep bed.
        2. * a * b / (a + b)
    }

    fn friction(self) -> f32 {
        let shallow = if self.optics.depth > 0. {
            1. / (1. + self.optics.depth * 1.8)
        } else {
            0.
        };
        let marsh = if self.motion.reach == motion::Reach::Swamp {
            0.09
        } else {
            0.
        };
        shallow * (0.066 + marsh + 0.030 * self.optics.turbidity)
    }
}

// Colours in this cache are sRGB bytes. Horizon converts the pipeline's
// vertex colour to linear light before shading.
#[derive(Clone, Copy, Default)]
struct Optics {
    depth: f32,
    bed: Option<[u8; 3]>,
    tint: [u8; 3],
    turbidity: f32,
    seam: [u8; 4],
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Substrate {
    Mud,
    Loose,
    Other,
}
struct Sediment([Option<BlockKey>; 6]);

impl Sediment {
    fn lookup(host: &dyn ClientHost) -> Self {
        Self(
            [
                "minecraft:mud",
                "minecraft:dirt",
                "minecraft:clay",
                "minecraft:sand",
                "minecraft:red_sand",
                "minecraft:gravel",
            ]
            .map(|s| host.block_key(s)),
        )
    }

    fn at(&self, bed: Option<&SurfaceColumn>) -> Substrate {
        match bed.map(|b| b.block.block()) {
            Some(k) if Some(k) == self.0[0] => Substrate::Mud,
            Some(k) if self.0.contains(&Some(k)) => Substrate::Loose,
            _ => Substrate::Other,
        }
    }
}

fn blend(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f32::from(a[i]) * (1.0 - amount) + f32::from(b[i]) * amount).round() as u8
    })
}
impl Optics {
    fn new(
        options: Settings,
        biome: u32,
        swamp: bool,
        bed_type: Substrate,
        depth: f32,
        bed: Option<[u8; 3]>,
        storm: f32,
    ) -> Self {
        let [_, r, g, b] = biome.to_be_bytes();
        let mut tint = [32, 121, 155];
        if options.enabled("biome") {
            tint = blend(tint, [r, g, b], 0.57);
        }
        if options.enabled("depth") && depth > 0.0 {
            tint = blend(tint, [63, 181, 175], 0.45 / (1.0 + depth));
            tint = blend(tint, [9, 38, 81], depth / (depth + 7.0));
        }
        let mut turbidity = 0.0;
        if swamp && options.enabled("algae") {
            tint = blend(tint, [67, 114, 45], 0.36);
            turbidity += 0.18;
        }
        if bed_type == Substrate::Mud && options.enabled("mud") {
            tint = blend(tint, [104, 74, 51], 0.48);
            turbidity += 0.4;
        }
        if bed_type != Substrate::Other && options.enabled("sediment") {
            let s = (0.16 + storm * 0.6) / (1.0 + depth * 0.15);
            tint = blend(tint, [176, 140, 94], s);
            turbidity += s;
        }
        Self {
            depth,
            bed,
            tint,
            turbidity: turbidity.min(1.0),
            seam: [0; 4],
        }
    }
}

// Local free-surface displacement, in blocks. These values never enter the
// authoritative volume balance. A dry cell has no associated motion.
#[derive(Default, Clone, Copy)]
struct Wave {
    height: f32,
    previous: f32,
    velocity: f32,
    foam: f32,
}

fn slot(origin: [i32; 2], side: usize, x: i32, z: i32) -> Option<usize> {
    let dx = usize::try_from(x.checked_sub(origin[0])?).ok()?;
    let dz = usize::try_from(z.checked_sub(origin[1])?).ok()?;
    if dx >= side || dz >= side {
        return None;
    }
    Some(dz * side + dx)
}

// Each face link exists only between compatible wet cells. Missing links
// represent solid banks or a free edge facing a different pool.
struct Link {
    cell: usize,
    neighbors: [usize; 4],
    coupling: [f32; 4],
    retention: f32,
    current: [f32; 2],
}

struct Patch {
    corners: [[f64; 3]; 4],
    indices: [usize; 4],
    cell: usize,
    uv: [[f32; 2]; 4],
    tint: u32,
}

// The spatial phases change only on a rescan. The reactive height endpoints
// change once per simulation step. Only the time phase and interpolation are
// evaluated at display rate.
struct Vertex {
    cell: usize,
    a: (f64, f64),
    b: (f64, f64),
    ocean: (f64, f64),
    chop: f64,
    swell: f64,
    previous: f64,
    delta: f64,
}

#[derive(Clone, Copy)]
struct Ripple {
    center: [f64; 3],
    born: i64,
    strength: f64,
}

#[derive(Default)]
struct WaterScene {
    banks: inland::Field,
    falls: crate::terrain::falls::Falls,
    drift: drift::Drift,
    shore: Option<crate::terrain::Area>,
    sun: f32,
    eye: [f64; 3],
    level: Option<LevelRef>,
    origin: [i32; 2],
    side: usize,
    previous: Option<[f64; 3]>,
    clock: i64,
    style: u8,
    options: Settings,
    storm: f32,
    dirty: bool,
    stale: Vec<bool>,
    columns: Vec<(i32, i32)>,
    water: Vec<Option<Water>>,
    waves: Vec<Wave>,
    scratch: Vec<Wave>,
    links: Vec<Link>,
    vertices: Vec<Vertex>,
    lift: Vec<f64>,
    patches: Vec<Patch>,
    foam: Vec<[f64; 3]>,
    ripples: Vec<Ripple>,
    highlights: Vec<PipelineQuad>,
    // Original patch indices in the exact order of the compact draw batch.
    visible: Vec<usize>,
    clip: Option<Frustum>,
    submitted: [usize; 2],
    lens: lens::Lens,
    waterline_tiles: usize,
    immersion: Option<([f64; 3], bool)>,
    material_eye: Option<[f64; 3]>,
    caustics: Vec<PipelineQuad>,
    crests: Vec<WorldQuad>,
}

#[derive(Default)]
struct Client {
    settings: Option<Settings>,
    splash: Option<ParticleKey>,
    bubble: Option<ParticleKey>,
    pipeline: Option<RenderPipelineRef>,
    inland: Option<RenderPipelineRef>,
    lens_pipeline: Option<RenderPipelineRef>,
    drift_pipeline: Option<RenderPipelineRef>,
    scene: WaterScene,
}

static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(|| Mutex::new(Client::default()));
// Fast negative check for the disabled preset. The mutex still guards all
// scene data. The first tick reads the preference from the config file.
static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn unload() {
    if let Ok(mut c) = CLIENT.lock() {
        c.scene = WaterScene::default();
    }
}

/// Reserve only server-owned columns. The regular renderer still handles
/// surrounding ponds, the river above a cliff and servers without Flow.
pub fn shoreline(area: Option<crate::terrain::Area>) -> Option<(u8, u8, u8, f32, f32)> {
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let mut c = CLIENT.try_lock().ok()?;
    let s = &mut c.scene;
    if s.shore != area {
        s.shore = area;
        s.dirty = true;
    }
    let flags = [
        "foam",
        "spray",
        "mud",
        "transparency",
        "caustics",
        "ripples",
    ]
    .into_iter()
    .enumerate()
    .fold(0u8, |r, (i, k)| r | (u8::from(s.options.enabled(k)) << i));
    (s.style > 0).then_some((s.style, s.options.quality, flags, s.sun, s.storm))
}

pub fn visibility(h: &mut dyn ClientHost) {
    if !ENABLED.load(Ordering::Relaxed) {
        if h.local_player().is_some() {
            crate::terrain::sync(h, false, true, None);
        }
        return;
    }
    let (ready, clear, area) = match CLIENT.try_lock() {
        Ok(c) if c.scene.level.is_some() => (
            c.scene.style != 0 && c.pipeline.is_some(),
            c.scene.options.enabled("transparency"),
            c.scene.shore,
        ),
        _ => return,
    };
    let enabled = ready && ENABLED.load(Ordering::Relaxed);
    crate::terrain::sync(h, enabled, clear, area.filter(|_| enabled));
}
pub fn register(r: &mut dyn Registrar) {
    controls::register(r);
    let splash = r.particle_key("minecraft:splash");
    let bubble = r.particle_key("minecraft:bubble");
    if let Ok(mut client) = CLIENT.lock() {
        client.splash = Some(splash);
        client.bubble = Some(bubble);
    }
}

/// Collapse a batch of edits into one resample on the next tick. A predicted
/// block placement must not leave animated water over a now-solid column.
pub fn invalidate(x: i32, z: i32) {
    if ENABLED.load(Ordering::Relaxed)
        && let Ok(mut c) = CLIENT.try_lock()
    {
        let scene = &mut c.scene;
        if let Some(i) = slot(scene.origin, scene.side, x, z) {
            scene.dirty = true;
            scene.material_eye = None;
            if let Some(changed) = scene.stale.get_mut(i) {
                *changed = true;
            }
        }
    }
}

pub fn pipelines(e: &mut RegisterRenderPipelinesEvent<'_>) {
    inland::register(e);
    lens::register(e);
    drift::register(e);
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
    let inland = inland::resolve(host);
    if let Ok(mut client) = CLIENT.lock() {
        client.pipeline = pipeline;
        client.inland = inland;
        client.lens_pipeline = lens::resolve(host);
        client.drift_pipeline = drift::resolve(host);
        client.scene.banks.invalidate();
    }
}

impl WaterScene {
    fn sample(&self, x: i32, z: i32) -> Option<Water> {
        let i = slot(self.origin, self.side, x, z)?;
        if self.dirty && self.stale.get(i) == Some(&true) {
            return None;
        }
        self.water.get(i).copied().flatten()
    }

    fn survey_lake(&mut self, host: &dyn ClientHost, level: LevelRef) {
        if self.banks.detailed() && !self.patches.is_empty() {
            let radius = (self.side / 2) as i32;
            let center = self.origin.map(|v| (v + radius) >> 4);
            self.banks.lake.tick(host, level, center);
        }
    }

    // Extract once per few client ticks. Frame submission only reads this cache.
    fn scan(
        &mut self,
        host: &dyn ClientHost,
        level: LevelRef,
        origin: [i32; 2],
        radius: i32,
        detailed: bool,
    ) {
        self.dirty = false;
        self.columns.clear();
        self.patches.clear();
        self.vertices.clear();
        self.highlights.clear();
        self.visible.clear();
        self.material_eye = None;
        self.caustics.clear();
        self.foam.clear();
        self.links.clear();
        let Some(water) = host.block_key("minecraft:water") else {
            self.water.clear();
            return;
        };
        for z in origin[1]..=origin[1] + 2 * radius {
            for x in origin[0]..=origin[0] + 2 * radius {
                self.columns.push((x, z));
            }
        }
        let Ok(columns) =
            host.client_surface_columns(&self.columns, Heightmap::MotionBlockingNoLeaves)
        else {
            self.water.clear();
            return;
        };
        let side = (2 * radius + 1) as usize;
        let sun = level.day_time(host).map_or(1.0, |ticks| {
            let angle = (ticks.rem_euclid(24000) as f32 / 24000.0) * std::f32::consts::TAU;
            (0.6 + angle.sin() * 1.5).clamp(0.22, 1.0)
        });
        let states = host.block_states();
        // Flat pools often contain a single shared state. Each distinct
        // water and bed state needs decoding only once per sampling pass.
        let mut levels = std::collections::HashMap::new();
        let mut palette = std::collections::HashMap::new();
        let mut biomes = std::collections::BTreeMap::new();
        let wet_columns: Vec<_> = self
            .columns
            .iter()
            .copied()
            .zip(&columns)
            .filter_map(|(pos, c)| (c.as_ref()?.block.block() == water).then_some(pos))
            .collect();
        let mut beds = if !wet_columns.is_empty() {
            host.client_surface_columns(&wet_columns, Heightmap::OceanFloor)
                .ok()
        } else {
            None
        }
        .unwrap_or_default()
        .into_iter();
        let sediment = Sediment::lookup(host);
        let mut next: Vec<_> = columns
            .iter()
            .map(|column| {
                column
                    .as_ref()
                    .filter(|c| c.block.block() == water)
                    .and_then(|c| {
                        let bed = beds.next().flatten();
                        let n = (*levels.entry(c.block).or_insert_with(|| {
                            c.block.property(&states, "level").ok()??.parse::<u8>().ok()
                        }))?;
                        // Falling water has a full-height column. Normal water has eight levels.
                        let height = if n >= 8 { 8 } else { 8 - n };
                        let y = f64::from(c.height) - 1.0 + f64::from(height) / 9.0;
                        let bed = bed.as_ref();
                        let depth = bed.map_or(0.0, |b| (y - f64::from(b.height)).max(0.0) as f32);
                        let rgb = bed.filter(|_| depth < 7.0).and_then(|b| {
                            *palette.entry(b.block).or_insert_with(|| {
                                if states.is_solid_render(b.block) != Some(true) {
                                    return None;
                                }
                                states
                                    .map_color(b.block)
                                    .and_then(|id| states.map_color_rgba((id << 2) | 2))
                                    .filter(|rgba| rgba[3] > 0)
                                    .map(|[r, g, b, _]| [r, g, b])
                            })
                        });
                        let basin = sediment.at(bed);
                        let swamp = c.biome.ends_with("swamp");
                        let biome = *biomes.entry(c.biome.as_str()).or_insert_with_key(|name| {
                            level
                                .biome_effects(host, name)
                                .map_or(0x3f76e4, |effects| effects.water)
                        });
                        Some(Water {
                            motion: motion::Motion::site(&c.biome, c.sky_light, n > 0),
                            falling: n >= 8,
                            y,
                            optics: Optics::new(
                                self.options,
                                biome,
                                swamp,
                                basin,
                                depth,
                                rgb,
                                self.storm,
                            ),
                            light: ((f32::from(c.sky_light) * sun).round() as u8)
                                .max(c.block_light),
                        })
                    })
            })
            .collect();
        if next.len() != side * side {
            self.water.clear();
            return;
        }
        if let Some(area) = self.shore {
            inland::join(area, &self.columns, side, &mut next);
        }
        self.recenter(origin, side, next);
        self.survey_motion();
        if detailed {
            self.banks.scan(host, origin, side, &columns, &self.water);
            self.banks
                .lake
                .select(&self.water, side, self.shore, origin);
        } else {
            self.banks.clear();
        }
        self.cache_patches(&columns);
        // A higher neighbouring surface is a waterfall only when the water
        // actually reaches this elevation. Reject pools separated by a wall.
        for &(x, z) in &self.columns {
            let Some(cell) = self.sample(x, z) else {
                continue;
            };
            for (dx, dz) in NEIGHBORS {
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

    fn recenter(&mut self, origin: [i32; 2], side: usize, next: Vec<Option<Water>>) {
        // The window follows the player, the waves stay at their world positions.
        self.scratch.clear();
        for (i, &(x, z)) in self.columns.iter().enumerate() {
            let saved = slot(self.origin, self.side, x, z).and_then(|old| {
                let delta = next[i]?.y - self.water.get(old).copied().flatten()?.y;
                if delta.abs() > 0.8 {
                    return None;
                }
                let mut wave = *self.waves.get(old)?;
                // A changing real fluid level also imparts an impulse.
                wave.velocity += delta as f32 * 0.12;
                wave.foam = wave.foam.max(delta.abs() as f32 * 0.8);
                Some(wave)
            });
            self.scratch.push(saved.unwrap_or_default());
        }
        self.origin = origin;
        self.side = side;
        self.water = next;
        std::mem::swap(&mut self.waves, &mut self.scratch);
        self.scratch.clear();
        self.scratch.resize(self.waves.len(), Wave::default());
        self.lift.resize(self.waves.len(), 0.0);
        self.stale.resize(self.waves.len(), false);
        self.stale.fill(false);
    }

    fn advance(&mut self) {
        // No change in the local disturbance field. Wind and swell still
        // animate from their independent phases in sheets().
        if self
            .waves
            .iter()
            .all(|w| w.height == 0. && w.previous == 0. && w.velocity == 0. && w.foam == 0.)
        {
            return;
        }
        for link in &self.links {
            let w = self.waves[link.cell];
            let mut laplacian = 0.;
            let mut pressure = 0.;
            let mut foam = 0.;
            for (n, coefficient) in link.neighbors.into_iter().zip(link.coupling) {
                let near = self.waves[n];
                let difference = near.height - w.height;
                laplacian += difference;
                pressure += difference * coefficient;
                foam += near.foam;
            }
            // Upwind transport of the displacement AND its material
            // derivative. Using the total change in place of velocity
            // would add the drift to the next step a second time.
            let mut carried = w;
            for (axis, drift) in link.current.into_iter().enumerate() {
                if drift != 0. {
                    let up = self.waves[link.neighbors[axis * 2 + usize::from(drift > 0.)]];
                    let t = drift.abs() * 0.23;
                    carried.height += (up.height - w.height) * t;
                    carried.velocity += (up.velocity - w.velocity) * t;
                    carried.foam += (up.foam - w.foam) * t;
                }
            }
            let v = (carried.velocity + pressure - 0.018 * carried.height) * link.retention;
            let height = (carried.height + v).clamp(-0.21, 0.32);
            // Concentrate foam along steep, collapsing crests. Eddy foam
            // spreads to immediate wet neighbors and decays independently.
            let breaking = ((-laplacian - 0.072) * 2.5 + v.abs() * 0.45).clamp(0.0, 1.0);
            self.scratch[link.cell] = Wave {
                height,
                previous: w.height,
                velocity: height - carried.height,
                foam: (carried.foam * 0.79 + foam * 0.036).max(breaking).min(1.0),
            };
        }
        std::mem::swap(&mut self.waves, &mut self.scratch);
        self.cache_motion();
    }

    fn cache_motion(&mut self) {
        self.material_eye = None;
        if !self.options.enabled("ripples") {
            return;
        }
        for v in &mut self.vertices {
            let i = v.cell;
            let mut previous = 0.0;
            let mut delta = 0.0;
            for k in [i, i - 1, i - self.side, i - self.side - 1] {
                let w = self.waves[k];
                previous += f64::from(w.previous);
                delta += f64::from(w.height - w.previous);
            }
            v.previous = previous * 0.25;
            v.delta = delta * 0.25;
        }
    }

    fn pulse(&mut self, center: [f64; 3], strength: f64) {
        let [x, y, z] = center;
        let Some(i) = slot(self.origin, self.side, x.floor() as i32, z.floor() as i32) else {
            return;
        };
        let Some(water) = self.water.get(i).copied().flatten() else {
            return;
        };
        if (water.y - y).abs() > 0.26 {
            return;
        }
        // Excite the center and its counter-moving wake together. Repeated
        // impacts should not pump an entire level of water upward.
        let kick = (0.14 * strength as f32).min(0.20);
        let mut neighbors = [0usize; 4];
        let mut count = 0;
        for (dx, dz) in NEIGHBORS {
            let (qx, qz) = (x.floor() as i32 + dx, z.floor() as i32 + dz);
            if let Some(j) = slot(self.origin, self.side, qx, qz)
                && self.water[j].is_some_and(|other| (other.y - water.y).abs() < 0.42)
            {
                neighbors[count] = j;
                count += 1;
            }
        }
        for &j in &neighbors[..count] {
            self.waves[j].velocity -= kick / (count as f32);
        }
        let w = &mut self.waves[i];
        w.velocity = (w.velocity + kick).min(0.20);
        w.foam = w
            .foam
            .max(((strength as f32 - 0.17) * 1.15).clamp(0.0, 1.0));
        let limit = if strength < 0.2 {
            self.side / 2
        } else {
            self.side - 1
        };
        if self.options.enabled("ripples") && self.ripples.len() < limit {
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

pub fn incoming_spills(spills: &[crate::terrain::falls::Spill]) {
    if ENABLED.load(Ordering::Relaxed)
        && let Ok(mut client) = CLIENT.lock()
        && client.scene.options.enabled("optics")
    {
        let scene = &mut client.scene;
        scene.falls.receive(scene.clock, spills);
    }
}

pub fn incoming(pulses: &[([f64; 3], f64)]) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut client) = CLIENT.lock() else {
        return;
    };
    let scene = &mut client.scene;
    if !scene.options.enabled("ripples") || scene.side == 0 {
        return;
    }
    for &([x, y, z], strength) in pulses {
        if let Some(wet) = scene.sample(x.floor() as i32, z.floor() as i32)
            && (wet.y - y).abs() < 0.95
        {
            scene.pulse([x, wet.y, z], strength);
        }
    }
}

pub fn tick(host: &mut dyn ClientHost) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut client) = CLIENT.lock() else {
        return;
    };
    // Client ticks also run in the main menu. Seed the native controls
    // from an older local preset before the first world is opened.
    if client.settings.is_none() && settings(&mut client, host).style == 0 {
        ENABLED.store(false, Ordering::Relaxed);
        return;
    }
    let Some(player) = host.local_player() else {
        if client.scene.level.is_some() {
            client.scene = WaterScene::default();
        }
        return;
    };
    let mut options = settings(&mut client, host);
    if options.quality == 0 {
        options.quality = crate::menu::auto_quality();
    }
    let style = options.style;
    if style == 0 {
        ENABLED.store(false, Ordering::Relaxed);
        return;
    }
    let detailed =
        options.enabled("optics") && client.inland.is_some() && !matches!(options.quality, 1 | 4);
    let Client {
        splash,
        bubble,
        scene,
        ..
    } = &mut *client;
    if host.is_paused() {
        return;
    }
    let entity = player.entity();
    let Some(level) = entity.level(host) else {
        *scene = WaterScene::default();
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
        crate::terrain::view(host.level("minecraft:overworld") == Some(level));
        *scene = WaterScene {
            level: Some(level),
            ..WaterScene::default()
        };
    } else if now == scene.clock && style == scene.style && !scene.dirty {
        // A held server tick freezes water dynamics, not the client's
        // terrain stream. Finish the view without advancing any waves.
        if detailed {
            scene.survey_lake(host, level);
        }
        return;
    }
    scene.clock = now;
    scene.sun = (level.day_time(host).unwrap_or(now).rem_euclid(24000) as f32) / 24000.;
    scene.style = style;
    scene.options = options;
    scene
        .ripples
        .retain(|wave| now.saturating_sub(wave.born) < if wave.strength < 0.2 { 9 } else { 20 });
    let graphics = host.graphics_options();
    let radius = options.radius(
        graphics.render_distance,
        graphics.smooth_lighting,
        graphics.particles,
    );
    let [x, _, z] = pos;
    if !pos.iter().all(|v| v.is_finite()) || x.abs() > 30_000_000.0 || z.abs() > 30_000_000.0 {
        *scene = WaterScene::default();
        return;
    }
    let origin = [x.floor() as i32 - radius, z.floor() as i32 - radius];
    let (rain, thunder) = if options.enabled("storms") {
        level.weather(host).unwrap_or_default()
    } else {
        (0.0, 0.0)
    };
    scene.storm = (0.55 * rain + 0.45 * thunder).clamp(0.0, 1.0);
    let check_falls = scene.dirty || now % 3 == 0;
    if scene.columns.is_empty()
        || scene.dirty
        || scene.side != (2 * radius + 1) as usize
        || now
            % match radius {
                8 => 8,
                12 => 6,
                _ => 4,
            }
            == 0
        || origin[0].abs_diff(scene.origin[0]) > 1
        || origin[1].abs_diff(scene.origin[1]) > 1
    {
        scene.scan(host, level, origin, radius, detailed);
    }
    if detailed {
        scene.survey_lake(host, level);
    }
    if options.enabled("optics") && check_falls {
        scene.falls.refresh(
            host,
            level,
            now,
            pos,
            scene.shore,
            radius,
            style,
            scene.sun,
            options.enabled("foam"),
        );
    } else if !options.enabled("optics") {
        scene.falls.faces.clear();
        scene.falls.nearby = 0;
        scene.falls.validated = [0; 3];
        scene.falls.pours = 0;
    }
    scene.drift();
    let spray = scene.movement(pos, vehicle.is_some());
    let particles = options.enabled("spray") && graphics.particles != 2;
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
        for i in 0..spray.min(radius as usize / 2) {
            emit(host, [x, p.y, z], now as f64 + i as f64);
        }
    }
    if !scene.foam.is_empty() {
        let point = scene.foam[now.rem_euclid(scene.foam.len() as i64) as usize];
        if let Some(key) = *bubble
            && options.enabled("bubbles")
            && options.enabled("optics")
            && graphics.particles != 2
            && now.rem_euclid(if graphics.particles == 0 { 2 } else { 5 }) == 0
            && scene
                .shore
                .is_none_or(|a| !a.excludes(point.map(|v| v.floor() as i32)))
        {
            let (dx, dz) = (now as f64 * 2.399963).sin_cos();
            host.add_particle(
                &ParticleOptions::simple(key),
                [point[0] + dx * 0.21, point[1] - 0.38, point[2] + dz * 0.21],
                [dx * 0.025, 0.015, dz * 0.025],
            );
        }
        // A continuous fall aerates the pool even in between splash impulses.
        for &[fx, _, fz] in &scene.foam {
            if let Some(i) = slot(
                scene.origin,
                scene.side,
                fx.floor() as i32,
                fz.floor() as i32,
            ) {
                scene.waves[i].foam = 1.0;
            }
        }
        if now % 2 == 0 {
            let i = now.div_euclid(2).rem_euclid(scene.foam.len() as i64) as usize;
            let center = scene.foam[i];
            scene.pulse(center, 0.68);
        }
        emit(host, point, now as f64);
    }
    if rain > 0.2 && !scene.water.is_empty() {
        let seed = (now as usize).wrapping_mul(127);
        for i in 0..(rain * (radius as f32 * 0.25)).ceil() as usize {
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
    if !scene.links.is_empty() && (options.enabled("ripples") || options.enabled("foam")) {
        scene.advance();
    }
    if detailed && options.enabled("foam") && scene.banks.detailed() {
        scene.banks.aeration(&scene.water, &scene.waves);
    } else {
        scene.banks.aeration(&[], &[]);
    }
}

impl WaterScene {
    // The survey and the terrain worker use the same free-edge rule.
    // A missing sample or a drop to lower ground cannot stand in for a
    // bank. Keep partial-tick lift off vertices that touch the shore.
    fn corner(
        &self,
        x: i32,
        z: i32,
        base: f64,
        ground: &[Option<SurfaceColumn>],
    ) -> ([f64; 3], bool) {
        let floor = base.floor();
        let mut corner = crate::terrain::WaterCorner::default();
        let mut count = 0;
        for (dx, dz) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
            let Some(i) = slot(self.origin, self.side, x + dx, z + dz) else {
                continue;
            };
            match self.water[i] {
                Some(w) if w.y.floor() == floor => {
                    corner.water(if w.falling { 1. } else { w.y - floor });
                    count += 1;
                }
                None if ground
                    .get(i)
                    .and_then(Option::as_ref)
                    .is_some_and(|c| f64::from(c.height) == floor) =>
                {
                    corner.dry_bed();
                }
                _ => {}
            }
        }
        let y = if count > 0 {
            floor + corner.level()
        } else {
            base
        };
        ([f64::from(x), y + 0.004, f64::from(z)], count == 4)
    }

    fn cache_patches(&mut self, ground: &[Option<SurfaceColumn>]) {
        let radius = (self.side / 2) as i32;
        // Index 0 is outside the interior and stands for the fixed bank.
        self.lift.fill(f64::NAN);
        if let Some(bank) = self.lift.first_mut() {
            *bank = 0.0;
        }
        let optics = self.options.enabled("optics");
        let caustics = optics && self.options.enabled("caustics");
        let transparency = self.options.enabled("transparency");
        for (cell, &(x, z)) in self.columns.iter().enumerate() {
            let Some(w) = self.sample(x, z) else { continue };
            if self
                .shore
                .is_some_and(|area| area.excludes([x, w.y.floor() as i32, z]))
            {
                continue;
            }
            let edge = (x - self.origin[0] - radius)
                .abs()
                .max((z - self.origin[1] - radius).abs());
            let fade = ((radius - edge) as f32 / 3.0).min(1.0);
            let neighbors = NEIGHBORS.map(|(dx, dz)| {
                slot(self.origin, self.side, x + dx, z + dz)
                    .filter(|&n| self.water[n].is_some_and(|other| (other.y - w.y).abs() < 0.42))
                    .unwrap_or(cell)
            });
            self.links.push(Link {
                cell,
                neighbors,
                coupling: neighbors.map(|n| {
                    if n == cell {
                        0.
                    } else {
                        w.coupling(self.water[n].unwrap())
                    }
                }),
                retention: 0.95 - 0.32 * (1.0 - fade) - w.friction(),
                current: w.motion.current,
            });
            if fade <= 0.0 {
                continue;
            }
            let points = std::array::from_fn::<_, 4, _>(|corner| {
                let (dx, dz) = [(0, 0), (0, 1), (1, 1), (1, 0)][corner];
                let (point, inside) = self.corner(x + dx, z + dz, w.y, ground);
                let index = slot(self.origin, self.side, x + dx, z + dz)
                    .filter(|&idx| {
                        inside
                            && w.optics.seam[corner] < 4
                            && idx > self.side
                            && idx % self.side != 0
                    })
                    .unwrap_or(0);
                (point, index)
            });
            for (point, index) in points {
                if self.lift[index].is_nan() {
                    let [px, _, pz] = point;
                    let mut chop = 0.;
                    let mut swell = 0.;
                    for k in [index, index - 1, index - self.side, index - self.side - 1] {
                        if let Some(wet) = self.water[k] {
                            chop += f64::from(wet.motion.chop) * 0.25;
                            swell += f64::from(wet.motion.swell) * 0.25;
                        }
                    }
                    self.vertices.push(Vertex {
                        cell: index,
                        chop,
                        swell,
                        ocean: (0.27 * px - 0.39 * pz).sin_cos(),
                        a: (0.86 * px + 0.31 * pz).sin_cos(),
                        b: (1.44 * pz - 0.53 * px).sin_cos(),
                        previous: 0.0,
                        delta: 0.0,
                    });
                    self.lift[index] = 0.0;
                }
            }
            // World anchored, periodic over 256 blocks to retain precision far from spawn.
            let u = x.rem_euclid(256) as f32;
            let v = z.rem_euclid(256) as f32;
            let uv = [[u, v], [u, v + 1.0], [u + 1.0, v + 1.0], [u + 1.0, v]];
            let o = w.optics;
            // Integer offsets in 512-unit UV bands carry per-face material
            // data in the stock position/UV/colour layout.
            let flags = f32::from(
                w.light.min(15) * 4
                    + u8::from(self.style == 2)
                    + 64 * u8::from(self.style == 3)
                    + 128 * u8::from(!optics),
            );
            if caustics
                && w.motion.grain() > 0.04
                && w.light >= 8
                && o.bed.is_some()
                && (0.15..7.0).contains(&o.depth)
            {
                let floor = (w.y - f64::from(o.depth)).round() + 0.005;
                let l = fade
                    * w.motion.grain().sqrt()
                    * (1.0 - o.turbidity)
                    * (1.0 - o.depth / 7.0)
                    * (1.0 - self.storm * 0.65);
                let tile = PipelineQuad::new(
                    points.map(|([x, _, z], _)| [x, floor, z]),
                    uv.map(|[u, v]| [u, v + 512.0 * (flags + 2.0)]),
                    ((l * 165.0) as u32) << 24 | 0x00daffff,
                );
                // The riverbed is planar. Merge contiguous equal-lit
                // segments while scanning each row, preserving UV seams.
                if let Some(left) = self.caustics.last_mut()
                    && left.color == tile.color
                    && left.corners[3] == tile.corners[0]
                    && left.corners[2] == tile.corners[1]
                    && left.uv[3] == tile.uv[0]
                    && left.uv[2] == tile.uv[1]
                {
                    left.corners[2..].copy_from_slice(&tile.corners[2..]);
                    left.uv[2..].copy_from_slice(&tile.uv[2..]);
                } else {
                    self.caustics.push(tile);
                }
            }
            // The smaller pipeline has no per-pixel bank samples. Use
            // the average across this tile only on that path.
            let cover = if self.banks.detailed() {
                1.
            } else {
                1. - f32::from(o.seam.into_iter().sum::<u8>()) / 16.
            };
            let alpha = (fade
                * cover
                * if transparency {
                    153.0 + 60.0 * o.turbidity + 42.0 * (o.depth * 0.12).min(1.0)
                } else {
                    255.0
                }) as u32;
            self.patches.push(Patch {
                corners: points.map(|p| p.0),
                indices: points.map(|p| p.1),
                cell,
                uv: uv.map(|[u, v]| [u, v + 512.0 * flags]),
                tint: alpha << 24,
            });
        }
        self.merge_bed_rows();
        self.cache_motion();
    }

    // Coalesce matching runs along Z. Check both ends, including material
    // flags in the UVs, to avoid spanning gaps or different floor heights.
    fn merge_bed_rows(&mut self) {
        let mut last = [None::<usize>; (MAX_RADIUS * 2 + 1) as usize];
        let mut count = 0;
        for i in 0..self.caustics.len() {
            let row = self.caustics[i];
            let x = (row.corners[0][0] as i32 - self.origin[0]) as usize;
            if let Some(prev) = last[x] {
                let above = &mut self.caustics[prev];
                if above.color == row.color
                    && above.corners[1] == row.corners[0]
                    && above.corners[2] == row.corners[3]
                    && above.uv[1] == row.uv[0]
                    && above.uv[2] == row.uv[3]
                {
                    above.corners[1..=2].copy_from_slice(&row.corners[1..=2]);
                    above.uv[1..=2].copy_from_slice(&row.uv[1..=2]);
                    continue;
                }
            }
            self.caustics[count] = row;
            last[x] = Some(count);
            count += 1;
        }
        self.caustics.truncate(count);
    }

    // The public pipeline has no scene texture. Trace a refracted ray from
    // the tile centre to the measured floor and sample its map colour.
    fn refract(&self, origin: [f64; 3], w: Water) -> [u8; 3] {
        let o = w.optics;
        let dy = self.eye[1] - w.y;
        if dy <= 0.0 || !(0.1..6.0).contains(&o.depth) {
            return o.tint;
        }
        let x = origin[0] + 0.5;
        let z = origin[2] + 0.5;
        let dx = x - self.eye[0];
        let dz = z - self.eye[2];
        let eta = 0.75;
        let scale = f64::from(o.depth) * eta
            / (dy * dy + (1.0 - eta * eta) * (dx * dx + dz * dz))
                .max(1e-9)
                .sqrt();
        let p = self.sample(
            (x + dx * scale).floor() as i32,
            (z + dz * scale).floor() as i32,
        );
        if let Some(rgb) = p
            .filter(|p| (p.y - w.y).abs() < 0.32)
            .and_then(|p| p.optics.bed)
        {
            blend(
                o.tint,
                rgb,
                0.41 * (1.0 - o.turbidity) * (1.0 - o.depth / 6.0),
            )
        } else {
            o.tint
        }
    }

    // Vertex colour changes with the camera's position, foam with the
    // simulation. Preserve the full quad batch between those changes.
    fn materials(&mut self) {
        self.highlights.clear();
        self.visible.clear();
        let origin = [f64::from(self.origin[0]), 0., f64::from(self.origin[1])];
        let refraction = self.options.enabled("optics") && self.options.enabled("refraction");
        let foam_on = self.options.enabled("optics") && self.options.enabled("foam");
        for (key, patch) in self.patches.iter().enumerate() {
            if self.dirty && self.stale[patch.cell] {
                continue;
            }
            if self.clip.is_some_and(|f| {
                let base = patch
                    .corners
                    .map(|v| std::array::from_fn(|i| (v[i] - origin[i]) as f32));
                f.excludes(&base)
            }) {
                continue;
            }
            let Some(w) = self.water[patch.cell] else {
                continue;
            };
            let [r, g, b] = if refraction {
                self.refract(patch.corners[0], w)
            } else {
                w.optics.tint
            };
            let foam = if foam_on {
                (self.waves[patch.cell].foam.sqrt() * 15.0).round()
            } else {
                16.0
            };
            // The lower five bits retain the original foam switch and
            // magnitude. Four higher bits tell both shaders how rough the
            // local surface is. The render pipeline and buffers do not grow.
            let tag = foam + 32. * (15. - (15. * w.motion.grain()).round());
            let color = patch.tint | u32::from_be_bytes([0, r, g, b]);
            self.visible.push(key);
            self.highlights.push(PipelineQuad::new(
                patch.corners,
                patch.uv.map(|[u, v]| [u + 512.0 * tag, v]),
                color,
            ));
        }
        self.material_eye = Some(self.eye);
    }

    fn set_view(&mut self, clip: Option<Frustum>) {
        // Includes the maximum smooth crest and the rounded voxel crest.
        let clip = clip.map(|f| f.rising(0.38));
        if self.clip != clip {
            self.clip = clip;
            self.material_eye = None;
        }
    }

    fn sheets(&mut self, time: f64, partial: f32) {
        if self.material_eye.is_none()
            || (self.material_eye != Some(self.eye)
                && self.options.enabled("optics")
                && self.options.enabled("refraction"))
        {
            self.materials();
        }
        // Three time phases per frame, shared by every active vertex.
        let (sa, ca) = (time * 2.63).sin_cos();
        let (sb, cb) = (time * 3.35).sin_cos();
        let (sc, cc) = (time * 1.31).sin_cos();
        let amplitude = if self.style == 2 { 0.089 } else { 0.032 };
        let height = amplitude * (1.0 + 1.55 * f64::from(self.storm));
        for v in &self.vertices {
            let a = 0.5 + 0.5 * (v.a.0 * ca - v.a.1 * sa);
            let b = 0.5 + 0.5 * (v.b.0 * cb - v.b.1 * sb);
            let h = v.previous + f64::from(partial) * v.delta;
            let sea = 0.5 + 0.5 * (v.ocean.0 * cc - v.ocean.1 * sc);
            let roughness = v.chop * (a * a + 0.42 * b * b) + v.swell * 1.67 * sea * sea;
            let y = (height * roughness + h).clamp(0.0, 0.38);
            self.lift[v.cell] = if self.style == 3 {
                (y * 16.0).round() / 16.0
            } else {
                y
            };
        }
        for (&key, quad) in self.visible.iter().zip(&mut self.highlights) {
            let patch = &self.patches[key];
            for i in 0..4 {
                quad.corners[i][1] = patch.corners[i][1] + self.lift[patch.indices[i]];
            }
        }
    }

    fn drift(&mut self) {
        if self.water.is_empty()
            || self.water.len() != self.banks.sites.len()
            || !self.options.enabled("optics")
        {
            self.drift = Default::default();
            return;
        }
        let origin = [self.origin[0], 0, self.origin[1]];
        let grid = drift::Grid {
            width: self.side,
            origin,
            step: self.clock.max(0) as u64,
            sample: |i: usize| {
                let Some(w) = self.water[i] else {
                    return drift::Sample::default();
                };
                let (x, z) = self.columns[i];
                if self
                    .shore
                    .is_some_and(|area| area.excludes([x, w.y.floor() as i32, z]))
                {
                    return drift::Sample::default();
                }
                drift::Sample {
                    height: w.y as f32,
                    // OceanFloor can return an overhanging tree. The separate
                    // no-leaves query confirmed a wet block at this site.
                    depth: w.optics.depth.max(1. / 9.),
                    velocity: w.motion.current,
                    foam: self.waves[i].foam,
                    frost: 0.,
                }
            },
        };
        self.drift.observe(
            grid,
            &self.banks.sites,
            self.options.quality,
            self.options.drift,
            self.storm,
        );
    }

    fn waterline(
        &self,
        host: &dyn ClientHost,
        e: &mut RenderLevelStageEvent<'_>,
        handle: RenderPipelineRef,
    ) -> usize {
        let eye = e.view.camera;
        let [x, _, z] = eye.map(|n| n.floor() as i32);
        let silt = self.options.enabled("sediment") && self.options.enabled("mud");
        if self
            .shore
            .is_some_and(|a| a.includes_eye(eye.map(|p| p.floor() as i32)))
        {
            return crate::shore::view::waterline(host, e, handle, self.sun, silt);
        }
        if self.dirty || self.submitted == [0; 2] {
            return 0;
        }
        let Some(water) = self.sample(x, z) else {
            return 0;
        };
        if (eye[1] - water.y).abs() > 1. {
            return 0;
        }
        let [ox, oz] = self.origin.map(f64::from);
        let turbidity = if silt { water.optics.turbidity } else { 0. };
        lens::crossing(host, e, handle, self.sun, turbidity, |[x, _, z]| {
            let i = slot(self.origin, self.side, x.floor() as i32, z.floor() as i32)?;
            let k = self
                .visible
                .binary_search_by_key(&i, |&k| self.patches[k].cell)
                .ok()?;
            if k >= self.submitted[0] + self.submitted[1] {
                return None;
            }
            let v = self
                .highlights
                .get(k)?
                .corners
                .map(|r| [(r[0] - ox) as f32, r[1] as f32, (r[2] - oz) as f32]);
            drift::plane_at(v, (x - ox) as f32, (z - oz) as f32).map(f64::from)
        })
    }

    fn draw_drift(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        pipeline: Option<RenderPipelineRef>,
        alpha: f32,
    ) {
        if self.dirty || !self.options.enabled("optics") {
            return;
        }
        let look = drift::Look {
            alpha,
            voxel: self.style == 3,
            rings: self.options.enabled("ripples"),
            sun: self.sun,
            storm: self.storm,
        };
        let [ox, oz] = self.origin;
        self.drift.draw(e, pipeline, look, |x, z| {
            let index = slot(
                self.origin,
                self.side,
                ox + x.floor() as i32,
                oz + z.floor() as i32,
            )?;
            // Patches retain column order. Read the four positions from
            // the exact quad just submitted, including the latest wake.
            let key = self
                .visible
                .binary_search_by_key(&index, |&k| self.patches[k].cell)
                .ok()?;
            if key >= self.submitted[0] + self.submitted[1] {
                return None;
            }
            let corners = self.highlights.get(key)?.corners.map(|v| {
                [
                    (v[0] - f64::from(ox)) as f32,
                    v[1] as f32,
                    (v[2] - f64::from(oz)) as f32,
                ]
            });
            drift::plane_at(corners, x, z)
        });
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
            let Some(source) = self
                .sample(x.floor() as i32, z.floor() as i32)
                .filter(|w| (w.y - y).abs() < 0.26)
            else {
                continue;
            };
            let age = self.clock.saturating_sub(ring.born) as f64 + f64::from(partial);
            let life = if ring.strength < 0.2 { 9.0 } else { 20.0 };
            if age >= life {
                continue;
            }
            let decay = 1.0 - age / life;
            // The bright contact ring marks the trailing part of the
            // disturbance. Move its centre while retaining the original
            // impact in the visibility test, so it cannot hop a bank.
            let [dx, dz] = source.motion.current.map(|v| f64::from(v) * 0.23 * age);
            let rate = 0.105 * (f64::from(source.travel2()).sqrt() / 0.34);
            let radius = (0.07 + age * rate) * ring.strength.sqrt();
            let width = (0.016 + 0.082 * ring.strength) * decay.sqrt();
            let mut a = (if self.style == 3 {
                std::f64::consts::FRAC_PI_4
            } else {
                ring.born as f64
            })
            .sin_cos();
            for _ in 0..angular_steps {
                let b = (a.0 * cos + a.1 * sin, a.1 * cos - a.0 * sin);
                let mid_x = x + dx + radius * (a.0 + b.0) * 0.5;
                let mid_z = z + dz + radius * (a.1 + b.1) * 0.5;
                if let Some(w) = self.sample(mid_x.floor() as i32, mid_z.floor() as i32)
                    && (w.y - y).abs() < 0.18
                {
                    let alpha =
                        (decay * ring.strength.sqrt() * (24.0 + f64::from(w.light) * 9.5)) as u32;
                    let level = w.y + 0.012 + width * 0.45;
                    let point =
                        |(ux, uz): (f64, f64), r: f64| [x + dx + r * ux, level, z + dz + r * uz];
                    let corners = [
                        point(a, radius),
                        point(a, radius + width),
                        point(b, radius + width),
                        point(b, radius),
                    ];
                    // Check from the impact through the whole segment. A pool
                    // on the other side of a thin wall cannot inherit a ring.
                    let mut lo = [x.floor() as i32, z.floor() as i32];
                    let mut hi = lo;
                    for [cx, _, cz] in corners {
                        let (cx, cz) = (cx.floor() as i32, cz.floor() as i32);
                        lo = [lo[0].min(cx), lo[1].min(cz)];
                        hi = [hi[0].max(cx), hi[1].max(cz)];
                    }
                    let clear = (lo[0]..=hi[0]).all(|cx| {
                        (lo[1]..=hi[1])
                            .all(|cz| self.sample(cx, cz).is_some_and(|p| (p.y - y).abs() < 0.18))
                    });
                    if clear {
                        self.crests.push(WorldQuad::new(
                            corners,
                            (alpha << 24) | 0x00d4f7ff,
                            WorldDepth::Tested,
                        ));
                    }
                }
                a = b;
            }
        }
    }
}

// Custom geometry and AfterLevel occupy the same final stage. One hook
// handles both passes without subscribing a second listener.
pub fn stage(host: &dyn ClientHost, e: &mut RenderLevelStageEvent<'_>) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    match e.stage {
        RenderLevelStage::AfterOpaqueBlocks => bed(e),
        RenderLevelStage::AfterLevel => draw(host, e),
        _ => {}
    }
}

fn bed(e: &mut RenderLevelStageEvent<'_>) {
    let Ok(client) = CLIENT.try_lock() else {
        return;
    };
    let Some(handle) = client.pipeline else {
        return;
    };
    let s = &client.scene;
    if s.dirty || s.caustics.is_empty() {
        return;
    }
    let usage = e.draw.usage();
    let free = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    let n = free.min(s.caustics.len());
    if n > 0 {
        let _ = e.draw.pipeline_quads(handle, &s.caustics[..n]);
    }
}

pub fn listener() -> Option<crate::soundscape::Listener> {
    use crate::soundscape::{Emitter, Listener};
    if !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let client = CLIENT.try_lock().ok()?;
    let s = &client.scene;
    let level = s.level?;
    let eye = s.eye;
    let [x, y, z] = eye;
    if !eye.iter().all(|n| n.is_finite()) || s.side == 0 || s.style == 0 {
        return None;
    }
    // A managed wave may cross the camera before its rounded block proxy.
    let below = s.immersion.filter(|(pos, _)| *pos == eye).map_or_else(
        || {
            s.sample(x.floor() as i32, z.floor() as i32)
                .is_some_and(|w| w.y > y && w.y - y < f64::from(w.optics.depth))
        },
        |(_, wet)| wet,
    );
    let mut spring = Emitter::default();
    let rain = Emitter {
        at: eye,
        power: s.storm,
    };
    let mut best = 0.;
    for (i, w) in s.water.iter().enumerate() {
        let Some(w) = w else { continue };
        let a = s.origin[0] + (i % s.side) as i32;
        let b = s.origin[1] + (i / s.side) as i32;
        let at = [f64::from(a) + 0.5, w.y, f64::from(b) + 0.5];
        let dist = ((at[0] - x).powi(2) + (at[2] - z).powi(2) + (w.y - y).powi(2)) as f32;
        if dist > 400.
            || s.shore
                .is_some_and(|area| area.excludes([a, w.y.floor() as i32, b]))
        {
            continue;
        }
        let height = w.y - w.y.floor();
        let stream = if height > 0.01 && height < 0.84 {
            0.33
        } else {
            0.
        };
        let power = s
            .waves
            .get(i)
            .map_or(stream, |wave| {
                stream + (wave.foam as f32) * 0.51 + (wave.velocity.abs() as f32) * 1.3
            })
            .min(1.);
        let score = power / (1. + 0.04 * dist);
        if score > best {
            best = score;
            spring = Emitter { at, power };
        }
    }
    Some(Listener {
        level,
        eye,
        below,
        spring,
        rain,
        volumes: s.options.volume,
        cheap: matches!(s.options.quality, 4 | 1),
    })
}
pub fn fog(e: &mut RenderFogEvent<'_>) {
    if e.fog_type != FogType::Water || !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(client) = CLIENT.try_lock() else {
        return;
    };
    let s = &client.scene;
    if s.style == 0 || !s.options.enabled("underwater") || !s.options.enabled("optics") {
        return;
    }
    let [x, y, z] = e.camera;
    let Some(w) = s.sample(x.floor() as i32, z.floor() as i32) else {
        return;
    };
    let d = (w.y - y) as f32;
    if d < 0.0 || d > w.optics.depth {
        return;
    }
    let strength = 0.14 + 0.25 * w.optics.turbidity;
    let attenuation = if s.options.enabled("depth") {
        1.0 / (1.0 + d * 0.05)
    } else {
        1.0
    };
    for (channel, b) in e.fog.color.iter_mut().zip(w.optics.tint) {
        *channel =
            attenuation * (*channel * (1.0 - strength) + strength * (f32::from(b) / 255.0).powi(2));
    }
    let range = attenuation * (1.0 - 0.65 * w.optics.turbidity);
    e.fog.environmental_end *= range;
    e.fog.environmental_start *= range;
}

pub fn immersion(e: &CameraSubmersionEvent<'_>) {
    if ENABLED.load(Ordering::Relaxed)
        && let Ok(mut c) = CLIENT.try_lock()
    {
        c.scene.immersion = Some((e.camera, *e.fog_type == FogType::Water));
        if c.scene.options.enabled("droplets") {
            c.scene.lens.observe(e.fog_type);
        }
    }
}

fn draw(host: &dyn ClientHost, e: &mut RenderLevelStageEvent<'_>) {
    let Ok(mut client) = CLIENT.try_lock() else {
        return;
    };
    let Client {
        scene,
        pipeline,
        inland,
        lens_pipeline,
        drift_pipeline,
        ..
    } = &mut *client;
    scene.eye = e.view.camera;
    let mut watch = crate::profile::Watch::new();
    scene.submitted = [0; 2];
    scene.falls.submitted = 0;
    scene.banks.lake.submitted = false;
    scene.waterline_tiles = 0;
    if scene.style == 0 {
        return;
    }
    if !scene.ripples.is_empty() || (!scene.patches.is_empty() && pipeline.is_some()) {
        if pipeline.is_some() && !scene.patches.is_empty() {
            let [x, z] = scene.origin;
            scene.set_view(Frustum::current(
                host,
                &e.view,
                [f64::from(x), 0., f64::from(z)],
            ));
        }
        draw_water(scene, *pipeline, *inland, *drift_pipeline, e);
    }
    if let Some(handle) = *pipeline
        && scene.options.enabled("optics")
        && !scene.falls.faces.is_empty()
    {
        let u = e.draw.usage();
        let n = scene
            .falls
            .faces
            .len()
            .min(u.quad_capacity.saturating_sub(u.quads) as usize);
        if n > 0
            && e.draw
                .pipeline_quads(handle, &scene.falls.faces[..n])
                .is_ok()
        {
            scene.falls.submitted = n;
        }
    }
    watch.split(crate::profile::Phase::Inland);
    if let Some(handle) = *lens_pipeline
        && scene.options.enabled("optics")
        && scene.options.enabled("underwater")
    {
        scene.waterline_tiles = scene.waterline(host, e, handle);
    }
    // Remain visible on a bank after leaving the last water column.
    if scene.options.enabled("droplets") {
        scene
            .lens
            .draw(host, e, *lens_pipeline, scene.options.quality, scene.sun);
    }
    watch.split(crate::profile::Phase::Lens);
}

fn draw_water(
    scene: &mut WaterScene,
    pipeline: Option<RenderPipelineRef>,
    inland: Option<RenderPipelineRef>,
    drift_pipeline: Option<RenderPipelineRef>,
    e: &mut RenderLevelStageEvent<'_>,
) {
    let usage = e.draw.usage();
    let mut free = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    if free == 0 {
        return;
    }
    let partial = e.view.partial_tick.clamp(0.0, 1.0);
    if !scene.ripples.is_empty() && scene.options.enabled("optics") {
        scene.rings(partial);
        let len = scene.crests.len().min(free);
        if len > 0 {
            let _ = e.draw.quads(&scene.crests[..len]);
            free -= len;
        }
    }
    if let Some(handle) = pipeline
        && free > 0
        && !scene.patches.is_empty()
    {
        scene.sheets((scene.clock as f64 + f64::from(partial)) * 0.05, partial);
        if !scene.highlights.is_empty() || scene.banks.lake.count() > 0 {
            let count = free.min(scene.highlights.len());
            let sky = [
                scene.sun,
                scene.storm,
                // Keep these per-view switches out of the per-corner UVs.
                f32::from(
                    u16::from(scene.options.enabled("refraction"))
                        + 2 * u16::from(scene.options.enabled("depth"))
                        + 4 * u16::from(scene.options.enabled("transparency"))
                        + 16 * u16::from(scene.options.enabled("biome"))
                        + 32 * u16::from(scene.options.enabled("mud"))
                        + 64 * u16::from(scene.options.enabled("sediment"))
                        + 128 * u16::from(scene.options.enabled("algae"))
                        + 256 * u16::from(scene.options.enabled("caustics")),
                ),
                f32::from(scene.options.enabled("ripples")),
            ];
            let enhanced = inland
                .filter(|_| scene.options.enabled("optics"))
                .and_then(|new| scene.banks.prepare(e, new, scene.origin, scene.side, sky));
            if count > 0 {
                let batch = &scene.highlights[..count];
                if enhanced.is_some_and(|new| e.draw.pipeline_quads(new, batch).is_ok()) {
                    scene.submitted[0] = count;
                } else if e.draw.pipeline_quads(handle, batch).is_ok() {
                    scene.submitted[1] = count;
                }
                scene.draw_drift(e, drift_pipeline, partial);
            }
            if let Some(new) = enhanced
                && (count == 0 || scene.submitted[0] == count)
            {
                scene.banks.lake.draw(e, new, scene.origin, scene.style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_settings_round_trip_and_reject_invalid_tiers() {
        let mut prefs = Settings::parse(b"style=realistic\nquality=auto\nfoam=false\n").unwrap();
        assert_eq!(prefs.radius(16, true, 0), 16);
        assert_eq!(prefs.radius(4, true, 0), 8);
        assert_eq!(prefs.radius(16, true, 2), 8);
        assert!(!prefs.enabled("foam"));
        assert!(prefs.enabled("ripples"));
        assert!(prefs.enabled("optics"));
        prefs.set("optics", "false").unwrap();
        assert!(!prefs.enabled("optics"));
        assert!(prefs.enabled("ripples"));
        prefs.set("quality", "medium").unwrap();
        assert_eq!(prefs.radius(3, false, 2), 12);
        assert_eq!(Settings::parse(prefs.text().as_bytes()), Some(prefs));
        for bad in ["quality=0", "style=unknown", "foam=123", "other=true"] {
            assert!(Settings::parse(bad.as_bytes()).is_none());
        }
    }

    #[test]
    fn water_clarity_and_tint_follow_bed_and_weather_options() {
        let mut prefs = Settings::default();
        let sample =
            |s, depth, storm| Optics::new(s, 0x488f70, true, Substrate::Mud, depth, None, storm);
        assert!(sample(prefs, 1.0, 1.0).turbidity > sample(prefs, 1.0, 0.0).turbidity);
        for name in ["algae", "mud", "sediment"] {
            let old = sample(prefs, 1.0, 0.0);
            prefs.set(name, "false").unwrap();
            assert!(old.turbidity > sample(prefs, 1.0, 0.0).turbidity);
        }
        assert_eq!(sample(prefs, 1.0, 1.0).turbidity, 0.0);
        assert_ne!(sample(prefs, 1.0, 0.0).tint, sample(prefs, 14.0, 0.0).tint);
        prefs.set("depth", "false").unwrap();
        assert_eq!(sample(prefs, 1.0, 0.0).tint, sample(prefs, 14.0, 0.0).tint);
    }

    #[test]
    fn oblique_view_samples_different_bed_and_caustics_stay_submerged() {
        let mut s = pond();
        let i = slot(s.origin, s.side, 0, 0).unwrap();
        let j = slot(s.origin, s.side, 1, 0).unwrap();
        let mut w = s.water[i].unwrap();
        w.optics = Optics {
            depth: 1.89,
            bed: Some([120, 80, 40]),
            tint: [40, 140, 160],
            turbidity: 0.0,
            ..Optics::default()
        };
        s.water[i] = Some(w);
        s.water[j].as_mut().unwrap().optics = Optics {
            bed: Some([180, 180, 200]),
            ..w.optics
        };
        s.eye = [0.5, 4.0, 0.5];
        let top_down = s.refract([0.0, w.y, 0.0], w);
        s.eye = [-2.5, 4.0, 0.5];
        assert_ne!(top_down, s.refract([0.0, w.y, 0.0], w));
        s.cache_patches(&[]);
        let tile = s.patches.iter().position(|p| p.cell == i).unwrap();
        s.sheets(1.0, 0.1);
        let oblique = s.highlights[tile].color;
        s.eye = [0.5, 4.0, 0.5];
        s.sheets(1.02, 0.5);
        assert_ne!(s.highlights[tile].color, oblique);
        assert_eq!(&s.highlights[tile].color.to_be_bytes()[1..], &top_down);
        assert_eq!(s.caustics.len(), 1);
        assert_eq!(s.caustics[0].corners[3][0], 2.0);
        assert!(
            s.caustics
                .iter()
                .flat_map(|q| q.corners)
                .all(|[_, y, _]| (y + 0.995).abs() < 1e-8)
        );
    }

    fn pond() -> WaterScene {
        const RADIUS: i32 = 8;
        let mut scene = WaterScene {
            origin: [-RADIUS, -RADIUS],
            style: 1,
            ..WaterScene::default()
        };
        for z in -RADIUS..=RADIUS {
            for x in -RADIUS..=RADIUS {
                scene.columns.push((x, z));
            }
        }
        let side = (2 * RADIUS + 1) as usize;
        scene.recenter(
            scene.origin,
            side,
            vec![
                Some(Water {
                    motion: motion::Motion::exposed(),
                    falling: false,
                    y: 0.89,
                    light: 15,
                    optics: Optics::default()
                });
                side * side
            ],
        );
        scene
    }

    #[test]
    fn the_ocean_reflection_meets_the_same_undisturbed_edge_from_both_sides() {
        let area = crate::terrain::Area {
            min: [-32, -2, -39],
            max: [-1, 2, 0],
            lip: None,
            reach: [3; 32],
            water_y: 0,
        };
        let mut s = pond();
        s.shore = Some(area);
        let cell = |x, z| slot([-8, -8], 17, x, z).unwrap();
        let mut water = s.water.clone();
        inland::join(area, &s.columns, s.side, &mut water);
        let face = |x, z| water[cell(x, z)].unwrap().optics.seam;
        assert_eq!(face(0, 1), [4, 4, 3, 3]);
        assert_eq!(face(-3, 4), [4, 3, 3, 4]);
        assert_eq!(face(3, 1), [1, 1, 0, 0]);
        assert_eq!(face(4, 1), [0; 4]);
        // Follow shared corners around the end of the inlet.
        for z in 1..7 {
            for x in 0..6 {
                let [_, sw, se, ne] = face(x, z);
                let east = face(x + 1, z);
                let south = face(x, z + 1);
                assert_eq!([ne, se], [east[0], east[1]]);
                assert_eq!([sw, se], [south[0], south[3]]);
            }
        }
        let mut separated = s.water.clone();
        for z in -8..=8 {
            separated[cell(0, z)] = None;
        }
        separated[cell(0, 1)] = s.water[cell(0, 1)].map(|w| Water { y: w.y + 1., ..w });
        inland::join(area, &s.columns, s.side, &mut separated);
        assert_eq!(separated[cell(0, 1)].unwrap().optics.seam, [0; 4]);
        assert_eq!(separated[cell(1, 1)].unwrap().optics.seam, [0; 4]);
        s.water = water;
        s.cache_patches(&[]);
        let patch = s.patches.iter().find(|p| p.cell == cell(0, 1)).unwrap();
        assert_eq!(&patch.indices[..2], &[0, 0]);
        assert!(patch.indices[2..].iter().all(|&i| i != 0));
    }

    #[test]
    fn foam_moves_down_the_visible_grade_and_stops_at_a_gap() {
        for direction in [-1, 1] {
            let mut s = pond();
            let index = |x| slot([-8, -8], 17, x, 0).unwrap();
            for x in -8..=8 {
                let column = s.water[index(x)].as_mut().unwrap();
                column.y -= f64::from(direction * x) / 9.;
                column.motion = motion::Motion::site("minecraft:river", 0, true);
            }
            s.water[index(2 * direction)] = None;
            s.survey_motion();
            s.cache_patches(&[]);
            s.waves[index(0)].foam = 1.;
            s.advance();
            let along = s.waves[index(direction)].foam;
            let across = s.waves[index(-direction)].foam;
            assert!(along > 2. * across && across > 0.);
            for _ in 0..2 {
                s.advance();
            }
            assert_eq!(s.waves[index(3 * direction)].foam, 0.);
        }
    }

    #[test]
    fn a_pulse_crosses_the_deep_channel_first_and_loses_energy_in_a_marsh() {
        fn trial(depth: f32, biome: &str) -> (usize, f32) {
            let mut s = pond();
            for w in s.water.iter_mut().flatten() {
                w.motion = motion::Motion::site(biome, 0, false);
                w.optics.depth = depth;
            }
            s.survey_motion();
            s.cache_patches(&[]);
            let far = slot(s.origin, s.side, 3, 0).unwrap();
            let source = slot(s.origin, s.side, 0, 0).unwrap();
            s.waves[source].velocity = 0.025;
            let mut first = usize::MAX;
            let mut energy = 0.;
            for t in 0..90 {
                s.advance();
                if s.waves[far].height.abs() > 0.0004 {
                    first = first.min(t);
                }
                energy += s.waves[far].height.powi(2);
            }
            assert!(first < 90);
            (first, energy)
        }
        let (slow, clear) = trial(1.35, "minecraft:plains");
        let (fast, _) = trial(7., "minecraft:plains");
        let (_, bog) = trial(1.35, "minecraft:swamp");
        assert!(slow > fast + 3, "shallow={slow}, deep={fast}");
        assert!(bog < clear * 0.82, "marsh={bog}, pond={clear}");
    }

    #[test]
    fn reversing_a_current_reverses_the_wake_without_lifting_the_whole_pool() {
        for sign in [-1, 1] {
            let mut s = pond();
            let at = |x| slot([-8, -8], 17, x, 0).unwrap();
            for i in 0..s.water.len() {
                let (x, z) = s.columns[i];
                let w = s.water[i].as_mut().unwrap();
                w.motion = motion::Motion::site("minecraft:river", 0, true);
                w.y -= f64::from(sign * x) / 5.;
                w.optics.depth = if z > 0 { 0.28 } else { 12. };
            }
            s.survey_motion();
            s.cache_patches(&[]);
            s.waves[at(0)].velocity = 0.06;
            s.advance();
            assert!(s.waves[at(sign)].height > 0.01);
            assert_eq!(s.waves[at(-sign)].height, 0.);
            for _ in 0..360 {
                s.advance();
                assert!(s.waves.iter().all(|w| w.height.abs() < 0.2));
            }
            assert!(s.waves.iter().all(|w| w.height.abs() < 0.001));
        }
    }

    #[test]
    fn a_sheltered_pool_is_completely_still_until_disturbed() {
        let mut s = pond();
        for i in 0..s.water.len() {
            let (x, z) = s.columns[i];
            if x.abs() > 1 || z.abs() > 1 {
                s.water[i] = None;
            } else {
                let w = s.water[i].as_mut().unwrap();
                w.motion = motion::Motion::site("minecraft:plains", 0, false);
                w.optics.depth = 1.89;
                w.optics.bed = Some([145, 123, 85]);
            }
        }
        s.storm = 1.;
        s.survey_motion();
        s.cache_patches(&[]);
        assert!(s.caustics.is_empty());
        s.sheets(0., 0.);
        let flat: Vec<_> = s.highlights.iter().map(|q| q.corners).collect();
        assert_eq!(flat.len(), 9);
        assert_eq!((s.highlights[0].uv[0][0] / 512.) as u32 >> 5, 15);
        s.sheets(18.3, 0.7);
        assert!(s.highlights.iter().zip(&flat).all(|(q, a)| q.corners == *a));
        s.pulse([0.5, 0.89, 0.5], 1.4);
        s.advance();
        s.sheets(18.4, 1.);
        assert!(s.highlights.iter().zip(&flat).any(|(q, a)| q.corners != *a));
        for _ in 0..600 {
            s.advance();
        }
        s.sheets(50., 1.);
        assert!(s.highlights.iter().zip(&flat).all(|(q, a)| {
            q.corners
                .iter()
                .zip(a)
                .all(|(p, r)| (p[1] - r[1]).abs() < 0.00001)
        }));
    }

    #[test]
    fn moving_water_stays_joined_across_negative_chunk_boundary() {
        let mut s = pond();
        s.cache_patches(&[]);
        for time in [0.0, 0.33, 10.5] {
            s.sheets(time, 0.5);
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
    fn cached_vertices_match_direct_wave_evaluation_over_multiple_frames() {
        let mut s = pond();
        s.style = 2;
        s.storm = 0.65;
        s.cache_patches(&[]);
        s.pulse([0.5, 0.89, 0.5], 1.2);
        for tick in 0..4 {
            s.advance();
            for partial in [0.0f32, 0.36, 0.98] {
                let t = 37.0 + (f64::from(tick) + f64::from(partial)) / 20.0;
                s.sheets(t, partial);
                assert_eq!(s.highlights.len(), s.patches.len());
                for (tile, quad) in s.patches.iter().zip(&s.highlights) {
                    for j in 0..4 {
                        let [x, y, z] = tile.corners[j];
                        let i = tile.indices[j];
                        if i == 0 {
                            assert_eq!(quad.corners[j][1], y);
                            continue;
                        }
                        let mut h = 0.0;
                        for k in [i, i - 1, i - s.side, i - s.side - 1] {
                            let w = s.waves[k];
                            h += w.previous + (w.height - w.previous) * partial;
                        }
                        let a = 0.5 + 0.5 * (0.86 * x + 0.31 * z - t * 2.63).sin();
                        let b = 0.5 + 0.5 * (1.44 * z - 0.53 * x - t * 3.35).sin();
                        let wind =
                            0.089 * (1.0 + 1.55 * f64::from(s.storm)) * (a * a + 0.42 * b * b);
                        let expected = y + (wind + 0.25 * f64::from(h)).clamp(0.0, 0.38);
                        assert!((quad.corners[j][1] - expected).abs() < 1e-7);
                    }
                }
            }
        }
    }

    #[test]
    fn bed_batches_preserve_uv_wrap_and_dark_gaps() {
        let mut s = pond();
        for z in 0..3 {
            for x in -2..3 {
                let i = slot(s.origin, s.side, x, z).unwrap();
                let w = s.water[i].as_mut().unwrap();
                w.optics.depth = 0.89;
                w.optics.bed = Some([91, 101, 75]);
                if x == 1 && z == 1 {
                    w.light = 1;
                }
            }
        }
        s.cache_patches(&[]);
        let mut area = 0.0;
        for q in &s.caustics {
            let [x, _, z] = q.corners[0];
            let [x2, _, z2] = q.corners[2];
            assert!(x >= 0.0 || x2 <= 0.0);
            assert!(x2 <= 1.0 || x >= 2.0 || z2 <= 1.0 || z >= 2.0);
            area += (x2 - x) * (z2 - z);
        }
        assert_eq!(area, 14.0);
        assert_eq!(s.caustics.len(), 5);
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

    #[test]
    fn impulse_reaches_connected_water_and_cannot_cross_a_dry_wall() {
        let mut s = pond();
        for z in -8..=8 {
            let wall = slot(s.origin, s.side, 0, z).unwrap();
            s.water[wall] = None;
        }
        s.cache_patches(&[]);
        s.pulse([-1.5, 0.89, 0.5], 1.1);
        let nearby = slot(s.origin, s.side, -4, 0).unwrap();
        let isolated = slot(s.origin, s.side, 1, 0).unwrap();
        let mut peak = 0.0f32;
        for _ in 0..28 {
            s.advance();
            peak = peak.max(s.waves[nearby].height.abs());
            assert_eq!(s.waves[isolated].height, 0.0);
            assert_eq!(s.waves[isolated].foam, 0.0);
        }
        assert!(peak > 0.001);
        s.ripples.clear();
        s.pulse([-0.5, 0.89, 0.5], 1.5);
        s.clock = 16;
        s.rings(0.5);
        assert!(!s.crests.is_empty());
        assert!(
            s.crests
                .iter()
                .flat_map(|q| q.corners)
                .all(|[x, _, _]| x < 0.0)
        );
        for _ in 0..260 {
            s.advance();
        }
        assert!(
            s.waves
                .iter()
                .all(|w| w.height.abs() < 0.001 && w.foam < 0.001)
        );
    }

    #[test]
    fn field_stays_in_world_coordinates_during_a_window_resize() {
        let mut s = pond();
        s.cache_patches(&[]);
        s.pulse([-0.5, 0.89, -0.5], 0.9);
        s.advance();
        let old = slot(s.origin, s.side, -1, -1).unwrap();
        let h = s.waves[old].height;
        assert!(h > 0.0);
        s.columns.clear();
        for z in -16..=16 {
            for x in -14..=18 {
                s.columns.push((x, z));
            }
        }
        s.recenter(
            [-14, -16],
            33,
            vec![
                Some(Water {
                    motion: motion::Motion::exposed(),
                    falling: false,
                    y: 0.89,
                    light: 15,
                    optics: Optics::default()
                });
                33 * 33
            ],
        );
        assert_eq!(s.waves[slot(s.origin, s.side, -1, -1).unwrap()].height, h);
        assert_eq!(s.waves[slot(s.origin, s.side, 18, 16).unwrap()].height, 0.0);
        assert!(s.sample(-15, -16).is_none());
        assert!(s.sample(19, 16).is_none());
    }

    #[test]
    fn negative_elevation_corners_give_sources_the_same_weight_as_positive_ones() {
        let mut s = pond();
        let index = slot(s.origin, s.side, 0, 0).unwrap();
        s.water[index].as_mut().unwrap().y = 0.2;
        let ([_, y, _], _) = s.corner(0, 0, 0.2, &[]);
        assert!(y > 0.85);
        for w in s.water.iter_mut().flatten() {
            w.y -= 36.0;
        }
        let ([_, below, _], _) = s.corner(0, 0, -35.8, &[]);
        assert!((below + 36.0 - y).abs() < 1e-9);
    }

    #[test]
    fn inland_view_keeps_the_submitted_crests_when_turning_and_editing() {
        let mut clipped = pond();
        let mut reference = pond();
        for s in [&mut clipped, &mut reference] {
            s.style = 2;
            s.storm = 1.;
            s.cache_patches(&[]);
            s.pulse([0.5, 0.89, -1.5], 1.7);
            s.advance();
            s.eye = [0.5, 1.1, 0.5];
        }
        let p = [
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., 0., 0., 0.05, 0.,
        ];
        let offset = [-8.5, -1.1, -8.5];
        for sign in [1., -1., 1.] {
            let v = [
                sign, 0., 0., 0., 0., 1., 0., 0., 0., 0., sign, 0., 0., 0., 0., 1.,
            ];
            clipped.set_view(Frustum::new(v, p, offset));
            for t in [0., 0.25, 0.875, 1.] {
                clipped.sheets(t * 4., t as f32);
                reference.sheets(t * 4., t as f32);
                assert!(clipped.visible.len() < reference.visible.len() / 2);
                for (key, q) in reference.highlights.iter().enumerate() {
                    let hidden = [(0, 1.), (0, -1.), (1, 1.), (1, -1.)]
                        .iter()
                        .any(|&(i, side)| {
                            q.corners.iter().all(|pt| {
                                let depth = f64::from(sign) * (0.5 - pt[2]);
                                side * (pt[i] - clipped.eye[i]) > depth
                            })
                        });
                    if !hidden {
                        let k = clipped
                            .visible
                            .binary_search(&key)
                            .expect("dropped visible tile");
                        let shown = &clipped.highlights[k];
                        assert_eq!(shown.corners, q.corners);
                        assert_eq!(shown.uv, q.uv);
                        assert_eq!(shown.color, q.color);
                    }
                }
            }
        }
        let removed = clipped.visible[clipped.visible.len() / 2];
        clipped.dirty = true;
        clipped.stale[clipped.patches[removed].cell] = true;
        clipped.material_eye = None;
        clipped.sheets(1., 1.);
        assert!(clipped.visible.binary_search(&removed).is_err());
        clipped.set_view(None);
        clipped.sheets(1., 1.);
        assert_eq!(clipped.visible.len() + 1, reference.visible.len());
    }

    #[test]
    fn repeated_falls_remain_bounded_and_geometry_drops_edited_water_immediately() {
        let mut s = pond();
        s.style = 2;
        s.storm = 1.0;
        s.cache_patches(&[]);
        for i in 0..180 {
            s.clock = i;
            s.pulse([0.5, 0.89, 0.5], 1.5);
            s.advance();
        }
        assert!(
            s.waves
                .iter()
                .all(|w| w.height.is_finite() && w.height.abs() < 0.4)
        );
        let index = slot(s.origin, s.side, 0, 0).unwrap();
        assert!(s.waves[index].foam > 0.3);
        s.stale[index] = true;
        s.dirty = true;
        s.sheets(9.0, 0.8);
        assert_eq!(s.highlights.len() + 1, s.patches.len());
        assert!(
            s.highlights
                .iter()
                .flat_map(|p| p.corners)
                .all(|[_, y, _]| (0.89..1.28).contains(&y))
        );
    }
}
