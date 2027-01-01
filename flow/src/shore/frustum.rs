//! The stock vertex stage projects the corners we send. Reject a face only
//! when a single side of the view excludes its entire convex hull. An edge
//! crossing the view can have all four corners outside different sides.
use mod_api::{ClientHost, WorldRenderView};

#[derive(Clone, Copy)]
pub(super) struct Frustum([[f32; 4]; 4]);

impl Frustum {
    pub(super) fn current(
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

    pub(super) fn new(view: [f32; 16], projection: [f32; 16], offset: [f32; 3]) -> Option<Self> {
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

    #[inline]
    pub(super) fn excludes(&self, corners: &[[f32; 3]; 4]) -> bool {
        self.0.iter().any(|&[a, b, c, d]| {
            corners
                .iter()
                .all(|&[x, y, z]| a * x + b * y + c * z + d < 0.)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const I: [f32; 16] = [
        1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
    ];
    const P: [f32; 16] = [
        0.5, 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., 0., 0., 0.05, 0.,
    ];

    #[test]
    fn unseen_faces_leave_without_opening_a_seam() {
        let f = Frustum::new(I, P, [0.; 3]).unwrap();
        for p in [
            [0., 0., 7.],
            [-25., 0., -10.],
            [0., 12., -10.],
            [0., -12., -10.],
        ] {
            assert!(f.excludes(&[p; 4]));
        }
        // All corners outside the projection but the face covers the screen.
        assert!(!f.excludes(&[
            [-32., -20., -10.],
            [-32., 20., -10.],
            [32., 20., -10.],
            [32., -20., -10.]
        ]));
        assert!(!f.excludes(&[[20.01, 0., -10.]; 4]));
        assert!(!f.excludes(&[[0., 0., 2.], [1., 0., -1.], [-1., 0., -1.], [-1., 0., 2.]]));
        assert!(Frustum::new([0.; 16], P, [0.; 3]).is_none());
        assert!(Frustum::new(I, P, [f32::NAN; 3]).is_none());
    }

    #[test]
    fn culling_preserves_all_visible_vertices_and_camera_contacts() {
        use super::super::{Mesh, tests::water_scene};
        let (mut f, mut mat) = water_scene();
        mat.optics = false;
        mat.eye = [0., 66., 8.];
        let offset = std::array::from_fn(|i| (mat.origin[i] - mat.eye[i]) as f32);
        for (i, c) in f.now.cells.iter_mut().enumerate() {
            c.height = (i % 29) as f32 / 28.;
            c.velocity = [0.22, -0.45];
            c.fresh = (i % 20) as f32 / 20.;
            c.foam = (i % 13) as f32 / 13.;
        }
        let mut full = Mesh::default();
        let mut visible = Mesh {
            frustum: Frustum::new(I, P, offset),
            ..Mesh::default()
        };
        // Reject only faces entirely beyond one of the *unexpanded*
        // projection planes in this independent reference check.
        let at_risk = |q: &mod_api::PipelineQuad| {
            ![(0, 1.), (0, -1.), (1, 1.), (1, -1.)]
                .into_iter()
                .any(|(axis, sign)| {
                    q.corners.iter().all(|p| {
                        let side = (p[axis] - mat.eye[axis]) * if axis == 0 { 0.5 } else { 1. };
                        sign * side > mat.eye[2] - p[2]
                    })
                })
        };
        for style in 1..=3 {
            mat.style = style;
            for alpha in [0., 0.375, 0.875, 1.] {
                full.assemble(&f, mat, alpha);
                visible.assemble(&f, mat, alpha);
                assert!(visible.sheet > 0 && visible.sheet < full.sheet * 2 / 3);
                let reference = full.quads.iter().filter(|q| at_risk(q));
                let submitted = visible.quads.iter().filter(|q| at_risk(q));
                assert!(reference.eq(submitted));
                assert_eq!(visible.at_eye(&f, mat.eye), full.at_eye(&f, mat.eye));
            }
        }
    }

    #[test]
    fn local_water_is_tested_with_view_rotation_and_translation() {
        // Rotate a camera looking down +X to view space -Z, one block bob.
        let v = [
            0., 0., -1., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0., 1., 0., 1.,
        ];
        let f = Frustum::new(v, P, [-16., -2., -12.]).unwrap();
        for x in 0..32 {
            for z in 0..40 {
                for y in -8..=12 {
                    let [x, y, z] = [x, y, z].map(|v| v as f32);
                    let w = x - 16.;
                    if w > 0. && (z - 12.).abs() <= 2. * w && (y - 1.).abs() <= w {
                        assert!(!f.excludes(&[[x, y, z]; 4]));
                    }
                }
            }
        }
        assert!(f.excludes(&[[5., 1., 12.]; 4]));
    }
}
