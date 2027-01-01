//! A server samples how much of a player's body is submerged. Both travel
//! loops apply the same coefficients to their own velocity. Sending a full
//! velocity packet for each small resistance would undo intervening input.
use mod_api::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

const HEADER: &[u8; 4] = b"FWT1";
const PERIOD: u64 = 6;
const TTL: u8 = (2 * PERIOD) as u8;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Resistance {
    drag: u8,
    weight: u8,
}

impl Resistance {
    pub fn sample(depth: f32, height: f32, load: f32, dragging: bool) -> Self {
        let (drag, gravity) = crate::waders::resistance(depth, height, load);
        Self {
            drag: if dragging {
                (1000. * drag).round() as u8
            } else {
                0
            },
            weight: (1000. * gravity / 0.08).round() as u8,
        }
    }
    fn apply(self, horizontal: &mut f64, vertical: &mut f64, gravity: &mut f64) {
        let drag = f64::from(self.drag) * 0.001;
        *horizontal *= 1. - drag;
        *vertical *= 1. - drag * 0.6;
        *gravity += f64::from(self.weight) * 0.001;
    }
    fn packet(self, id: u32) -> PayloadBytes {
        let mut out = Vec::with_capacity(10);
        out.extend_from_slice(HEADER);
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&[self.drag, self.weight]);
        PayloadBytes(out)
    }
}

// Only active, locally sampled swimmers have an entry. No player identifiers
// in world storage, and no broadcasts to spectators or other clients.
pub(super) type Swimmers = BTreeMap<u32, Resistance>;

pub(super) fn publish(
    h: &mut dyn ServerHost,
    previous: &Swimmers,
    now: &Swimmers,
    step: u64,
) -> u64 {
    if previous.is_empty() && now.is_empty() {
        return 0;
    }
    let mut bytes = 0;
    for p in h.players().server_players() {
        let id = p.entity().id();
        let sample = now.get(&id);
        if previous.get(&id) == sample && (sample.is_none() || !step.is_multiple_of(PERIOD)) {
            continue;
        }
        let data = sample.copied().unwrap_or_default().packet(id);
        let size = data.0.len() as u64;
        if matches!(
            h.send_payload_to_players(&[p], &super::channel(), data)
                .first(),
            Some(Ok(_))
        ) {
            bytes += size;
        }
    }
    bytes
}

#[derive(Default)]
struct Local {
    id: u32,
    sample: Resistance,
    life: u8,
}

impl Local {
    fn update(&mut self, data: &[u8]) -> bool {
        let [a, b, c, d, drag @ 0..=65, weight @ 0..=94] = *data else {
            return false;
        };
        self.id = u32::from_le_bytes([a, b, c, d]);
        self.sample = Resistance { drag, weight };
        self.life = if self.sample == Resistance::default() {
            0
        } else {
            TTL
        };
        true
    }
    fn read(&self, id: u32) -> Option<Resistance> {
        (self.life != 0 && self.id == id).then_some(self.sample)
    }
    fn age(&mut self) {
        self.life = self.life.saturating_sub(1);
    }
}

static LOCAL: std::sync::LazyLock<Mutex<Local>> =
    std::sync::LazyLock::new(|| Mutex::new(Local::default()));

pub(super) fn accept(raw: &[u8]) -> Option<bool> {
    let body = raw.strip_prefix(HEADER)?;
    Some(LOCAL.lock().is_ok_and(|mut l| l.update(body)))
}
pub(super) fn clear() {
    if let Ok(mut l) = LOCAL.lock() {
        *l = Local::default();
    }
}
pub(super) fn tick() {
    if let Ok(mut l) = LOCAL.try_lock() {
        l.age();
    }
}
pub(super) fn display() -> String {
    LOCAL
        .try_lock()
        .ok()
        .and_then(|l| l.read(l.id))
        .map(|r| format!("drag={} ballast={}", r.drag, r.weight))
        .unwrap_or_else(|| "drag=0 ballast=0".into())
}

pub(crate) fn travel(
    sim: &Mutex<crate::world::Simulation>,
    side: LoopSide,
    e: &mut LivingFluidTravelEvent<'_>,
) {
    if e.kind != "minecraft:player"
        || !matches!(e.fluid, "minecraft:water" | "minecraft:flowing_water")
    {
        return;
    }
    let sample = match side {
        LoopSide::Client => LOCAL.try_lock().ok().and_then(|l| l.read(e.entity)),
        LoopSide::Server => sim.try_lock().ok().and_then(|s| {
            if s.fault || s.paused {
                return None;
            }
            s.shore
                .as_ref()
                .filter(|v| v.active() && v.waiting.is_none())?
                .swimmers
                .get(&e.entity)
                .copied()
        }),
        _ => None,
    };
    if let Some(sample) = sample {
        sample.apply(
            &mut e.horizontal_drag,
            &mut e.vertical_drag,
            &mut e.extra_gravity_factor,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resistance_is_relative_to_host_drag_and_gear_is_independent() {
        let values = |r: Resistance| {
            let (mut x, mut y, mut gravity) = (0.96, 0.8, 0.002);
            r.apply(&mut x, &mut y, &mut gravity);
            (x, y, gravity)
        };
        let bare = Resistance::sample(0.9, 1.8, 0., true);
        assert_eq!(
            bare,
            Resistance {
                drag: 18,
                weight: 0
            }
        );
        let (x, y, g) = values(bare);
        assert!((x - 0.96 * 0.982).abs() < 1e-7 && y < 0.8 && g == 0.002);
        assert_eq!(
            values(Resistance::sample(-0.1, 1.7, 1., true)),
            (0.96, 0.8, 0.002)
        );
        let (x, y, g) = values(Resistance::sample(4., 1.7, 1.5, false));
        assert_eq!((x, y), (0.96, 0.8));
        assert!((g - 0.096).abs() < 1e-7);
    }
    #[test]
    fn prediction_is_id_scoped_read_only_and_expires_on_loss_or_exit() {
        let mut l = Local::default();
        let r = Resistance::sample(1.8, 1.8, 1.5, true);
        let data = r.packet(257).0;
        assert_eq!(&data[..4], HEADER);
        assert!(l.update(&data[4..]));
        assert_eq!(l.read(258), None);
        assert!(!l.update(&data[5..]));
        assert!(!l.update(&[1, 1, 0, 0, 66, 0]));
        assert!(!l.update(&[1, 1, 0, 0, 0, 95]));
        for _ in 0..TTL {
            assert_eq!(l.read(257), Some(r));
            assert_eq!(l.read(257), Some(r));
            l.age();
        }
        assert_eq!(l.read(257), None);
        assert!(l.update(&data[4..]));
        assert!(l.update(&Resistance::default().packet(257).0[4..]));
        assert_eq!(l.read(257), None);
    }
}
