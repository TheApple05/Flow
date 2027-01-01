//! Water clinging to the camera. A real wet-to-air transition starts a
//! short trail. Only the occupied rectangles are drawn. No full-screen
//! copy or screen-sized pass, and no simulation state crosses the network.
use mod_api::*;

const ID: &str = "flow:lens";
const LIFE: f32 = 2.6;

pub(super) fn register(e: &mut RegisterRenderPipelinesEvent<'_>) {
    let id = Identifier::parse(ID).unwrap();
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::ThroughWalls,
        )
        .optional(),
    );
}

pub(super) fn resolve(host: &dyn ClientHost) -> Option<RenderPipelineRef> {
    host.render_assets()
        .render_pipeline(&Identifier::parse(ID).unwrap())
        .ok()
}

#[derive(Default)]
pub(super) struct Lens {
    // None for lava, powder snow or an unobserved view.
    water: Option<bool>,
    last: Option<(f64, [f64; 3])>,
    entered: Option<f64>,
    emerged: Option<(f64, u32)>,
    quads: Vec<PipelineQuad>,
    pub(super) visible: usize,
    pub(super) exits: u32,
}

impl Lens {
    pub(super) fn observe(&mut self, kind: &FogType) {
        self.water = match kind {
            FogType::Water => Some(true),
            FogType::Atmospheric => Some(false),
            _ => None,
        };
    }

    fn advance(&mut self, time: f64, pos: [f64; 3]) -> Option<(f32, u32)> {
        let previous = self.last.replace((time, pos));
        if previous.is_none_or(|(when, at)| {
            !(0.0..=10.).contains(&(time - when))
                || at.iter().zip(pos).any(|(a, b)| (a - b).abs() > 3.5)
        }) {
            self.entered = None;
            self.emerged = None;
        }
        match self.water {
            Some(true) => {
                self.entered.get_or_insert(time);
                self.emerged = None;
            }
            Some(false) => {
                if let Some(when) = self.entered.take()
                    && time - when >= 1.0
                {
                    self.exits = self.exits.wrapping_add(1);
                    self.emerged = Some((time, (time as u32).wrapping_mul(747796405) ^ self.exits));
                }
            }
            None => {
                self.entered = None;
                self.emerged = None;
            }
        }
        let (then, seed) = self.emerged?;
        let age = ((time - then) * 0.05) as f32;
        if !(0.0..LIFE).contains(&age) {
            self.emerged = None;
            return None;
        }
        Some((age, seed))
    }

    pub(super) fn draw(
        &mut self,
        host: &dyn ClientHost,
        e: &mut RenderLevelStageEvent<'_>,
        pipeline: Option<RenderPipelineRef>,
        quality: u8,
        sun: f32,
    ) {
        self.visible = 0;
        let Some(pipeline) = pipeline else { return };
        let time = e.view.game_time as f64 + f64::from(e.view.partial_tick);
        let Some((age, seed)) = self.advance(time, e.view.camera) else {
            return;
        };
        let Some(camera) = host.camera() else { return };
        if camera.position != e.view.camera || camera.partial_tick != e.view.partial_tick {
            return;
        }
        let Some(screen) = Screen::new(camera.view, camera.projection, camera.near) else {
            return;
        };
        let amount = match quality {
            4 => 3,
            1 => 5,
            3 | 5 => 16,
            _ => 10,
        };
        let light = ((sun * std::f32::consts::TAU).sin() * 1.6 + 0.24).clamp(0.10, 1.);
        let gravity = camera.view[5].abs().min(1.);
        let usage = e.draw.usage();
        let room = usage.quad_capacity.saturating_sub(usage.quads) as usize;
        self.quads.clear();
        for i in 0..amount {
            if self.quads.len() == room {
                break;
            }
            let Some(d) = bead(seed, i, age, gravity) else {
                continue;
            };
            let corners = [[-1., 1.], [-1., -1.], [1., -1.], [1., 1.]].map(|[u, v]| {
                let delta =
                    screen.project(d.x + u * d.radius * screen.aspect, d.y + v * d.radius * 1.6);
                std::array::from_fn(|k| camera.position[k] + f64::from(delta[k]))
            });
            let tint = ((light * 255.).round() as u32) * 0x010101;
            self.quads.push(PipelineQuad::new(
                corners,
                [[-1., -1.6], [-1., 1.6], [1., 1.6], [1., -1.6]],
                ((255. * d.fade).round() as u32) << 24 | tint,
            ));
        }
        if !self.quads.is_empty() && e.draw.pipeline_quads(pipeline, &self.quads).is_ok() {
            self.visible = self.quads.len();
        }
    }
}

struct Bead {
    x: f32,
    y: f32,
    radius: f32,
    fade: f32,
}

fn bead(seed: u32, i: u32, age: f32, gravity: f32) -> Option<Bead> {
    let mut word = seed ^ i.wrapping_mul(0x9e3779b9);
    let mut sample = || {
        word = word.wrapping_mul(1664525).wrapping_add(1013904223);
        (word >> 8) as f32 / 16777216.
    };
    // Keep the reticle clear. The larger drops overcome adhesion sooner.
    let initial = 0.011 + 0.043 * sample().powi(2);
    let life = 1.04 + (LIFE - 1.04) * sample();
    let fade = ((life - age) / 0.43).clamp(0., 1.);
    if fade <= 0. {
        return None;
    }
    let x = (0.24 + sample() * 0.73) * if i % 2 == 0 { -1. } else { 1. };
    let from = 0.92 - 1.37 * sample();
    let wait = (0.68 + sample() * 0.24 - initial * 11.).max(0.);
    let t = (age - wait).max(0.);
    let terminal = gravity * initial * 18.;
    // Integral of acceleration with linear drag, starting from rest.
    let slide = terminal * (t - 0.18 * (1. - (-t / 0.18).exp()));
    let y = from - slide;
    if y < -1.1 {
        return None;
    }
    let wiggle = 0.37 * initial * (slide * 19. + x * 11.).sin();
    Some(Bead {
        x: x + wiggle,
        y,
        radius: initial * (0.60 + 0.40 * fade),
        fade,
    })
}

// Invert the three rows for clip X, Y and W once. WorldDrawContext
// subtracts the camera from these world-space corners before projection.
struct Screen {
    basis: [[f32; 3]; 3],
    offset: [f32; 3],
    w: f32,
    aspect: f32,
}

impl Screen {
    fn new(view: [f32; 16], projection: [f32; 16], near: f32) -> Option<Self> {
        let row = |i: usize| -> [f32; 4] {
            std::array::from_fn(|j| {
                (0..4)
                    .map(|k| projection[i + 4 * k] * view[j * 4 + k])
                    .sum()
            })
        };
        let [x, y, w] = [0, 1, 3].map(row);
        let cross = |a: [f32; 4], b: [f32; 4]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let basis = [cross(y, w), cross(w, x), cross(x, y)];
        let det = (0..3).map(|k| x[k] * basis[0][k]).sum::<f32>();
        let aspect = (projection[0] / projection[5]).abs();
        if !det.is_finite()
            || det.abs() < 1e-6
            || !(0.08..=6.0).contains(&aspect)
            || !(0.0..=4.).contains(&near)
            || ![x[3], y[3], w[3]].iter().all(|v| v.is_finite())
        {
            return None;
        }
        Some(Self {
            basis: basis.map(|r| r.map(|a| a / det)),
            offset: [x[3], y[3], w[3]],
            w: (near * 1.6).max(0.1),
            aspect,
        })
    }
    fn project(&self, x: f32, y: f32) -> [f32; 3] {
        let p = [x, y, 1.];
        std::array::from_fn(|i| {
            (0..3)
                .map(|k| (p[k] * self.w - self.offset[k]) * self.basis[k][i])
                .sum()
        })
    }
}

/// Intersect the small plane through the face of the camera with the same
/// triangles the renderer drew. World coordinates remain double precision.
/// A missing height leaves an opening at the bank, never an invented surface.
pub(crate) fn crossing(
    host: &dyn ClientHost,
    e: &mut RenderLevelStageEvent<'_>,
    handle: RenderPipelineRef,
    sun: f32,
    silt: f32,
    height: impl Fn([f64; 3]) -> Option<f64>,
) -> usize {
    let eye = e.view.camera;
    let Some(top) = height(eye) else { return 0 };
    let immersion = (top - eye[1]) as f32;
    if !(0.0..0.27).contains(&immersion.abs()) {
        return 0;
    }
    let Some(camera) = host.camera() else {
        return 0;
    };
    if camera.position != eye || camera.partial_tick != e.view.partial_tick {
        return 0;
    }
    let Some(screen) = Screen::new(camera.view, camera.projection, camera.near) else {
        return 0;
    };
    let usage = e.draw.usage();
    if usage.quad_capacity.saturating_sub(usage.quads) < 16 {
        return 0;
    }
    let mut quads = Vec::with_capacity(16);
    screen.waterline(eye, top, sun, silt, height, &mut quads);
    if !quads.is_empty() && e.draw.pipeline_quads(handle, &quads).is_ok() {
        quads.len()
    } else {
        0
    }
}

impl Screen {
    fn waterline(
        &self,
        eye: [f64; 3],
        top: f64,
        sun: f32,
        silt: f32,
        height: impl Fn([f64; 3]) -> Option<f64>,
        out: &mut Vec<PipelineQuad>,
    ) {
        // At most 25 height samples. Each pair of adjacent patches shares
        // the very same positions and signed depths, including at high FOV.
        let nodes = std::array::from_fn::<_, 25, _>(|i| {
            let x = (i % 5) as f32 * 0.5 - 1.0;
            let y = 1.0 - (i / 5) as f32 * 0.5;
            let r = self.project(x, y);
            let pos = std::array::from_fn(|k| eye[k] + f64::from(r[k]));
            let h = height(pos)?;
            // A shelf high over a second pool has its own meniscus.
            if (h - top).abs() > 0.42 {
                return None;
            }
            Some((pos, [x + 4., (h - pos[1]) as f32]))
        });
        // Fade the shallow tint back into the host's deep fog. The line
        // itself follows the projected liquid, including at a tilted view.
        let proximity = ((0.27 - (top - eye[1]).abs()) / 0.14).clamp(0., 1.) as f32;
        let day = ((sun * std::f32::consts::TAU).sin() * 1.35 + 0.31).clamp(0.17, 1.);
        let color = [0.15f32, 0.45, 0.51]
            .into_iter()
            .zip([0.48, 0.37, 0.26])
            .fold((255. * proximity).round() as u32, |c, (a, b)| {
                let value = (a + (b - a) * silt.clamp(0., 1.)) * day.sqrt();
                (c << 8) | (value * 255.).round() as u32
            });
        for j in 0..4 {
            for i in 0..4 {
                let k = j * 5 + i;
                let [Some(a), Some(b), Some(c), Some(d)] =
                    [nodes[k], nodes[k + 5], nodes[k + 6], nodes[k + 1]]
                else {
                    continue;
                };
                let quad = [a, b, c, d];
                let uv = quad.map(|p| p.1);
                if uv.iter().all(|p| p[1] < -0.008) {
                    continue;
                }
                out.push(PipelineQuad::new(quad.map(|p| p.0), uv, color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inclined_wave_cuts_the_screen_and_stops_at_a_vertical_bank() {
        let screen = Screen::new(
            [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
            ],
            [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., 0., 0., 0.05, 0.,
            ],
            0.05,
        )
        .unwrap();
        let eye = [29_000_000., 63., -27_000_000.];
        let mut patches = Vec::new();
        screen.waterline(
            eye,
            63.,
            0.25,
            0.1,
            |p| (p[0] <= eye[0]).then_some(63. + 0.3 * (p[0] - eye[0])),
            &mut patches,
        );
        assert!((4..16).contains(&patches.len()));
        let mut split = false;
        for q in patches {
            for ([x, y, _], [u, v]) in q.corners.into_iter().zip(q.uv) {
                assert!(x <= eye[0] && (3.0..=4.0).contains(&u));
                assert!((63. + 0.3 * (x - eye[0]) - y - f64::from(v)).abs() < 1e-6);
            }
            split |= q.uv.iter().any(|t| t[1] < 0.) && q.uv.iter().any(|t| t[1] > 0.);
        }
        assert!(split);
    }

    #[test]
    fn a_dive_starts_one_trail_and_a_teleport_clears_it() {
        let mut l = Lens::default();
        let eye = [0., 64., 0.];
        l.observe(&FogType::Water);
        assert!(l.advance(0., eye).is_none());
        l.observe(&FogType::Atmospheric);
        assert!(l.advance(0.4, eye).is_none());
        l.observe(&FogType::Water);
        assert!(l.advance(1., eye).is_none());
        l.observe(&FogType::Atmospheric);
        let (age, seed) = l.advance(4., eye).unwrap();
        assert_eq!(age, 0.);
        assert_eq!(l.advance(6., eye), Some((0.1, seed)));
        for t in [12., 20., 28., 36., 44., 52.] {
            assert!(l.advance(t, eye).is_some());
        }
        assert!(l.advance(57., eye).is_none());
        l.observe(&FogType::Water);
        l.advance(58., eye);
        l.observe(&FogType::Atmospheric);
        assert!(l.advance(61., [16., 64., 0.]).is_none());
        assert_eq!(l.exits, 1);
    }

    #[test]
    fn beads_stick_at_first_slide_down_and_keep_the_reticle_clear() {
        for i in 0..16 {
            let start = bead(57, i, 0., 1.).unwrap();
            let flat = bead(57, i, 0.95, 0.).unwrap();
            assert_eq!(flat.y, start.y);
            let moving = bead(57, i, 0.95, 1.).unwrap();
            assert!(moving.y < start.y);
            assert!(moving.x.abs() - moving.radius > 0.15);
            assert!(bead(57, i, LIFE, 1.).is_none());
        }
    }

    #[test]
    fn screen_corners_track_a_rotated_view_with_bob_and_wide_aspect() {
        let view = [
            0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0., 0.015, -0.02, 0.035, 1.,
        ];
        let p = [
            0.9, 0., 0., 0., 0., 1.6, 0., 0., 0., 0., 0., -1., 0., 0., 0.05, 0.,
        ];
        let screen = Screen::new(view, p, 0.05).unwrap();
        for [u, v] in [[0.8, -0.5], [-0.9, 0.2], [0., 0.]] {
            let [x, y, z] = screen.project(u, v);
            let w = -(x + 0.035);
            assert!(w > 0.05);
            assert!(((-z + 0.015) * 0.9 / w - u).abs() < 1e-5);
            assert!(((y - 0.02) * 1.6 / w - v).abs() < 1e-5);
        }
        assert!(Screen::new(view, [0.; 16], 0.05).is_none());
    }
}
