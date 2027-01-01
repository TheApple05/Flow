//! World-owned forcing of a local water body. Operators change the drive
//! on existing faces. An impulse never writes a new height or creates water.
use crate::surf::{DT, H, N, Pool, UNIT, W};
const NAMES: [(&str, i16, i16); 12] = [
    ("discharge", 1, 4096),
    ("gravity", 40, 150),
    ("viscosity", 5, 500),
    ("tension", 0, 250),
    ("windx", -120, 120),
    ("windz", -120, 120),
    ("tidecm", 0, 150),
    ("wavecm", 0, 650),
    ("weather", 0, 250),
    ("impact", 0, 300),
    ("frequency", 0, 24),
    ("intensity", 0, 250),
];
const PATTERNS: [&str; 6] = ["off", "crest", "surge", "vortex", "drawdown", "blast"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub discharge: i16,
    pub gravity: i16,
    pub viscosity: i16,
    pub tension: i16,
    pub windx: i16,
    pub windz: i16,
    pub tidecm: i16,
    pub wavecm: i16,
    pub weather: i16,
    pub impact: i16,
    pub frequency: i16,
    pub intensity: i16,
    pub pulse: Pulse,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Pulse {
    kind: i16,
    center: i16,
    radius: i16,
    percent: i16,
    duration: i16,
    left: i16,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            discharge: 885,
            gravity: 100,
            viscosity: 100,
            tension: 100,
            windx: 0,
            windz: 0,
            tidecm: 16,
            wavecm: 315,
            weather: 100,
            impact: 100,
            frequency: 0,
            intensity: 100,
            pulse: Pulse::default(),
        }
    }
}
pub const WORDS: usize = NAMES.len() + 6;
impl Tuning {
    pub fn words(self) -> [i16; WORDS] {
        let p = self.pulse;
        [
            self.discharge,
            self.gravity,
            self.viscosity,
            self.tension,
            self.windx,
            self.windz,
            self.tidecm,
            self.wavecm,
            self.weather,
            self.impact,
            self.frequency,
            self.intensity,
            p.kind,
            p.center,
            p.radius,
            p.percent,
            p.duration,
            p.left,
        ]
    }
    pub fn read(words: [i16; WORDS]) -> Option<Self> {
        if words
            .iter()
            .zip(NAMES)
            .any(|(n, (_, lo, hi))| !(lo..=hi).contains(n))
        {
            return None;
        }
        let [
            discharge,
            gravity,
            viscosity,
            tension,
            windx,
            windz,
            tidecm,
            wavecm,
            weather,
            impact,
            frequency,
            intensity,
            kind,
            center,
            radius,
            percent,
            duration,
            left,
        ] = words;
        let pulse = Pulse {
            kind,
            center,
            radius,
            percent,
            duration,
            left,
        };
        if pulse != Pulse::default()
            && (!(1..PATTERNS.len() as i16).contains(&kind)
                || !(0..N as i16).contains(&center)
                || !(1..=32).contains(&radius)
                || !(1..=250).contains(&percent)
                || !(1..=1200).contains(&duration)
                || !(1..=duration).contains(&left))
        {
            return None;
        }
        Some(Self {
            discharge,
            gravity,
            viscosity,
            tension,
            windx,
            windz,
            tidecm,
            wavecm,
            weather,
            impact,
            frequency,
            intensity,
            pulse,
        })
    }
    pub fn set(&mut self, key: &str, value: i32) -> Result<(), String> {
        let Some(index) = NAMES.iter().position(|x| x.0 == key) else {
            return Err("Unknown control. Check /flow physics".into());
        };
        let (_, lo, hi) = NAMES[index];
        if !(i32::from(lo)..=i32::from(hi)).contains(&value) {
            return Err(format!("Use {lo} to {hi} for {key}"));
        }
        let mut data = self.words();
        data[index] = value as i16;
        *self = Self::read(data).ok_or("Invalid physical parameters")?;
        Ok(())
    }
    pub fn describe(self) -> String {
        let values = NAMES
            .iter()
            .zip(self.words())
            .map(|((name, _, _), v)| format!("{name}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        let p = self.pulse;
        format!(
            "Shore physics {values} event={} left={}",
            PATTERNS[p.kind as usize], p.left
        )
    }
    pub fn start(
        &mut self,
        action: &str,
        i: usize,
        radius: i32,
        strength: i32,
        duration: i32,
    ) -> Result<(), &'static str> {
        let Some(kind) = PATTERNS.iter().position(|&s| s == action) else {
            return Err("Use crest, surge, vortex, drawdown or blast");
        };
        if kind == 0 {
            self.pulse = Pulse::default();
            return Ok(());
        }
        if i >= N
            || !(1..=32).contains(&radius)
            || !(1..=250).contains(&strength)
            || !(1..=1200).contains(&duration)
        {
            return Err(
                "Choose radius 1 to 32, strength 1 to 250 percent and duration 1 to 1200 ticks",
            );
        }
        self.pulse = Pulse {
            kind: kind as i16,
            center: i as i16,
            radius: radius as i16,
            percent: strength as i16,
            duration: duration as i16,
            left: duration as i16,
        };
        Ok(())
    }
    pub fn wind(self, step: u64, rain: f32) -> [f32; 2] {
        let t = (step % 720000) as f32 * DT;
        let storm = rain * self.weather as f32 * 0.01;
        let gust = storm * (3.8 + 1.28 * (0.78 * t).sin() + 0.68 * (1.91 * t).cos());
        [
            self.windx as f32 * 0.1 + gust,
            self.windz as f32 * 0.1 - 0.66 * gust,
        ]
    }
    pub fn gravity(self) -> f32 {
        9.81 * self.gravity as f32 * 0.01
    }
    pub fn adhesion(self, base: u8) -> u8 {
        ((base as i32 * self.tension as i32 + 50) / 100).max(1) as u8
    }
}

/// Boundary conditions shared by the conservative solver and the visible
/// approach to its open sea face. The offshore field cannot deposit water.
/// Only the exchange in Pool::edges can credit or debit this boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sea {
    pub level: f32,
    pub amplitude: f32,
    pub surge: f32,
    pub limit: f32,
    pub gravity: f32,
}

impl Sea {
    pub fn new(p: &Pool, wind: [f32; 2]) -> Self {
        let tide = (p.step % 12000) as f32 * std::f32::consts::TAU / 12000.;
        let speed = wind[0].hypot(wind[1]);
        Self {
            level: tide.sin() * p.tuning.tidecm as f32 * 0.01,
            amplitude: p.swell * (1. + speed * 0.072),
            surge: (-wind[1] * speed * 0.0042).clamp(-0.92, 1.18),
            limit: p.tuning.wavecm as f32 * 0.01,
            gravity: p.tuning.gravity(),
        }
    }

    pub fn phases(step: u64, x: f32) -> [f32; 3] {
        let t = (step % 720000) as f32 * DT;
        [
            t * 1.61 + x * 0.074,
            t * 2.55 - x * 0.186,
            t * 0.83 + x * 0.16,
        ]
    }

    pub fn target(self, [a, b, c]: [f32; 3]) -> f32 {
        let wave = self.amplitude * (a * 0.78 + b * 0.31 + c * 0.27);
        self.level + (wave + self.surge).clamp(-self.limit, self.limit)
    }
}

impl Pool {
    /// Couple an explosion to submerged water only. The initial impulse is
    /// additive. Preserve an operator's current event when blasts overlap.
    pub(crate) fn blast(&mut self, i: usize, y: f32, radius: f32) -> bool {
        let Some(c) = self.cell.get(i).copied() else {
            return false;
        };
        if !radius.is_finite()
            || radius <= 0.
            || !y.is_finite()
            || self.tuning.impact == 0
            || c.mass == 0
            || y < c.bed as f32
            || y > c.altitude()
        {
            return false;
        }
        let power = radius.min(12.);
        let depth = c.altitude() - y;
        self.disturb(i, 0.83 * power, [0.; 2]);
        if depth < 1.6 * power {
            self.impact_spray(i, (power / (1. + depth)) * 0.28, 1.9);
        }
        if self.tuning.pulse.kind == 0 {
            let range = (power * 2.4).ceil().clamp(1., 26.) as i32;
            let energy = (power * self.tuning.impact as f32 * 0.29).clamp(1., 250.) as i32;
            let _ = self.tuning.start("blast", i, range, energy, range + 2);
        }
        true
    }
    pub(crate) fn force(&mut self) {
        let cfg = self.tuning;
        // Infrequent weather-driven pulses require a nonzero world setting.
        // Never schedule them in finite tanks or on a dry shoreline.
        if cfg.frequency > 0
            && cfg.pulse.kind == 0
            && self.ocean
            && self.rain > 0.5
            && self.step.is_multiple_of(24000 / cfg.frequency as u64)
        {
            let i = W * (H - 3) + W / 2;
            if self.cell[i].mass > UNIT / 2 {
                let k = if self.hash(i) < 0.44 {
                    "drawdown"
                } else {
                    "surge"
                };
                let _ = self.tuning.start(k, i, 18, 90, 120);
            }
        }
        let p = self.tuning.pulse;
        if p.kind == 0 {
            return;
        }
        let time = 1. - (p.left as f32 - 0.5) / p.duration as f32;
        let energy = (p.percent as f32 * cfg.intensity as f32 * 0.0001).min(5.);
        let cx = p.center as usize % W;
        let cz = p.center as usize / W;
        let radius = p.radius as usize;
        let envelope = (std::f32::consts::PI * time).sin();
        let draw = if time < 0.39 { 1.4 } else { -1. };
        for z in cz.saturating_sub(radius)..=(cz + radius).min(H - 1) {
            for x in cx.saturating_sub(radius)..=(cx + radius).min(W - 1) {
                let i = z * W + x;
                let col = &mut self.cell[i];
                if col.mass == 0 {
                    continue;
                }
                let dx = x as f32 - cx as f32;
                let dz = z as f32 - cz as f32;
                let distance = dx.hypot(dz);
                let r = distance / p.radius as f32;
                if r >= 1. {
                    continue;
                }
                let depth = (col.mass as f32 / UNIT as f32).min(4.);
                let q = (1. - r * r) * energy * depth;
                let norm = 1. / distance.max(1.);
                let [a, b] = match p.kind {
                    1 => [0., -0.29 * envelope],
                    2 => [0., -0.086 * envelope],
                    3 => [
                        (-dz - 0.25 * dx) * norm * 0.14 * envelope,
                        (dx - 0.25 * dz) * norm * 0.14 * envelope,
                    ],
                    4 => [0., 0.16 * draw * envelope],
                    5 => {
                        let front = (1. - (r - time).abs() * 4.).max(0.);
                        [dx * norm * front * 0.81, dz * norm * front * 0.81]
                    }
                    _ => [0.; 2],
                };
                if x + 1 < W {
                    col.q[0] = (col.q[0] + a * q).clamp(-25., 25.);
                }
                if z + 1 < H {
                    col.q[1] = (col.q[1] + b * q).clamp(-25., 25.);
                }
            }
        }
        self.tuning.pulse.left -= 1;
        if self.tuning.pulse.left == 0 {
            self.tuning.pulse = Pulse::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::Column;
    fn lake() -> Pool {
        let mut p = Pool::new(vec![
            Column {
                bed: -2,
                mass: 2 * UNIT,
                ..Default::default()
            };
            N
        ]);
        p.ocean = false;
        p
    }
    #[test]
    fn blast_starts_in_water_and_crosses_a_wet_front_without_mass_loss() {
        let mut p = lake();
        let i = 20 * W + 13;
        assert!(!p.blast(i, 0.75, 4.));
        assert!(!p.blast(i, -3., 4.));
        p.tuning.impact = 0;
        assert!(!p.blast(i, -1., 4.));
        p.tuning.impact = 100;
        assert!(p.blast(i, -1., 4.));
        assert!(!p.air.is_empty());
        assert_eq!(p.cell[i + 4].q, [0.; 2]);
        for _ in 0..6 {
            p.tick();
        }
        assert!(p.cell[i + 4].q[0] > 0.);
        assert!(p.cell[i - 4].q[0] < 0.);
        assert_eq!(p.error(), 0);
        p.tuning.start("vortex", i, 6, 25, 120).unwrap();
        p.blast(i, -1., 3.);
        assert_eq!(p.tuning.pulse.kind, 3);
    }
    #[test]
    fn all_impulses_drive_currents_without_changing_sealed_volume() {
        for kind in &PATTERNS[1..] {
            let mut p = lake();
            let total = p.stored();
            let center = W * 20 + 16;
            p.tuning.start(kind, center, 9, 140, 18).unwrap();
            for _ in 0..7 {
                p.tick();
            }
            assert!(
                p.cell.iter().any(|c| c.q.iter().any(|v| v.abs() > 0.04)),
                "{kind}"
            );
            assert_eq!(Tuning::read(p.tuning.words()), Some(p.tuning));
            for _ in 0..13 {
                p.tick();
            }
            assert_eq!(p.tuning.pulse, Pulse::default());
            assert_eq!(p.stored(), total);
            assert_eq!(p.error(), 0);
        }
    }
    #[test]
    fn natural_hazards_are_opt_in_and_controls_reject_out_of_range_values() {
        let mut t = Tuning::default();
        assert_eq!(t.frequency, 0);
        for (name, lo, hi) in NAMES {
            assert!(t.set(name, i32::from(lo) - 1).is_err());
            assert!(t.set(name, i32::from(hi) + 1).is_err());
        }
        assert_eq!(t, Tuning::default());
        assert!(t.start("vortex", 1, 1, 500, 1).is_err());
        let mut w = t.words();
        w[WORDS - 1] = -1;
        assert!(Tuning::read(w).is_none());
    }
}
