//! Replace vanilla water in the existing terrain pass. Section workers build
//! the quiet and distant water once. Only the bounded server surface is drawn
//! separately, leaving the renderer's stock collision, fog and chunk ownership.
use mod_api::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static AREA: Mutex<Option<Area>> = Mutex::new(None);
static KEYS: OnceLock<Keys> = OnceLock::new();

#[derive(Clone, Copy)]
struct Keys {
    water: BlockKey,
    air: [BlockKey; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub lip: Option<[i32; 3]>,
}
impl Area {
    pub fn excludes(self, [x, y, z]: [i32; 3]) -> bool {
        let [a, b, c] = self.min;
        let [i, j, k] = self.max;
        ((a..=i).contains(&x) && (b..=j).contains(&y) && (c..=k).contains(&z))
            || self.lip.is_some_and(|[u, v, w]| {
                x.abs_diff(u) <= 5 && (b..v - 1).contains(&y) && (w - 3..=w + 6).contains(&z)
            })
    }
    fn refresh(self, host: &mut dyn ClientHost) {
        let mut top = self.max;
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
    fn block_render_visibility(&self, _: &dyn ClientHost, e: &mut BlockRenderVisibilityEvent) {
        if ACTIVE.load(Ordering::Acquire) {
            e.hidden = true;
        }
    }
}
pub fn register(r: &mut dyn Registrar) {
    let water = r.block_key("minecraft:water");
    let air =
        ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"].map(|id| r.block_key(id));
    let _ = KEYS.set(Keys { water, air });
    r.block_part(water, Water);
}
pub fn geometry(e: &mut AddSectionGeometryEvent<'_>) {
    e.renderers.register(Arc::new(Water));
}
pub fn unload() {
    ACTIVE.store(false, Ordering::Release);
    if let Ok(mut a) = AREA.lock() {
        *a = None;
    }
}
pub fn sync(host: &mut dyn ClientHost, enabled: bool, next: Option<Area>) {
    let enabled = enabled && KEYS.get().is_some();
    let previous = if let Ok(mut area) = AREA.lock() {
        std::mem::replace(&mut *area, next)
    } else {
        return;
    };
    if ACTIVE.swap(enabled, Ordering::AcqRel) != enabled {
        // Only a real on/off transition can remesh the entire loaded world.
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

const SIDES: [[i32; 2]; 4] = [[-1, 0], [0, 1], [1, 0], [0, -1]];
fn height(level: &dyn BlockAndTintGetter, keys: Keys, [x, y, z]: [i32; 3]) -> f32 {
    if level.block_state([x, y + 1, z]).block() == keys.water {
        return 1.;
    }
    level.fluid_state([x, y, z]).map_or(0.89, |f| {
        if f.falling {
            1.
        } else {
            f32::from(f.amount) / 9.
        }
    })
}

fn corner(
    level: &dyn BlockAndTintGetter,
    keys: Keys,
    [x, y, z]: [i32; 3],
    own: f32,
    dx: i32,
    dz: i32,
) -> f32 {
    let mut n = if own >= 0.88 { 5. } else { 1. };
    let mut sum = own * n;
    for [i, j] in [[dx, 0], [0, dz], [dx, dz]] {
        let p = [x + i, y, z + j];
        let block = level.block_state(p).block();
        if block == keys.water {
            let h = height(level, keys, p);
            if h >= 1. {
                return 1.;
            }
            let w = if h >= 0.88 { 5. } else { 1. };
            n += w;
            sum += h * w;
        } else if keys.air.contains(&block) && own < 0.85 {
            n += 0.38;
        }
    }
    sum / n
}

fn tint(biome: u32, depth: u32, vertical: bool) -> u32 {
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
fn tile(
    cx: &mut dyn SectionGeometryContext,
    positions: [[f32; 3]; 4],
    color: u32,
    light: [u8; 2],
) -> bool {
    // One texel of a neutral material. The shape, colour and lighting
    // come from the local fluid and the biome, without a tiled animation.
    cx.add(
        "minecraft:block/white_concrete",
        SectionQuad {
            positions,
            uvs: [[0.53125, 0.46875]; 4],
            color,
            light,
            translucent: true,
        },
    )
}

impl SectionGeometry for Water {
    fn add(&self, origin: [i32; 3], cx: &mut dyn SectionGeometryContext) {
        if !ACTIVE.load(Ordering::Acquire) {
            return;
        }
        let Some(&keys) = KEYS.get() else {
            return;
        };
        let area = AREA.lock().ok().and_then(|a| *a);
        let [ox, oy, oz] = origin;
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let level = cx.level();
                    let p = [ox + x, oy + y, oz + z];
                    if level.block_state(p).block() != keys.water
                        || area.is_some_and(|a| a.excludes(p))
                    {
                        continue;
                    }
                    let [wx, wy, wz] = p;
                    let above = [wx, wy + 1, wz];
                    let top = level.block_state(above).block() != keys.water;
                    let sides = SIDES.map(|[i, k]| {
                        keys.air
                            .contains(&level.block_state([wx + i, wy, wz + k]).block())
                    });
                    let bottom = keys
                        .air
                        .contains(&level.block_state([wx, wy - 1, wz]).block());
                    if !top && !bottom && !sides.iter().any(|&v| v) {
                        continue;
                    }
                    let h = if top { height(level, keys, p) } else { 1. };
                    let base = [[0, 0], [0, 1], [1, 1], [1, 0]]
                        .map(|[u, v]| [(x + u) as f32, y as f32, (z + v) as f32]);
                    let mut cap = base;
                    for (v, [dx, dz]) in cap.iter_mut().zip([[-1, -1], [-1, 1], [1, 1], [1, -1]]) {
                        v[1] += if !top || h == 1. {
                            1.
                        } else {
                            corner(level, keys, p, h, dx, dz)
                        };
                    }
                    let mut depth = 1;
                    while depth < 8 && level.block_state([wx, wy - depth, wz]).block() == keys.water
                    {
                        depth += 1;
                    }
                    let biome = level.block_tint(p, ColorResolver::Water);
                    let light = [LightLayer::Sky, LightLayer::Block]
                        .map(|l| level.brightness(l, above).clamp(0, 15) as u8);
                    let tint_side = tint(biome, depth as u32, true);
                    if top && !tile(cx, cap, tint(biome, depth as u32, false), light) {
                        return;
                    }
                    for (i, visible) in sides.into_iter().enumerate() {
                        let j = (i + 1) % 4;
                        if visible
                            && !tile(cx, [cap[i], base[i], base[j], cap[j]], tint_side, light)
                        {
                            return;
                        }
                    }
                    if bottom && !tile(cx, [base[3], base[2], base[1], base[0]], tint_side, light) {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cove_replaces_its_own_basin_and_free_fall_only() {
        let a = Area {
            min: [-16, 55, -12],
            max: [15, 73, 27],
            lip: Some([0, 175, -11]),
        };
        assert!(a.excludes([0, 123, -13]));
        assert!(a.excludes([-16, 63, 27]));
        assert!(!a.excludes([0, 174, -14]));
        assert!(!a.excludes([0, 49, 0]));
        assert!(!a.excludes([16, 63, 0]));
        assert!(tint(0xff3988ee, 8, false) >> 24 > tint(0xff3988ee, 1, false) >> 24);
    }
}
