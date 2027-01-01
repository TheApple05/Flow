//! Operator-requested server timings. Nothing is saved with a world, and there
//! is no sampling, history allocation or traffic without a current request.
use mod_api::*;

const MARK: &[u8; 4] = b"FTM1";
const PERIOD: u16 = 5;
const LENGTH: u16 = 600;
const LIMIT: usize = 8;

#[derive(Default)]
pub(crate) struct Meter {
    viewers: Vec<(PlayerRef, u16)>,
    window: Window,
}
#[derive(Default)]
struct Window {
    steps: u16,
    work_us: u64,
}
impl Window {
    fn add(&mut self, micros: u64) -> Option<u64> {
        self.steps += 1;
        self.work_us = self.work_us.saturating_add(micros);
        if self.steps < PERIOD {
            return None;
        }
        let mean = self.work_us / u64::from(self.steps);
        *self = Self::default();
        Some(mean)
    }
}
pub(crate) struct Start {
    #[cfg(not(target_arch = "wasm32"))]
    at: std::time::Instant,
}
impl Start {
    fn elapsed(&self) -> u64 {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.at.elapsed().as_micros().min(u128::from(u32::MAX - 1)) as u64
        }
        #[cfg(target_arch = "wasm32")]
        {
            0
        }
    }
}
impl Meter {
    pub(crate) fn command(
        &mut self,
        h: &mut dyn ServerHost,
        cmd: &CommandInvocation,
    ) -> Result<String, &'static str> {
        let Some(CommandArgumentValue::Boolean(on)) = cmd.argument("enabled") else {
            return Err("Choose true or false for the server graph");
        };
        let player = h
            .players()
            .acting_player()
            .ok_or("Open the graph as a player")?;
        if cmd.entity != Some(player.entity())
            || player.permission_level(h).unwrap_or_default() < 2
            || player.entity().level(h) != h.level("minecraft:overworld")
        {
            return Err("Server graphs need an operator in the Overworld");
        }
        self.viewers.retain(|(p, _)| p.uuid() != player.uuid());
        if self.viewers.is_empty() {
            self.window = Window::default();
        }
        if !on {
            let _ = h.send_payload_to_players(
                &[player],
                &crate::shore::channel(),
                PayloadBytes(MARK.to_vec()),
            );
            return Ok("Flow server sample stopped".into());
        }
        if self.viewers.len() >= LIMIT {
            return Err("All Flow timing slots are in use");
        }
        self.viewers.push((player, LENGTH));
        Ok(format!("Recording Flow server timing for {LENGTH} ticks"))
    }
    pub(crate) fn begin(&self) -> Option<Start> {
        (!self.viewers.is_empty()).then(|| Start {
            #[cfg(not(target_arch = "wasm32"))]
            at: std::time::Instant::now(),
        })
    }
    pub(crate) fn finish(&mut self, h: &mut dyn ServerHost, level: LevelRef, start: Start) {
        let Some(work) = self.window.add(start.elapsed()) else {
            return;
        };
        // Horizon supplies its own rolling tick average. Flow time covers
        // the showcase, water update and wakes in this level callback only.
        let (rate, mean) = h.tick_stats();
        let ms = (!cfg!(target_arch = "wasm32")).then_some(work as f32 / 1000.);
        self.viewers.retain_mut(|(p, left)| {
            if h.player(p.uuid()) != Some(*p)
                || p.permission_level(h).unwrap_or_default() < 2
                || p.entity().level(h) != Some(level)
            {
                return false;
            }
            *left = left.saturating_sub(PERIOD);
            let msg = Sample {
                rate,
                tick: mean as f32,
                work: ms,
                left: *left,
            };
            let Some(packet) = msg.encode() else {
                return false;
            };
            let sent =
                h.send_payload_to_players(&[*p], &crate::shore::channel(), PayloadBytes(packet));
            *left > 0 && sent.first().is_some_and(Result::is_ok)
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    rate: f32,
    tick: f32,
    work: Option<f32>,
    left: u16,
}
impl Sample {
    fn valid(self) -> bool {
        let timing = |v: f32| (0. ..=4_300_000.).contains(&v);
        (0.01..=10_000.).contains(&self.rate)
            && timing(self.tick)
            && self.work.is_none_or(timing)
            && self.left < LENGTH
            && self.left % PERIOD == 0
    }
    fn encode(self) -> Option<Vec<u8>> {
        if !self.valid() {
            return None;
        }
        let mut out = Vec::with_capacity(18);
        out.extend(MARK);
        out.extend(self.left.to_le_bytes());
        for value in [self.rate, self.tick, self.work.unwrap_or(-1.)] {
            out.extend(value.to_le_bytes());
        }
        Some(out)
    }
    fn decode(b: &[u8]) -> Option<Self> {
        let b: &[u8; 18] = b.try_into().ok()?;
        if !b.starts_with(MARK) {
            return None;
        }
        let float = |s: usize| f32::from_le_bytes(b[s..s + 4].try_into().unwrap());
        let work = float(14);
        let value = Self {
            left: u16::from_le_bytes([b[4], b[5]]),
            rate: float(6),
            tick: float(10),
            work: (work != -1.).then_some(work),
        };
        value.valid().then_some(value)
    }
}
pub(crate) fn accept(b: &[u8]) -> Option<bool> {
    if !b.starts_with(MARK) {
        return None;
    }
    if b == MARK {
        crate::menu::record_server(None);
        return Some(true);
    }
    let Some(s) = Sample::decode(b) else {
        return Some(false);
    };
    crate::menu::record_server(Some((s.rate, s.tick, s.work, s.left)));
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_is_bounded_and_has_a_distinct_no_clock_state() {
        assert!(Meter::default().begin().is_none());
        let mut w = Window::default();
        for us in [0, 1000, 0, 1000] {
            assert_eq!(w.add(us), None);
        }
        assert_eq!(w.add(3000), Some(1000));
        assert_eq!(w.add(1000), None);
        for work in [Some(0.), Some(1.024), None] {
            let s = Sample {
                rate: 20.,
                tick: 33.,
                work,
                left: 595,
            };
            let bytes = s.encode().unwrap();
            assert_eq!(Sample::decode(&bytes), Some(s));
            for n in 0..bytes.len() {
                assert!(Sample::decode(&bytes[..n]).is_none());
            }
            for (i, value) in [(6, 0.), (10, f32::NAN), (14, -2.), (14, f32::INFINITY)] {
                let mut bad = bytes.clone();
                bad[i..i + 4].copy_from_slice(&value.to_le_bytes());
                assert_eq!(Sample::decode(&bad), None);
            }
            assert!(Sample { left: 600, ..s }.encode().is_none());
            assert!(Sample { left: 13, ..s }.encode().is_none());
            assert!(
                Sample {
                    rate: f32::NAN,
                    ..s
                }
                .encode()
                .is_none()
            );
        }
    }
}
