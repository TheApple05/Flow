use crate::surface::visibility::Frustum;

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
    fn a_wave_can_enter_the_bottom_of_the_projection() {
        let f = Frustum::new(I, P, [0.; 3]).unwrap();
        let base = [[0., -1.4, -1.]; 4];
        assert!(f.excludes(&base));
        assert!(!f.rising(0.38).excludes(&base));
        assert!(f.rising(0.38).excludes(&[[0., 1.4, -1.]; 4]));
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
    fn a_partly_visible_fall_keeps_every_strand_and_wisp_in_order() {
        use super::super::{Bead, Mesh, tests::water_scene};
        let (mut frame, mut mat) = water_scene();
        frame.now.mouth = Some([8., 56., 8.]);
        frame.now.step = 33;
        for lane in 0..2 {
            for age in 1..=56 {
                let p = Bead {
                    pos: [7.5 + f32::from(lane), 56.2 - f32::from(age), 8.],
                    linked: age != 27,
                    lane,
                    age,
                    jet: 15,
                    speed: [0.; 3],
                    spill: None,
                    crest: None,
                };
                frame.now.air.push(p);
                frame.prev.as_mut().unwrap().air.push(Bead {
                    pos: [p.pos[0] - 0.5, p.pos[1] + 0.4, 8.5],
                    ..p
                });
            }
        }
        // Pan from the impact to just above the lip. Include a narrow
        // side view where the frayed edge can appear before its centre.
        for offset in [
            [-8., 0., -17.],
            [-8., -26., -13.],
            [-8., -58., -15.],
            [-17., -23., -12.],
        ] {
            let clip = Frustum::new(I, P, offset).unwrap();
            mat.eye = std::array::from_fn(|k| mat.origin[k] - f64::from(offset[k]));
            for style in 1..=3 {
                mat.style = style;
                for alpha in [0., 0.375, 0.875, 1.] {
                    let draw = |frustum| {
                        let mut m = Mesh {
                            frustum,
                            ..Default::default()
                        };
                        m.cell.clone_from(&frame.now.cells);
                        m.fall(&frame, mat, alpha);
                        m
                    };
                    let full = draw(None);
                    let seen = draw(Some(clip));
                    assert!(seen.quads.len() < full.quads.len());
                    if style == 2 {
                        assert!(!full.filaments.is_empty());
                    }
                    for (all, actual) in [
                        (&full.quads, &seen.quads),
                        (&full.filaments, &seen.filaments),
                    ] {
                        let expected = all.iter().filter(|q| {
                            let relative = q
                                .corners
                                .map(|p| std::array::from_fn(|k| (p[k] - mat.origin[k]) as f32));
                            !clip.excludes(&relative)
                        });
                        assert!(
                            expected.eq(actual.iter()),
                            "offset={offset:?} style={style} alpha={alpha}"
                        );
                    }
                }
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
