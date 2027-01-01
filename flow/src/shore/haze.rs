//! Cool dawn fog and warm rising vapor share the translucent leaf pass.
//! Use only replicated water properties. No terrain lookups or server edits.
use super::super::codec::{ARID, COLD, HOT, SHADE};
use super::{Material, Mesh, Picture, Sample, W, shade};
use mod_api::*;

#[derive(Default)]
pub(super) struct Veil {
    cards: Vec<PipelineQuad>,
    pub(super) fog: usize,
    pub(super) steam: usize,
}

#[derive(Clone, Copy)]
struct Air {
    dawn: f32,
    day: f32,
    storm: f32,
}

impl Air {
    fn new(sun: f32, storm: f32) -> Self {
        // Time zero is sunrise. The same low sun at dusk has warmer air.
        let phase = sun * std::f32::consts::TAU;
        let morning = if phase.cos() > 0. {
            1. - ((phase.sin() - 0.057).abs() / 0.51).min(1.)
        } else {
            0.
        };
        Self {
            dawn: morning * morning * (3. - 2. * morning),
            day: phase.sin().max(0.),
            storm,
        }
    }

    fn plume(self, c: Sample, water: f32, site: u8) -> Option<(f32, bool)> {
        if c.depth < 0.125 || c.frost > 0.4 {
            return None;
        }
        let canopy = site & SHADE != 0;
        let arid = site & ARID != 0;
        let air = if site & COLD != 0 {
            -1.4
        } else if canopy {
            11.
        } else if arid {
            31.
        } else {
            16.
        };
        let air = air
            + if canopy {
                0.
            } else {
                6. * self.day - 5. * self.dawn - 2.5 * self.storm
            };
        let humidity = f32::from(site & 15) / 15.;
        let steam = if site & HOT != 0 {
            1.
        } else {
            ((water - air - 10.) / 26.).clamp(0., 1.)
        };
        let shelter = if canopy || arid { 0. } else { 1. };
        let speed = c.velocity[0].hypot(c.velocity[1]);
        let still = 1. / (1. + speed * 1.4 + 2. * c.foam);
        let lake = if water < 1. {
            0.
        } else {
            shelter
                * self.dawn
                * still
                * (1. - 0.84 * self.storm)
                * c.depth.min(1.)
                * (0.81 + humidity * 0.19)
        };
        let hot = steam * (0.48 + 0.35 * humidity + 0.17 * c.foam);
        let weight = lake.max(hot);
        (weight > 0.055).then_some((weight, hot > lake))
    }
}

impl Veil {
    pub(super) fn reset(&mut self) {
        self.steam = 0;
        self.fog = 0;
        self.cards.clear();
    }
}

impl Mesh {
    pub(super) fn weather(
        &mut self,
        e: &mut RenderLevelStageEvent<'_>,
        handle: RenderPipelineRef,
        now: &Picture,
        mat: Material,
        time: f32,
    ) {
        let air = Air::new(mat.sun, mat.storm);
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        let usage = e.draw.usage();
        let cap = usage.quad_capacity.saturating_sub(usage.quads) as usize;
        if cap == 0 || !(-2.0..52.).contains(&eye[1]) {
            return;
        }
        let stride = match mat.quality {
            1 | 4 => return,
            2 => 4,
            3 => 2,
            _ => 1,
        };
        let u = if mat.style == 3 { 12. } else { 8. };
        let v = 4. * ((mat.sun * 1023.).round() + 1024. * (mat.storm * 7.).round());
        let count = now.vapor.len();
        for n in (0..count).step_by(stride) {
            if self.veil.cards.len() == cap {
                break;
            }
            // Permute tiles to keep every row represented when reducing quality.
            let k = 8 * (n / 8) + (n % 8 + 3 * (n / 8)) % 8;
            let a = 4 * (k % (W / 4));
            let b = 4 * (k / (W / 4));
            let water = now.celsius[a / 8 + b / 8 * (W / 8)];
            let site = now.vapor[k];
            if air.dawn < 0.02 && site & (COLD | HOT) == 0 && water < 18. {
                continue;
            }
            let mut source = None;
            for offset in [W + 1, 2 * W + 2, W + 2, 2 * W + 1] {
                let i = b * W + a + offset;
                let c = self.cell[i];
                if let Some((value, hot)) = air.plume(c, water, site) {
                    source = Some((value, hot, i));
                    break;
                }
            }
            let Some((value, hot, i)) = source else {
                continue;
            };
            let c = self.cell[i];
            let seed = (k as f32 * 0.618034).fract();
            let phase = (time * if hot { 0.27 } else { 0.075 } + seed).rem_euclid(1.);
            let carry = phase - 0.5;
            let wind = now.airflow.as_ref().map_or([0.; 2], |w| w.at(k));
            let [wx, wz] = wind.map(|v| (v * 0.25).clamp(-2.7, 2.7));
            let x = (i % W) as f32 + 0.5 + carry * (wx + c.velocity[0] * 0.14);
            let z = (i / W) as f32 + 0.5 + carry * (wz + c.velocity[1] * 0.14);
            let height = if hot {
                1.5 + phase * 1.06
            } else {
                0.71 + 0.28 * phase
            };
            let base = c.height + 0.022 + if hot { phase * 0.83 } else { 0. };
            if eye[1] < c.height - 0.18 {
                continue;
            }
            let px = eye[0] - x;
            let pz = eye[2] - z;
            let radius = px.hypot(pz);
            if !(1.2..68.).contains(&radius) {
                continue;
            }
            let size = if hot { 0.8 + phase * 0.69 } else { 3.6 + seed };
            let dx = size * pz / radius;
            let dz = size * px / radius;
            let top = base + height;
            let lean = if hot { 0.5 } else { 0.11 };
            let local = [
                [x - dx + lean * wx, top, z + dz + lean * wz],
                [x - dx, base, z + dz],
                [x + dx, base, z - dz],
                [x + dx + lean * wx, top, z - dz + lean * wz],
            ];
            if self.frustum.as_ref().is_some_and(|f| f.excludes(&local)) {
                continue;
            }
            let intensity = value
                * (phase * std::f32::consts::PI).sin().sqrt()
                * ((radius - 1.2) / 2.).min(1.)
                * ((68. - radius) / 16.).min(1.);
            if intensity < 0.034 {
                continue;
            }
            let color = u32::from_be_bytes([
                shade(intensity) as u8,
                if hot { 255 } else { 0 },
                shade(seed) as u8,
                shade(phase) as u8,
            ]);
            let vertices = local.map(|p| std::array::from_fn(|k| mat.origin[k] + f64::from(p[k])));
            self.veil.cards.push(PipelineQuad::new(
                vertices,
                [[u, v], [u, v + 1.], [u + 1., v + 1.], [u + 1., v]],
                color,
            ));
            if hot {
                self.veil.steam += 1
            } else {
                self.veil.fog += 1
            }
        }
        if !self.veil.cards.is_empty() && e.draw.pipeline_quads(handle, &self.veil.cards).is_err() {
            self.veil.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fog_needs_open_quiet_water_and_lifts_with_the_sun() {
        let c = Sample {
            depth: 2.,
            ..Default::default()
        };
        let dawn = Air::new(0.01, 0.);
        let (strength, hot) = dawn.plume(c, 15., 0).unwrap();
        assert!(!hot && strength > 0.75);
        let fast = Sample {
            velocity: [1.7, 1.5],
            foam: 0.24,
            ..c
        };
        assert!(dawn.plume(fast, 15., 0).unwrap().0 < strength * 0.25);
        assert!(dawn.plume(c, 15., SHADE).is_none());
        assert!(dawn.plume(c, 15., ARID).is_none());
        for sun in [0.115, 0.25, 0.5, 0.75] {
            assert!(Air::new(sun, 0.).plume(c, 15., 0).is_none());
        }
        assert!(Air::new(0.01, 1.).plume(c, 15., 0).unwrap().0 < 0.2);
    }
    #[test]
    fn retained_vapor_strengthens_steam_but_never_over_dry_ground() {
        let c = Sample {
            depth: 1.,
            ..Default::default()
        };
        let day = Air::new(0.25, 0.);
        assert!(day.plume(c, 20., 0).is_none());
        assert!(day.plume(c, 20., COLD).unwrap().1);
        let (hot, steam) = day.plume(c, 60., SHADE).unwrap();
        assert!(steam);
        assert!(day.plume(c, 60., SHADE | 15).unwrap().0 > hot);
        assert!(day.plume(c, 15., HOT).unwrap().1);
        assert!(day.plume(Sample::default(), 60., HOT | 15).is_none());
        assert!(
            day.plume(Sample { frost: 0.7, ..c }, 60., HOT | 15)
                .is_none()
        );
    }
}
