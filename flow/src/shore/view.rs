//! Turn the server's water samples into a continuous, depth-tested surface.
//! The client never owns water. It interpolates between whole observations.
use super::codec::{Bead, Picture, Sample, picture};
use crate::surf::{FREE, H, LANES, N, W};
use mod_api::*;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

const ID: &str = "flow:shore";
const CORNERS: usize = (W + 1) * (H + 1);
const TRACK: usize = 256;
pub struct Receive;
struct Frame {
    now: Picture,
    prev: Option<Picture>,
    at: Instant,
}
#[derive(Default)]
struct Client {
    frame: Option<Frame>,
    pipeline: Option<RenderPipelineRef>,
    mesh: Mesh,
}
static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(|| Mutex::new(Client::default()));

impl IPayloadHandler for Receive {
    fn handle(
        &self,
        bytes: PayloadBytes,
        _: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let fail = || PayloadHandleError::Failed("Invalid Flow shore message".into());
        if bytes.0 == [0] {
            clear();
            return Ok(());
        }
        let now = picture(&bytes.0).ok_or_else(fail)?;
        let mut c = CLIENT.lock().map_err(|_| fail())?;
        let prev = c
            .frame
            .take()
            .map(|f| f.now)
            .filter(|p| p.origin == now.origin && now.step > p.step && now.step - p.step <= 8);
        c.frame = Some(Frame {
            now,
            prev,
            at: Instant::now(),
        });
        Ok(())
    }
}
pub fn clear() {
    if let Ok(mut c) = CLIENT.lock() {
        c.frame = None;
    }
    let _ = crate::surface::shoreline(None);
}
pub fn pipelines(e: &mut RegisterRenderPipelinesEvent<'_>) {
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
    let id = Identifier::parse(ID).expect("Flow shore id");
    if let Ok(mut c) = CLIENT.lock() {
        c.pipeline = host.render_assets().render_pipeline(&id).ok();
    }
}

#[derive(Default)]
struct Mesh {
    grid: Vec<[f32; 3]>,
    cell: Vec<Sample>,
    quads: Vec<PipelineQuad>,
    tracks: Vec<Option<Bead>>,
}
#[derive(Clone, Copy)]
struct Material {
    origin: [f64; 3],
    eye: [f64; 3],
    style: u8,
    quality: u8,
    effects: u8,
    sun: f32,
    storm: f32,
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}
fn shade(v: f32) -> u32 {
    (v.clamp(0., 1.) * 255.).round() as u32
}

impl Material {
    fn quad(
        self,
        corners: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        kind: usize,
        params: [f32; 4],
    ) -> PipelineQuad {
        let [a, b, c, d] = params.map(shade);
        let color = (a << 24) | (b << 16) | (c << 8) | d;
        let vertex = corners.map(|p| std::array::from_fn(|k| self.origin[k] + f64::from(p[k])));
        let flags = self.style as usize + 4 * self.effects as usize + 256 * kind;
        let time = (self.sun * 1023.).round() + 1024. * (self.storm * 7.).round();
        let tex = uv.map(|[u, v]| [u + 64. * flags as f32, v + 64. * time]);
        PipelineQuad::new(vertex, tex, color)
    }
}
fn around_corner(x: usize, z: usize) -> impl Iterator<Item = usize> {
    (z.saturating_sub(1)..=z.min(H - 1))
        .flat_map(move |j| (x.saturating_sub(1)..=x.min(W - 1)).map(move |i| j * W + i))
}

impl Mesh {
    fn assemble(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        self.quads.clear();
        self.grid.clear();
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
                    for k in 0..2 {
                        c.velocity[k] = lerp(p.velocity[k], c.velocity[k], alpha);
                    }
                }
            }
            self.cell.push(c);
        }
        self.grid.reserve(CORNERS);
        for z in 0..=H {
            for x in 0..=W {
                let mut level = 0.;
                let mut weight = 0.;
                let mut shallow = 0.;
                let mut current = [0., 0.];
                for i in around_corner(x, z) {
                    let c = self.cell[i];
                    if c.depth == 0. {
                        continue;
                    }
                    let w = c.depth.clamp(0.1, 1.);
                    weight += w;
                    level += w * c.height;
                    current[0] += w * c.velocity[0];
                    current[1] += w * c.velocity[1];
                    shallow += w * (1. - c.depth / 3.).max(0.);
                }
                let div = weight.max(0.001);
                let mut y = level / div;
                let mut lean = (shallow / div) * 0.058 / div;
                if x == 0 || z == 0 || x == W || z == H || weight < 3.5 {
                    lean = 0.;
                }
                if mat.style == 3 {
                    y = (y * 16.).round() / 16.;
                    lean = 0.;
                }
                self.grid.push([
                    x as f32 + (current[0] * lean).clamp(-0.24, 0.24),
                    y + 0.018,
                    z as f32 + (current[1] * lean).clamp(-0.24, 0.24),
                ]);
            }
        }
        for i in 0..N {
            let c = self.cell[i];
            let x = i % W;
            let z = i / W;
            let j = i + z;
            let vs = [j, j + W + 1, j + W + 2, j + 1].map(|k| self.grid[k]);
            if c.depth == 0. {
                if c.wet > 0.08 && c.height < 6. {
                    let v = vs.map(|p| [p[0], c.height + 0.007, p[2]]);
                    self.quads
                        .push(mat.quad(v, v.map(|p| [p[0], p[2]]), 3, [c.wet, 0., 0., 0.]));
                }
                continue;
            }
            let velocity = c.velocity[0].hypot(c.velocity[1]);
            let pigment = [c.foam, c.fresh, c.mud, velocity / 4.];
            let uv = vs.map(|p| [p[0], p[2]]);
            self.quads.push(mat.quad(vs, uv, 0, pigment));
            // A free leading edge has thickness and a visibly lit underside.
            // Project it beyond the top face only at an overturning front.
            let dir = if c.velocity[0].abs() > c.velocity[1].abs() {
                if c.velocity[0] > 0. { 2 } else { 0 }
            } else if c.velocity[1] > 0. {
                1
            } else {
                3
            };
            let next = [
                x.checked_sub(1).map(|_| i - 1),
                (z + 1 < H).then_some(i + W),
                (x + 1 < W).then_some(i + 1),
                i.checked_sub(W),
            ][dir];
            if let Some(k) = next {
                let diff = c.height - self.cell[k].height;
                let steepness = diff * velocity;
                if steepness > 0.21 && velocity > 0.85 && c.depth < 4.2 {
                    let l = vs[dir];
                    let r = vs[(dir + 1) % 4];
                    let forward = [[-1., 0.], [0., 1.], [1., 0.], [0., -1.]][dir];
                    let lip = steepness.clamp(0.25, 1.15).min(diff * 2.4);
                    let extend = |mut point: [f32; 3], s: f32, h: f32| {
                        point[0] += forward[0] * lip * s;
                        point[2] += forward[1] * lip * s;
                        point[1] += lip * h;
                        point
                    };
                    let mut a = l;
                    let mut b = r;
                    for (u, v) in [
                        (0.28, 0.22),
                        (0.63, 0.29),
                        (0.86, 0.16),
                        (0.9, -0.12),
                        (0.79, -0.32),
                    ] {
                        let d = extend(l, u, v);
                        let e = extend(r, u, v);
                        let points = [a, b, e, d];
                        self.quads.push(mat.quad(
                            points,
                            points.map(|p| [p[0], p[2]]),
                            4,
                            [
                                c.foam.max(0.24 + u * 0.58),
                                pigment[1],
                                pigment[2],
                                pigment[3],
                            ],
                        ));
                        a = d;
                        b = e;
                    }
                }
            }
        }
        self.fall(frame, mat, alpha);
    }

    fn fall(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        let now = &frame.now;
        self.tracks.clear();
        self.tracks.resize(TRACK * LANES, None);
        if let Some(prev) = &frame.prev {
            for d in &prev.air {
                if d.lane != FREE {
                    self.tracks[d.lane as usize * TRACK + d.age as usize] = Some(*d);
                }
            }
        }
        let mut moving = Vec::with_capacity(now.air.len());
        for d in &now.air {
            if d.lane == FREE {
                continue;
            }
            let key = d.lane as usize * TRACK + d.age as usize;
            let mut bead = *d;
            if let Some(old) = self.tracks[key] {
                bead.pos = mix3(old.pos, d.pos, alpha);
            }
            moving.push((key, bead));
        }
        self.tracks.fill(None);
        for (key, d) in moving {
            self.tracks[key] = Some(d);
        }
        if let Some(p) = now.mouth {
            for lane in 0..LANES {
                let pos = [p[0] + (lane as f32 - 2.) * 1.13, p[1], p[2]];
                self.tracks[lane * TRACK] = Some(Bead {
                    pos,
                    age: 0,
                    lane: lane as u8,
                });
            }
        }
        for lane in 0..LANES {
            let path = &self.tracks[lane * TRACK..(lane + 1) * TRACK];
            let width = if lane == 0 || lane == 4 { 0.43 } else { 0.64 };
            let end = path.iter().rposition(Option::is_some).unwrap_or(0);
            for pair in path[..=end].windows(2) {
                let [Some(a), Some(b)] = pair else {
                    continue;
                };
                let side = |d: Bead, sign: f32| {
                    let mut p = d.pos;
                    let f = (d.age as f32 * 0.57 + lane as f32 * 3.9).sin();
                    p[0] += sign * width * (1. + (d.age as f32 * 0.0035).min(0.42) * f);
                    p[2] += sign * 0.08 * (f + lane as f32 - 2.);
                    p
                };
                let va = side(*a, -1.);
                let vb = side(*b, -1.);
                let vc = side(*b, 1.);
                let vd = side(*a, 1.);
                let norm = b.age as f32 / end as f32;
                let v = [va, vb, vc, vd];
                self.quads.push(mat.quad(
                    v,
                    v.map(|p| [p[0], p[1] * 0.25]),
                    1,
                    [norm, lane as f32 / 4., width, 0.],
                ));
            }
        }
        if mat.effects & 2 == 0 {
            return;
        }
        let skip = match mat.quality {
            1 => 3,
            2 => 2,
            _ => 1,
        };
        for (i, d) in now.air.iter().enumerate().step_by(skip) {
            if d.lane != FREE {
                continue;
            }
            let dx = mat.eye[0] - mat.origin[0] - f64::from(d.pos[0]);
            let dz = mat.eye[2] - mat.origin[2] - f64::from(d.pos[2]);
            let norm = dx.hypot(dz).max(0.001);
            let scale = 0.035 + 0.029 * ((i % 7) as f32 / 6.);
            let a = (dz / norm) as f32 * scale;
            let b = (dx / norm) as f32 * scale;
            let [x, y, z] = d.pos;
            let h = scale * 1.45;
            self.quads.push(mat.quad(
                [
                    [x - a, y + h, z + b],
                    [x - a, y - h, z + b],
                    [x + a, y - h, z - b],
                    [x + a, y + h, z - b],
                ],
                [[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
                2,
                [1., 1., 1., 1.],
            ));
        }
    }
}
pub fn stage(e: &mut RenderLevelStageEvent<'_>) {
    if e.stage != RenderLevelStage::AfterOpaqueBlocks {
        return;
    }
    let Ok(mut c) = CLIENT.try_lock() else {
        return;
    };
    let Client {
        frame,
        pipeline,
        mesh,
    } = &mut *c;
    let (Some(f), Some(handle)) = (frame.as_ref(), *pipeline) else {
        return;
    };
    let [x, _, z] = f.now.origin;
    let elapsed = f.at.elapsed().as_secs_f32();
    let eye = e.view.camera;
    if elapsed > 4. || (eye[0] - f64::from(x)).abs() > 300. || (eye[2] - f64::from(z)).abs() > 300.
    {
        let _ = crate::surface::shoreline(None);
        return;
    }
    let Some((style, quality, effects, sun, storm)) =
        crate::surface::shoreline(Some([x, z, x + W as i32, z + H as i32]))
    else {
        return;
    };
    let usage = e.draw.usage();
    let capacity = usage.quad_capacity.saturating_sub(usage.quads) as usize;
    if capacity == 0 {
        return;
    }
    let mat = Material {
        origin: f.now.origin.map(f64::from),
        eye,
        style,
        quality,
        effects,
        sun,
        storm,
    };
    let dt = f.prev.as_ref().map_or(1, |p| f.now.step - p.step);
    mesh.assemble(f, mat, (elapsed * 20. / dt as f32).min(1.));
    let n = mesh.quads.len().min(capacity);
    if n > 0 {
        let _ = e.draw.pipeline_quads(handle, &mesh.quads[..n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joined_surface_uses_signed_world_coordinates_and_previous_levels() {
        let make = |y: f32| Picture {
            origin: [-16, 63, -12],
            step: 30,
            cells: vec![
                Sample {
                    height: y,
                    depth: 1.,
                    ..Default::default()
                };
                N
            ],
            air: vec![],
            mouth: None,
        };
        let f = Frame {
            now: make(0.),
            prev: Some(make(-0.5)),
            at: Instant::now(),
        };
        let mat = Material {
            origin: f.now.origin.map(f64::from),
            eye: [3., 70., 2.],
            style: 1,
            quality: 0,
            effects: 63,
            sun: 0.24,
            storm: 0.,
        };
        let mut mesh = Mesh::default();
        mesh.assemble(&f, mat, 0.5);
        assert_eq!(mesh.quads.len(), N);
        let q = &mesh.quads[15];
        assert_eq!(q.corners[3], mesh.quads[16].corners[0]);
        assert_eq!(q.corners[1], mesh.quads[15 + W].corners[0]);
        assert_eq!(q.corners[0][0], -1.);
        assert!((q.corners[0][1] - 62.768).abs() < 0.0001);
    }
}
