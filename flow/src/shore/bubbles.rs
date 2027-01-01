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

impl Cloud {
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
                b.p[1] = c.height + 0.028;
                return c.depth > 0. && b.burst < 0.37;
            }
            if c.depth <= 0.04 || b.age > 7. {
                return false;
            }
            let phase = b.seed * 45.1 + b.age * (5.1 + b.radius * 26.);
            let vx = 0.18 * phase.cos() + 0.81 * c.velocity[0];
            let vz = 0.14 * (phase * 0.79).sin() + 0.81 * c.velocity[1];
            let mut next = [b.p[0] + vx * dt, b.p[1], b.p[2] + vz * dt];
            let Some(j) = cell_at(next[0], next[2]) else {
                return false;
            };
            let mut target = cells[j];
            if target.depth < 0.05 || next[1] < target.height - target.depth {
                target = c;
                next = b.p;
            }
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
