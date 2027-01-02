//! Continue the solver's incident wave over loaded, deep source columns.
//! The survey never creates a block, moves a player or supplies the solver.
//! This is the incident field on the outside of an open boundary.
use super::{Frame, Frustum, Material, Picture, Rim, lerp, plane_at};
use crate::forcing::Sea;
use crate::surf::{H, N, W};
use mod_api::{ClientHost, Heightmap, HostBlockStates, PipelineQuad};

const LENGTH: usize = 32;
pub(super) const SLOPE_BYTES: usize = LENGTH * W * 8;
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
    mask: Option<Reach>,
    distance: Vec<[u8; W + 1]>,
    spacing: usize,
    pub(super) count: usize,
}

#[derive(Clone, Copy)]
struct Component {
    normal: f32,
    decay: f32,
    k: f32,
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
            k: if d > 0. { k } else { 0. },
        }
    }

    // The deep-water Stokes correction for a travelling sine. The phase
    // is already available. Cap steepness and fade its second harmonic
    // in shoals and before the grid can alias it. A bound mode has k=0.
    fn second(self, stride: f32, depth: f32, amplitude: f32, sine: f32) -> f32 {
        let resolved = 1. - ease((2. * self.normal * stride - 2.36) / 0.77);
        let deep = ease((self.k * depth - 0.55) / 1.48);
        let steep = (self.k * amplitude).min(0.32);
        resolved * deep * 0.5 * amplitude * steep * (2. * sine * sine - 1.)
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

// A corner on the shore or the far end of a strip has zero clearance.
// Inside, keep the shortest grid distance to any unmodelled sea, including
// an island splitting the inlet in two. The first row touches the solved
// domain, so only the two sides and the open end count as boundaries.
fn clearance(reach: Reach, rows: &mut Vec<[u8; W + 1]>) {
    rows.clear();
    rows.resize(LENGTH + 1, [0; W + 1]);
    for z in (0..LENGTH).rev() {
        for x in 1..W {
            if z < usize::from(reach[x - 1].min(reach[x])) {
                rows[z][x] = 1 + rows[z][x - 1].min(rows[z + 1][x]);
            }
        }
        for x in (1..W).rev() {
            rows[z][x] = rows[z][x].min(rows[z][x + 1] + 1);
        }
    }
}

// Four corner weights, two foam readings at the solved end of the
// first interval, the grid spacing and the surveyed depth. Both built-in
// shaders decode the same word. Nothing crosses the network.
fn sea_color(distance: [u8; 4], foam: [f32; 2], spacing: usize, depth: i16) -> u32 {
    let [a, b] = foam.map(|v| (31. * v.clamp(0., 1.)).round() as u32);
    let properties =
        a | (b << 5) | (spacing.trailing_zeros() << 10) | ((depth.clamp(0, 8) as u32) << 12);
    let edge = distance.map(|d| (15. * ease(f32::from(d) / 5.)).round() as u8);
    u32::from_be_bytes(std::array::from_fn(|i| {
        (((properties >> (4 * i)) as u8) << 4) | edge[i]
    }))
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

    /// One gradient at the center of each wet quad. Average the two
    /// parallel edges, so both triangles of a crest share a tangent plane.
    /// The grid already includes the inlet blend, time and shoal falloff.
    pub(super) fn slopes(&self, out: &mut Vec<u8>) {
        out.clear();
        if self.count == 0 {
            return;
        }
        let size = SLOPE_BYTES / self.spacing;
        out.reserve(size);
        let scale = 0.5 / self.spacing as f32;
        for (r, pair) in self.grid.windows(2).enumerate() {
            let end = (r + 1) * self.spacing;
            let [a, b] = [&pair[0], &pair[1]];
            for x in 0..W {
                if usize::from(self.active[x]) < end {
                    out.extend_from_slice(&[0; 8]);
                    continue;
                }
                let dx = ((a[x + 1] - a[x]) + (b[x + 1] - b[x])) * 0.5;
                let dz = ((b[x] - a[x]) + (b[x + 1] - a[x + 1])) * scale;
                out.extend_from_slice(&dx.to_le_bytes());
                out.extend_from_slice(&dz.to_le_bytes());
            }
        }
        // A shorter survey must never expose an earlier extended row.
        out.resize(size, 0);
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

    /// Sample only connected, drawn water. The survey stores the depth
    /// below the still datum. A trough reduces that wet interval.
    pub fn column(&self, x: f32, z: f32) -> Option<super::Sample> {
        let height = self.height(x, z)?;
        let bed = *self.bottom.get((z as usize - H) * W + x as usize)?;
        let depth = f32::from(bed) + height;
        (bed >= 3 && depth > 0.).then_some(super::Sample {
            height,
            depth,
            ..Default::default()
        })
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
        if self.mask != Some(reach) {
            clearance(reach, &mut self.distance);
            self.mask = Some(reach);
        }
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
                // Use the shallower of the adjoining soundings. The
                // solver owns row zero, and its boundary exchange keeps
                // using the original linear target.
                let bed = row * self.spacing * W + x;
                let depth = self
                    .bottom
                    .get(bed - 1..=bed)
                    .map_or(0., |b| f32::from(b[0].min(b[1])));
                let incoming = |phase: [(f32, f32); 3], drive: Sea| {
                    let mut correction = 0.;
                    let sine = std::array::from_fn(|k| {
                        let (s, c) = phase[k];
                        let (u, v) = angles[k];
                        let value = s * v + c * u;
                        correction += waves[k].second(
                            self.spacing as f32,
                            depth,
                            drive.amplitude * Sea::WEIGHTS[k],
                            value,
                        );
                        value
                    });
                    drive.surface(sine, correction)
                };
                let wave = lerp(
                    incoming(previous[x], old.1),
                    incoming(current[x], sea),
                    alpha,
                );
                let approach = lerp(seam, wave, ease(distance / 4.));
                let inside = self.distance[row * self.spacing][x] as f32;
                let edge = ease((actual - distance) / 6.) * ease(inside / 4.);
                // Avoid a sudden drop where the moving mouth meets the
                // edge fade around a small island.
                let edge = lerp(1., edge, ease(distance / 5.));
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
                let foam = if r == 0 {
                    [rim[1].air, rim[2].air]
                } else {
                    [0.; 2]
                };
                let z = r * self.spacing;
                let top = &self.distance[z];
                let end = &self.distance[z + self.spacing];
                let depth = self
                    .bottom
                    .get((z + self.spacing / 2) * W + x)
                    .copied()
                    .unwrap_or(8);
                let code = sea_color(
                    [top[x], end[x], end[x + 1], top[x + 1]],
                    foam,
                    self.spacing,
                    depth,
                );
                out.push(mat.packed(q, uv, 0, code));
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
            out.push(mat.packed(q, uv, 0, sea_color([0; 4], [0.; 2], self.spacing, 3)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inlet_slopes_keep_a_tilted_plane_at_every_stride_and_clear_the_shoals() {
        let mut data = Vec::new();
        for step in [1, 2, 4] {
            let mut patch = Patch {
                count: 2 * W,
                spacing: step,
                grid: (0..=2)
                    .map(|r| std::array::from_fn(|x| x as f32 * 0.25 - (r * step) as f32 * 0.125))
                    .collect(),
                active: [2 * step as u8; W],
                ..Patch::default()
            };
            patch.active[5] = step as u8;
            patch.slopes(&mut data);
            assert_eq!(data.len(), SLOPE_BYTES / step);
            for (k, pair) in data.chunks_exact(8).enumerate() {
                let dx = f32::from_le_bytes(pair[..4].try_into().unwrap());
                let dz = f32::from_le_bytes(pair[4..].try_into().unwrap());
                if k == W + 5 || k >= 2 * W {
                    assert_eq!([dx, dz], [0.; 2]);
                } else {
                    assert_eq!([dx, dz], [0.25, -0.125]);
                }
            }
            patch.count = 0;
            patch.slopes(&mut data);
            assert!(data.is_empty());
        }
    }

    #[test]
    fn irregular_shoals_and_the_open_end_reach_the_section_material() {
        let mut rows = Vec::new();
        let mut reach = [32; W];
        reach[12] = 0;
        reach[21] = 12;
        clearance(reach, &mut rows);
        for (z, row) in rows.iter().enumerate() {
            for (x, &distance) in row.iter().enumerate() {
                // Brute force distance to every exposed vertex. The
                // surface does not restart on the far side of the island.
                let want = (0..=W)
                    .map(|i| {
                        let len = if i == 0 || i == W {
                            0
                        } else {
                            reach[i - 1].min(reach[i]) as usize
                        };
                        x.abs_diff(i) + len.saturating_sub(z)
                    })
                    .min()
                    .unwrap();
                assert_eq!(distance as usize, want, "at {x} {z}");
            }
        }
        assert_eq!(rows[12][21], 0);
        assert_eq!(rows[11][21], 1);
        clearance([32; W], &mut rows);
        assert_eq!(rows[12][21], 11);
        for width in [1, 2, 4] {
            for depth in 3..=18 {
                let raw = sea_color([0, 1, 5, 2], [1., 0.42], width, depth).to_be_bytes();
                let [a, b, c, d] = raw.map(|n| (n >> 4) as u32);
                let code = a | (b << 4) | (c << 8) | (d << 12);
                assert_eq!(code & 31, 31);
                assert_eq!((code >> 5) & 31, 13);
                assert_eq!(1 << ((code >> 10) & 3), width);
                assert_eq!(code >> 12, depth.min(8) as u32);
                assert_eq!(raw.map(|v| v & 15), [0, 2, 15, 5]);
            }
        }
    }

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
    fn grain_water_tracks_the_trough_and_the_end_of_drawn_water() {
        let mut a = Patch {
            spacing: 2,
            grid: vec![[-0.7; W + 1]; 3],
            bottom: vec![5; W * LENGTH],
            ..Default::default()
        };
        a.active[4] = 4;
        let c = a.column(4.25, 43.75).unwrap();
        assert!((c.height - c.depth + 5.).abs() < 1e-5);
        assert!(a.column(4.25, 44.).is_none());
        assert!(a.column(5.25, 42.).is_none());
        a.clear();
        assert!(a.column(4.25, 42.).is_none());
    }

    #[test]
    fn a_resolved_crest_sharpens_without_raising_the_mean_or_breaking_the_limit() {
        let [long, short, trapped] = components(9.81);
        let second = |s| long.second(2., 12., 0.78, s);
        assert!(second(1.) > 0.07 && second(0.) < 0.);
        let avg = (0..128)
            .map(|i| second((std::f32::consts::TAU * i as f32 / 128.).sin()))
            .sum::<f32>()
            / 128.;
        assert!(avg.abs() < 1e-5);
        assert_eq!(trapped.second(1., 12., 0.27, 1.), 0.);
        assert_eq!(short.second(4., 12., 0.31, 1.), 0.);
        assert_eq!(long.second(2., 1., 0.78, 1.), 0.);
        assert_eq!(long.second(2., 12., 0., 1.), 0.);
        let sea = Sea {
            level: 0.25,
            amplitude: 1.,
            surge: 0.,
            limit: 0.8,
            gravity: 9.81,
        };
        assert_eq!(sea.surface([1., 0., 0.], second(1.)), 1.05);
        assert_eq!(sea.target([1., 0., 0.]), 0.25 + 0.78);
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
        mesh.sea.bottom = vec![10; LENGTH * W];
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
