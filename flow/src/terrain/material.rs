//! The terrain vertex's alpha is a light code on stock Horizon.
//! Use the block atlas for coverage. Only the shader draws moving detail.
use mod_api::*;
use std::sync::atomic::{AtomicBool, Ordering};

const ID: &str = "flow:block/transmission";
static PRESENT: AtomicBool = AtomicBool::new(false);
static CLEAR: AtomicBool = AtomicBool::new(true);

pub(crate) fn register(e: &mut RegisterRuntimeSpritesEvent<'_>) {
    e.sprites.push(RuntimeSprite {
        atlas: TextureAtlas::Blocks,
        id: Identifier::parse(ID).unwrap(),
        png: palette(),
    });
}

pub(crate) fn stitched(h: &dyn ClientHost, e: &TextureAtlasStitchedEvent) {
    if e.atlas == TextureAtlas::Blocks {
        let ok = h
            .texture_sprites(&[ID])
            .first()
            .is_some_and(Option::is_some);
        PRESENT.store(ok, Ordering::Release);
    }
}

pub(super) fn change(clear: bool) -> bool {
    CLEAR.swap(clear, Ordering::AcqRel) != clear
}

pub(super) fn active() -> bool {
    PRESENT.load(Ordering::Acquire)
}

#[derive(Clone, Copy)]
pub(super) enum Sheet {
    Pack,
    Glass,
    Solid,
}
impl Sheet {
    pub(super) fn current() -> Self {
        if !CLEAR.load(Ordering::Acquire) {
            Self::Solid
        } else if active() {
            Self::Pack
        } else {
            Self::Glass
        }
    }

    // The second half of the same atlas contains a side-on view. The
    // light rim belongs only to the free surface. A deep column must
    // never repeat that rim on every block or at a section boundary.
    pub(super) fn wall(
        self,
        tint: u32,
        positions: [[f32; 3]; 4],
        origin: [i32; 3],
        top: bool,
        foot: bool,
    ) -> (&'static str, [[f32; 2]; 4], u32) {
        if !matches!(self, Self::Pack) {
            let (id, uv) = self.sample(tint, positions, origin);
            return (id, uv, tint);
        }
        let u = ((((tint >> 24) + 8) / 17) as f32 + 0.5) / 16.;
        let head = if top { 8.5 } else { 13.5 };
        let toe = if foot { 15.5 } else { 13.5 };
        let uv = [head, toe, toe, head].map(|row| [u, row / 16.]);
        // The atlas carries the absorption colour. Keep a contribution
        // from the biome and let perpendicular facets catch different sky.
        let exposure = if positions[0][0] == positions[3][0] {
            219
        } else {
            255
        };
        let channel = |shift: u32| {
            let hue = (tint >> shift) & 255;
            ((hue + 3 * 255) * exposure / 1020) << shift
        };
        (ID, uv, channel(16) | channel(8) | channel(0))
    }

    pub(super) fn sample(
        self,
        color: u32,
        positions: [[f32; 3]; 4],
        origin: [i32; 3],
    ) -> (&'static str, [[f32; 2]; 4]) {
        match self {
            Self::Pack => {
                let a = color >> 24;
                // Columns encode coverage. Always use a texel centre so
                // precision and filtering cannot mix in the opposite edge.
                let u = (((a + 8) / 17) as f32 + 0.5) / 16.;
                // Subtle variation between deep and shallow columns.
                // Shared corners evaluate identically across chunk edges,
                // including on the far side of the world's float precision limit.
                let uv = positions.map(|[x, _, z]| {
                    let x = origin[0] + x.round() as i32;
                    let z = origin[2] + z.round() as i32;
                    let s = field(x, z);
                    [u, (4.0 + 7.0 * s * (a as f32 / 255.)) / 16.]
                });
                (ID, uv)
            }
            // A modpack may have exhausted the runtime sprite budget.
            Self::Glass => (
                "minecraft:block/white_stained_glass",
                [[0.53125, 0.46875]; 4],
            ),
            Self::Solid => ("minecraft:block/white_concrete", [[0.53125, 0.46875]; 4]),
        }
    }
}

fn field(x: i32, z: i32) -> f32 {
    // Broad changes of shade follow the bottom. No animation is baked
    // into a section, and advancing the client clock never remeshes it.
    let x = x as i64;
    let z = z as i64;
    let band = |a: i64, span: i64| (a.rem_euclid(span) as f32 / span as f32 - 0.5).abs() - 0.25;
    band(7 * x + 4 * z, 131) + 0.50 * band(11 * z - 3 * x, 89) + 0.34 * band(13 * x - 17 * z, 73)
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    png.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    png.extend_from_slice(kind);
    png.extend_from_slice(payload);
    let mut crc = !0_u32;
    for &b in kind.iter().chain(payload) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb88320 } else { 0 };
        }
    }
    png.extend_from_slice(&(!crc).to_be_bytes());
}

// A single stored zlib block avoids a native PNG dependency in the mod.
// This 16×16 lookup table is created only at load and on pack reload.
fn palette() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(
        &mut png,
        b"IHDR",
        &[0, 0, 0, 16, 0, 0, 0, 16, 8, 6, 0, 0, 0],
    );
    let len = 16_u16 * (1 + 16 * 4);
    let mut data = Vec::with_capacity(11 + usize::from(len));
    data.extend([0x78, 0x01, 1]);
    data.extend(len.to_le_bytes());
    data.extend((!len).to_le_bytes());
    // Texel centres 0..7 retain the original horizontal transmission
    // range. Below them the air interface scatters white, longer paths
    // lose red first, and the foot gets less light from the open sky.
    let wall = [
        [218, 255, 249, 255],
        [95, 227, 222, 196],
        [51, 208, 211, 179],
        [31, 185, 197, 189],
        [22, 162, 182, 214],
        [18, 137, 164, 239],
        [13, 113, 142, 247],
        [9, 81, 110, 255],
    ];
    for row in 0..16_u8 {
        data.push(0);
        for x in 0..16_u8 {
            if row < 8 {
                let light = 210 + row * 45 / 7;
                data.extend([light, light, light, x * 17]);
            } else {
                let [r, g, b, a] = wall[usize::from(row - 8)];
                data.extend([r, g, b, ((u16::from(x) * u16::from(a) + 7) / 15) as u8]);
            }
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &data[7..] {
        a = (a + u32::from(v)) % 65521;
        b = (b + a) % 65521;
    }
    data.extend(((b << 16) | a).to_be_bytes());
    chunk(&mut png, b"IDAT", &data);
    chunk(&mut png, b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shallow_depths_reveal_the_bed_and_deep_columns_absorb_more_light() {
        let png = palette();
        assert!(png.len() < 1200);
        let mut last = 0;
        for depth in 1..=8 {
            let tint = super::super::tint(0x3f76e4, depth, false);
            let (id, uv) = Sheet::Pack.sample(tint, [[0.; 3]; 4], [0, 0, 0]);
            assert_eq!(id, ID);
            let [u, v] = uv[0].map(|s| (s * 16.) as usize);
            // 8 byte signature, 25 IHDR, 8 IDAT prefix, 7 zlib prefix,
            // one filter byte per scanline followed by RGBA.
            let coverage = png[48 + 65 * v + 1 + 4 * u + 3];
            assert!(coverage > last && coverage < 240);
            assert!(i32::from(coverage).abs_diff((tint >> 24) as i32) <= 8);
            last = coverage;
        }
    }
    #[test]
    fn only_the_top_of_a_column_has_a_lit_rim_and_thin_films_stay_clear() {
        let png = palette();
        let quad = [[1., 1., 0.], [1., 0., 0.], [1., 0., 1.], [1., 1., 1.]];
        let pixels = |tint, surface, foot| {
            let (id, uv, _) = Sheet::Pack.wall(tint, quad, [0; 3], surface, foot);
            assert_eq!(id, ID);
            uv.map(|[u, v]| {
                let offset = 49 + 65 * (v * 16.) as usize + 4 * (u * 16.) as usize;
                <[u8; 4]>::try_from(&png[offset..offset + 4]).unwrap()
            })
        };
        let tint = super::super::tint(0x3f76e4, 4, true);
        let head = pixels(tint, true, false);
        let middle = pixels(tint, false, false);
        let bottom = pixels(tint, false, true);
        assert_eq!(head[1], middle[0]);
        assert_eq!(middle[1], bottom[0]);
        assert!(head[0][0] > middle[0][0] * 4);
        assert!(bottom[1][1] < middle[0][1]);
        let film = pixels(super::super::film_tint(tint, 0.11), true, true);
        assert!(film.iter().all(|p| p[3] < head[0][3] / 2));
    }

    #[test]
    fn opposite_sections_share_uvs_and_a_missing_sprite_keeps_water_visible() {
        for x in [-29999984, -16, 0, 16, 29999984] {
            let color = 0xf12a9388;
            let (id, a) = Sheet::Pack.sample(color, [[16., 0., 0.]; 4], [x - 16, 0, -128]);
            let (_, b) = Sheet::Pack.sample(color, [[0., 0., 0.]; 4], [x, 0, -128]);
            assert_eq!(a, b);
            assert!(a[0].iter().all(|z| (0.0..1.0).contains(z)));
            let glass = Sheet::Glass.sample(color, [[0.; 3]; 4], [0; 3]).0;
            let solid = Sheet::Solid.sample(color, [[0.; 3]; 4], [0; 3]).0;
            assert_ne!(id, glass);
            assert_ne!(glass, solid);
        }
    }
}
