//! Continuous, positional water sounds. Each emitter has its own noise and
//! bubble resonator. No audio samples, files or microphone access are used.
use crate::menu::Moment as Instant;
use mod_api::*;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

pub const NAMES: [&str; 6] = ["fall", "surf", "creek", "spray", "bubbles", "rainfall"];
const RANGE: [f32; 6] = [132., 72., 25., 31., 13., 23.];
const RATE: usize = 16000;
const C: usize = NAMES.len();

#[derive(Default, Clone, Copy)]
pub struct Emitter {
    pub at: [f64; 3],
    pub power: f32,
}
pub struct Listener {
    pub eye: [f64; 3],
    pub below: bool,
    pub level: LevelRef,
    pub volumes: [u8; C],
    pub cheap: bool,
    pub spring: Emitter,
    pub rain: Emitter,
}

struct Generator {
    rng: u32,
    bass: f32,
    body: f32,
    spray: f32,
    slow: f32,
    ripple: f32,
    envelope: f32,
    bubbles: [f32; 2],
    pole: f32,
    echo: [f32; 1129],
    cursor: usize,
    underwater: f32,
    fade: f32,
}
impl Generator {
    fn new(seed: u32) -> Self {
        Self {
            rng: seed | 1,
            bass: 0.,
            body: 0.,
            spray: 0.,
            slow: 0.,
            ripple: 0.,
            envelope: 0.,
            bubbles: [0.; 2],
            pole: 0.,
            echo: [0.; 1129],
            cursor: 0,
            underwater: 0.,
            fade: 0.,
        }
    }
    fn white(&mut self) -> f32 {
        let mut n = self.rng;
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.rng = n;
        n as i32 as f32 * (1. / 2147483648.)
    }
    fn render(&mut self, ch: usize, gain: f32, muffled: f32, reflection: f32, out: &mut [i16]) {
        // Low-frequency rolling noise, driven turbulence, aeration, and decaying
        // pressure pulses. A new pulse replaces the previous resonance gradually.
        let (low, mid, high, rate, drop_gain) = [
            (2.5, 1.23, 0.23, 1.4, 0.06),
            (2.31, 0.89, 0.39, 5.2, 0.08),
            (0.38, 0.68, 0.16, 24., 0.46),
            (0.16, 0.35, 0.71, 38., 0.17),
            (0.55, 0.27, 0.05, 15., 0.77),
            (0.19, 0.38, 0.3, 62., 0.38),
        ][ch];
        let cutoff = 0.99 - muffled * 0.94;
        for x in out {
            let w = self.white();
            self.slow += 0.0007 * (w - self.slow);
            self.bass += 0.039 * (w - self.bass);
            self.body += 0.21 * (w - self.body);
            self.spray += 0.67 * (w - self.spray);
            self.ripple += 0.00014 * (w - self.ripple);
            self.envelope += 0.002
                * ((0.85 + 12. * self.ripple + 2.8 * self.slow).clamp(0.3, 1.54) - self.envelope);
            let event = w > 1. - 2. * rate / RATE as f32;
            if event {
                let freq = if ch == 4 {
                    270.
                } else if ch == 5 {
                    1380.
                } else {
                    600.
                };
                let angle =
                    (freq * (1.45 + 0.94 * self.white())) * std::f32::consts::TAU / RATE as f32;
                self.pole = 1.984 * angle.cos();
                self.bubbles = [self.white() * angle.sin(), 0.];
            }
            let bubble = self.bubbles[0] * self.pole - self.bubbles[1] * 0.984064;
            self.bubbles = [bubble, self.bubbles[0]];
            let sample = self.envelope
                * (low * (self.bass - self.slow)
                    + mid * (self.body - self.bass)
                    + high * (w - self.spray))
                + drop_gain * bubble;
            let wet = self.echo[self.cursor];
            self.echo[self.cursor] = sample + 0.32 * wet;
            self.cursor = (self.cursor + 1) % self.echo.len();
            let combined = sample + reflection * wet;
            self.underwater += cutoff * (combined - self.underwater);
            self.fade += 0.0014 * (gain - self.fade);
            let v = self.underwater * self.fade * 0.43;
            *x = (v / (1. + v.abs()) * 32760.) as i16;
        }
    }
}
struct Voice {
    source: Option<AudioStreamRef>,
    synth: Generator,
    occlusion: f32,
    denied: Option<Instant>,
}
struct Mixer {
    voices: [Voice; C],
    shore: Option<(Instant, [Emitter; 4])>,
    clock: u32,
    active: usize,
}
impl Default for Mixer {
    fn default() -> Self {
        Self {
            voices: std::array::from_fn(|k| Voice {
                source: None,
                synth: Generator::new(0xa6e54213 ^ (k as u32 * 23019)),
                occlusion: 0.,
                denied: None,
            }),
            shore: None,
            clock: 0,
            active: 0,
        }
    }
}
static MIXER: LazyLock<Mutex<Mixer>> = LazyLock::new(Default::default);

pub fn shore(emitters: [Emitter; 4]) {
    if let Ok(mut m) = MIXER.try_lock() {
        m.shore = Some((Instant::now(), emitters));
    }
}
pub fn unload() {
    if let Ok(mut m) = MIXER.lock() {
        *m = Mixer::default();
    }
}
pub fn active() -> usize {
    MIXER.try_lock().ok().map_or(0, |m| m.active)
}
fn distance(a: [f64; 3], b: [f64; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() as f32
}
fn obstruction(h: &dyn ClientHost, l: &Listener, at: [f64; 3], length: f32) -> f32 {
    let n = (length as usize).clamp(2, 18);
    let mut occlusion = 0f32;
    for i in 1..n {
        let t = i as f64 / n as f64;
        let p = std::array::from_fn(|k| (l.eye[k] + t * (at[k] - l.eye[k])).floor() as i32);
        if let Some(state) = l.level.block_state(h, p) {
            match state.block().id(h).as_str() {
                "minecraft:air" | "minecraft:water" | "minecraft:cave_air"
                | "minecraft:void_air" | "" => (),
                key if key.ends_with("_leaves") => occlusion += 0.04,
                _ => occlusion += 0.27,
            }
        }
        if occlusion >= 0.95 {
            break;
        }
    }
    occlusion.min(0.95)
}

pub fn tick(h: &dyn ClientHost) {
    if h.is_paused() {
        return;
    }
    let view = crate::surface::listener();
    let Ok(mut m) = MIXER.try_lock() else { return };
    m.active = 0;
    let Some(l) = view else {
        for v in &mut m.voices {
            v.source = None;
        }
        return;
    };
    let [fall, surf, spray, bubbles] = m
        .shore
        .filter(|(at, _)| at.elapsed() < Duration::from_secs(2))
        .map(|(_, v)| v)
        .unwrap_or_default();
    let mut buffer = [0i16; RATE * 16 / 100];
    m.clock = m.clock.wrapping_add(1);
    let now = m.clock;
    for (ch, signal) in [fall, surf, l.spring, spray, bubbles, l.rain]
        .into_iter()
        .enumerate()
    {
        let v = &mut m.voices[ch];
        let range = RANGE[ch];
        let d = distance(signal.at, l.eye);
        let level = f32::from(l.volumes[ch]) * 0.01 * signal.power.clamp(0., 1.);
        if d > range
            || !d.is_finite()
            || level < 0.002
            || (l.cheap && (ch == 3 || ch == 4) && !l.below)
        {
            v.source = None;
            v.synth.fade = 0.;
            continue;
        }
        if v.denied
            .is_some_and(|at| at.elapsed() < Duration::from_secs(10))
        {
            continue;
        }
        let placement = StreamPlacement::At {
            position: signal.at,
            range,
        };
        if v.source
            .as_ref()
            .is_some_and(|src| src.state() == AudioStreamState::Stopped)
        {
            v.source = None;
        }
        if v.source.is_none() {
            let spec = StreamSpec::new(RATE as u32, 1, SoundSource::Ambient)
                .with_placement(placement.clone())
                .with_prebuffer_ms(55);
            match h.open_audio_stream(&spec) {
                Ok(source) => {
                    v.source = Some(source);
                    v.denied = None;
                }
                Err(_) => {
                    v.denied = Some(Instant::now());
                    continue;
                }
            }
        }
        if (now + ch as u32) % 8 == 0 {
            v.occlusion = obstruction(h, &l, signal.at, d);
        }
        let Some(src) = &v.source else { continue };
        let _ = src.set_placement(placement);
        let gain = level * (1. - 0.58 * v.occlusion);
        let sub = if l.below && ch != 4 {
            0.995
        } else {
            v.occlusion.max((d / range).min(0.96))
        };
        let n = (150u32.saturating_sub(src.buffered_ms()) as usize * RATE / 1000).min(buffer.len());
        if n > 0 {
            v.synth
                .render(ch, gain, sub, 0.04 + 0.23 * v.occlusion, &mut buffer[..n]);
            let _ = src.push(&buffer[..n]);
        }
        m.active += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn voices_are_bounded_and_submersion_reduces_high_frequencies() {
        for ch in 0..C {
            let mut dry = vec![0i16; RATE];
            let mut wet = vec![0i16; RATE];
            Generator::new(593).render(ch, 1., 0., 0.21, &mut dry);
            Generator::new(593).render(ch, 1., 1., 0.21, &mut wet);
            let slope = |a: &[i16]| {
                a.windows(2)
                    .map(|p| i32::from(p[0]).abs_diff(i32::from(p[1])) as u64)
                    .sum::<u64>()
            };
            assert!(slope(&dry) > 100000);
            assert!(slope(&wet) * 2 < slope(&dry));
            assert!(dry.iter().all(|v| v.unsigned_abs() < 32000));
            assert_ne!(dry[..RATE / 2], dry[RATE / 2..]);
        }
    }
}
