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

// A flash is brief. At three ticks between samples an individual flash
// can be shorter than one observation. This tail represents many flashes
// across the width of a block and continues between observations.
const FLASH_DECAY: f32 = 6.;

fn excitation(
    c: Sample,
    old: Option<Sample>,
    [algae, organic, pollution, _]: [f32; 4],
    temp: f32,
    interval: f32,
) -> f32 {
    if c.depth < 0.08 || c.frost >= 0.42 || c.fresh > 0.97 || !(5.0..38.).contains(&temp) {
        return 0.;
    }
    let Some(b) = old else { return 0. };
    // Use the change in motion and newly entrained air. Old foam rides
    // the current without repeatedly exciting the same patch. A missed
    // packet must not amplify a slow change in speed into an impact.
    let dv = [0, 1].map(|i| c.velocity[i] - b.velocity[i]);
    let acceleration = dv[0].hypot(dv[1]) / interval.max(0.10);
    // A wave can reverse its current without breaking. A low-speed
    // reversal produces a large acceleration but little new agitation.
    // Weight the impulse by the speed of the faster sample. Breaking
    // bubbles still trigger a flash in otherwise motionless water.
    let speed = |v: [f32; 2]| v[0].hypot(v[1]);
    let activity = speed(c.velocity).max(speed(b.velocity)).min(1.);
    let impulse = ((acceleration * activity - 2.8) * 0.25).clamp(0., 1.);
    let bubbles = ((c.foam - b.foam - 0.055) * 2.4).clamp(0., 1.);
    let start = impulse * impulse + bubbles * bubbles;
    let water = (1. - c.fresh) * (1. - pollution) * (1. - c.mud);
    let food = (3.6 * algae + 6.4 * organic).min(1.);
    let warm = ((temp - 5.) / 10.).clamp(0., 1.) * ((38. - temp) / 9.).clamp(0., 1.);
    water * food * warm * start.min(1.)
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
        let decay = (-dt * FLASH_DECAY).exp();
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
            let energy = excitation(c, old, a, temp, dt);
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
        assert_eq!(excitation(c, Some(c), living, 20., 0.15), 0.);
        let quiet = Sample {
            velocity: [-0.38, 0.],
            ..c
        };
        let reverse = Sample {
            velocity: [0.38, 0.],
            ..c
        };
        assert_eq!(excitation(reverse, Some(quiet), living, 20., 0.15), 0.);
        let old = c;
        c.velocity[0] += 1.;
        c.foam = 0.22;
        let value = excitation(c, Some(old), living, 20., 0.15);
        assert_eq!(excitation(c, Some(c), living, 20., 0.15), 0.);
        assert_eq!(excitation(c, None, living, 20., 0.15), 0.);
        let mut slower = c;
        slower.velocity[1] -= 0.32;
        assert_eq!(excitation(slower, Some(c), living, 20., 0.30), 0.);
        assert!(value > 0.7);
        for t in [-5., 0., 5., 40., 65.] {
            assert_eq!(excitation(c, Some(old), living, t, 0.15), 0.)
        }
        assert_eq!(excitation(c, Some(old), [0.; 4], 20., 0.15), 0.);
        assert_eq!(excitation(c, Some(old), [0.5, 0.2, 1., 0.], 20., 0.15), 0.);
        c.fresh = 0.5;
        assert_eq!(excitation(c, Some(old), living, 20., 0.15), 0.5 * value);
        c.fresh = 1.;
        assert_eq!(excitation(c, Some(old), living, 20., 0.15), 0.);
    }

    #[test]
    fn splash_lights_a_local_wake_then_the_closed_pool_goes_dark() {
        use super::super::{
            Shore,
            codec::{picture, snapshot},
        };
        use crate::surf::{Column, Pool, UNIT};

        let mut pool = Pool::new(
            (0..N)
                .map(|i| {
                    let mut c = Column::default();
                    if (8..=24).contains(&(i % W)) && (12..=28).contains(&(i / W)) {
                        c.bed = -3;
                        c.mass = 3 * UNIT;
                        c.mix.algae = 0.23;
                        c.mix.organic = 0.07;
                        c.mix.celsius = 20.;
                    }
                    c
                })
                .collect(),
        );
        pool.ocean = false;
        pool.swell = 0.;
        let mut shore = Shore::new([-16, 180, -20], pool);
        let mut glow = Plankton::default();
        let mut prev = picture(&snapshot(&shore)).unwrap();
        let mut history = Vec::new();
        for t in 1..=180 {
            if t == 13 {
                for x in [14, 16, 18] {
                    shore.pool.disturb(x + W * 22, 3., [0.; 2]);
                }
            }
            shore.pool.tick_with(|_| false);
            assert_eq!(shore.pool.error(), 0);
            if t % 3 != 0 {
                continue;
            }
            let now = picture(&snapshot(&shore)).unwrap();
            let lights = glow.observe(&now, Some(&prev), true);
            let count = lights.iter().filter(|&&v| v > 0.025).count();
            let power = lights.iter().sum::<f32>();
            let peak = lights[16 + W * 22];
            if t <= 12 {
                assert_eq!(power, 0.);
            }
            history.push((t, count, power, peak));
            prev = now;
        }
        let peak = history[4..9].iter().map(|v| v.2).fold(0., f32::max);
        assert!(history[4].3 > 0.5 && peak > 2., "{history:?}");
        // Outgoing waves are allowed to flare at the wall. After several
        // crossings a weak oscillation should not light most of the pool.
        assert!(
            history
                .iter()
                .filter(|v| v.0 >= 120)
                .all(|v| v.1 < 20 && v.2 < peak * 0.25),
            "{history:?}"
        );
    }

    fn pond(step: u64) -> Picture {
        Picture {
            landings: None,
            airflow: None,
            hanging: Vec::new(),
            sea: None,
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
        assert!((out[i] - a * (-FLASH_DECAY * 0.2).exp()).abs() < 0.00001);
        assert_eq!(out[b], 0.);
        let cooled = out[i];
        // A second render of the same packet must not cool it twice.
        assert_eq!(glow.observe(&still, Some(&peak), true)[i], cooled);
        assert!(glow.observe(&still, Some(&peak), false).is_empty());
        assert_eq!(glow.observe(&still, Some(&peak), true)[i], 0.);
        // A connected channel does carry the same trace downstream.
        still.cells[i + 1] = calm;
        glow.observe(&peak, Some(&old), true);
        let advected = glow.observe(&still, Some(&peak), true)[b];
        assert!((advected - 0.81 * cooled).abs() < 0.00001);
        old.step = 36;
        assert_eq!(glow.observe(&old, Some(&still), true)[i], 0.);
    }
}
