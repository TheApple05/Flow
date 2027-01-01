//! Emission follows local disturbance of warm, nutrient-rich coastal water.
//! The server already sends mixed composition, heat, foam and current.
//! This presentation model adds no organism entities or replicated state.
use super::codec::{Picture, Sample};
use crate::surf::{H, N, W, cell_at};

#[derive(Default)]
pub(super) struct Plankton {
    step: Option<u64>,
    values: Vec<f32>,
    next: Vec<f32>,
}

fn excitation(
    c: Sample,
    old: Option<Sample>,
    [algae, organic, pollution, _]: [f32; 4],
    temp: f32,
) -> f32 {
    if c.depth < 0.08 || c.frost >= 0.42 || c.fresh > 0.97 || !(5.0..38.).contains(&temp) {
        return 0.;
    }
    // A uniform current by itself should not produce a luminous river.
    let start = old.map_or(0., |b| {
        let dv = [c.velocity[0] - b.velocity[0], c.velocity[1] - b.velocity[1]];
        let speed = (dv[0].abs() + dv[1].abs() - 0.12).max(0.);
        speed * 0.56 + (c.foam - b.foam).max(0.) * 2.4
    });
    let water = (1. - c.fresh) * (1. - pollution) * (1. - c.mud);
    let food = (3.6 * algae + 6.4 * organic).min(1.);
    let warm = ((temp - 5.) / 10.).clamp(0., 1.) * ((38. - temp) / 9.).clamp(0., 1.);
    water * food * warm * (start + 0.25 * c.foam).min(1.)
}

impl Plankton {
    pub fn observe(&mut self, p: &Picture, prev: Option<&Picture>, enabled: bool) -> &[f32] {
        if !enabled {
            self.step = None;
            self.values.clear();
            return &[];
        }
        if self.step == Some(p.step) {
            return &self.values;
        }
        let prev = prev.filter(|q| {
            q.origin == p.origin && q.step < p.step && p.step - q.step <= 8 && !q.distant
        });
        let dt = prev.map_or(0., |q| (p.step - q.step) as f32 * crate::surf::DT);
        let fading = prev.is_some_and(|q| self.step == Some(q.step)) && self.values.len() == N;
        let decay = (-dt * 1.76).exp();
        self.next.clear();
        self.next.reserve(N);
        for (i, &c) in p.cells.iter().enumerate() {
            let x = i % W;
            let z = i / W;
            let a = p.color[x / 4 + (z / 4) * (W / 4)];
            let temp = p.celsius[x / 8 + (z / 8) * (W / 8)];
            let old = prev
                .map(|p| p.cells[i])
                .filter(|v| v.depth > 0. && v.touches(&c));
            let energy = excitation(c, old, a, temp);
            let left = if fading && c.depth > 0. && c.fresh < 0.97 && c.frost < 0.42 {
                let u = (x as f32 - (c.velocity[0] * dt).clamp(-1., 1.)).clamp(0., (W - 1) as f32);
                let v = (z as f32 - (c.velocity[1] * dt).clamp(-1., 1.)).clamp(0., (H - 1) as f32);
                let wx = u.fract();
                let wz = v.fract();
                let mut tail = 0.;
                for (du, dz, w) in [
                    (0., 0., (1. - wx) * (1. - wz)),
                    (1., 0., wx * (1. - wz)),
                    (0., 1., (1. - wx) * wz),
                    (1., 1., wx * wz),
                ] {
                    if w <= 0. {
                        continue;
                    }
                    if let Some(j) = cell_at(u.floor() + du, v.floor() + dz)
                        && p.cells[j].depth > 0.
                        && c.touches(&p.cells[j])
                    {
                        if x != j % W && z != j / W {
                            let legal = |k: usize| {
                                let path = p.cells[k];
                                path.depth > 0. && c.touches(&path) && path.touches(&p.cells[j])
                            };
                            if !legal(x + (j / W) * W) && !legal(j % W + z * W) {
                                continue;
                            }
                        }
                        tail += w * self.values[j];
                    }
                }
                tail * decay
            } else {
                0.
            };
            self.next.push(energy.max(left));
        }
        std::mem::swap(&mut self.values, &mut self.next);
        self.step = Some(p.step);
        &self.values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_disturbed_living_salt_water_lights_up() {
        let living = [0.18, 0.07, 0., 0.];
        let mut c = Sample {
            depth: 1.,
            velocity: [0.8, 0.5],
            ..Default::default()
        };
        assert_eq!(excitation(c, Some(c), living, 20.), 0.);
        let old = c;
        c.velocity[0] += 1.;
        c.foam = 0.22;
        let value = excitation(c, Some(old), living, 20.);
        assert!(value > 0.7);
        for t in [-5., 0., 5., 40., 65.] {
            assert_eq!(excitation(c, Some(old), living, t), 0.)
        }
        assert_eq!(excitation(c, Some(old), [0.; 4], 20.), 0.);
        assert_eq!(excitation(c, Some(old), [0.5, 0.2, 1., 0.], 20.), 0.);
        c.fresh = 0.5;
        assert_eq!(excitation(c, Some(old), living, 20.), 0.5 * value);
        c.fresh = 1.;
        assert_eq!(excitation(c, Some(old), living, 20.), 0.);
    }

    fn pond(step: u64) -> Picture {
        Picture {
            distant: false,
            origin: [-5, 62, 8],
            step,
            cells: vec![Sample::default(); N],
            color: [[0.25, 0.1, 0., 0.]; super::super::codec::SWATCHES],
            celsius: [20.; super::super::codec::TEMPERATURES],
            vapor: [0; super::super::codec::SWATCHES],
            air: Vec::new(),
            ledges: Default::default(),
            mouth: None,
            gravity: 1.,
            discharge: 0,
            impact: None,
        }
    }

    #[test]
    fn glow_cools_between_packets_and_skips_dry_corners() {
        let mut old = pond(10);
        let mut peak = pond(12);
        let mut still = pond(16);
        let i = 11 + W * 15;
        let b = i + W + 1;
        let calm = Sample {
            height: 1.5,
            depth: 1.,
            ..Default::default()
        };
        for p in [&mut old, &mut peak, &mut still] {
            p.cells[i] = calm;
            p.cells[b] = Sample {
                velocity: [4.5, 4.5],
                ..calm
            };
        }
        peak.cells[i].foam = 0.75;
        let mut glow = Plankton::default();
        let a = glow.observe(&peak, Some(&old), true)[i];
        assert!(a > 0.97);
        let out = glow.observe(&still, Some(&peak), true);
        assert!((out[i] - a * (-1.76_f32 * 0.2).exp()).abs() < 0.00001);
        assert_eq!(out[b], 0.);
        let cooled = out[i];
        // A second render of the same packet must not cool it twice.
        assert_eq!(glow.observe(&still, Some(&peak), true)[i], cooled);
        assert!(glow.observe(&still, Some(&peak), false).is_empty());
        assert_eq!(glow.observe(&still, Some(&peak), true)[i], 0.);
        // A connected channel does carry the same trace downstream.
        still.cells[i + 1] = calm;
        glow.observe(&peak, Some(&old), true);
        assert!(glow.observe(&still, Some(&peak), true)[b] > 0.54);
        old.step = 36;
        assert_eq!(glow.observe(&old, Some(&still), true)[i], 0.);
    }
}
