//! Surface tracers for ordinary streams and the managed pool. Reuse
//! the lighting survey, never request terrain or write server state.
use mod_api::*;

const ID: &str = "flow:drift";
const DT: f32 = 0.05;

pub(super) fn register(e: &mut RegisterRenderPipelinesEvent<'_>) {
    let id = Identifier::parse(ID).unwrap();
    e.pipelines.push(
        RenderPipeline::new(
            id.clone(),
            id,
            PipelineBlend::Translucent,
            WorldDepth::Tested,
        )
        .optional(),
    );
}

pub(crate) fn resolve(host: &dyn ClientHost) -> Option<RenderPipelineRef> {
    host.render_assets()
        .render_pipeline(&Identifier::parse(ID).unwrap())
        .ok()
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Sample {
    pub height: f32,
    pub depth: f32,
    pub velocity: [f32; 2],
    pub foam: f32,
    pub frost: f32,
}

impl Sample {
    fn connects(self, c: Self) -> bool {
        wet(c)
            && (self.height - c.height).abs() <= 0.54
            && self.height + 0.063 >= c.height - c.depth
            && c.height + 0.063 >= self.height - self.depth
    }
}

pub(crate) struct Grid<F> {
    pub width: usize,
    pub origin: [i32; 3],
    pub step: u64,
    pub sample: F,
}

impl<F> Grid<F> {
    fn index(&self, x: f32, z: f32, len: usize) -> Option<usize> {
        if !(0.0..self.width as f32).contains(&x) || !(0.0..(len / self.width) as f32).contains(&z)
        {
            return None;
        }
        Some(z as usize * self.width + x as usize)
    }
}

pub(crate) struct Look {
    pub alpha: f32,
    pub voxel: bool,
    pub rings: bool,
    pub sun: f32,
    pub storm: f32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Site {
    foliage: u8,
    marsh: bool,
    temperate: bool,
    height: f32,
}

impl Site {
    pub fn observe(foliage: u8, biome: &str, height: f32) -> Self {
        Self {
            foliage,
            marsh: biome.ends_with("swamp") || biome.ends_with("jungle"),
            temperate: biome.ends_with("river")
                || biome.ends_with("forest")
                || biome.ends_with("meadow")
                || biome.ends_with("cherry_grove"),
            height,
        }
    }
}

pub(crate) fn foliage(id: &str) -> u8 {
    if id.ends_with("cherry_leaves") || id.ends_with("flowering_azalea_leaves") {
        2
    } else {
        u8::from(id.ends_with("_leaves"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Form {
    Leaf,
    Petal,
    Twig,
    Pollen,
    Skater,
}

#[derive(Clone, Copy)]
struct Fleck {
    pub form: Form,
    pub p: [f32; 2],
    pub old: [f32; 2],
    pub rise: f32,
    pub prev_rise: f32,
    pub angle: f32,
    pub spin: f32,
    pub age: f32,
    pub life: f32,
    pub tone: f32,
    pub held: bool,
    kick: f32,
}

fn wet(c: Sample) -> bool {
    c.depth >= 0.06 && c.frost < 0.45
}

// PipelineQuad is ARGB. The fragment stage receives the high byte
// unmodified and decodes the form and shade from linear RGB.
fn pigment(opacity: f32, variant: f32, tone: f32) -> u32 {
    u32::from_be_bytes(
        [opacity, variant / 5., tone, 0.].map(|q| (255. * q.clamp(0., 1.)).round() as u8),
    )
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

#[derive(Clone, Copy)]
struct Wake {
    pub p: [f32; 2],
    pub age: f32,
    pub size: f32,
}

fn ripple(rings: &mut Vec<Wake>, p: [f32; 2], size: f32) {
    if rings.len() < 16 {
        rings.push(Wake { p, age: 0., size });
    }
}

impl Fleck {
    fn travel(
        &mut self,
        grid: &Grid<impl Fn(usize) -> Sample>,
        len: usize,
        dt: f32,
        rings: &mut Vec<Wake>,
    ) -> bool {
        let cell_at = |x, z| grid.index(x, z, len);
        self.old = self.p;
        self.prev_rise = self.rise;
        self.angle += self.spin;
        self.spin = 0.;
        self.age += dt;
        if self.age >= self.life {
            return false;
        }
        let Some(i) = cell_at(self.p[0], self.p[1]) else {
            return false;
        };
        let mut c = (grid.sample)(i);
        if !wet(c) {
            return false;
        }
        let skater = self.form == Form::Skater;
        let mut moving = dt;
        if self.rise > 0. {
            let speed = match self.form {
                Form::Petal => 0.59,
                Form::Pollen => 0.37,
                Form::Twig => 2.7,
                _ => 1.13,
            };
            moving = (dt - self.rise / speed).max(0.);
            self.rise = (self.rise - dt * speed).max(0.);
            self.spin = 1.4 * dt;
            if self.rise > 0. {
                return true;
            }
            if self.form != Form::Pollen {
                ripple(
                    rings,
                    self.p,
                    if self.form == Form::Twig { 0.48 } else { 0.31 },
                );
            }
        }
        self.kick -= dt;
        if skater && self.kick <= 0. {
            ripple(rings, self.p, 0.26);
            self.spin = 0.72 * (self.age * 3.1).sin();
            self.kick = 0.65 + self.tone * 0.62;
        }
        let boost = if skater && self.kick > 0.42 + self.tone * 0.62 {
            1.47
        } else {
            0.
        };
        let heading = self.angle.sin_cos();
        self.held = false;
        // Step by at most a quarter cell so the tracer cannot skip
        // a wall during a long observation or turn through a dry corner.
        for _ in 0..48 {
            if moving <= 0. {
                break;
            }

            let [vx, vz] = c.velocity;
            let v = [vx + boost * heading.1, vz + boost * heading.0];
            let step = moving.min(0.24 / v[0].abs().max(v[1].abs()).max(0.02));
            moving -= step;
            let q = [self.p[0] + v[0] * step, self.p[1] + v[1] * step];
            let Some(k) = cell_at(q[0], q[1]) else {
                return false;
            };
            let diagonal = self.p[0].floor() != q[0].floor() && self.p[1].floor() != q[1].floor();
            let next = (grid.sample)(k);
            let blocked = |j| !c.connects((grid.sample)(j));
            let corner = diagonal
                && [cell_at(self.p[0], q[1]), cell_at(q[0], self.p[1])]
                    .into_iter()
                    .any(|j| j.is_none_or(blocked));
            if corner || !c.connects(next) {
                self.held = true;
                if skater {
                    self.spin += 2.15;
                }
                break;
            }
            self.p = q;
            if !skater {
                let turn = vx * next.velocity[1] - vz * next.velocity[0];
                self.spin += (0.28 * (vx - vz) * step + 0.38 * turn).clamp(-0.61, 0.61);
            }
            c = next;
        }
        true
    }
}

#[derive(Default)]
pub(crate) struct Drift {
    at: Option<([i32; 3], u64)>,
    items: Vec<Fleck>,
    rings: Vec<Wake>,
    cursor: usize,
    dt: f32,
    cards: Vec<PipelineQuad>,
}

impl Drift {
    pub(crate) fn counts(&self) -> (usize, usize, usize) {
        (
            self.items.len(),
            self.items.iter().filter(|i| i.held).count(),
            self.rings.len(),
        )
    }

    pub fn observe(
        &mut self,
        p: Grid<impl Fn(usize) -> Sample>,
        sites: &[Site],
        quality: u8,
        density: u8,
        storm: f32,
    ) {
        let cap = match quality {
            1 | 4 => 0,
            2 => 12,
            5 => 48,
            _ => 26,
        };
        let count = (cap * usize::from(density)).div_ceil(100);
        let n = sites.len();
        if count == 0 || n == 0 || p.width == 0 || n % p.width != 0 {
            if self.at.is_some() {
                *self = Self::default();
            }
            return;
        }
        self.items.truncate(count);
        self.rings.truncate(count.min(16));
        if self.at == Some((p.origin, p.step)) {
            return;
        }
        let ticks = match self.at {
            Some((o, t))
                if o[1] == p.origin[1]
                    && p.step >= t
                    && p.step - t <= 9
                    && o[0].abs_diff(p.origin[0]) < p.width as u32
                    && o[2].abs_diff(p.origin[2]) < (n / p.width) as u32 =>
            {
                // Local grids follow the camera. Preserve world positions
                // when the sample window moves or its radius changes.
                if o != p.origin {
                    let shift = |q: &mut [f32; 2]| {
                        q[0] += (o[0] - p.origin[0]) as f32;
                        q[1] += (o[2] - p.origin[2]) as f32;
                    };
                    for d in &mut self.items {
                        shift(&mut d.p)
                    }
                    for r in &mut self.rings {
                        shift(&mut r.p)
                    }
                }
                p.step - t
            }
            _ => {
                self.items.clear();
                self.rings.clear();
                self.cursor = 0;
                3
            }
        };
        self.dt = ticks as f32 * DT;
        self.at = Some((p.origin, p.step));
        self.rings.retain_mut(|r| {
            r.age += self.dt;
            r.age < 0.72
        });
        self.items
            .retain_mut(|v| v.travel(&p, n, self.dt, &mut self.rings));
        if self.items.len() >= count {
            return;
        }
        // Scan a permuted subset. A single overhanging tree still receives
        // a turn. Patches of calm, bare water are allowed to stay empty.
        let mut added = 0;
        self.cursor %= n;
        for _ in 0..(ticks as usize * 32).min(96).min(n) {
            let i = self.cursor;
            self.cursor = (self.cursor + 293) % n;
            let c = (p.sample)(i);
            if !wet(c) || c.foam > 0.55 {
                continue;
            }
            let s = sites[i];
            let seed = hash(
                (i as u32).wrapping_mul(0x69dd2d5b)
                    ^ (p.step as u32).rotate_left(13)
                    ^ (p.origin[0] as u32).rotate_left(17)
                    ^ p.origin[2] as u32,
            );
            let t = (seed & 255) as f32 / 255.;
            let slot = ((seed >> 8) & 255) as f32 / 255.;
            let leaf = s.foliage != 0 && (1.2..=18.).contains(&(s.height - c.height));
            let (form, rise) = if leaf {
                let form = if s.foliage == 2 && slot < 0.72 {
                    Form::Petal
                } else if slot < 0.12 {
                    Form::Twig
                } else if slot > 0.86 {
                    Form::Pollen
                } else {
                    Form::Leaf
                };
                (form, (s.height - c.height - 1.).min(5.))
            } else if storm < 0.57
                && c.depth < 2.5
                && c.velocity[0].abs() + c.velocity[1].abs() < 0.31
                && s.height <= c.height + 0.03
                && slot
                    < if s.marsh {
                        0.032
                    } else if s.temperate {
                        0.004
                    } else {
                        0.
                    }
            {
                (Form::Skater, 0.)
            } else {
                continue;
            };
            let at = [
                (i % p.width) as f32 + 0.18 + 0.64 * t,
                (i / p.width) as f32 + 0.23 + 0.54 * slot,
            ];
            if self
                .items
                .iter()
                .any(|d| (d.p[0] - at[0]).abs() < 0.55 && (d.p[1] - at[1]).abs() < 0.55)
            {
                continue;
            }
            self.items.push(Fleck {
                form,
                p: at,
                old: at,
                rise,
                prev_rise: rise,
                angle: t * 6.2831855,
                spin: 0.,
                age: 0.,
                life: 15. + 12. * slot,
                tone: t,
                held: false,
                kick: 0.32 + slot,
            });
            added += 1;
            if self.items.len() >= count || added >= 2 {
                break;
            }
        }
    }
}

// Height queries use the two triangles of the actual interpolated
// surface. Drawing never interpolates a zero-height dry placeholder.
pub(crate) fn plane_at(v: [[f32; 3]; 4], x: f32, z: f32) -> Option<f32> {
    let a = v[0];
    let cross =
        |u: [f32; 3], w: [f32; 3]| (u[0] - a[0]) * (w[2] - a[2]) - (u[2] - a[2]) * (w[0] - a[0]);
    let p = [x, 0., z];
    for [b, c] in [[v[1], v[2]], [v[2], v[3]]] {
        let det = cross(b, c);
        if det.abs() < 1e-6 {
            continue;
        }
        let u = cross(p, c) / det;
        let w = cross(b, p) / det;
        if u >= -0.0001 && w >= -0.0001 && u + w <= 1.0001 {
            return Some(a[1] + u * (b[1] - a[1]) + w * (c[1] - a[1]));
        }
    }
    None
}

impl Drift {
    pub fn draw(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        pipeline: Option<RenderPipelineRef>,
        look: Look,
        height: impl Fn(f32, f32) -> Option<f32>,
    ) {
        if self.items.is_empty() && self.rings.is_empty() {
            return;
        }
        let (Some((o, _)), Some(handle)) = (self.at, pipeline) else {
            return;
        };
        let usage = e.draw.usage();
        let free = usage.quad_capacity.saturating_sub(usage.quads) as usize;
        if free == 0 {
            return;
        }
        self.cards.clear();
        let origin = o.map(f64::from);
        let eye: [f32; 3] = std::array::from_fn(|k| (e.view.camera[k] - origin[k]) as f32);
        let alpha = look.alpha;
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let u = if look.voxel { 4. } else { 0. };
        let v = 4. * ((look.sun * 1023.).round() + 1024. * (look.storm * 7.).round());
        let card = |[x, z]: [f32; 2],
                    rise: f32,
                    r: f32,
                    angle: f32,
                    variant: f32,
                    tone: f32,
                    fade: f32| {
            let y = height(x, z)?;
            let d =
                ((eye[0] - x).powi(2) + (eye[1] - y - rise).powi(2) + (eye[2] - z).powi(2)).sqrt();
            if !(0.09..32.).contains(&d) || r / d < 0.0016 {
                return None;
            }
            let (sn, cs) = angle.sin_cos();
            let mut corners = [[0.; 3]; 4];
            for (k, [du, dv]) in [[-r, -r], [-r, r], [r, r], [r, -r]].into_iter().enumerate() {
                let a = x + du * cs - dv * sn;
                let b = z + du * sn + dv * cs;
                let top = if rise > 0. {
                    y + rise + du * (0.57 * sn) + dv * 0.29
                } else {
                    let h = height(a, b)?;
                    if (h - y).abs() > 0.42 {
                        return None;
                    }
                    h
                };
                corners[k] = std::array::from_fn(|i| origin[i] + f64::from([a, top + 0.014, b][i]));
            }
            let opacity = fade * (1. - (d - 23.).max(0.) / 9.);
            let color = pigment(opacity, variant, tone);
            Some(PipelineQuad::new(
                corners,
                [[u, v], [u, v + 1.], [u + 1., v + 1.], [u + 1., v]],
                color,
            ))
        };
        if !self.rings.is_empty() && look.rings {
            for w in &self.rings {
                let f = (w.age + self.dt * alpha) / 0.72;
                if f < 1.
                    && let Some(quad) = card(w.p, 0., 0.04 + f * w.size, 0., 5., f, 1. - f)
                {
                    self.cards.push(quad);
                }
            }
        }
        for d in &self.items {
            let mut pos = std::array::from_fn(|k| lerp(d.old[k], d.p[k], alpha));
            let rise = lerp(d.prev_rise, d.rise, alpha);
            let angle = d.angle + d.spin * alpha;
            if rise > 0. {
                let sway = 0.19 * rise.min(1.);
                pos[0] += sway * (3.17 * angle).sin();
                pos[1] += sway * (2.36 * angle).cos();
            }
            let kind = d.form as usize;
            let r = [0.148, 0.092, 0.214, 0.056, 0.138][kind] * (0.84 + 0.32 * d.tone);
            let fade = ((d.age + alpha * self.dt) * 2.5).min(1.) * (d.life - d.age).min(1.);
            if let Some(quad) = card(pos, rise, r, angle, kind as f32, d.tone, fade) {
                self.cards.push(quad);
            }
        }

        let n = free.min(self.cards.len());
        if n > 0 {
            let _ = e.draw.pipeline_quads(handle, &self.cards[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn float() -> Fleck {
        Fleck {
            p: [1.87, 1.54],
            old: [1.87, 1.54],
            age: 0.,
            spin: 0.,
            rise: 0.,
            prev_rise: 0.,
            life: 30.,
            angle: 0.,
            tone: 0.,
            held: false,
            form: Form::Leaf,
            kick: 0.,
        }
    }

    const W: usize = 32;
    const N: usize = 1280;
    struct Picture {
        cells: Vec<Sample>,
        origin: [i32; 3],
        step: u64,
    }
    impl Picture {
        fn grid(&self) -> Grid<impl Fn(usize) -> Sample + '_> {
            Grid {
                width: W,
                origin: self.origin,
                step: self.step,
                sample: |i| self.cells[i],
            }
        }
    }

    fn pool() -> Picture {
        Picture {
            origin: [0; 3],
            step: 10,
            cells: vec![
                Sample {
                    depth: 1.,
                    ..Default::default()
                };
                N
            ],
        }
    }

    #[test]
    fn leaf_opacity_is_independent_of_its_species_and_shade() {
        for form in 0..=5 {
            for age in [0., 0.25, 1.] {
                let argb = pigment(age, form as f32, 0.5);
                assert_eq!(argb >> 24, (age * 255.).round() as u32);
                assert_eq!((argb >> 16) & 255, form * 51);
                assert_eq!((argb >> 8) & 255, 128);
            }
        }
    }
    #[test]
    fn debris_holds_at_a_rock_and_releases_on_reversal_without_crossing_dry_cells() {
        let mut p = pool();
        let mut item = float();
        let mut rings = vec![];
        p.cells[W + 1].velocity = [6., 0.];
        p.cells[W + 2].depth = 0.;
        assert!(item.travel(&p.grid(), N, 0.45, &mut rings));
        assert!(item.held && item.p[0] < 2.);
        p.cells[W + 1].velocity = [-1., 0.];
        let old = item.p;
        assert!(item.travel(&p.grid(), N, 0.15, &mut rings));
        assert!(!item.held && item.p[0] < old[0]);
        p.cells[W + 1].depth = 0.;
        assert!(!item.travel(&p.grid(), N, 0.15, &mut rings));
        assert!(rings.is_empty());
    }

    #[test]
    fn a_falling_petal_has_one_impact_and_a_skater_can_kick_again() {
        let p = pool();
        let mut item = float();
        let mut rings = vec![];
        item.form = Form::Petal;
        item.rise = 0.17;
        assert!(item.travel(&p.grid(), N, 0.15, &mut rings));
        assert!(rings.is_empty());
        for _ in 0..6 {
            assert!(item.travel(&p.grid(), N, 0.15, &mut rings));
        }
        assert_eq!(rings.len(), 1);
        item.form = Form::Skater;
        for _ in 0..9 {
            assert!(item.travel(&p.grid(), N, 0.15, &mut rings));
        }
        assert_eq!(rings.len(), 3);
    }

    #[test]
    fn crossing_a_chunk_boundary_does_not_slide_debris_with_the_camera() {
        let mut p = pool();
        let mut d = Drift::default();
        let bare = vec![Site::default(); N];
        d.observe(p.grid(), &bare, 2, 100, 0.);
        d.items.push(float());
        p.origin[0] -= 2;
        p.origin[2] += 1;
        p.step += 1;
        d.observe(p.grid(), &bare, 2, 100, 0.);
        assert_eq!(d.items.len(), 1);
        let pos = d.items[0].p;
        assert!((pos[0] - 3.87).abs() < 1e-6 && (pos[1] - 0.54).abs() < 1e-6);
        assert_eq!(d.items[0].old, pos);
        p.step += 1;
        p.origin[2] += 2;
        d.observe(p.grid(), &bare, 2, 100, 0.);
        assert!(d.items.is_empty());
    }

    #[test]
    fn canopy_and_marsh_use_loaded_columns_and_local_limits() {
        let mut p = pool();
        let mut d = Drift::default();
        let mut sites = vec![Site::observe(0, "minecraft:desert", -1.); N];
        let run = |d: &mut Drift, p: &mut Picture, sites: &[Site], count: usize| {
            for _ in 0..count {
                p.step += 3;
                d.observe(p.grid(), sites, 2, 100, 0.);
            }
        };
        run(&mut d, &mut p, &sites, 18);
        assert!(d.items.is_empty());
        sites.fill(Site::observe(
            foliage("minecraft:cherry_leaves"),
            "minecraft:cherry_grove",
            3.,
        ));
        run(&mut d, &mut p, &sites, 40);
        assert_eq!(d.items.len(), 12);
        assert!(d.items.iter().any(|v| v.form == Form::Petal));
        let age = d.items[0].age;
        d.observe(p.grid(), &sites, 2, 100, 0.);
        assert_eq!(age, d.items[0].age);
        d.observe(p.grid(), &sites, 2, 0, 0.);
        assert!(d.items.is_empty() && d.rings.is_empty());
        sites.fill(Site::observe(0, "minecraft:mangrove_swamp", -1.));
        run(&mut d, &mut p, &sites, 18);
        assert!(!d.items.is_empty() && d.items.iter().all(|d| d.form == Form::Skater));
        p.origin[0] = 4096;
        d.observe(p.grid(), &sites, 2, 100, 1.);
        assert!(d.items.is_empty() && d.rings.is_empty());
        run(&mut d, &mut p, &sites, 8);
        d.observe(p.grid(), &sites, 4, 100, 0.);
        assert!(d.items.is_empty());
        assert!(
            p.cells
                .iter()
                .all(|c| c.depth == 1. && c.velocity == [0., 0.])
        );
    }
}
