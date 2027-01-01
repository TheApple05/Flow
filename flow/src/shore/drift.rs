//! Tracers for the managed pool. The client reads the same columns that
//! provide reflections and the current measured by the server. No new
//! block queries, server writes, volume, packets or saved entities.
use super::codec::{Picture, Sample};
use crate::surf::{DT, N, W, cell_at};

#[derive(Clone, Copy, Default)]
pub(super) struct Site {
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

pub(super) fn foliage(id: &str) -> u8 {
    if id.ends_with("cherry_leaves") || id.ends_with("flowering_azalea_leaves") {
        2
    } else {
        u8::from(id.ends_with("_leaves"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Form {
    Leaf,
    Petal,
    Twig,
    Pollen,
    Skater,
}

#[derive(Clone, Copy)]
pub(super) struct Fleck {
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

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

#[derive(Clone, Copy)]
pub(super) struct Wake {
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
    fn travel(&mut self, cells: &[Sample], dt: f32, rings: &mut Vec<Wake>) -> bool {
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
        if !wet(cells[i]) {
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
        let mut c = cells[i];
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
            let blocked = |j: usize| {
                !wet(cells[j]) || !c.touches(&cells[j]) || (c.height - cells[j].height).abs() > 0.54
            };
            let corner = diagonal
                && [cell_at(self.p[0], q[1]), cell_at(q[0], self.p[1])]
                    .into_iter()
                    .any(|j| j.is_none_or(blocked));
            if corner || blocked(k) {
                self.held = true;
                if skater {
                    self.spin += 2.15;
                }
                break;
            }
            self.p = q;
            if !skater {
                let turn = vx * cells[k].velocity[1] - vz * cells[k].velocity[0];
                self.spin += (0.28 * (vx - vz) * step + 0.38 * turn).clamp(-0.61, 0.61);
            }
            c = cells[k];
        }
        true
    }
}

#[derive(Default)]
pub(super) struct Drift {
    at: Option<([i32; 3], u64)>,
    pub items: Vec<Fleck>,
    pub rings: Vec<Wake>,
    cursor: usize,
    pub dt: f32,
}

impl Drift {
    pub fn observe(&mut self, p: &Picture, sites: &[Site], quality: u8, density: u8, storm: f32) {
        let cap = match quality {
            1 | 4 => 0,
            2 => 12,
            5 => 48,
            _ => 26,
        };
        let count = (cap * usize::from(density)).div_ceil(100);
        if p.distant || count == 0 || sites.len() != N {
            if self.at.is_some() {
                *self = Self::default();
            }
            return;
        }
        self.items.truncate(count);
        if self.at == Some((p.origin, p.step)) {
            return;
        }
        let ticks = match self.at {
            Some((o, t)) if o == p.origin && p.step > t && p.step - t <= 9 => p.step - t,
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
            .retain_mut(|v| v.travel(&p.cells, self.dt, &mut self.rings));
        if self.items.len() >= count {
            return;
        }
        // Scan a permuted subset. A single overhanging tree still receives
        // a turn. Patches of calm, bare water are allowed to stay empty.
        let mut added = 0;
        for _ in 0..96 {
            let i = self.cursor;
            self.cursor = (self.cursor + 293) % N;
            let c = p.cells[i];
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
                (i % W) as f32 + 0.18 + 0.64 * t,
                (i / W) as f32 + 0.23 + 0.54 * slot,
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

    fn pool() -> Picture {
        Picture {
            distant: false,
            origin: [0; 3],
            step: 10,
            cells: vec![
                Sample {
                    depth: 1.,
                    ..Default::default()
                };
                N
            ],
            air: Vec::new(),
            ledges: Default::default(),
            mouth: None,
            impact: None,
            color: [[0.; 4]; super::super::codec::SWATCHES],
            celsius: [15.; super::super::codec::TEMPERATURES],
            gravity: 1.,
            discharge: 0,
        }
    }

    #[test]
    fn debris_holds_at_a_rock_and_releases_on_reversal_without_crossing_dry_cells() {
        let mut p = pool();
        let mut item = float();
        let mut rings = vec![];
        p.cells[W + 1].velocity = [6., 0.];
        p.cells[W + 2].depth = 0.;
        assert!(item.travel(&p.cells, 0.45, &mut rings));
        assert!(item.held && item.p[0] < 2.);
        p.cells[W + 1].velocity = [-1., 0.];
        let old = item.p;
        assert!(item.travel(&p.cells, 0.15, &mut rings));
        assert!(!item.held && item.p[0] < old[0]);
        p.cells[W + 1].depth = 0.;
        assert!(!item.travel(&p.cells, 0.15, &mut rings));
        assert!(rings.is_empty());
    }

    #[test]
    fn a_falling_petal_has_one_impact_and_a_skater_can_kick_again() {
        let p = pool();
        let mut item = float();
        let mut rings = vec![];
        item.form = Form::Petal;
        item.rise = 0.17;
        assert!(item.travel(&p.cells, 0.15, &mut rings));
        assert!(rings.is_empty());
        for _ in 0..6 {
            assert!(item.travel(&p.cells, 0.15, &mut rings));
        }
        assert_eq!(rings.len(), 1);
        item.form = Form::Skater;
        for _ in 0..9 {
            assert!(item.travel(&p.cells, 0.15, &mut rings));
        }
        assert_eq!(rings.len(), 3);
    }

    #[test]
    fn canopy_and_marsh_use_loaded_columns_and_local_limits() {
        let mut p = pool();
        let mut d = Drift::default();
        let mut sites = vec![Site::observe(0, "minecraft:desert", -1.); N];
        let run = |d: &mut Drift, p: &mut Picture, sites: &[Site], count: usize| {
            for _ in 0..count {
                p.step += 3;
                d.observe(p, sites, 2, 100, 0.);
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
        d.observe(&p, &sites, 2, 100, 0.);
        assert_eq!(age, d.items[0].age);
        d.observe(&p, &sites, 2, 0, 0.);
        assert!(d.items.is_empty() && d.rings.is_empty());
        sites.fill(Site::observe(0, "minecraft:mangrove_swamp", -1.));
        run(&mut d, &mut p, &sites, 18);
        assert!(!d.items.is_empty() && d.items.iter().all(|d| d.form == Form::Skater));
        p.origin[0] = 4096;
        d.observe(&p, &sites, 2, 100, 1.);
        assert!(d.items.is_empty() && d.rings.is_empty());
        run(&mut d, &mut p, &sites, 8);
        d.observe(&p, &sites, 4, 100, 0.);
        assert!(d.items.is_empty());
        assert!(
            p.cells
                .iter()
                .all(|c| c.depth == 1. && c.velocity == [0., 0.])
        );
    }
}
