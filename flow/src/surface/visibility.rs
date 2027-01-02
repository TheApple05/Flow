//! The stock vertex stage projects the corners we send. Reject a face only
//! when a single side of the view excludes its entire convex hull. An edge
//! crossing the view can have all four corners outside different sides.
use mod_api::{ClientHost, WorldRenderView};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Frustum([[f32; 4]; 4]);

impl Frustum {
    pub(crate) fn current(
        host: &dyn ClientHost,
        view: &WorldRenderView,
        origin: [f64; 3],
    ) -> Option<Self> {
        let camera = host.camera()?;
        if camera.position != view.camera
            || camera.partial_tick != view.partial_tick
            || camera.dimension != "minecraft:overworld"
            || host.shader_pack_active()
        {
            return None;
        }
        // Subtract in double precision, including near the world border.
        let offset = std::array::from_fn(|i| (origin[i] - camera.position[i]) as f32);
        Self::new(camera.view, camera.projection, offset)
    }

    pub(crate) fn new(view: [f32; 16], projection: [f32; 16], offset: [f32; 3]) -> Option<Self> {
        // Matrices in Horizon's camera snapshot are column major. The depth
        // convention is reversed Z. Leave both depth planes to the rasterizer.
        let row = |i: usize| -> [f32; 4] {
            std::array::from_fn(|j| {
                projection[i] * view[j * 4]
                    + projection[4 + i] * view[j * 4 + 1]
                    + projection[8 + i] * view[j * 4 + 2]
                    + projection[12 + i] * view[j * 4 + 3]
            })
        };
        let w = row(3);
        let planes = [(0, 1.), (0, -1.), (1, 1.), (1, -1.)].map(|(axis, sign)| {
            let side = row(axis);
            let mut p: [f32; 4] = std::array::from_fn(|i| w[i] * 1.06 + sign * side[i]);
            let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            // Leave room for rasterization at the edge and numerical error.
            p[3] += p[0] * offset[0] + p[1] * offset[1] + p[2] * offset[2] + 0.2 * length;
            (length > 0.0001 && p.iter().all(|x| x.is_finite())).then_some(p)
        });
        Some(Self([planes[0]?, planes[1]?, planes[2]?, planes[3]?]))
    }

    /// Expand each plane by the greatest possible increase of the dot
    /// product as the water rises. Reuse one visibility list through the
    /// entire interpolation interval, even when the crest crosses a plane.
    pub(crate) fn rising(self, height: f32) -> Self {
        self.expanded(0., height)
    }

    // Support of a box extending sideways by radius and upwards by
    // height. Shift the planes once before testing the centre lines.
    pub(crate) fn expanded(mut self, radius: f32, height: f32) -> Self {
        for p in &mut self.0 {
            p[3] += p[1].max(0.) * height + (p[0].abs() + p[2].abs()) * radius;
        }
        self
    }

    #[inline]
    pub(crate) fn excludes<const N: usize>(&self, corners: &[[f32; 3]; N]) -> bool {
        self.0.iter().any(|&[a, b, c, d]| {
            corners
                .iter()
                .all(|&[x, y, z]| a * x + b * y + c * z + d < 0.)
        })
    }
}
