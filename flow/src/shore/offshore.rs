//! Continue the solver's incident wave over loaded, deep source columns.
//! The survey never creates a block, moves a player or supplies the solver.
//! This is the incident field on the outside of an open boundary.
use super::{Frame, Frustum, Material, Picture, Rim, lerp, plane_at, water_color};
use crate::forcing::Sea;
use crate::surf::{H, N, W};
use mod_api::{ClientHost, Heightmap, HostBlockStates, PipelineQuad};

const LENGTH: usize = 32;
const REST: f32 = -1. / 9.;
type Reach = [u8; W];

#[derive(Default)]
pub(super) struct Patch {
    anchor: Option<([i32; 3], u64)>,
    reach: Reach,
    pub(super) active: Reach,
    bottom: Vec<i16>,
    sites: Vec<(i32, i32)>,
    grid: Vec<[f32; W + 1]>,
    spacing: usize,
    pub(super) count: usize,
}

#[derive(Clone, Copy)]
struct Component {
    normal: f32,
    decay: f32,
}

impl Component {
    fn new(omega: f32, along: f32, gravity: f32) -> Self {
        // Deep-water dispersion gives the magnitude of the wave vector.
        // A component with too large a longshore wavenumber is bound to
        // the boundary. It decays away from the mouth instead of travelling.
        let k = omega * omega / gravity;
        let d = k * k - along * along;
        Self {
            normal: d.max(0.).sqrt(),
            decay: (-d).max(0.).sqrt(),
        }
    }
}

fn components(g: f32) -> [Component; 3] {
    [
        Component::new(1.61, 0.074, g),
        Component::new(2.55, -0.186, g),
        Component::new(0.83, 0.16, g),
    ]
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lengths(bottom: &[i16]) -> Reach {
    let mut reach = [0; W];
    if bottom.len() != LENGTH * W {
        return reach;
    }
    for x in 0..W {
        let count = (0..LENGTH).take_while(|&z| bottom[z * W + x] >= 3).count();
        // Whole four-block lengths ensure all detail levels end on the
        // same line. Never resume beyond a rock, island or unloaded cell.
        reach[x] = (count / 4 * 4) as u8;
    }
    reach
}

impl Patch {
    pub fn clear(&mut self) {
        self.anchor = None;
        self.reach.fill(0);
        self.active.fill(0);
        self.grid.clear();
        self.count = 0;
    }

    pub fn observe(&mut self, h: &dyn ClientHost, p: &Picture) {
        if p.sea.is_none() || p.distant {
            self.clear();
            return;
        }
        if let Some((origin, step)) = self.anchor
            && origin == p.origin
            && (step..step.saturating_add(20)).contains(&p.step)
        {
            return;
        }
        self.clear();
        self.anchor = Some((p.origin, p.step));
        let [x, y, z] = p.origin;
        self.sites.clear();
        self.sites
            .extend((0..LENGTH * W).map(|i| (x + (i % W) as i32, z + (H + i / W) as i32)));
        let Some(water) = h.block_key("minecraft:water") else {
            return;
        };
        let Ok(top) = h.client_surface_columns(&self.sites, Heightmap::WorldSurface) else {
            return;
        };
        let Ok(bed) = h.client_surface_columns(&self.sites, Heightmap::OceanFloor) else {
            return;
        };
        let registry = h.block_states();
        let mut source = None;
        self.bottom.clear();
        for (t, b) in top.into_iter().zip(bed) {
            let mut depth = 0;
            if let (Some(t), Some(b)) = (t, b)
                && t.height == y
                && t.block.block() == water
                && (Some(t.block) == source
                    || t.block
                        .property(&registry, "level")
                        .ok()
                        .flatten()
                        .as_deref()
                        == Some("0"))
            {
                source = Some(t.block);
                depth = (y - b.height).clamp(0, 512) as i16;
            }
            self.bottom.push(depth);
        }
        self.reach = lengths(&self.bottom);
    }

    pub fn coverage(&self, p: &Picture) -> Reach {
        if p.sea.is_none()
            || p.distant
            || !self.anchor.is_some_and(|(origin, _)| origin == p.origin)
        {
            return [0; W];
        }
        std::array::from_fn(|x| {
            let c = p.cells[N - W + x];
            if c.depth > 0. && c.height - c.depth < REST {
                self.reach[x]
            } else {
                0
            }
        })
    }

    fn quad(&self, x: usize, row: usize) -> [[f32; 3]; 4] {
        [[x, row], [x, row + 1], [x + 1, row + 1], [x + 1, row]]
            .map(|[u, r]| [u as f32, self.grid[r][u], (H + r * self.spacing) as f32])
    }

    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let reach = &self.active;
        let offset = z - H as f32;
        if self.grid.is_empty()
            || !(0.0..W as f32).contains(&x)
            || !(0.0..reach[x as usize] as f32).contains(&offset)
        {
            return None;
        }
        plane_at(self.quad(x as usize, offset as usize / self.spacing), x, z)
    }

    pub fn draw(
        &mut self,
        f: &Frame,
        mat: Material,
        rims: &[[Rim; 4]],
        alpha: f32,
        frustum: Option<Frustum>,
        out: &mut Vec<PipelineQuad>,
    ) {
        self.grid.clear();
        self.count = 0;
        let Some(sea) = f.now.sea else { return };
        let reach = self.active;
        let max = usize::from(reach.into_iter().max().unwrap_or_default());
        if max == 0 {
            return;
        }
        if let Some(view) = frustum {
            // Bound all interpolated vertices, including a raised front
            // row and the most extreme permitted tide and wave height.
            let (lo, hi) = rims[N - W..]
                .iter()
                .fold((-3_f32, 8.1_f32), |(low, high), rim| {
                    (
                        low.min(rim[1].point[1]).min(rim[2].point[1]),
                        high.max(rim[1].point[1]).max(rim[2].point[1]),
                    )
                });
            let far = (H + max) as f32;
            if view.rising(hi - lo).excludes(&[
                [0., lo, H as f32],
                [W as f32, lo, H as f32],
                [0., lo, far],
                [W as f32, lo, far],
            ]) {
                return;
            }
        }
        let old = f
            .prev
            .as_ref()
            .and_then(|p| p.sea.map(|v| (p.step, v)))
            .unwrap_or((f.now.step, sea));
        self.spacing = match mat.quality {
            1 | 4 => 4,
            5 => 1,
            _ => 2,
        };
        self.grid.resize(max / self.spacing + 1, [REST; W + 1]);
        let waves = components(sea.gravity);
        let phases = |step| {
            std::array::from_fn::<_, { W + 1 }, _>(|x| {
                Sea::phases(step, x as f32 - 0.5).map(f32::sin_cos)
            })
        };
        let previous = phases(old.0);
        let current = phases(f.now.step);
        // Cache the phase shift for each cross section. Adjacent columns
        // use exactly the same vertices, including the last solved rim.
        for (row, heights) in self.grid.iter_mut().enumerate() {
            let distance = (row * self.spacing) as f32;
            let angles = waves.map(|w| {
                let (s, c) = (distance * w.normal).sin_cos();
                let gain = (-distance * w.decay).exp();
                (s * gain, c * gain)
            });
            for x in 0..=W {
                let left = x.checked_sub(1).map_or(0, |i| reach[i]);
                let right = reach.get(x).copied().unwrap_or_default();
                let end = left.max(right) as f32;
                if end == 0. {
                    continue;
                }
                let seam = if right > 0 {
                    rims[N - W + x][1].point[1]
                } else {
                    rims[N - W + x - 1][2].point[1]
                };
                if row == 0 {
                    heights[x] = seam;
                    continue;
                }
                let actual = left.min(right) as f32;
                if distance >= actual {
                    continue;
                }
                let incoming = |phase: [(f32, f32); 3], drive: Sea| {
                    drive.target(std::array::from_fn(|k| {
                        let (s, c) = phase[k];
                        let (u, v) = angles[k];
                        s * v + c * u
                    }))
                };
                let wave = lerp(
                    incoming(previous[x], old.1),
                    incoming(current[x], sea),
                    alpha,
                );
                let approach = lerp(seam, wave, ease(distance / 4.));
                let edge = ease((actual - distance) / 6.) * ease(x.min(W - x) as f32 / 4.);
                let h = lerp(REST, approach.max(-2.75), edge);
                heights[x] = if mat.style == 3 {
                    lerp(REST, (h * 16.).round() / 16., edge)
                } else {
                    h
                };
            }
        }
        let first = out.len();
        for (x, &len) in reach.iter().enumerate() {
            let rim = rims[N - W + x];
            for r in 0..usize::from(len) / self.spacing {
                let q = self.quad(x, r);
                if frustum.is_some_and(|v| v.excludes(&q)) {
                    continue;
                }
                // Keep the coordinates below the 56-block UV packing
                // boundary. The lagoon shader expands them for shading.
                let uv = q.map(|[u, _, v]| [u, H as f32 + (v - H as f32) * 0.375]);
                let air = if r == 0 {
                    [rim[1].air, 0., 0., rim[2].air]
                } else {
                    [0.; 4]
                };
                out.push(mat.packed(q, uv, 0, water_color(air, 0., 0., [0., -0.7])));
            }
        }
        self.count = out.len() - first;
        // Close the small triangular side under the first interval
        // wherever the solved row meets the static water of a neighbour.
        for x in 0..=W {
            let wet_left = x > 0 && reach[x - 1] > 0;
            let wet_right = x < W && reach[x] > 0;
            let h = self.grid[0][x];
            if wet_left == wet_right || (h - REST).abs() < 0.001 {
                continue;
            }
            let a = [x as f32, h, H as f32];
            let b = [x as f32, REST, H as f32];
            let c = [x as f32, REST, (H + self.spacing) as f32];
            let q = if wet_left { [a, b, c, c] } else { [a, c, c, b] };
            if frustum.is_some_and(|v| v.excludes(&q)) {
                continue;
            }
            let uv = q.map(|[u, _, v]| [u, H as f32 + (v - H as f32) * 0.375]);
            out.push(mat.packed(q, uv, 0, water_color([0.; 4], 0., 0., [0., -0.7])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposed_sea_stops_at_the_first_shoal_or_unsurveyed_cell() {
        let mut depths = vec![5; W * LENGTH];
        depths[W * 18 + 4] = 2; // rock below sea level
        depths[W * 3 + 5] = 0; // land or missing column
        depths[W * 24 + 6] = 0;
        let reach = lengths(&depths);
        assert_eq!((reach[3], reach[4], reach[5], reach[6]), (32, 16, 0, 24));
        assert_eq!(lengths(&depths[1..]), [0; W]);
        let wave = components(9.81);
        assert!(wave[0].normal > 0. && wave[1].normal > wave[0].normal);
        assert!(wave[2].normal == 0. && wave[2].decay > 0.);
        for g in [3.924, 9.81, 14.715] {
            for k in components(g) {
                assert!(k.normal.is_finite() && k.decay.is_finite());
            }
        }
    }

    #[test]
    fn all_resolutions_join_the_solved_rim_and_return_to_the_section_plane() {
        let (mut f, mut mat) = super::super::tests::water_scene();
        f.prev = None;
        f.now.sea = Some(Sea {
            level: 0.12,
            amplitude: 0.86,
            surge: 0.06,
            limit: 3.15,
            gravity: 9.81,
        });
        let mut mesh = super::super::Mesh::default();
        mesh.sea.anchor = Some((f.now.origin, 0));
        mesh.sea.reach = [32; W];
        mesh.sea.active = mesh.sea.coverage(&f.now);
        assert_eq!(mesh.sea.active, [32; W]);
        for quality in 0..=5 {
            mat.quality = quality;
            mesh.assemble(&f, mat, 1.);
            let a = &mesh.sea;
            assert_eq!(a.count, W * LENGTH / a.spacing);
            for x in 0..W {
                let p = a.quad(x, 0);
                assert_eq!(p[0], mesh.rims[N - W + x][1].point);
                assert_eq!(p[3], mesh.rims[N - W + x][2].point);
                assert_eq!(a.quad(x, LENGTH / a.spacing - 1)[1][1], REST);
                if x > 0 {
                    assert_eq!(p[1], a.quad(x - 1, 0)[2]);
                }
            }
            let local = [14.25, 53.5];
            let y = a.height(local[0], local[1]).unwrap();
            let camera = [
                -16. + f64::from(local[0]),
                63. + f64::from(y),
                -12. + f64::from(local[1]),
            ];
            assert_eq!(mesh.at_eye(&f, camera), Some(y));
            assert!(a.height(14.25, 72.).is_none());
            mat.optics = false;
            mesh.assemble(&f, mat, 1.);
            assert_eq!(mesh.at_eye(&f, camera), Some(y));
            mat.optics = true;
            f.now.step += 13;
            mesh.assemble(&f, mat, 1.);
            assert_ne!(mesh.at_eye(&f, camera), Some(y));
        }
        f.now.cells[N - 2].depth = 0.;
        assert_eq!(mesh.sea.coverage(&f.now)[W - 2], 0);
        f.now.sea = None;
        assert_eq!(mesh.sea.coverage(&f.now), [0; W]);
    }
}
