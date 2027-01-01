//! Visual tracers of air in the measured water. Only the server moves
//! liquid. A gas bubble never adds a drop or modifies the body ledger.
use super::codec::{Picture, Sample};
use crate::surf::{N, W, cell_at};

#[derive(Clone, Copy, Debug)]
pub(super) struct Bubble {
    pub before: [f32; 3],
    pub p: [f32; 3],
    pub radius: f32,
    pub burst: f32,
    pub age: f32,
    pub seed: f32,
    lift: f32,
}

#[derive(Default)]
pub(super) struct Cloud {
    pub points: Vec<Bubble>,
    origin: Option<[i32; 3]>,
    step: u64,
    // One candidate per block bounds coalescence work during storms.
    merge: Vec<usize>,
}

fn hash(mut v: u32) -> f32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846ca68b);
    ((v ^ (v >> 16)) >> 8) as f32 / 16777216.
}

// Advance through connected surface cells in sub-block steps. A diagonal
// crossing requires an open edge. Thin barriers still stop a fast bubble
// when a few client observations were missed.
fn carry(
    cells: &[Sample],
    from: usize,
    point: &mut [f32; 3],
    dx: f32,
    dz: f32,
    surface: bool,
) -> Option<usize> {
    let count = (dx.abs().max(dz.abs()) * 2.5).ceil().max(1.) as usize;
    let [x, y, z] = *point;
    let mut i = from;
    let open = |slot: usize| {
        let c = cells[slot];
        c.depth >= 0.05 && c.frost < 0.6 && (surface || y >= c.height - c.depth)
    };
    for step in 1..=count {
        let u = step as f32 / count as f32;
        let next = [x + u * dx, y, z + u * dz];
        let j = cell_at(next[0], next[2])?;
        if j != i {
            if !open(j) || !cells[i].touches(&cells[j]) {
                break;
            }
            if i % W != j % W && i / W != j / W {
                let via = |k| open(k) && cells[i].touches(&cells[k]) && cells[k].touches(&cells[j]);
                if !via(i / W * W + j % W) && !via(j / W * W + i % W) {
                    break;
                }
            }
        }
        *point = next;
        i = j;
    }
    Some(i)
}

// Ambient underwater particles come from the host after its density and
// distance checks. In a visible Flow pool, carry them as suspended grains.
// They neither seed bubbles nor contribute water, foam or dissolved mass.
#[derive(Clone, Copy)]
pub(super) struct Grain {
    pub before: [f32; 3],
    /// Offshore surface at birth and the fraction of its heave felt at depth.
    pub swell: Option<[f32; 2]>,
    pub p: [f32; 3],
    pub seed: f32,
    pub age: f32,
}

#[derive(Default)]
pub(super) struct Sediment {
    pub grains: Vec<Grain>,
    origin: Option<[i32; 3]>,
    step: u64,
    capacity: usize,
}

impl Sediment {
    pub fn receive(&mut self, frame: &Picture, local: [f32; 3], offshore: Option<Sample>) -> bool {
        if self.capacity == 0 || self.origin != Some(frame.origin) || frame.distant {
            return false;
        }
        let [x, y, z] = local;
        let (c, sea) = match (cell_at(x, z), offshore, frame.sea) {
            (Some(i), _, _) => (frame.cells[i], None),
            (None, Some(s), Some(sea)) => (s, Some(sea)),
            _ => return false,
        };
        if c.depth <= 0. || c.frost >= 0.6 || !(c.height - c.depth..=c.height).contains(&y) {
            return false;
        }
        if self.grains.len() < self.capacity {
            let seed =
                hash(x.to_bits() ^ y.to_bits().rotate_left(13) ^ z.to_bits().rotate_left(23));
            // Deep-water orbital displacement falls as exp(-k * depth).
            // Use the dominant incoming frequency and the actual drawn
            // swell so restarting or pausing never starts a second clock.
            let swell = sea.map(|sea| {
                let k = 1.61 * 1.61 / sea.gravity;
                [c.height, (-k * (c.height - y)).exp()]
            });
            self.grains.push(Grain {
                before: local,
                swell,
                p: local,
                seed,
                age: 0.,
            });
        }
        // At the detail limit, do not fall back to a full-size square.
        true
    }

    pub fn observe(&mut self, frame: &Picture, capacity: usize) {
        let ticks = frame.step.saturating_sub(self.step);
        self.capacity = capacity;
        if self.origin != Some(frame.origin) || frame.step < self.step || ticks > 9 || capacity == 0
        {
            self.grains.clear();
            self.origin = Some(frame.origin);
        }
        self.step = frame.step;
        self.grains.truncate(capacity);
        if ticks == 0 || self.grains.is_empty() {
            return;
        }
        let dt = ticks as f32 * crate::surf::DT;
        self.grains.retain_mut(|grain| {
            grain.before = grain.p;
            grain.age += dt;
            if grain.age >= 2.5 {
                return false;
            }
            let settling = 0.012 + 0.031 * grain.seed;
            if grain.swell.is_some() {
                grain.p[1] -= dt * settling;
                return frame.sea.is_some();
            }
            let Some(i) = cell_at(grain.p[0], grain.p[2]) else {
                return false;
            };
            let c = frame.cells[i];
            if c.depth <= 0.0 || c.frost >= 0.6 {
                return false;
            }
            let [dx, dz] = c.velocity.map(|v| v * dt);
            let Some(j) = carry(&frame.cells, i, &mut grain.p, dx, dz, false) else {
                return false;
            };
            // Slight settling in still water. A breaking crest resuspends
            // fines, with individual drift kept below the gas rise speed.
            grain.p[1] += dt * (0.085 * c.foam - settling);
            let next = frame.cells[j];
            (next.height - next.depth..=next.height).contains(&grain.p[1])
        });
    }
}

impl Cloud {
    // Bursting bubbles leave a short-lived surface trace after the ring
    // has faded. Blend it back into the same air field as breaking waves.
    // This is a visual contribution only, never a repeated liquid impulse.
    pub fn deposit(&self, cells: &mut [Sample], alpha: f32, scale: f32) {
        for b in &self.points {
            if b.burst <= 0. {
                continue;
            }
            let x = b.before[0] + (b.p[0] - b.before[0]) * alpha;
            let z = b.before[2] + (b.p[2] - b.before[2]) * alpha;
            let Some(i) = cell_at(x, z) else { continue };
            let c = &mut cells[i];
            if c.depth < 0.05 || c.frost >= 0.6 {
                continue;
            }
            let residual = (1. - b.burst / 1.25).clamp(0., 1.);
            let gain = (b.radius * b.radius * 58. * scale * residual * residual).min(0.45);
            c.foam += gain * (1. - c.foam);
        }
    }
    fn travel(&mut self, cells: &[Sample], dt: f32) {
        self.points.retain_mut(|b| {
            b.before = b.p;
            b.age += dt;
            let Some(i) = cell_at(b.p[0], b.p[2]) else {
                return false;
            };
            let c = cells[i];
            if b.burst > 0. {
                b.burst += dt;
                if b.burst >= 1.25 || c.depth < 0.05 || c.frost >= 0.6 {
                    return false;
                }
                let Some(k) = carry(
                    cells,
                    i,
                    &mut b.p,
                    c.velocity[0] * dt,
                    c.velocity[1] * dt,
                    true,
                ) else {
                    return false;
                };
                b.p[1] = cells[k].height + 0.028;
                return true;
            }
            if c.depth <= 0.04 || b.age > 7. {
                return false;
            }
            let phase = b.seed * 45.1 + b.age * (5.1 + b.radius * 26.);
            let vx = 0.18 * phase.cos() + 0.81 * c.velocity[0];
            let vz = 0.14 * (phase * 0.79).sin() + 0.81 * c.velocity[1];
            let Some(j) = carry(cells, i, &mut b.p, vx * dt, vz * dt, false) else {
                return false;
            };
            let target = cells[j];
            let mut next = b.p;
            // Large bubbles rise faster. An incoming jet initially carries
            // them down. They turn upwards as this impulse dissipates.
            let terminal = 0.36 + 2.75 * b.radius.sqrt();
            b.lift += (terminal - b.lift) * (3.7 * dt).min(1.);
            next[1] = (next[1] + dt * b.lift).max(target.height - target.depth + 0.025);
            if next[1] >= target.height - 0.006 {
                b.burst = 0.001;
                next[1] = target.height + 0.028;
            }
            b.p = next;
            true
        });
        self.merge.resize(N, usize::MAX);
        self.merge.fill(usize::MAX);
        for k in 0..self.points.len() {
            let b = self.points[k];
            if b.burst > 0. {
                continue;
            }
            let Some(i) = cell_at(b.p[0], b.p[2]) else {
                continue;
            };
            let j = self.merge[i];
            if j != usize::MAX {
                let a = &mut self.points[j];
                let distance = (0..3)
                    .map(|axis| (a.p[axis] - b.p[axis]).powi(2))
                    .sum::<f32>();
                if distance < (a.radius + b.radius).powi(2) && a.radius.max(b.radius) < 0.088 {
                    // Combine gas volume, retaining the earlier bubble's path.
                    a.radius = (a.radius.powi(3) + b.radius.powi(3)).cbrt();
                    self.points[k].radius = 0.;
                    continue;
                }
            }
            self.merge[i] = k;
        }
        self.points.retain(|p| p.radius > 0.);
    }

    pub fn observe(&mut self, p: &Picture, eye: [f32; 3], budget: usize) {
        if budget == 0 {
            self.points.clear();
            self.origin = None;
            return;
        }
        if self.origin != Some(p.origin)
            || p.step < self.step
            || p.step.saturating_sub(self.step) > 9
        {
            self.points.clear();
            self.origin = Some(p.origin);
            self.step = p.step.saturating_sub(3);
        }
        self.points.truncate(budget);
        if self.step == p.step {
            return;
        }
        let dt = (p.step - self.step) as f32 * 0.05;
        self.step = p.step;
        self.travel(&p.cells, dt);
        let candidates = (budget / 6).clamp(6, 96);
        let hit = p.impact.filter(|pos| {
            cell_at(pos[0], pos[2]).is_some_and(|i| {
                let c = p.cells[i];
                c.depth > 0.13 && (c.height - pos[1]).abs() < 1.35
            })
        });
        for k in 0..candidates {
            if self.points.len() >= budget {
                break;
            }
            let seed = (p.step as u32)
                .wrapping_mul(829)
                .wrapping_add(k as u32 * 79)
                & 0x7fff_ffff;
            let jet = k < candidates / 2 && hit.is_some();
            let (x, z) = if let Some([x, _, z]) = hit.filter(|_| jet) {
                let weight = [0.04, 0.19, 0.53, 1.][p.discharge as usize];
                if hash(seed + 1) > weight {
                    continue;
                }
                (
                    x + (hash(seed + 2) - 0.5) * 4.6 * weight,
                    z + (hash(seed + 3) - 0.27) * 2.25,
                )
            } else {
                let i = (hash(seed + 3) * N as f32) as usize;
                (
                    (i % W) as f32 + hash(seed + 1),
                    (i / W) as f32 + hash(seed + 2),
                )
            };
            let Some(i) = cell_at(x, z) else {
                continue;
            };
            let c = p.cells[i];
            if c.depth < 0.12 || (x - eye[0]).powi(2) + (z - eye[2]).powi(2) > 26. * 26. {
                continue;
            }
            if !jet && (c.foam < 0.075 || hash(seed + 4) > c.foam) {
                continue;
            }
            let u = hash(seed + 5);
            let r = 0.012 + 0.045 * u * u;
            let d = (0.08 + hash(seed + 6) * if jet { 2.6 } else { 0.88 }).min(c.depth - 0.035);
            let pos = [x, c.height - d, z];
            self.points.push(Bubble {
                before: pos,
                p: pos,
                radius: r,
                age: 0.,
                burst: 0.,
                lift: if jet { -1.8 } else { 0.16 },
                seed: hash(seed + 7),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tank() -> Picture {
        Picture {
            landings: None,
            airflow: None,
            hanging: Vec::new(),
            sea: None,
            distant: false,
            origin: [0; 3],
            step: 30,
            cells: vec![
                Sample {
                    depth: 3.,
                    ..Default::default()
                };
                N
            ],
            air: Vec::new(),
            ledges: Default::default(),
            mouth: Some([13., 112., 9.]),
            impact: Some([13., -0.1, 9.]),
            color: [[0.; 4]; super::super::codec::SWATCHES],
            celsius: [15.; super::super::codec::TEMPERATURES],
            vapor: [0; super::super::codec::SWATCHES],
            gravity: 1.,
            discharge: 3,
        }
    }
    #[test]
    fn suspended_grains_need_a_visible_wet_column_and_follow_one_step_only() {
        let mut s = Sediment::default();
        let mut p = tank();
        let start = [4.9, -0.4, 4.5];
        assert!(!s.receive(&p, start, None));
        s.observe(&p, 1);
        assert!(!s.receive(&p, [4.9, 0.2, 4.5], None));
        assert!(!s.receive(&p, [4.9, -3.1, 4.5], None));
        assert!(!s.receive(&p, [-1., -0.1, 4.5], None));
        assert!(s.receive(&p, start, None));
        assert!(s.receive(&p, start, None));
        assert_eq!(s.grains.len(), 1);
        let source = 4 * W + 4;
        p.cells[source].velocity = [3., 0.];
        p.step += 2;
        s.observe(&p, 1);
        let grain = s.grains[0];
        assert!((grain.p[0] - 5.2).abs() < 1e-5 && grain.p[1] < start[1]);
        assert_eq!(grain.before, start);
        s.observe(&p, 1);
        assert_eq!(grain.p, s.grains[0].p);
        p.cells[source + 2].depth = 0.;
        p.cells[source + 1].velocity = [10., 0.];
        p.step += 3;
        s.observe(&p, 1);
        assert!(s.grains[0].p[0] < 6.);
        p.origin[0] += 1;
        s.observe(&p, 1);
        assert!(s.grains.is_empty());
        assert!(s.receive(&p, start, None));
        s.observe(&p, 0);
        assert!(!s.receive(&p, start, None) && s.grains.is_empty());
    }

    #[test]
    fn offshore_grains_feel_the_swell_less_at_depth_and_leave_with_the_survey() {
        let mut s = Sediment::default();
        let mut p = tank();
        p.sea = Some(crate::forcing::Sea {
            amplitude: 0.9,
            level: 0.,
            surge: 0.,
            gravity: 9.81,
            limit: 3.15,
        });
        s.observe(&p, 2);
        let sea = Some(Sample {
            height: -0.5,
            depth: 7.5,
            ..Default::default()
        });
        let at = |y| [5.5, y, 46.5];
        assert!(!s.receive(&p, at(-1.), None));
        assert!(!s.receive(&p, at(-0.2), sea));
        assert!(!s.receive(&p, at(-8.1), sea));
        assert!(s.receive(&p, at(-1.), sea));
        assert!(s.receive(&p, at(-7.), sea));
        let [rest, near] = s.grains[0].swell.unwrap();
        let [_, deep] = s.grains[1].swell.unwrap();
        assert_eq!(rest, -0.5);
        assert!(near > 0.8 && near < 1. && deep < near * 0.25);
        p.step += 3;
        s.observe(&p, 2);
        assert!(s.grains[0].p[1] < -1.);
        p.sea = None;
        p.step += 3;
        s.observe(&p, 2);
        assert!(s.grains.is_empty());
        assert!(!s.receive(&p, at(-1.), sea));
    }

    #[test]
    fn only_impact_in_water_seeds_bubbles_which_keep_rising_after_cutoff() {
        let mut f = Cloud::default();
        let mut p = tank();
        let eye = [13., -1., 9.];
        f.observe(&p, eye, 128);
        assert!(f.points.len() > 2);
        let n = f.points.len();
        f.observe(&p, eye, 128);
        assert_eq!(n, f.points.len());
        p.impact = Some([13., 50., 9.]);
        let mut bursts = false;
        for _ in 0..60 {
            p.step += 3;
            f.observe(&p, eye, 128);
            bursts |= f.points.iter().any(|b| b.burst > 0.);
        }
        assert!(bursts);
        assert!(f.points.is_empty());
        p.impact = Some([13., 0., 9.]);
        for _ in 0..40 {
            p.step += 3;
            f.observe(&p, eye, 14);
            assert!(f.points.len() <= 14);
        }
        f.observe(&p, eye, 0);
        assert!(f.points.is_empty());
    }
    #[test]
    fn a_burst_leaves_drifting_foam_without_crossing_a_wall_or_surviving_forever() {
        let mut p = tank();
        let i = 12 * W + 12;
        let b = Bubble {
            before: [12.5, 0., 12.5],
            p: [12.5, 0., 12.5],
            age: 1.,
            burst: 0.01,
            seed: 0.1,
            lift: 0.,
            radius: 0.05,
        };
        p.cells[i].velocity = [5., 0.];
        p.cells[i + 1].depth = 0.;
        let mut cloud = Cloud::default();
        cloud.points.push(b);
        cloud.travel(&p.cells, 0.4);
        assert!(cloud.points[0].p[0] < 13.);
        cloud.deposit(&mut p.cells, 1., 1.);
        assert!(p.cells[i].foam > 0. && p.cells[i + 1].foam == 0.);
        p.cells[i + 1].depth = 2.;
        cloud.travel(&p.cells, 0.2);
        cloud.deposit(&mut p.cells, 1., 1.);
        assert!(p.cells[i + 1].foam > 0.);
        for _ in 0..5 {
            cloud.travel(&p.cells, 0.2);
        }
        assert!(cloud.points.is_empty());
        let mut d = b;
        p.cells[i + 1].depth = 0.;
        p.cells[i + W].depth = 0.;
        assert_eq!(carry(&p.cells, i, &mut d.p, 1., 1., true), Some(i));
    }

    #[test]
    fn touching_bubbles_merge_by_gas_volume_before_they_break() {
        let p = tank();
        let mut field = Cloud::default();
        let b = Bubble {
            before: [0.; 3],
            p: [12.5, -2., 12.5],
            age: 0.,
            burst: 0.,
            seed: 0.3,
            lift: 0.,
            radius: 0.04,
        };
        field.points.extend([b, b]);
        field.travel(&p.cells, 0.05);
        assert_eq!(field.points.len(), 1);
        assert!((field.points[0].radius.powi(3) - 2. * b.radius.powi(3)).abs() < 1e-8);
    }
}
