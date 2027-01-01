//! Native, non-pausing field guide. Only explicit button activations send
//! commands and the server applies its normal permission checks to each one.
use crate::surface;
use mod_api::*;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

// The WebAssembly target has no OS monotonic clock. Both builds interpolate
// against the same intervals reported by Horizon's frame time counter.
static RENDER_TIME: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy)]
pub(crate) struct Moment(u64);
impl Moment {
    pub fn now() -> Self {
        Self(RENDER_TIME.load(Ordering::Relaxed))
    }
    fn duration_since(self, earlier: Self) -> Duration {
        Duration::from_nanos(self.0.saturating_sub(earlier.0))
    }
    pub fn elapsed(self) -> Duration {
        Self::now().duration_since(self)
    }
}
use Moment as Instant;

const MOD: &str = "flow";
// Flow Visuals has no shore receiver and must never offer world commands.
use crate::SHORE_RECEIVER;
static GUIDE: LazyLock<Mutex<Guide>> = LazyLock::new(Default::default);
static AUTO: AtomicU8 = AtomicU8::new(0);
// Keep the graph raw. Adapt on separate, non-overlapping intervals so a
// single hitch cannot count again at the next decision on a slow machine.
#[derive(Default)]
struct Cadence {
    elapsed: f32,
    peak: f32,
    count: u32,
    slow: u8,
    fast: u8,
    grade: u8,
    budget: Option<f32>,
}
impl Cadence {
    fn sample(&mut self, ms: f32) -> Option<f32> {
        if !ms.is_finite() || ms <= 0. {
            return None;
        }
        self.elapsed += ms;
        self.peak = self.peak.max(ms);
        self.count += 1;
        if self.elapsed < 1000. || self.count < 6 {
            return None;
        }
        let sustained = (self.elapsed - self.peak) / (self.count - 1) as f32;
        self.elapsed = 0.;
        self.peak = 0.;
        self.count = 0;
        Some(sustained)
    }

    fn decide(&mut self, ms: f32, budget: Option<f32>) -> u8 {
        let Some(target) = budget else {
            *self = Self::default();
            return 0;
        };
        if self.budget != budget {
            self.budget = budget;
            self.slow = 0;
            self.fast = 0;
        }
        self.slow = if ms > target * 1.25 {
            self.slow.saturating_add(1)
        } else {
            0
        };
        self.fast = if ms < target * 1.06 {
            self.fast.saturating_add(1)
        } else {
            0
        };
        if self.slow >= 3 {
            self.grade = (self.grade + 1).min(2);
            self.slow = 0;
        } else if self.fast >= 6 {
            self.grade = self.grade.saturating_sub(1);
            self.fast = 0;
        }
        // Auto detail, Low, Potato. Never select Cinematic automatically.
        [0, 1, 4][self.grade as usize]
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Places,
    Experiments,
    Sky,
    Optics,
    Contact,
    Audio,
    Water,
    Developer,
    Server,
    Physics,
}
// Per-session traces. Never accumulate per-frame heap allocations while playing.
// Shore samples arrive at different rates from frame samples. Keep their time
// axes separate and keep collecting while the user inspects a held copy.
const SAMPLES: usize = 128;
#[derive(Clone)]
struct History {
    values: [f32; SAMPLES],
    next: usize,
    count: usize,
}
impl Default for History {
    fn default() -> Self {
        Self {
            values: [0.; SAMPLES],
            next: 0,
            count: 0,
        }
    }
}
impl History {
    fn push(&mut self, v: f32) {
        self.values[self.next] = v;
        self.next = (self.next + 1) % SAMPLES;
        self.count = (self.count + 1).min(SAMPLES);
    }
    fn get(&self, n: usize) -> f32 {
        self.values[(self.next + SAMPLES - self.count + n) % SAMPLES]
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Chart {
    #[default]
    Frames,
    Cells,
    Parcels,
    Payload,
    Interval,
    Storage,
    Ticks,
    Simulation,
}
impl Chart {
    fn next(self) -> Self {
        match self {
            Self::Frames => Self::Cells,
            Self::Cells => Self::Parcels,
            Self::Parcels => Self::Payload,
            Self::Payload => Self::Interval,
            Self::Interval => Self::Storage,
            Self::Storage => Self::Frames,
            Self::Ticks => Self::Simulation,
            Self::Simulation => Self::Ticks,
        }
    }
    fn series(self, r: &Readings) -> (&History, &'static str) {
        match self {
            Self::Frames => (&r.frames, "Frame time (ms)"),
            Self::Cells => (&r.cells, "Wet cells"),
            Self::Parcels => (&r.parcels, "Airborne parcels"),
            Self::Payload => (&r.data, "Shore update (KiB)"),
            Self::Interval => (&r.gaps, "Arrival gap (ms)"),
            Self::Storage => (&r.arrays, "Shore arrays (KiB)"),
            Self::Ticks => (&r.server.ticks, "Host tick average (ms)"),
            Self::Simulation => (&r.server.solver, "Flow update (ms)"),
        }
    }
}
#[derive(Clone, Default)]
struct Server {
    ticks: History,
    solver: History,
    last: Option<Instant>,
    rate: f32,
    left: u16,
}
impl Server {
    fn record(&mut self, rate: f32, ms: f32, work: Option<f32>, left: u16) {
        if self.left <= left {
            *self = Self::default();
        }
        self.ticks.push(ms);
        if let Some(v) = work {
            self.solver.push(v);
        }
        self.last = Some(Instant::now());
        self.rate = rate;
        self.left = left;
    }
    fn status(&self, held: bool, chart: Chart) -> String {
        let Some(last) = self.last else {
            return "Operator  ·  Record up to 600 ticks".into();
        };
        if chart == Chart::Simulation && self.solver.count == 0 {
            return "Flow timing needs a native server".into();
        }
        if self.left == 0 {
            return "Sample ended  ·  Last window".into();
        }
        if !held && last.elapsed().as_secs_f32() > (15. / self.rate).max(4.) {
            return "Waiting for new server data".into();
        }
        format!("Target {:.1} Hz  ·  {} ticks left", self.rate, self.left)
    }
}
#[derive(Clone, Default)]
struct Readings {
    server: Server,
    frames: History,
    cells: History,
    parcels: History,
    data: History,
    gaps: History,
    arrays: History,
    last_packet: Option<Instant>,
    updates: u64,
    bytes: u64,
    distant: bool,
}
impl Readings {
    fn observe(
        &mut self,
        now: Instant,
        bytes: usize,
        cells: usize,
        drops: usize,
        arrays: usize,
        distant: bool,
    ) {
        // Delivery measured on the render clock, never an estimate of server TPS.
        if let Some(then) = self.last_packet.replace(now) {
            self.gaps
                .push(now.duration_since(then).as_secs_f32() * 1000.);
        }
        self.updates += 1;
        self.bytes += bytes as u64;
        self.cells.push(cells as f32);
        self.parcels.push(drops as f32);
        self.data.push(bytes as f32 / 1024.);
        self.arrays.push(arrays as f32 / 1024.);
        self.distant = distant;
    }
}
struct Guide {
    page: Page,
    world: bool,
    pending: Option<String>,
    opening: u8,
    caption: String,
    chart: Chart,
    live: Readings,
    held: Option<Box<Readings>>,
    last: Option<Instant>,
    cadence: Cadence,
    trial: Option<(Instant, usize, f64, f64)>,
    request: Option<Instant>,
    server_request: Option<Instant>,
    panel_request: Option<(i32, Instant)>,
    ticket: i32,
    editor: crate::dial::Editor,
}
impl Default for Guide {
    fn default() -> Self {
        Self {
            page: Page::Home,
            world: false,
            pending: None,
            opening: 0,
            caption: String::new(),
            chart: Chart::Frames,
            live: Readings::default(),
            held: None,
            last: None,
            cadence: Cadence::default(),
            trial: None,
            request: None,
            server_request: None,
            panel_request: None,
            ticket: 0,
            editor: crate::dial::Editor::default(),
        }
    }
}
pub fn auto_quality() -> u8 {
    AUTO.load(Ordering::Relaxed)
}
pub fn unload() {
    if let Ok(mut g) = GUIDE.lock() {
        *g = Guide::default();
    }
    AUTO.store(0, Ordering::Relaxed);
}
pub fn field(world: bool) {
    if let Ok(mut g) = GUIDE.lock() {
        g.world = world;
    }
}
impl Guide {
    fn readings(&self) -> &Readings {
        self.held.as_deref().unwrap_or(&self.live)
    }
    fn hold(&mut self) {
        self.held = self.held.is_none().then(|| Box::new(self.live.clone()));
    }
}
pub fn observe(bytes: usize, cells: usize, drops: usize, arrays: usize, distant: bool) {
    if let Ok(mut g) = GUIDE.lock() {
        g.live
            .observe(Instant::now(), bytes, cells, drops, arrays, distant);
    }
}
pub fn record_server(sample: Option<(f32, f32, Option<f32>, u16)>) {
    if let Ok(mut g) = GUIDE.lock() {
        if let Some((rate, ms, work, left)) = sample {
            g.live.server.record(rate, ms, work, left);
        } else {
            g.live.server.left = 0;
        }
        g.server_request = None;
        if g.page == Page::Server {
            g.caption.clear();
        }
    }
}
pub fn server_status() -> String {
    let Ok(g) = GUIDE.try_lock() else {
        return "Flow graph busy".into();
    };
    let server = &g.live.server;
    let newest = |h: &History| h.count.checked_sub(1).map(|n| h.get(n));
    let label = |h: &History| newest(h).map_or_else(|| "unavailable".into(), |v| format!("{v:.3}"));
    format!(
        "Flow graph samples={} left={} target={:.2} tick_ms={} update_ms={}",
        server.ticks.count,
        server.left,
        server.rate,
        label(&server.ticks),
        label(&server.solver)
    )
}
pub fn leave_shore() {
    if let Ok(mut g) = GUIDE.lock() {
        g.live.last_packet = None;
    }
}
fn frame_budget(target: u8, limit: u32) -> f32 {
    1000.
        / f32::from(target.clamp(20, 240)).min(if (1..260).contains(&limit) {
            limit as f32
        } else {
            240.
        })
}
pub fn frame(h: &dyn ClientHost, e: &RenderLevelStageEvent<'_>) {
    if e.stage != RenderLevelStage::AfterLevel {
        return;
    }
    let nanos = h
        .client_session()
        .client_frame_stats()
        .and_then(|s| s.frame_time_ns);
    // Before the first completed frame only, progress interpolation but
    // omit that sample from diagnostics and adaptive quality.
    RENDER_TIME.fetch_add(nanos.unwrap_or(16_666_667), Ordering::Relaxed);
    let Ok(mut g) = GUIDE.try_lock() else { return };
    let now = Instant::now();
    let Some(old) = g.last.replace(now) else {
        return;
    };
    if nanos.is_none() {
        return;
    }
    let dt = now.duration_since(old).as_secs_f64() * 1000.;
    if !dt.is_finite() || dt <= 0. {
        return;
    }
    g.live.frames.push(dt as f32);
    if let Some((_, n, sum, max)) = &mut g.trial {
        *n += 1;
        *sum += dt;
        *max = (*max).max(dt);
    }
    if let Some(ms) = g.cadence.sample(dt as f32) {
        let budget =
            surface::frame_target().map(|fps| frame_budget(fps, h.graphics_options().max_fps));
        AUTO.store(g.cadence.decide(ms, budget), Ordering::Relaxed);
    }
}
pub fn commands(e: &mut RegisterClientCommandsEvent<'_>) {
    e.commands.push(Command::new("flowmenu"));
    e.commands.push(Command::new("flowstyle menu"));
}
pub fn open(h: &dyn ClientHost, e: &CommandEvent<'_>) -> bool {
    let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
        return false;
    };
    let path = cmd.literals.as_slice();
    if !(matches!(path,[s] if s=="flowmenu") || matches!(path,[s,t] if s=="flowstyle" && t=="menu"))
    {
        return false;
    }
    if let Ok(mut g) = GUIDE.lock() {
        g.held = None;
        g.chart = Chart::Frames;
        g.panel_request = None;
        g.page = if g.world && path.len() == 1 {
            Page::Home
        } else {
            Page::Water
        };
        g.opening = 10;
        g.caption.clear();
    }
    true
}
fn layout([x, y, w, h]: [f32; 4], page: Page) -> [f32; 4] {
    let preview = matches!(
        page,
        Page::Water
            | Page::Optics
            | Page::Audio
            | Page::Contact
            | Page::Developer
            | Page::Server
            | Page::Physics
    ) && w >= 358.;
    let width = (w - 10.).clamp(188., if preview { 232. } else { 264. });
    let height = (h - 8.).clamp(148., 204.);
    [
        x + if preview { 6. } else { (w - width) * 0.5 },
        y + (h - height) * 0.5,
        width,
        height,
    ]
}
type Button = (&'static str, &'static str);
const HOME: &[Button] = &[
    ("explore", "Explore"),
    ("cinematic", "Cinematic"),
    ("experiments", "Experiment"),
    ("benchmark", "Benchmark"),
    ("developer", "Developer"),
    ("places", "Travel"),
    ("water", "Water settings"),
    ("stop", "Stop tour"),
];
const PLACES: &[Button] = &[
    ("cove", "Cascade Cove"),
    ("creek", "Whispering Creek"),
    ("lake", "Mirror Lake"),
    ("abyss", "The Abyss"),
    ("storm", "Stormbreaker"),
    ("caverns", "Crystal Caverns"),
    ("dam", "The Dam"),
    ("lab", "Hydraulics Lab"),
    ("lagoon", "Tropical Lagoon"),
    ("explore", "Back to deck"),
];
const EXPERIMENT: &[Button] = &[
    ("open", "Open dam"),
    ("close", "Close dam"),
    ("equalize", "Open tank"),
    ("divide", "Close tank"),
    ("surf_high", "Heavy surf"),
    ("surf_calm", "Calm surf"),
    ("flow_on", "Start falls"),
    ("flow_off", "Stop falls"),
    ("sky", "Weather & light"),
    ("surf_norm", "Normal surf"),
];
const SKY: &[Button] = &[
    ("rain", "Thunderstorm"),
    ("clear", "Clear skies"),
    ("morning", "Sunrise"),
    ("dusk", "Sunset"),
    ("noon", "Noon"),
    ("experiments", "Gates & waves"),
];
const WATER: &[Button] = &[
    ("style/smooth", "Smooth"),
    ("style/realistic", "Realistic"),
    ("style/voxel", "Voxel"),
    ("style/off", "Stock water"),
    ("quality/auto", "Auto"),
    ("quality/potato", "Potato"),
    ("quality/low", "Low"),
    ("quality/balanced", "Balanced"),
    ("quality/high", "High"),
    ("quality/cinematic", "Cinematic"),
];
const AUDIO: &[Button] = &[
    ("volume/fall", "Falls"),
    ("volume/surf", "Surf"),
    ("volume/creek", "Creeks"),
    ("volume/spray", "Spray"),
    ("volume/bubbles", "Bubbles"),
    ("volume/rainfall", "Rain"),
    ("reset", "Reset all"),
    ("water", "Appearance"),
    ("preset/export", "Export preset"),
    ("preset/import", "Import preset"),
];
const OPTICS: &[Button] = &[
    ("toggle/foam", "Foam"),
    ("toggle/spray", "Spray"),
    ("toggle/ripples", "Ripples"),
    ("toggle/caustics", "Caustics"),
    ("toggle/underwater", "Underwater"),
    ("toggle/biome", "Biome color"),
    ("toggle/mud", "Mud"),
    ("toggle/transparency", "Clarity"),
    ("toggle/storms", "Storms"),
    ("contact", "More details"),
];
const CONTACT: &[Button] = &[
    ("toggle/sediment", "Sediment"),
    ("toggle/algae", "Algae"),
    ("toggle/mist", "Mist"),
    ("toggle/bubbles", "Bubbles"),
    ("toggle/wetness", "Wet edges"),
    ("toggle/depth", "Depth color"),
    ("toggle/refraction", "Refraction"),
    ("toggle/optics", "Optics"),
    ("toggle/droplets", "Camera drops"),
    ("settings", "All settings"),
];
const PHYSICS: &[Button] = &[
    ("previous", "Previous"),
    ("next", "Next control"),
    ("less", "−1"),
    ("more", "+1"),
    ("lower", "Less"),
    ("raise", "More"),
];
impl Guide {
    fn waiting(&self) -> bool {
        self.panel_request
            .is_some_and(|(_, t)| t.elapsed().as_secs() < 4)
    }
    fn can_edit(&self, id: &str) -> bool {
        if id == "server" {
            return true;
        }
        if self.waiting() {
            return false;
        }
        if id == "refresh" {
            return true;
        }
        if !self.editor.ready() || self.panel_request.is_some() {
            return false;
        }
        match id {
            "apply" => self.editor.dirty(),
            "previous" | "next" => !self.editor.dirty(),
            _ => true,
        }
    }
    fn prepare_panel(&mut self, save: bool) -> Option<String> {
        self.ticket = if self.ticket == i32::MAX {
            1
        } else {
            self.ticket + 1
        };
        let line = if save {
            self.editor.command(self.ticket)?
        } else {
            format!("/flow panel {}", self.ticket)
        };
        self.panel_request = Some((self.ticket, Instant::now()));
        self.caption = if save {
            "Saving for everyone…"
        } else {
            "Reading shore  ·  Op level 2"
        }
        .into();
        Some(line)
    }
}
pub fn panel_reply(ticket: i32, reply: crate::dial::Reply, snapshot: crate::dial::Snapshot) {
    if let Ok(mut g) = GUIDE.lock()
        && g.page == Page::Physics
        && g.panel_request.is_some_and(|(n, _)| n == ticket)
    {
        g.panel_request = None;
        g.editor.load(snapshot);
        g.caption = match reply {
            crate::dial::Reply::Read => "Apply changes this shore for everyone",
            crate::dial::Reply::Changed => "Changed elsewhere  ·  Reloaded",
            crate::dial::Reply::Saved => "Saved for everyone",
        }
        .into();
    }
}

fn edit_shore(h: &mut dyn ClientHost, id: &str) {
    let (line, ticket) = {
        let Ok(mut g) = GUIDE.lock() else {
            return;
        };
        if id == "physics" && g.page == Page::Server {
            g.page = Page::Physics;
            g.editor = crate::dial::Editor::default();
            g.server_request = None;
            g.held = None;
        } else if g.page != Page::Physics || !g.can_edit(id) {
            return;
        }
        if matches!(id, "physics" | "refresh" | "apply") {
            let Some(line) = g.prepare_panel(id == "apply") else {
                return;
            };
            (line, g.ticket)
        } else {
            g.editor.edit(id);
            g.caption = if g.editor.dirty() {
                "Draft  ·  Apply changes it for everyone"
            } else {
                "Apply changes this shore for everyone"
            }
            .into();
            return;
        }
    };
    if h.send_chat(&line).is_err()
        && let Ok(mut g) = GUIDE.lock()
        && g.panel_request.is_some_and(|(n, _)| n == ticket)
    {
        g.panel_request = None;
        g.caption = "Cannot reach server  ·  Try reload".into();
    }
}

const DEVELOPER: &[Button] = &[
    ("chart", "Next graph"),
    ("hold", "Hold graphs"),
    ("report", "Water balance"),
    ("region", "Region status"),
];

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Cascade Cove",
            Self::Places => "Travel",
            Self::Experiments => "Experiment",
            Self::Sky => "Weather & light",
            Self::Optics => "Water details",
            Self::Contact => "Water and air",
            Self::Audio => "Sound",
            Self::Water => "Water settings",
            Self::Developer => "Developer",
            Self::Server => "Server",
            Self::Physics => "Shore physics",
        }
    }
    fn buttons(self) -> &'static [Button] {
        match self {
            Self::Home => HOME,
            Self::Places => PLACES,
            Self::Experiments => EXPERIMENT,
            Self::Sky => SKY,
            Self::Optics => OPTICS,
            Self::Contact => CONTACT,
            Self::Audio => AUDIO,
            Self::Water => WATER,
            Self::Developer if !SHORE_RECEIVER => {
                &[("hold", "Hold graphs"), ("settings", "Settings")]
            }
            Self::Developer => DEVELOPER,
            Self::Physics => PHYSICS,
            Self::Server => &[
                ("chart", "Flow work"),
                ("hold", "Hold graphs"),
                ("start_time", "Start sample"),
                ("stop_time", "Stop sample"),
            ],
        }
    }
    fn footer(self, world: bool) -> [Button; 3] {
        let home = if world {
            ("home", "Cove")
        } else {
            ("developer", "Statistics")
        };
        match self {
            Self::Water => [home, ("optics", "Details"), ("exit", "Done")],
            Self::Optics => [("water", "Water"), ("audio", "Sound"), ("exit", "Done")],
            Self::Contact => [("optics", "Back"), ("audio", "Sound"), ("exit", "Done")],
            Self::Audio => [home, ("optics", "Details"), ("exit", "Done")],
            Self::Developer => [
                if world { home } else { ("water", "Water") },
                if SHORE_RECEIVER {
                    ("server", "Server")
                } else {
                    ("optics", "Details")
                },
                ("exit", "Done"),
            ],
            Self::Physics => [
                ("server", "Back"),
                ("refresh", "Reload"),
                ("apply", "Apply"),
            ],
            Self::Server => [
                ("developer", "Client"),
                ("physics", "Physics"),
                ("exit", "Done"),
            ],
            _ => [("home", "Cove"), ("water", "Water"), ("exit", "Done")],
        }
    }
}

pub fn widgets(h: &dyn ClientHost, e: &mut ScreenWidgetsEvent<'_>) {
    if h.mod_screen() != Some(MOD) {
        return;
    }
    let Ok(g) = GUIDE.try_lock() else { return };
    let [x, y, w, b] = layout(e.screen.rect, g.page);
    let margin = 9.;
    let stride = (b - 68.) / 5.;
    let dx = (w - 2. * margin + 4.) * 0.5;
    let (style, quality) = surface::selection();
    for (n, &(id, label)) in g.page.buttons().iter().enumerate() {
        let mut text = label.to_string();
        if let Some((key, value)) = id.split_once('/') {
            if key == "volume" {
                text = format!("{label}  {}%", surface::volume(value));
            }
            if key == "toggle" {
                text = format!(
                    "{}  {}",
                    label,
                    if surface::effect(value) { "On" } else { "Off" }
                );
            }
            if (key == "style" && value == style) || (key == "quality" && value == quality) {
                text = format!("[ {label} ]");
            }
        }
        if id == "chart" && g.chart == Chart::Simulation {
            text = "Host ticks".into();
        }
        if id == "start_time" && g.live.server.last.is_some() {
            text = "New sample".into();
        }
        if id == "hold" && g.held.is_some() {
            text = "Resume graphs".into();
        }
        if g.page == Page::Physics && matches!(id, "lower" | "raise") {
            text = format!(
                "{}{}",
                if id == "lower" { "−" } else { "+" },
                g.editor.jump()
            );
        }
        let row = n / 2
            + if matches!(g.page, Page::Developer | Page::Server) {
                if SHORE_RECEIVER { 3 } else { 4 }
            } else if g.page == Page::Physics {
                2
            } else {
                0
            };
        let rect = [
            x + margin + dx * (n % 2) as f32,
            y + 36. + stride * row as f32,
            dx - 4.,
            (stride - 2.).min(20.),
        ];
        let mut button = ScreenWidget::button(id, Text::literal(text), rect);
        if g.page == Page::Physics {
            button.active = g.can_edit(id);
        }
        e.widgets.push(button);
    }
    let dx = (w - 2. * margin + 4.) / 3.;
    for (n, (id, label)) in g.page.footer(g.world).into_iter().enumerate() {
        let mut button = ScreenWidget::button(
            id,
            Text::literal(label),
            [x + margin + n as f32 * dx, y + b - 26., dx - 4., 18.],
        );
        if g.page == Page::Physics {
            button.active = g.can_edit(id);
        }
        if id == "home" && g.page == Page::Home {
            button.active = false;
        }
        e.widgets.push(button);
    }
}
pub fn click(h: &dyn ClientHost, e: &ScreenWidgetClickEvent<'_>) -> Option<bool> {
    if h.mod_screen() != Some(MOD) || e.owner != MOD {
        return None;
    }
    let mut g = GUIDE.lock().ok()?;
    if !g
        .page
        .buttons()
        .iter()
        .chain(g.page.footer(g.world).iter())
        .any(|v| v.0 == e.id)
    {
        return None;
    }
    g.pending = Some(e.id.to_owned());
    Some(true)
}
pub fn draw(h: &dyn ClientHost, e: &mut ScreenRenderBackgroundEvent<'_>) {
    if h.mod_screen() != Some(MOD) {
        return;
    }
    let Ok(g) = GUIDE.try_lock() else {
        return;
    };
    let [x, y, w, b] = layout(e.screen.rect, g.page);
    let d = &mut e.draw;
    d.fill_gradient([x, y, w, b], 0xee0d2633, 0xee07131d);
    d.fill([x, y, w, 1.], 0xff5bdece);
    d.text("Flow", [x + 9., y + 8.], 0xff7feada, true);
    d.text(g.page.title(), [x + 44., y + 8.], 0xfff0fbff, true);
    let line =
        if g.page == Page::Server && g.server_request.is_some_and(|t| t.elapsed().as_secs() >= 4) {
            "No reply  ·  Check operator access".to_owned()
        } else if g.page == Page::Physics && g.panel_request.is_some() && !g.waiting() {
            "No reply  ·  Check shore and op access".into()
        } else if !g.caption.is_empty() {
            g.caption.clone()
        } else {
            match g.page {
                Page::Home => "Follow the river from lake to sea.".into(),
                Page::Places => "Visit in Spectator. Explore to build.".into(),
                Page::Experiments => "Visit the gate before operating it.".into(),
                Page::Sky => "Changes the showcase for everyone.".into(),
                Page::Developer | Page::Server => {
                    let (_, mode) = surface::selection();
                    let q = match (mode, auto_quality()) {
                        ("auto", 1) => "Auto · Low",
                        ("auto", 4) => "Auto · Potato",
                        ("auto", _) => "Auto",
                        _ => mode,
                    };
                    let (_, title) = g.chart.series(g.readings());
                    let state = if g.held.is_some() {
                        "Held"
                    } else if g.page == Page::Server {
                        "Server"
                    } else {
                        q
                    };
                    format!("{title}  ·  {state}")
                }
                Page::Physics => "Op level 2  ·  Shared shore".into(),
                Page::Audio => format!(
                    "{} active sources  ·  click to change",
                    crate::soundscape::active()
                ),
                Page::Water | Page::Optics | Page::Contact => {
                    let (s, q) = surface::selection();
                    format!("{s}  /  {q}   ·   Local appearance")
                }
            }
        };
    let fit = ((w - 18.) / d.text_width(&line).max(1.)).min(1.);
    d.text_scaled(&line, [x + 9., y + 21.], 0xffb1d2da, false, fit);
    if g.page == Page::Physics {
        let left = x + 9.;
        let width = w - 18.;
        if let Some((label, live, draft)) = g.editor.display() {
            let fit = (width / d.text_width(&label).max(1.)).min(1.);
            d.text_scaled(&label, [left, y + 37.], 0xfff0fbff, false, fit);
            let top = y + 51.;
            d.fill([left, top, width, 5.], 0xff24444f);
            d.fill(
                [left, top, width * draft, 5.],
                if g.editor.dirty() {
                    0xffffbf62
                } else {
                    0xff60decd
                },
            );
            d.fill([left + (width - 2.) * live, top - 2., 2., 9.], 0xffffffff);
        } else {
            d.text("Needs an active shore", [left, y + 37.], 0xff9bbfc9, false);
        }
    }
    if matches!(g.page, Page::Developer | Page::Server) {
        let readings = g.readings();
        let (series, _) = g.chart.series(readings);
        let plot = (b - 68.) * (if SHORE_RECEIVER { 0.6 } else { 0.8 }) - 23.;
        let bar = (w - 18.) / SAMPLES as f32;
        d.fill([x + 9., y + 36., w - 18., plot], 0xa0000a10);
        let data = &series.values[..series.count];
        let peak = data.iter().copied().fold(0.0_f32, f32::max);
        let mean = data.iter().sum::<f32>() / series.count.max(1) as f32;
        let cursor = ((e.screen.mouse[0] - x - 9.) / bar).floor();
        let hover = cursor >= 0.
            && cursor < series.count as f32
            && (y + 36. ..=y + 36. + plot).contains(&e.screen.mouse[1]);
        let tint = match g.chart {
            Chart::Frames | Chart::Cells => 0xff65e0ca,
            Chart::Parcels | Chart::Storage | Chart::Simulation => 0xffbda6ff,
            Chart::Payload | Chart::Interval | Chart::Ticks => 0xff64bdeb,
        };
        for n in 0..series.count {
            let v = series.get(n);
            let height = (v / peak.max(0.001)) * plot;
            let left = x + 9. + n as f32 * bar;
            let color = if g.chart == Chart::Frames && v > 33.33 {
                0xffffb464
            } else {
                tint
            };
            if height > 0. {
                d.fill([left, y + 36. + plot - height, bar, height], color);
            }
            if hover && cursor as usize == n {
                d.fill([left, y + 36., bar.max(1.), plot], 0xaaffffff);
            }
        }
        let stats = if series.count == 0 {
            "Waiting for samples".to_owned()
        } else if hover {
            let n = cursor as usize;
            format!(
                "Sample {} of {}  ·  {:.2}",
                n + 1,
                series.count,
                series.get(n)
            )
        } else {
            format!("Mean {mean:.2}  ·  Peak {peak:.2}  ·  n {}", series.count)
        };
        let context = if g.page == Page::Server {
            readings.server.status(g.held.is_some(), g.chart)
        } else if !SHORE_RECEIVER {
            "Flow Visuals  ·  Local frames".to_owned()
        } else if readings.last_packet.is_none() {
            "No shore data in view".to_owned()
        } else {
            let range = if readings.distant { "Far" } else { "Near" };
            let wet = readings.cells.get(readings.cells.count - 1);
            let air = readings.parcels.get(readings.parcels.count - 1);
            match g.chart {
                Chart::Payload | Chart::Interval => format!(
                    "{} updates  ·  {} KiB received",
                    readings.updates,
                    readings.bytes / 1024
                ),
                Chart::Storage => "Latest cell, parcel and ice arrays".to_owned(),
                _ => format!("{range}  ·  {wet:.0} wet cells  ·  {air:.0} parcels"),
            }
        };
        for (i, line) in [stats, context].iter().enumerate() {
            let scale = ((w - 18.) / d.text_width(line).max(1.)).min(0.88);
            d.text_scaled(
                line,
                [x + 9., y + 38. + plot + 9. * i as f32],
                0xffdeeff6,
                false,
                scale,
            );
        }
    }
}

pub fn replay(start: bool) {
    if let Ok(mut g) = GUIDE.lock() {
        if start && g.request.take().is_some_and(|t| t.elapsed().as_secs() < 8) {
            g.trial = Some((Instant::now(), 0, 0., 0.));
            g.caption.clear();
        } else if let Some((time, n, total, peak)) = g.trial.take() {
            g.caption = format!(
                "{n} frames / {:.1}s · {:.1} ms avg · {peak:.1} ms max",
                time.elapsed().as_secs_f64(),
                total / n.max(1) as f64
            );
            g.chart = Chart::Frames;
            g.held = None;
            g.page = Page::Developer;
            g.opening = 10;
        }
    }
}
fn server_action(id: &str) -> Option<String> {
    Some(match id {
        "surf_high" => "/flow waves 185".to_owned(),
        "surf_norm" => "/flow waves 100".to_owned(),
        "surf_calm" => "/flow waves 0".to_owned(),
        "flow_off" => "/flow dryfall".to_owned(),
        "flow_on" => "/flow fall 0 175 -11".to_owned(),
        "report" => "/flow surf".to_owned(),
        "region" => "/flow status".to_owned(),
        _ if PLACES
            .iter()
            .chain(SKY)
            .chain(EXPERIMENT)
            .chain(HOME)
            .any(|v| v.0 == id) =>
        {
            format!("/flow show {id}")
        }
        _ => return None,
    })
}
pub fn tick(h: &mut dyn ClientHost) {
    let (pending, open) = {
        let Ok(mut g) = GUIDE.try_lock() else { return };
        let open = g.opening > 0;
        g.opening = g.opening.saturating_sub(1);
        (g.pending.take(), open)
    };
    if open
        && h.mod_screen_open(MOD)
        && let Ok(mut g) = GUIDE.lock()
    {
        g.opening = 0;
    }
    let Some(id) = pending else {
        return;
    };
    if h.mod_screen() != Some(MOD) {
        return;
    }
    let id = id.as_str();
    if SHORE_RECEIVER
        && matches!(
            id,
            "physics"
                | "previous"
                | "next"
                | "more"
                | "less"
                | "raise"
                | "lower"
                | "refresh"
                | "apply"
        )
    {
        edit_shore(h, id);
        return;
    }
    let page = match id {
        "home" => Some(Page::Home),
        "places" => Some(Page::Places),
        "experiments" => Some(Page::Experiments),
        "sky" => Some(Page::Sky),
        "optics" => Some(Page::Optics),
        "contact" => Some(Page::Contact),
        "audio" => Some(Page::Audio),
        "water" => Some(Page::Water),
        "developer" => Some(Page::Developer),
        "server" if SHORE_RECEIVER => Some(Page::Server),
        _ => None,
    };
    if let Some(page) = page {
        if let Ok(mut g) = GUIDE.lock() {
            g.held = None;
            g.chart = if page == Page::Server {
                Chart::Ticks
            } else {
                Chart::Frames
            };
            g.page = page;
            g.panel_request = None;
            g.server_request = None;
            g.caption.clear();
        }
        return;
    }
    if SHORE_RECEIVER && matches!(id, "start_time" | "stop_time") {
        let start = id == "start_time";
        if let Ok(mut g) = GUIDE.lock() {
            if g.page != Page::Server {
                return;
            }
            g.held = None;
            g.server_request = Some(Instant::now());
            g.caption = if start {
                "Requesting sample  ·  Op level 2"
            } else {
                "Stopping sample"
            }
            .into();
        }
        if h.send_chat(if start {
            "/flow graph true"
        } else {
            "/flow graph false"
        })
        .is_err()
            && let Ok(mut g) = GUIDE.lock()
        {
            g.server_request = None;
            g.caption = "Cannot contact the server".into();
        }
        return;
    }
    if matches!(id, "chart" | "hold") {
        if let Ok(mut g) = GUIDE.lock() {
            if id == "hold" {
                g.hold()
            } else {
                g.chart = g.chart.next()
            }
            g.caption.clear();
        }
        return;
    }
    if id == "reset" || id.contains('/') {
        let (key, value) = id.split_once('/').unwrap_or(("reset", ""));
        let line =
            surface::change(h, key, value).unwrap_or_else(|| "Water settings unavailable".into());
        if let Ok(mut g) = GUIDE.lock() {
            g.caption = line;
        }
        return;
    }
    h.mod_screen_close(MOD);
    if id == "settings" {
        if !h.open_mod_settings(MOD) {
            let _ = h.chat_line_tagged(
                "guide",
                Text::literal("Open Options > Mods > Flow > Config"),
            );
        }
        return;
    }
    if id == "benchmark"
        && let Ok(mut g) = GUIDE.lock()
    {
        g.request = Some(Instant::now());
    }
    if let Some(line) = server_action(id)
        && let Err(problem) = h.send_chat(&line)
    {
        let _ = h.chat_line_tagged("guide", Text::literal(problem));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_leaves_water_visible_and_small_screens_keep_the_full_dialog() {
        for w in [320., 358., 426., 512., 684., 854.] {
            let [x, y, a, b] = layout([0., 0., w, 240.], Page::Water);
            assert!(x >= 0. && y >= 0. && x + a <= w && y + b <= 240.);
            if w >= 358. {
                assert!(w - x - a >= 120.);
            } else {
                assert_eq!(2. * x + a, w);
            }
        }
        assert_eq!(frame_budget(120, 30), 1000. / 30.);
        assert_eq!(frame_budget(60, 260), 1000. / 60.);
        assert_eq!(frame_budget(144, 0), 1000. / 144.);
    }

    #[test]
    fn auto_uses_each_frame_once_and_steps_back_up_gradually() {
        let mut a = Cadence::default();
        let cap = Some(frame_budget(120, 30));
        for _ in 0..2 {
            assert_eq!(a.decide(50., cap), 0);
        }
        assert_eq!(a.decide(50., cap), 1);
        for _ in 0..2 {
            assert_eq!(a.decide(50., cap), 1);
        }
        assert_eq!(a.decide(50., cap), 4);
        for _ in 0..5 {
            assert_eq!(a.decide(33.4, cap), 4);
        }
        assert_eq!(a.decide(33.4, cap), 1);
        for _ in 0..5 {
            assert_eq!(a.decide(33.4, cap), 1);
        }
        assert_eq!(a.decide(33.4, cap), 0);
        for _ in 0..2 {
            assert_eq!(a.decide(80., cap), 0);
        }
        assert_eq!(a.decide(80., Some(50.)), 0);
        assert_eq!(a.decide(80., None), 0);
        assert_eq!(a.slow, 0);
    }
    #[test]
    fn a_pause_cannot_drive_multiple_decisions_even_at_low_fps() {
        let mut a = Cadence::default();
        for _ in 0..9 {
            assert_eq!(a.sample(100.), None);
        }
        assert_eq!(a.sample(650.), Some(100.));
        assert_eq!(a.sample(f32::NAN), None);
        for _ in 0..9 {
            assert_eq!(a.sample(100.), None);
        }
        assert_eq!(a.sample(100.), Some(100.));
        assert_eq!(a.sample(1000.), None);
        for _ in 0..4 {
            assert_eq!(a.sample(16.), None);
        }
        assert_eq!(a.sample(16.), Some(16.));
    }
    #[test]
    fn charts_wrap_and_hold_without_stopping_live_samples() {
        let mut g = Guide::default();
        for n in 0..SAMPLES + 3 {
            g.live.frames.push(n as f32);
        }
        assert_eq!(g.live.frames.count, SAMPLES);
        assert_eq!(g.live.frames.get(0), 3.);
        g.live.observe(Moment(10), 2048, 25, 7, 8192, false);
        assert_eq!(g.live.gaps.count, 0);
        g.hold();
        g.live.observe(Moment(150_000_010), 1024, 10, 2, 4096, true);
        g.live.frames.push(500.);
        for expected in [130., 25., 7., 2., 8.] {
            if g.chart == Chart::Interval {
                assert_eq!(g.chart.series(g.readings()).0.count, 0);
                g.chart = g.chart.next();
            }
            let (s, _) = g.chart.series(g.readings());
            assert_eq!(s.get(s.count - 1), expected);
            g.chart = g.chart.next();
        }
        assert!(g.chart == Chart::Frames);
        assert_eq!(g.readings().updates, 1);
        g.hold();
        assert_eq!(g.readings().frames.get(SAMPLES - 1), 500.);
        assert_eq!(g.readings().bytes, 3072);
        assert_eq!(g.readings().gaps.get(0), 150.);
        assert!(g.readings().distant);
        assert!(server_action("chart").is_none() && server_action("hold").is_none());
    }
    #[test]
    fn another_recording_does_not_mix_hosts_or_invent_clock_samples() {
        let mut s = Server::default();
        s.record(20., 4., Some(1.), 595);
        s.record(20., 7., Some(2.), 590);
        assert_eq!(s.ticks.count, 2);
        assert_eq!(s.solver.get(1), 2.);
        s.record(15., 5., None, 595);
        assert_eq!(s.ticks.count, 1);
        assert_eq!(s.solver.count, 0);
        assert!(s.status(false, Chart::Simulation).contains("native"));
        assert!(Chart::Ticks.next().next() == Chart::Ticks);
        assert_eq!(
            Page::Developer.footer(false)[1].0 == "server",
            SHORE_RECEIVER
        );
    }
    #[test]
    fn client_only_has_no_shore_commands_or_empty_traces() {
        let buttons = Page::Developer.buttons();
        assert_eq!(buttons.iter().any(|(id, _)| *id == "chart"), SHORE_RECEIVER);
        assert_eq!(
            buttons.iter().any(|(id, _)| server_action(id).is_some()),
            SHORE_RECEIVER
        );
    }
    #[test]
    fn widget_actions_have_bounded_command_vocabulary() {
        assert!(server_action("open").is_some());
        assert!(server_action("open\nop Steve").is_none());
        assert!(server_action("style/voxel").is_none());
        assert!(server_action("unshore").is_none());
        assert_eq!(
            server_action("flow_on").as_deref(),
            Some("/flow fall 0 175 -11")
        );
    }
}
