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

// Reuse the loaded block palette. This is a deliberately short acoustic
// survey, never a ticket to load a new column or a second copy of the map.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Contact {
    #[default]
    Open,
    Rock,
    Sand,
    Gravel,
    Leaves,
    Wood,
    Metal,
}

impl Contact {
    fn of(id: &str) -> Self {
        let name = id.strip_prefix("minecraft:").unwrap_or(id);
        match name {
            "" | "air" | "cave_air" | "void_air" | "water" | "bubble_column" | "seagrass"
            | "tall_seagrass" | "kelp_plant" | "kelp" | "vine" => Self::Open,
            "gravel" | "suspicious_gravel" => Self::Gravel,
            "sand" | "red_sand" | "suspicious_sand" | "mud" | "clay" | "soul_sand"
            | "grass_block" | "dirt" | "moss_block" | "snow_block" | "snow" => Self::Sand,
            n if n.ends_with("_leaves") || n.ends_with("_wool") => Self::Leaves,
            n if n.ends_with("_planks")
                || n.ends_with("_log")
                || n.ends_with("_wood")
                || n.ends_with("_stem")
                || n == "bamboo_mosaic" =>
            {
                Self::Wood
            }
            n if n.contains("copper") || n.contains("glass") || n == "iron_block" => Self::Metal,
            _ => Self::Rock,
        }
    }

    fn reflectance(self) -> f32 {
        match self {
            Self::Open => 0.,
            Self::Leaves => 0.06,
            Self::Sand => 0.16,
            Self::Gravel => 0.32,
            Self::Wood => 0.56,
            Self::Rock => 0.82,
            Self::Metal => 0.92,
        }
    }

    // Low, mid, spray, rate of isolated impacts and the median bubble
    // radius in millimetres. Artistic voicing, not measured coefficients.
    fn timbre(self) -> [f32; 5] {
        match self {
            Self::Open => [1., 1., 1., 1., 1.],
            Self::Rock => [1.13, 1.06, 1.20, 0.85, 0.87],
            Self::Sand => [0.94, 0.71, 0.41, 0.53, 1.25],
            Self::Gravel => [0.79, 1.24, 1.38, 2.10, 0.71],
            Self::Leaves => [0.45, 0.74, 1.56, 1.45, 0.67],
            Self::Wood => [1.48, 1.34, 0.76, 0.75, 1.51],
            Self::Metal => [0.81, 1.1, 1.37, 1.2, 0.64],
        }
    }
}

fn contact(h: &dyn ClientHost, l: &Listener, p: [i32; 3]) -> Option<Contact> {
    let state = l.level.block_state(h, p)?;
    Some(Contact::of(state.block().id(h).as_str()))
}

fn bed(h: &dyn ClientHost, l: &Listener, at: [f64; 3]) -> (Contact, f32) {
    let [x, y, z] = at.map(|n| n.floor() as i32);
    for depth in 0..=8 {
        let Some(material) = contact(h, l, [x, y - depth, z]) else {
            break;
        };
        if material != Contact::Open {
            return (
                material,
                (at[1] - (f64::from(y - depth) + 1.)).clamp(0., 8.) as f32,
            );
        }
    }
    (Contact::Open, 0.)
}

#[derive(Clone, Copy)]
struct Wall {
    axis: usize,
    sign: f64,
    plane: f64,
    at: [f64; 3],
    reflectance: f32,
}

#[derive(Default, Clone, Copy, Debug)]
struct EarlyReflection {
    delay: f32,
    gain: f32,
    tail: f32,
}

#[derive(Default)]
struct Surroundings {
    walls: [Option<Wall>; 5],
    cursor: usize,
    last: Option<[f64; 3]>,
}

impl Surroundings {
    fn probe(&mut self, eye: [f64; 3], mut read: impl FnMut([i32; 3]) -> Option<Contact>) {
        if self.last.is_some_and(|p| distance(p, eye) > 5.) {
            self.walls.fill(None);
        }
        self.last = Some(eye);
        let i = self.cursor;
        self.cursor = (i + 1) % 5;
        self.walls[i] = None;
        let (axis, sign) = [(0, -1), (0, 1), (2, -1), (2, 1), (1, 1)][i];
        let mut block = eye.map(|x| x.floor() as i32);
        for _ in 0..12 {
            block[axis] += sign;
            let Some(material) = read(block) else { break };
            if material == Contact::Open || material == Contact::Leaves {
                continue;
            }
            let plane = f64::from(block[axis] + i32::from(sign < 0));
            let mut at = eye;
            at[axis] = plane;
            self.walls[i] = Some(Wall {
                axis,
                sign: f64::from(sign),
                plane,
                at,
                reflectance: material.reflectance(),
            });
            break;
        }
    }

    fn reflection(&self, eye: [f64; 3], source: [f64; 3], direct: f32) -> EarlyReflection {
        // First-order image source. A wall between source and listener
        // blocks the direct signal but cannot also be its reflecting face.
        let mut best = EarlyReflection::default();
        let mut energy = 0.;
        for w in self.walls.iter().flatten() {
            let a = (w.plane - eye[w.axis]) * w.sign;
            let b = (w.plane - source[w.axis]) * w.sign;
            if a < 0.1 || b <= 0. || a > 12. {
                continue;
            }
            let mut strike = std::array::from_fn(|k| eye[k] + (source[k] - eye[k]) * a / (a + b));
            strike[w.axis] = w.plane;
            let lateral = distance(strike, w.at);
            if lateral > 6. {
                continue;
            }
            let path = (direct * direct + (4. * a * b) as f32).sqrt();
            let delay = (path - direct) * RATE as f32 / 343.;
            if !(2.0..1128.0).contains(&delay) {
                continue;
            }
            let gain = w.reflectance * 0.36 * (1. - lateral / 6.) / (1. + 0.052 * path);
            energy += gain;
            if gain > best.gain {
                best.gain = gain;
                best.delay = delay;
            }
        }
        best.tail = (0.08 + energy * 0.62).min(0.60);
        best
    }
}

// Approximate free-bubble resonance at one atmosphere. Pressure rises
// with submergence. Stay below Nyquist on our 16 kHz ambient stream.
fn resonance(radius_mm: f32, depth: f32) -> f32 {
    (3260. * (1. + depth.clamp(0., 32.) / 10.33).sqrt() / radius_mm.max(0.01)).clamp(110., 6700.)
}

#[derive(Default, Clone, Copy)]
struct VoiceColor {
    contact: Contact,
    depth: f32,
    reflection: EarlyReflection,
    motion: f32,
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
    previous: EarlyReflection,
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
            previous: EarlyReflection::default(),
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
    fn render(&mut self, ch: usize, gain: f32, muffled: f32, color: VoiceColor, out: &mut [i16]) {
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
        let [lo, md, hi, pulse, size] = color.contact.timbre();
        let flow = color.motion.clamp(0., 1.);
        let low = low * lo * (0.81 + 0.31 * flow);
        let mid = mid * md;
        let high = high * hi * (0.73 + 0.43 * flow);
        let rate = rate * pulse * (0.64 + 0.72 * flow);
        let radius = [5.4, 4.0, 3.2, 2.6, 8.4, 1.9][ch] * size;
        let cutoff = 0.99 - muffled * 0.94;
        // Crossfade delays when the listener turns a corner. Reading a
        // moving tap every sample would detune the whole stream.
        let reflection = color.reflection;
        let old = self.previous;
        let dt = 1. / out.len().max(1) as f32;
        let mut t = 0.;
        for x in out {
            t += dt;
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
                let freq = resonance(radius * (1.18 + 0.76 * self.white()), color.depth);
                let angle = freq * std::f32::consts::TAU / RATE as f32;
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
            let combined = if old.gain > 0. || reflection.gain > 0. {
                let len = self.echo.len();
                let tap = |r: EarlyReflection| {
                    self.echo[(self.cursor + len - r.delay.round() as usize) % len]
                };
                let first = tap(old);
                let next = tap(reflection);
                let tail = (1. - t) * old.tail * first + t * reflection.tail * next;
                self.echo[self.cursor] = sample + tail;
                self.cursor = (self.cursor + 1) % len;
                sample + (1. - t) * old.gain * first + t * reflection.gain * next
            } else {
                self.echo[self.cursor] = sample;
                self.cursor = (self.cursor + 1) % self.echo.len();
                sample
            };
            self.underwater += cutoff * (combined - self.underwater);
            self.fade += 0.0014 * (gain - self.fade);
            let v = self.underwater * self.fade * 0.43;
            *x = (v / (1. + v.abs()) * 32760.) as i16;
        }
        self.previous = reflection;
    }
}
struct Voice {
    source: Option<AudioStreamRef>,
    synth: Generator,
    occlusion: f32,
    color: VoiceColor,
    denied: Option<Instant>,
}
struct Mixer {
    voices: [Voice; C],
    room: Surroundings,
    rain_at: Option<([f64; 3], Contact)>,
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
                color: VoiceColor::default(),
                denied: None,
            }),
            shore: None,
            room: Surroundings::default(),
            rain_at: None,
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
        match contact(h, l, p) {
            None | Some(Contact::Open) => (),
            Some(Contact::Leaves) => occlusion += 0.04,
            Some(_) => occlusion += 0.27,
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
    let mut rain = l.rain;
    if rain.power > 0. && l.volumes[5] > 0 {
        if now % 6 == 1
            || m.rain_at.is_some_and(|(pos, _)| {
                (pos[0] - l.eye[0]).abs() > 4. || (pos[2] - l.eye[2]).abs() > 4.
            })
        {
            let [x, _, z] = l.eye.map(|n| n.floor() as i32);
            m.rain_at = h
                .client_surface_columns(&[(x, z)], Heightmap::MotionBlocking)
                .ok()
                .and_then(|cols| cols.into_iter().next().flatten())
                .filter(|hit| {
                    l.level.precipitation_at(h, [x, hit.height, z])
                        == Some(BiomePrecipitation::Rain)
                })
                .map(|hit| {
                    (
                        [x as f64 + 0.5, f64::from(hit.height), z as f64 + 0.5],
                        Contact::of(hit.block.block().id(h).as_str()),
                    )
                });
        }
        if let Some((at, _)) = m.rain_at {
            rain.at = at;
        } else {
            rain.power = 0.;
        }
    } else {
        m.rain_at = None;
    }
    let sources = [fall, surf, l.spring, spray, bubbles, rain];
    let live = sources
        .iter()
        .zip(l.volumes)
        .any(|(s, v)| s.power > 0.002 && v != 0);
    if live && !l.cheap && now % 3 == 1 {
        m.room.probe(l.eye, |p| contact(h, &l, p));
    }
    for (ch, signal) in sources.into_iter().enumerate() {
        let range = RANGE[ch];
        let d = distance(signal.at, l.eye);
        let level = f32::from(l.volumes[ch]) * 0.01 * signal.power.clamp(0., 1.);
        let Mixer {
            voices,
            room,
            rain_at,
            ..
        } = &mut *m;
        let v = &mut voices[ch];
        if d > range
            || !d.is_finite()
            || level < 0.002
            || (l.cheap && (ch == 3 || ch == 4) && !l.below)
        {
            v.source = None;
            v.synth.fade = 0.;
            if v.synth.previous.gain > 0. {
                v.synth.echo.fill(0.);
                v.synth.previous = EarlyReflection::default();
            }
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
        let starting = v.source.is_none();
        if starting {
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
        if starting || (now + ch as u32) % 8 == 0 {
            v.occlusion = obstruction(h, &l, signal.at, d);
            (v.color.contact, v.color.depth) = if ch == 5 {
                (rain_at.map_or(Contact::Open, |v| v.1), 0.)
            } else if ch <= 2 {
                bed(h, &l, signal.at)
            } else {
                (Contact::Open, if ch == 4 { 1. } else { 0. })
            };
        }
        v.color.motion = signal.power;
        v.color.reflection = if l.cheap || l.below {
            EarlyReflection::default()
        } else {
            room.reflection(l.eye, signal.at, d)
        };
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
            v.synth.render(ch, gain, sub, v.color, &mut buffer[..n]);
            let _ = src.push(&buffer[..n]);
        }
        m.active += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stone_cliff_echo_arrives_later_with_distance_and_stops_behind_the_wall() {
        let eye = [0., 2., 0.];
        let room = |x: i32, material: Contact| {
            let mut r = Surroundings::default();
            for _ in 0..5 {
                r.probe(eye, |p| {
                    Some(if p[0] == x { material } else { Contact::Open })
                });
            }
            r
        };
        let mut short = room(3, Contact::Rock);
        let far = room(9, Contact::Rock);
        let a = short.reflection(eye, eye, 0.);
        let b = far.reflection(eye, eye, 0.);
        assert!((a.delay * 343. / RATE as f32 - 6.).abs() < 0.0001);
        assert!((b.delay - 3. * a.delay).abs() < 0.0005 && b.gain < a.gain);
        assert_eq!(short.reflection(eye, [4., 2., 0.], 4.).gain, 0.);
        assert_eq!(room(3, Contact::Leaves).reflection(eye, eye, 0.).gain, 0.);
        assert!(room(3, Contact::Sand).reflection(eye, eye, 0.).gain < a.gain * 0.3);
        short.probe([40., 0., 0.], |_| None);
        assert!(short.walls.iter().all(Option::is_none));

        // The mixed samples stay identical until the extra travel time.
        let record = |reflection| {
            let mut x = vec![0i16; RATE / 4];
            Generator::new(37).render(
                0,
                1.,
                0.,
                VoiceColor {
                    motion: 1.,
                    reflection,
                    ..Default::default()
                },
                &mut x,
            );
            x
        };
        let dry = record(EarlyReflection::default());
        for r in [a, b] {
            let reflected = record(r);
            let first = dry
                .iter()
                .zip(&reflected)
                .position(|(l, r)| l != r)
                .unwrap();
            assert!(first.abs_diff(r.delay.round() as usize) < 18);
        }
    }
    #[test]
    fn shallow_sand_softens_surf_and_rain_changes_with_cover() {
        let highs = |ch, material| {
            let mut x = vec![0i16; RATE];
            Generator::new(99373).render(
                ch,
                1.,
                0.,
                VoiceColor {
                    motion: 0.68,
                    contact: material,
                    ..Default::default()
                },
                &mut x,
            );
            x.windows(2)
                .map(|s| (s[1] as f64 - s[0] as f64).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let sand = highs(1, Contact::of("minecraft:red_sand"));
        let rock = highs(1, Contact::of("minecraft:sandstone"));
        let gravel = highs(1, Contact::of("minecraft:gravel"));
        assert!(rock > sand * 1.5 && gravel > rock, "{sand} {rock} {gravel}");
        let canopy = highs(5, Contact::of("minecraft:cherry_leaves"));
        let deck = highs(5, Contact::of("minecraft:oak_planks"));
        assert!(canopy > deck * 1.18, "{canopy} {deck}");
        assert_eq!(resonance(1., 0.), 3260.);
        assert!(resonance(1., 4.) > resonance(1., 0.));
        assert!(resonance(2., 0.) < resonance(1., 0.));
    }

    #[test]
    fn voices_are_bounded_and_submersion_reduces_high_frequencies() {
        for ch in 0..C {
            let mut dry = vec![0i16; RATE];
            let mut wet = vec![0i16; RATE];
            let color = VoiceColor {
                motion: 1.,
                reflection: EarlyReflection {
                    delay: 780.,
                    gain: 0.21,
                    tail: 0.3,
                },
                ..Default::default()
            };
            Generator::new(593).render(ch, 1., 0., color, &mut dry);
            Generator::new(593).render(ch, 1., 1., color, &mut wet);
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
