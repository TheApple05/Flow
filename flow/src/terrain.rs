//! Replace vanilla water in the existing terrain pass. Section workers build
//! the quiet and distant water once. Only the bounded server surface is drawn
//! separately, leaving the renderer's stock collision, fog and chunk ownership.
use mod_api::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub(crate) mod falls;
pub(crate) mod material;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static AREA: Mutex<Option<Area>> = Mutex::new(None);
static KEYS: OnceLock<Keys> = OnceLock::new();
// Resolve the level property once on the main thread. Section workers
// and the live spill overlay must use the same registry and height.
static WATER_LEVELS: OnceLock<[BlockState; 16]> = OnceLock::new();

fn falling(state: BlockState, fluid: impl FnOnce() -> bool) -> bool {
    WATER_LEVELS
        .get()
        .map_or_else(fluid, |keys| keys[8..].contains(&state))
}

pub(crate) fn source_water() -> Option<BlockState> {
    WATER_LEVELS.get().map(|states| states[0])
}

fn level_height(level: usize) -> f32 {
    if level >= 8 {
        1.
    } else {
        (8 - level) as f32 / 9.
    }
}

fn exposed_height(state: BlockState, fluid: impl FnOnce() -> Option<FluidState>) -> Option<f32> {
    if let Some(n) = WATER_LEVELS
        .get()
        .and_then(|keys| keys.iter().position(|s| *s == state))
    {
        return Some(level_height(n));
    }
    // Plants, bubble columns and hosts without the vanilla level table
    // retain their own fluid state. A missing value cannot start a fall.
    let f = fluid()?;
    if f.falling {
        Some(1.)
    } else {
        (f.amount > 0).then_some(f32::from(f.amount.min(8)) / 9.)
    }
}
static WINDOWS: OnceLock<std::collections::HashSet<BlockKey>> = OnceLock::new();

// A section mesh has no Host. Sample chunk palettes while the column is
// adopted, and only reject a section if all six lookups ruled it out.
// Never hold the lock across a call to Horizon. The mask can overestimate
// wet sections until unload, but a placement must be visible immediately.
const OVERWORLD: &str = "minecraft:overworld";
static CLIENT_READY: AtomicBool = AtomicBool::new(false);
static VIEW_OVERWORLD: AtomicBool = AtomicBool::new(false);
static COLUMNS: std::sync::LazyLock<Mutex<Columns>> = std::sync::LazyLock::new(Mutex::default);

#[derive(Default)]
struct Columns {
    falls: falls::Index,
    masks: std::collections::HashMap<[i32; 2], u32>,
    dry: u64,
    possible_water: u64,
    unknown: u64,
    reopened: u64,
}

impl Columns {
    // Vanilla Overworld heights, -64 through 319. A custom section
    // outside this band takes the ordinary worker path.
    fn bit(y: i32) -> Option<u32> {
        (-4..20).contains(&y).then(|| 1 << (y + 4))
    }

    fn possible(&mut self, [x, y, z]: [i32; 3]) -> bool {
        let check = Self::bit(y >> 4).zip(self.masks.get(&[x >> 4, z >> 4]));
        match check {
            Some((bit, mask)) if mask & bit == 0 => {
                self.dry += 1;
                false
            }
            Some(_) => {
                self.possible_water += 1;
                true
            }
            None => {
                self.unknown += 1;
                true
            }
        }
    }

    fn include(&mut self, [x, y, z]: [i32; 3]) {
        if let Some(bit) = Self::bit(y >> 4)
            && let Some(bits) = self.masks.get_mut(&[x >> 4, z >> 4])
            && *bits & bit == 0
        {
            self.reopened += 1;
            *bits |= bit;
        }
    }
}

pub fn report() -> String {
    match COLUMNS.lock() {
        Ok(m) => format!(
            "Flow terrain columns={} dry={} candidates={} unknown={} reopened={} atlas={} fall_sections={} fall_keys={}",
            m.masks.len(),
            m.dry,
            m.possible_water,
            m.unknown,
            m.reopened,
            u8::from(material::active()),
            m.falls.sections(),
            u8::from(WATER_LEVELS.get().is_some()),
        ),
        Err(_) => "Flow terrain index unavailable".into(),
    }
}

pub fn ready() {
    CLIENT_READY.store(true, Ordering::Release);
}

pub fn view(overworld: bool) {
    VIEW_OVERWORLD.store(overworld, Ordering::Release);
}

pub fn forget(pos: [i32; 2]) {
    if CLIENT_READY.load(Ordering::Acquire)
        && let Ok(mut m) = COLUMNS.lock()
    {
        m.masks.remove(&pos);
        m.falls.forget(pos);
    }
}

pub fn column(h: &dyn Host, dimension: &str, pos: [i32; 2]) {
    if dimension != OVERWORLD || !CLIENT_READY.load(Ordering::Acquire) {
        return;
    }
    // A mesh can finish before the full column packet. Invalidate the
    // old palette immediately, but retain pending fall hints until the new
    // section arrives. The client revalidates them against current blocks.
    if let Ok(mut m) = COLUMNS.lock() {
        m.masks.remove(&pos);
    }
    let Some(&k) = KEYS.get() else {
        return;
    };
    let Some(chunk) = h.level(dimension).and_then(|level| h.chunk(level, pos)) else {
        return;
    };
    let mut bits = 0;
    for key in [k.water, k.seagrass, k.tall, k.kelp, k.stem, k.bubbles] {
        let Some(sections) = chunk.sections_with_block(h, key) else {
            return;
        };
        for y in sections {
            if let Some(bit) = Columns::bit(y) {
                bits |= bit;
            }
        }
    }
    if let Ok(mut m) = COLUMNS.lock() {
        m.masks.insert(pos, bits);
    }
}

pub fn changed(pos: BlockPos, state: BlockState) {
    if CLIENT_READY.load(Ordering::Acquire)
        && KEYS.get().is_some_and(|k| k.wet(state.block()))
        && let Ok(mut m) = COLUMNS.lock()
    {
        m.include([pos.x, pos.y, pos.z]);
    }
}

// The server already sends the velocity at the surface. Retain a damped
// sample per wet column. Terrain workers consult it only for an actual
// plant inside the managed area, never requesting a remesh for a gust.
#[derive(Default)]
pub(crate) struct Current {
    pub origin: Option<[i32; 3]>,
    pub width: usize,
    // Surface, wet depth and horizontal velocity in local coordinates.
    pub samples: Vec<[f32; 4]>,
}
pub(crate) static CURRENT: Mutex<Current> = Mutex::new(Current {
    origin: None,
    width: 0,
    samples: Vec::new(),
});

impl Current {
    fn lean(&self, [x, y, z]: [i32; 3]) -> Option<[f32; 2]> {
        let [ox, oy, oz] = self.origin?;
        let dx = usize::try_from(x - ox).ok()?;
        let dz = usize::try_from(z - oz).ok()?;
        if dx >= self.width {
            return None;
        }
        let [surface, depth, vx, vz] = *self.samples.get(dz * self.width + dx)?;
        let above = surface - (y - oy) as f32;
        if above <= 0. || above > depth + 0.125 {
            return None;
        }
        let scale = 0.34 * above.min(1.) / (0.52 + vx.hypot(vz));
        Some([vx * scale, vz * scale])
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Boundary {
    Hidden,
    Air,
    Window,
}

impl Boundary {
    // Keep faces away from coplanar glass. Move the entire face along
    // the inward normal, never along the waterline or across a section.
    fn inset(self, mut quad: [[f32; 3]; 4], normal: [i32; 3]) -> [[f32; 3]; 4] {
        if self == Self::Window {
            for p in &mut quad {
                for k in 0..3 {
                    p[k] -= normal[k] as f32 / 1024.;
                }
            }
        }
        quad
    }
}

#[derive(Clone, Copy)]
struct Keys {
    water: BlockKey,
    air: [BlockKey; 3],
    seagrass: BlockKey,
    tall: BlockKey,
    kelp: BlockKey,
    stem: BlockKey,
    bubbles: BlockKey,
}

static UPPER: OnceLock<BlockState> = OnceLock::new();

impl Keys {
    #[inline]
    fn wet(self, b: BlockKey) -> bool {
        b == self.water
            || b == self.seagrass
            || b == self.tall
            || b == self.stem
            || b == self.kelp
            || b == self.bubbles
    }

    fn boundary(
        self,
        level: &dyn BlockAndTintGetter,
        window: &mut Window<BlockState>,
        at: [i32; 3],
    ) -> Boundary {
        let key = window.state(level, at).block();
        if self.wet(key) {
            Boundary::Hidden
        } else if self.air.contains(&key) {
            Boundary::Air
        } else if WINDOWS.get().is_some_and(|set| set.contains(&key))
            && !level.fluid_state(at).is_some_and(|f| f.amount > 0)
        {
            Boundary::Window
        } else {
            Boundary::Hidden
        }
    }

    fn vegetation(
        self,
        level: &dyn BlockAndTintGetter,
        state: BlockState,
        [x, y, z]: [i32; 3],
    ) -> Option<Frond> {
        let b = state.block();
        if b == self.seagrass {
            Some(Frond::Grass)
        } else if b == self.stem {
            Some(Frond::Stem)
        } else if b == self.kelp {
            Some(Frond::Kelp)
        } else if b == self.tall {
            let upper = UPPER.get().map_or_else(
                || level.block_state([x, y - 1, z]).block() == self.tall,
                |s| *s == state,
            );
            Some(if upper { Frond::Top } else { Frond::Base })
        } else {
            None
        }
    }
}

/// Hidden water in a stock section counts as air to its neighbours. Mask
/// the fluid in these plant blocks as well and put their cutouts back in
/// the same section, including plants below the dynamic shore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frond {
    Grass,
    Base,
    Top,
    Kelp,
    Stem,
}
impl Frond {
    fn sprite(self) -> &'static str {
        match self {
            Self::Grass => "minecraft:block/seagrass",
            Self::Base => "minecraft:block/tall_seagrass_bottom",
            Self::Top => "minecraft:block/tall_seagrass_top",
            Self::Kelp => "minecraft:block/kelp",
            Self::Stem => "minecraft:block/kelp_plant",
        }
    }

    // Keep both vertices of every joint fixed, including when the lower
    // and upper halves belong to sections built from different snapshots.
    fn bend(self, quad: &mut SectionQuad, [x, y, z]: [f32; 3], [u, v]: [f32; 2]) {
        if matches!(self, Self::Base | Self::Stem) || (u == 0. && v == 0.) {
            return;
        }
        for p in &mut quad.positions {
            if p[1] > y + 0.5 {
                p[0] += 2. * u * if u > 0. { x + 1. - p[0] } else { p[0] - x };
                p[2] += 2. * v * if v > 0. { z + 1. - p[2] } else { p[2] - z };
                p[1] -= 0.5 * (u * u + v * v);
                p[0] = p[0].clamp(x, x + 1.);
                p[2] = p[2].clamp(z, z + 1.);
            }
        }
    }
    fn emit(
        self,
        [x, y, z]: [f32; 3],
        light: [u8; 2],
        mut add: impl FnMut(SectionQuad) -> bool,
    ) -> bool {
        // The four seagrass planes form an open clump. Kelp crosses at
        // the centre. Use both windings so the leaves survive a dive.
        const CLUMP: [[f32; 4]; 4] = [
            [0., 0.25, 1., 0.25],
            [1., 0.75, 0., 0.75],
            [0.25, 1., 0.25, 0.],
            [0.75, 0., 0.75, 1.],
        ];
        const CROSS: [[f32; 4]; 2] = [[0.05, 0.05, 0.95, 0.95], [0.95, 0.05, 0.05, 0.95]];
        let planes: &[_] = match self {
            Self::Kelp | Self::Stem => &CROSS,
            _ => &CLUMP,
        };
        for &[a, b, c, d] in planes {
            let mut quad = SectionQuad {
                positions: [
                    [x + a, y, z + b],
                    [x + c, y, z + d],
                    [x + c, y + 1., z + d],
                    [x + a, y + 1., z + b],
                ],
                uvs: [[0., 1.], [1., 1.], [1., 0.], [0., 0.]],
                color: u32::MAX,
                light,
                translucent: false,
            };
            if !add(quad) {
                return false;
            }
            quad.positions.reverse();
            quad.uvs.reverse();
            if !add(quad) {
                return false;
            }
        }
        true
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub lip: Option<[i32; 3]>,
    /// Number of full, surveyed water blocks beyond each seaward edge.
    pub reach: [u8; 32],
    pub water_y: i32,
}
impl Area {
    fn seaward(self, x: i32, z: i32) -> bool {
        let col = i64::from(x) - i64::from(self.min[0]);
        let distance = i64::from(z) - i64::from(self.max[2]);
        distance > 0
            && self
                .reach
                .get(col as usize)
                .is_some_and(|&r| distance <= i64::from(r))
    }
    pub fn includes_eye(self, p: [i32; 3]) -> bool {
        self.excludes(p)
            || (self.seaward(p[0], p[2]) && (self.min[1]..=self.max[1]).contains(&p[1]))
    }
    pub fn excludes(self, [x, y, z]: [i32; 3]) -> bool {
        let [a, b, c] = self.min;
        let [i, j, k] = self.max;
        ((a..=i).contains(&x) && (b..=j).contains(&y) && (c..=k).contains(&z))
            || (y == self.water_y && self.seaward(x, z))
            || self.lip.is_some_and(|[u, v, w]| {
                x.abs_diff(u) <= 5 && (b..v - 1).contains(&y) && (w - 3..=w + 6).contains(&z)
            })
    }
    fn refresh(self, host: &mut dyn ClientHost) {
        let mut top = self.max;
        top[2] += i32::from(self.reach.into_iter().max().unwrap_or_default());
        let mut bottom = self.min;
        if let Some([_, y, z]) = self.lip {
            top[1] = top[1].max(y);
            bottom[2] = bottom[2].min(z - 3);
        }
        let _ = host.remesh_sections(bottom, top);
    }
}

struct Water;
#[mod_api::horizon_part]
impl BlockPart for Water {
    fn block_render_visibility(&self, host: &dyn ClientHost, e: &mut BlockRenderVisibilityEvent) {
        if ACTIVE.load(Ordering::Acquire) {
            if KEYS.get().is_some_and(|k| k.tall == e.state.block())
                && e.state
                    .property(&host.block_states(), "half")
                    .ok()
                    .flatten()
                    == Some("upper")
            {
                let _ = UPPER.set(e.state);
            }
            e.hidden = true;
        }
    }
}
pub fn register(r: &mut dyn Registrar) {
    let water = r.block_key("minecraft:water");
    let air =
        ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"].map(|id| r.block_key(id));
    let keys = Keys {
        water,
        air,
        seagrass: r.block_key("minecraft:seagrass"),
        tall: r.block_key("minecraft:tall_seagrass"),
        kelp: r.block_key("minecraft:kelp"),
        stem: r.block_key("minecraft:kelp_plant"),
        bubbles: r.block_key("minecraft:bubble_column"),
    };
    // SectionGeometry has no host metadata for an arbitrary neighbor.
    // Resolve these keys once. Transparent blocks are still solid to the
    // solver. A waterlogged pane must not create a second internal wall.
    WINDOWS.get_or_init(|| {
        let mut blocks = std::collections::HashSet::from([
            r.block_key("minecraft:barrier"),
            r.block_key("minecraft:glass"),
            r.block_key("minecraft:glass_pane"),
            r.block_key("minecraft:tinted_glass"),
            r.block_key("minecraft:ice"),
            r.block_key("minecraft:frosted_ice"),
            r.block_key("minecraft:honey_block"),
            r.block_key("minecraft:slime_block"),
        ]);
        for dye in [
            "white",
            "orange",
            "magenta",
            "light_blue",
            "yellow",
            "lime",
            "pink",
            "gray",
            "light_gray",
            "cyan",
            "purple",
            "blue",
            "brown",
            "green",
            "red",
            "black",
        ] {
            blocks.insert(r.block_key(&format!("minecraft:{dye}_stained_glass")));
            blocks.insert(r.block_key(&format!("minecraft:{dye}_stained_glass_pane")));
        }
        blocks
    });
    let _ = KEYS.set(keys);
    for key in [
        water,
        keys.seagrass,
        keys.tall,
        keys.kelp,
        keys.stem,
        keys.bubbles,
    ] {
        r.block_part(key, Water);
    }
}
pub fn geometry(e: &mut AddSectionGeometryEvent<'_>) {
    e.renderers.register(Arc::new(Water));
}
pub fn unload() {
    ACTIVE.store(false, Ordering::Release);
    view(false);
    if let Ok(mut m) = COLUMNS.lock() {
        *m = Columns::default();
    }
    if let Ok(mut speeds) = CURRENT.lock() {
        *speeds = Current::default();
    }
    if let Ok(mut a) = AREA.lock() {
        *a = None;
    }
}
pub fn sync(host: &mut dyn ClientHost, enabled: bool, clear: bool, next: Option<Area>) {
    let enabled = enabled && KEYS.get().is_some();
    if enabled && WATER_LEVELS.get().is_none() {
        let states: Option<Vec<_>> = (0..=15)
            .map(|i| host.block_state_id(&format!("minecraft:water[level={i}]")))
            .collect();
        if let Some(keys) = states.and_then(|v| v.try_into().ok()) {
            let _ = WATER_LEVELS.set(keys);
        }
    }
    let previous = if let Ok(mut area) = AREA.lock() {
        std::mem::replace(&mut *area, next)
    } else {
        return;
    };
    let changed = material::change(clear);
    if ACTIVE.swap(enabled, Ordering::AcqRel) != enabled || (enabled && changed) {
        // Only a change to surface coverage invalidates existing sections.
        host.refresh_render_visibility();
    } else if enabled && previous != next {
        if let Some(a) = previous {
            a.refresh(host);
        }
        if let Some(a) = next {
            a.refresh(host);
        }
    }
}

pub(crate) const SIDES: [[i32; 2]; 4] = [[-1, 0], [0, 1], [1, 0], [0, -1]];
// A worker has a snapshot and can see a one-cell border. Reuse reads
// within that callback only, including across consecutive Y layers.
// A call for a deeper column sample goes straight to the snapshot.
struct Window<T> {
    x: i32,
    y: i32,
    z: i32,
    planes: [Vec<Option<T>>; 3],
    heights: [f32; 18 * 18],
}

impl<T: Copy> Window<T> {
    fn new([x, y, z]: [i32; 3]) -> Self {
        Self {
            x: x - 1,
            y,
            z: z - 1,
            planes: std::array::from_fn(|_| vec![None; 18 * 18]),
            heights: [-1.; 18 * 18],
        }
    }

    fn advance(&mut self) {
        self.planes.rotate_left(1);
        self.planes[2].fill(None);
        self.heights.fill(-1.);
        self.y += 1;
    }

    #[inline]
    fn index(&self, [x, _, z]: [i32; 3]) -> usize {
        debug_assert!((0..18).contains(&(x - self.x)) && (0..18).contains(&(z - self.z)));
        ((z - self.z) * 18 + (x - self.x)) as usize
    }

    #[inline]
    fn read(&mut self, pos: [i32; 3], fetch: impl FnOnce() -> T) -> T {
        let at = self.index(pos);
        let plane = (pos[1] - self.y + 1) as usize;
        match self.planes.get_mut(plane) {
            Some(row) => *row[at].get_or_insert_with(fetch),
            None => fetch(),
        }
    }
}

impl Window<BlockState> {
    #[inline]
    fn state(&mut self, level: &dyn BlockAndTintGetter, p: [i32; 3]) -> BlockState {
        self.read(p, || level.block_state(p))
    }

    fn height(&mut self, level: &dyn BlockAndTintGetter, keys: Keys, p: [i32; 3]) -> f32 {
        let at = self.index(p);
        if self.heights[at] < 0. {
            let [x, y, z] = p;
            self.heights[at] = if keys.wet(self.state(level, [x, y + 1, z]).block()) {
                1.
            } else {
                exposed_height(self.state(level, p), || level.fluid_state(p)).unwrap_or(0.89)
            };
        }
        self.heights[at]
    }
}

// Shared by the permanent terrain and the nearby optical sheet. Build
// the same corner no matter which cell or section supplied it. Only an
// exposed bed at the current elevation thins a flowing front. Treat
// walls, glass, missing neighbours and unsupported drops separately.
#[derive(Default)]
pub(crate) struct WaterCorner {
    sum: f64,
    weight: u8,
    dry: u8,
    full: bool,
}

impl WaterCorner {
    #[inline]
    pub(crate) fn water(&mut self, level: f64) {
        let source = level >= 0.88;
        let weight = if source { 10 } else { 1 };
        self.full |= level >= 1.;
        self.weight += weight;
        self.sum += level * f64::from(weight);
    }

    #[inline]
    pub(crate) fn dry_bed(&mut self) {
        self.dry += 1;
    }

    #[inline]
    pub(crate) fn level(&self) -> f64 {
        if self.full {
            return 1.;
        }
        let y = self.sum / f64::from(self.weight.max(1));
        if self.dry == 0 {
            return y;
        }
        // The first advancing cell on gravel can itself be eight eighths.
        // A source affects the interior weighting, but its near face still
        // runs out over the exposed bed. Leave a thin continuous film.
        let wet = 1. - 0.25 * f64::from(self.dry);
        y * (0.055 + 0.945 * wet * wet * wet)
    }
}

fn corner(
    window: &mut Window<BlockState>,
    level: &dyn BlockAndTintGetter,
    keys: Keys,
    [x, y, z]: [i32; 3],
    own: f32,
    dx: i32,
    dz: i32,
) -> f32 {
    let mut edge = WaterCorner::default();
    edge.water(f64::from(own));
    for [i, j] in [[dx, 0], [0, dz], [dx, dz]] {
        let p = [x + i, y, z + j];
        let block = window.state(level, p).block();
        if keys.wet(block) {
            let h = window.height(level, keys, p);
            if h >= 1. {
                return 1.;
            }
            edge.water(f64::from(h));
        } else if keys.air.contains(&block) {
            let under = window.state(level, [p[0], y - 1, p[2]]).block();
            if !keys.wet(under) && !keys.air.contains(&under) {
                edge.dry_bed();
            }
        }
    }
    edge.level() as f32
}

// Thin sheets should not project the same cyan wall as a full drop.
// Use the actual edge height, keeping the bed and full falls unchanged.
fn film_tint(tint: u32, thickness: f32) -> u32 {
    let a = (tint >> 24) as f32;
    let thick = (thickness * 1.125).clamp(0., 1.);
    let coverage = (17. + (a - 17.) * thick).round() as u32;
    (coverage << 24) | (tint & 0xffffff)
}

pub(crate) fn tint(biome: u32, depth: u32, vertical: bool) -> u32 {
    let b = biome & 255;
    let g = (biome >> 8) & 255;
    let r = (biome >> 16) & 255;
    let blend = |c: u32, shallow: u32, deep: u32| {
        ((c * 2 + ((shallow * (8 - depth) + deep * depth) / 8) * 5) / 7).min(255)
    };
    let a = if vertical {
        148
    } else {
        (61 + depth * 18).min(205)
    };
    (a << 24) | (blend(r, 57, 19) << 16) | (blend(g, 191, 84) << 8) | blend(b, 168, 121)
}

impl SectionGeometry for Water {
    fn add(&self, origin: [i32; 3], cx: &mut dyn SectionGeometryContext) {
        if !ACTIVE.load(Ordering::Acquire) {
            return;
        }
        let Some(&keys) = KEYS.get() else {
            return;
        };
        if VIEW_OVERWORLD.load(Ordering::Acquire)
            && COLUMNS.lock().is_ok_and(|mut m| !m.possible(origin))
        {
            return;
        }
        let area = AREA.lock().ok().and_then(|a| *a);
        let [ox, oy, oz] = origin;
        let mut window = Window::new(origin);
        let sheet = material::Sheet::current();
        let track = Columns::bit(oy >> 4).is_some();
        let mut hints = Vec::new();
        let tile = |cx: &mut dyn SectionGeometryContext, positions, color, light, wall| {
            let (id, uvs, color) = if let Some((top, foot)) = wall {
                sheet.wall(color, positions, origin, top, foot)
            } else {
                let (id, uv) = sheet.sample(color, positions, origin);
                (id, uv, color)
            };
            cx.add(
                id,
                SectionQuad {
                    positions,
                    uvs,
                    color: color | 0xff00_0000,
                    light,
                    translucent: true,
                },
            )
        };
        for y in 0..16 {
            if y != 0 {
                window.advance();
            }
            for z in 0..16 {
                for x in 0..16 {
                    let level = cx.level();
                    let p = [ox + x, oy + y, oz + z];
                    let state = window.state(level, p);
                    if !keys.wet(state.block()) {
                        continue;
                    }
                    if state.block() != keys.water
                        && let Some(plant) = keys.vegetation(level, state, p)
                    {
                        let light = [LightLayer::Sky, LightLayer::Block]
                            .map(|l| level.brightness(l, p).clamp(0, 15) as u8);
                        let lean = area
                            .filter(|a| a.excludes(p))
                            .and_then(|_| CURRENT.lock().ok()?.lean(p))
                            .unwrap_or_default();
                        let base = [x as f32, y as f32, z as f32];
                        if !plant.emit(base, light, |mut q| {
                            plant.bend(&mut q, base, lean);
                            cx.add(plant.sprite(), q)
                        }) {
                            return;
                        }
                    }
                    if area.is_some_and(|a| a.excludes(p)) {
                        continue;
                    }
                    let level = cx.level();
                    let [wx, wy, wz] = p;
                    let above = [wx, wy + 1, wz];
                    let top = !keys.wet(window.state(level, above).block());
                    let sides =
                        SIDES.map(|[i, k]| keys.boundary(level, &mut window, [wx + i, wy, wz + k]));
                    let bottom = keys.boundary(level, &mut window, [wx, wy - 1, wz]);
                    if !top && bottom == Boundary::Hidden && sides == [Boundary::Hidden; 4] {
                        continue;
                    }
                    let h = if top {
                        window.height(level, keys, p)
                    } else {
                        1.
                    };
                    let base = [[0, 0], [0, 1], [1, 1], [1, 0]]
                        .map(|[u, v]| [(x + u) as f32, y as f32, (z + v) as f32]);
                    let mut cap = base;
                    for (v, [dx, dz]) in cap.iter_mut().zip([[-1, -1], [-1, 1], [1, 1], [1, -1]]) {
                        v[1] += if !top || h == 1. {
                            1.
                        } else {
                            corner(&mut window, level, keys, p, h, dx, dz)
                        };
                    }
                    let mut depth = 1;
                    while depth < 8 && keys.wet(window.state(level, [wx, wy - depth, wz]).block()) {
                        depth += 1;
                    }
                    let biome = level.block_tint(p, ColorResolver::Water);
                    let light = [LightLayer::Sky, LightLayer::Block]
                        .map(|l| level.brightness(l, above).clamp(0, 15) as u8);
                    if track
                        && state.block() == keys.water
                        && sides.contains(&Boundary::Air)
                        && falling(state, || {
                            level.fluid_state(p).is_some_and(|water| water.falling)
                        })
                    {
                        let mut open = 0;
                        for (i, side) in sides.iter().enumerate() {
                            if *side == Boundary::Air {
                                open |= 1 << i;
                            }
                        }
                        falls::Hint::collect(&mut hints, [x, y, z], open, light);
                    }
                    let tint_side = tint(biome, depth as u32, true);
                    let film = top && depth == 1 && h < 1.;
                    if top {
                        let mut shade = tint(biome, depth as u32, false);
                        if film {
                            let height = cap.iter().map(|v| v[1] - y as f32).sum::<f32>() * 0.25;
                            shade = film_tint(shade, height);
                        }
                        if !tile(cx, cap, shade, light, None) {
                            return;
                        }
                    }
                    for (i, edge) in sides.into_iter().enumerate() {
                        if edge == Boundary::Hidden {
                            continue;
                        }
                        let j = (i + 1) % 4;
                        let [dx, dz] = SIDES[i];
                        let side = edge.inset([cap[i], base[i], base[j], cap[j]], [dx, 0, dz]);
                        let shade = if edge == Boundary::Air && film {
                            film_tint(tint_side, (cap[i][1] + cap[j][1]) * 0.5 - y as f32)
                        } else {
                            tint_side
                        };
                        if !tile(cx, side, shade, light, Some((top, depth == 1))) {
                            return;
                        }
                    }
                    if bottom != Boundary::Hidden {
                        let underside =
                            bottom.inset([base[3], base[2], base[1], base[0]], [0, -1, 0]);
                        if !tile(cx, underside, tint_side, light, None) {
                            return;
                        }
                    }
                }
            }
        }
        if track && let Ok(mut m) = COLUMNS.lock() {
            m.falls.replace(origin, hints);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_spill_thins_over_a_dry_bed_but_not_over_a_drop() {
        let film = 2. / 9.;
        let mut tip = WaterCorner::default();
        tip.water(film);
        let over_drop = tip.level();
        let mut edge = WaterCorner::default();
        edge.water(film);
        edge.water(film);
        edge.dry_bed();
        edge.dry_bed();
        let rim = edge.level();
        let mut point = WaterCorner::default();
        point.water(film);
        for _ in 0..3 {
            point.dry_bed();
        }
        assert_eq!(over_drop, film);
        let tip_height = point.level();
        assert!(0. < tip_height && tip_height < rim && rim < film);
        let side = tint(0x3f76e4, 1, true);
        let thin = film_tint(side, rim as f32);
        assert_eq!(thin & 0xffffff, side & 0xffffff);
        assert!((17..48).contains(&(thin >> 24)));
        assert_eq!(film_tint(side, 1.), side);

        // Turning the camera across a full source or a waterfall must
        // not expose a crack where two sections meet on the same tip.
        for level in [8. / 9., 1.] {
            let at = |left: bool| {
                let mut c = WaterCorner::default();
                c.dry_bed();
                c.water(if left { level } else { film });
                c.water(if left { film } else { level });
                c.level()
            };
            assert_eq!(at(true), at(false));
            if level == 1. {
                assert_eq!(at(false), 1.);
            }
        }
    }

    #[test]
    fn a_source_runs_out_on_gravel_and_holds_at_a_cliff() {
        let mut c = WaterCorner::default();
        c.water(8. / 9.);
        c.water(8. / 9.);
        assert!((c.level() - 8. / 9.).abs() < 1e-9);
        c.dry_bed();
        c.dry_bed();
        assert!((0.08..0.16).contains(&c.level()));
        c.water(1.);
        assert_eq!(c.level(), 1.);
    }

    #[test]
    fn section_reads_keep_exact_neighbors_through_negative_edges_and_layer_turnover() {
        let origin = [-32, -64, 16];
        let mut window = Window::new(origin);
        let mut reads = 0;
        for y in -64..-48 {
            for z in 16..32 {
                for x in -32..-16 {
                    for p in [
                        [x, y, z],
                        [x, y + 1, z],
                        [x, y - 1, z],
                        [x - 1, y, z],
                        [x + 1, y, z],
                        [x, y, z - 1],
                        [x, y, z + 1],
                        [x - 1, y, z - 1],
                        [x + 1, y, z + 1],
                    ] {
                        let sample = window.read(p, || {
                            reads += 1;
                            p
                        });
                        assert_eq!(sample, p);
                    }
                }
            }
            window.advance();
        }
        // At most one state read per distinct coordinate in the halo,
        // including the top and bottom faces. No 3x3x3 corner requests.
        assert_eq!(reads, 16 * (18 * 18 - 2) + 2 * 16 * 16);
        assert_eq!(window.read(origin, || [1; 3]), [1; 3]);
        assert_eq!(window.read(origin, || [2; 3]), [2; 3]);
    }

    #[test]
    fn only_a_loaded_palette_can_rule_out_water_and_placements_reopen_it() {
        let mut m = Columns::default();
        let column = [-2, 3];
        let point = [-17, -1, 51];
        let origin = [-32, -16, 48];
        assert!(m.possible(origin));
        m.masks.insert(column, 0);
        assert!(!m.possible(origin));
        assert!(m.possible([-16, -16, 48]));
        assert!(m.possible([-32, -80, 48]));
        assert!(m.possible([-32, 320, 48]));
        for y in [-64, -1, 0, 319] {
            assert!(!m.possible([-32, y, 48]));
            m.include([point[0], y, point[2]]);
            assert!(m.possible([-32, y & !15, 48]));
        }
        assert!(m.possible(origin));
        assert!(!m.possible([-32, 16, 48]));
        m.include(point);
        assert_eq!(m.reopened, 4);
        assert_eq!((m.dry, m.possible_water, m.unknown), (6, 5, 4));
        m.masks.remove(&column);
        assert!(m.possible([-32, 16, 48]));
    }

    #[test]
    fn a_window_moves_the_water_face_inward_without_opening_a_horizontal_crack() {
        for [dx, dz] in SIDES {
            let side = [dx, 0, dz];
            let edge = if dx + dz > 0 { 16. } else { 0. };
            let axis = usize::from(dz != 0) * 2;
            let mut far = [[0., 13., 0.], [0., 12., 0.], [1., 12., 1.], [1., 13., 1.]];
            for p in &mut far {
                p[axis] = edge;
            }
            assert_eq!(Boundary::Air.inset(far, side), far);
            for (before, after) in far.into_iter().zip(Boundary::Window.inset(far, side)) {
                assert!(after[axis] > 0. && after[axis] < 16.);
                assert_eq!(before[1], after[1]);
                assert_eq!(before[2 - axis], after[2 - axis]);
            }
        }
    }

    #[test]
    fn tips_follow_the_wet_flow_and_both_sides_keep_the_same_anchored_base() {
        let mut stream = Current {
            origin: Some([-16, 63, -12]),
            width: 2,
            samples: vec![[0., 2., 3., -2.]; 4],
        };
        assert!(stream.lean([-14, 62, -12]).is_none());
        assert!(stream.lean([-17, 62, -12]).is_none());
        assert!(stream.lean([-16, 60, -12]).is_none());
        assert!(stream.lean([-16, 63, -12]).is_none());
        let pos = [-15, 61, -11];
        let lean = stream.lean(pos).unwrap();
        assert!(lean[0] > 0. && lean[1] < 0.);
        let base = [15., 15., 15.];
        for plant in [
            Frond::Grass,
            Frond::Kelp,
            Frond::Base,
            Frond::Top,
            Frond::Stem,
        ] {
            let mut corners = Vec::new();
            assert!(plant.emit(base, [15, 0], |mut q| {
                let old = q.positions;
                plant.bend(&mut q, base, lean);
                for (a, b) in old.into_iter().zip(q.positions) {
                    if a[1] == 15. || matches!(plant, Frond::Base | Frond::Stem) {
                        assert_eq!(a, b);
                    } else {
                        assert!(b[0] >= a[0] && b[2] <= a[2] && b[1] < a[1]);
                        assert!(b.into_iter().all(|p| (15.0..=16.0).contains(&p)));
                    }
                }
                corners.push(q.positions);
                true
            }));
            for pair in corners.chunks_exact(2) {
                assert!(pair[0].iter().eq(pair[1].iter().rev()));
            }
        }
        stream.samples[3] = [0., 2., 0., 0.];
        assert_eq!(stream.lean(pos), Some([0.; 2]));
    }

    #[test]
    fn fronds_keep_their_sprite_on_both_sides_and_stay_in_the_section() {
        for (plant, planes) in [
            (Frond::Grass, 4),
            (Frond::Base, 4),
            (Frond::Top, 4),
            (Frond::Stem, 2),
            (Frond::Kelp, 2),
        ] {
            let mut faces = Vec::new();
            assert!(plant.emit([15., 15., 15.], [10, 2], |q| {
                faces.push(q);
                true
            }));
            assert_eq!(faces.len(), planes * 2);
            for pair in faces.chunks_exact(2) {
                let [a, b] = [pair[0], pair[1]];
                assert!(!a.translucent && !b.translucent);
                assert_eq!(a.light, [10, 2]);
                assert!(
                    a.positions
                        .iter()
                        .flatten()
                        .all(|n| (15.0..=16.0).contains(n))
                );
                assert!(
                    a.positions
                        .iter()
                        .zip(b.positions.iter().rev())
                        .all(|(l, r)| l == r)
                );
                assert!(a.uvs.iter().zip(b.uvs.iter().rev()).all(|(l, r)| l == r));
                assert_eq!([a.positions[0][1], a.positions[2][1]], [15., 16.]);
                assert_ne!(a.positions[0], a.positions[1]);
            }
        }
        assert_ne!(Frond::Top.sprite(), Frond::Base.sprite());
        assert_ne!(Frond::Kelp.sprite(), Frond::Stem.sprite());
    }

    #[test]
    fn a_full_section_stops_emitting_immediately() {
        let mut called = 0;
        assert!(!Frond::Grass.emit([0.; 3], [0; 2], |_| {
            called += 1;
            called < 2
        }));
        assert_eq!(called, 2);
    }

    #[test]
    fn cove_replaces_its_own_basin_and_free_fall_only() {
        let a = Area {
            min: [-16, 55, -12],
            max: [15, 73, 27],
            lip: Some([0, 175, -11]),
            water_y: 62,
            reach: std::array::from_fn(|x| if x == 16 { 12 } else { 0 }),
        };
        assert!(a.excludes([0, 123, -13]));
        assert!(a.excludes([0, 62, 28]) && a.excludes([0, 62, 39]));
        assert!(a.includes_eye([0, 64, 33]));
        for q in [[0, 61, 31], [0, 63, 31], [1, 62, 31], [0, 62, 40]] {
            assert!(!a.excludes(q));
        }
        assert!(a.excludes([-16, 63, 27]));
        assert!(!a.excludes([0, 174, -14]));
        assert!(!a.excludes([0, 49, 0]));
        assert!(!a.excludes([16, 63, 0]));
        assert!(tint(0xff3988ee, 8, false) >> 24 > tint(0xff3988ee, 1, false) >> 24);
    }
}
