//! The 12 saved forcing controls are shared between the solver and field guide.
//! A client can draft one value at a time. Only an explicit Apply generates
//! an operator command, including the source shore and previously read value.
pub const NAMES: [(&str, i16, i16); 12] = [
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

const LABELS: [(&str, &str, i16); NAMES.len()] = [
    ("Feed", " units/step", 100),
    ("Gravity", "%", 10),
    ("Viscosity", "%", 25),
    ("Surface tension", "%", 10),
    ("Wind X", " × 0.1", 10),
    ("Wind Z", " × 0.1", 10),
    ("Tide", " cm", 10),
    ("Wave limit", " cm", 25),
    ("Weather", "%", 10),
    ("Impact", "%", 10),
    ("Events", "/day", 4),
    ("Event strength", "%", 10),
];

pub const TAG: &[u8; 4] = b"FPN1";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Read,
    Saved,
    Changed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub origin: [i32; 3],
    pub values: [i16; NAMES.len()],
}
impl Snapshot {
    pub fn encode(self, ticket: i32, reply: Reply) -> Vec<u8> {
        let mut p = TAG.to_vec();
        p.extend(ticket.to_le_bytes());
        p.push(reply as u8);
        for v in self.origin {
            p.extend(v.to_le_bytes());
        }
        for v in self.values {
            p.extend(v.to_le_bytes());
        }
        p
    }
    pub fn decode(bytes: &[u8]) -> Option<(i32, Reply, Self)> {
        let p = bytes.strip_prefix(TAG)?;
        if p.len() != 17 + NAMES.len() * 2 {
            return None;
        }
        let ticket = i32::from_le_bytes(p[..4].try_into().ok()?);
        if ticket <= 0 {
            return None;
        }
        let reply = match p[4] {
            0 => Reply::Read,
            1 => Reply::Saved,
            2 => Reply::Changed,
            _ => return None,
        };
        let mut origin = [0; 3];
        for (v, bytes) in origin.iter_mut().zip(p[5..17].chunks_exact(4)) {
            *v = i32::from_le_bytes(bytes.try_into().ok()?);
        }
        let mut values = [0; NAMES.len()];
        for ((v, bytes), (_, lo, hi)) in values.iter_mut().zip(p[17..].chunks_exact(2)).zip(NAMES) {
            *v = i16::from_le_bytes(bytes.try_into().ok()?);
            if !(lo..=hi).contains(v) {
                return None;
            }
        }
        Some((ticket, reply, Self { origin, values }))
    }
}

#[derive(Default)]
pub struct Editor {
    selected: usize,
    live: Option<Snapshot>,
    draft: i16,
}
impl Editor {
    pub fn load(&mut self, snapshot: Snapshot) {
        self.live = Some(snapshot);
        self.draft = snapshot.values[self.selected];
    }
    pub fn ready(&self) -> bool {
        self.live.is_some()
    }
    pub fn dirty(&self) -> bool {
        self.live
            .is_some_and(|s| s.values[self.selected] != self.draft)
    }
    pub fn jump(&self) -> i16 {
        LABELS[self.selected].2
    }
    pub fn edit(&mut self, id: &str) {
        let Some(s) = self.live else { return };
        let (_, lo, hi) = NAMES[self.selected];
        let delta = match id {
            "previous" | "next" if !self.dirty() => {
                let step = if id == "previous" { NAMES.len() - 1 } else { 1 };
                self.selected = (self.selected + step) % NAMES.len();
                self.draft = s.values[self.selected];
                return;
            }
            "less" => -1,
            "more" => 1,
            "lower" => -self.jump(),
            "raise" => self.jump(),
            _ => return,
        };
        self.draft = (self.draft + delta).clamp(lo, hi);
    }
    pub fn command(&self, ticket: i32) -> Option<String> {
        let s = self.live?;
        if !self.dirty() {
            return None;
        }
        let [x, y, z] = s.origin;
        Some(format!(
            "/flow adjust {ticket} {x} {y} {z} {} {} {}",
            NAMES[self.selected].0, s.values[self.selected], self.draft
        ))
    }
    pub fn display(&self) -> Option<(String, f32, f32)> {
        let v = self.live?.values[self.selected];
        let (_, lo, hi) = NAMES[self.selected];
        let (label, unit, _) = LABELS[self.selected];
        let label = if self.dirty() {
            format!("{label}   {v} → {}{unit}", self.draft)
        } else {
            format!(
                "{} / {}   {label}   {v}{unit}",
                self.selected + 1,
                NAMES.len()
            )
        };
        let pos = |n: i16| f32::from(n - lo) / f32::from(hi - lo);
        Some((label, pos(v), pos(self.draft)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Snapshot {
        Snapshot {
            origin: [-64, 63, -18],
            values: [885, 100, 100, 100, -50, 20, 16, 315, 100, 100, 0, 100],
        }
    }
    #[test]
    fn bad_panel_data_cannot_supply_a_control() {
        for reply in [Reply::Read, Reply::Saved, Reply::Changed] {
            let s = fixture();
            let mut packet = s.encode(338, reply);
            assert_eq!(Snapshot::decode(&packet), Some((338, reply, s)));
            for k in 0..packet.len() {
                assert!(Snapshot::decode(&packet[..k]).is_none());
            }
            packet.push(0);
            assert!(Snapshot::decode(&packet).is_none());
            packet.pop();
            packet[8] = 3;
            assert!(Snapshot::decode(&packet).is_none());
        }
        for (n, (_, lo, hi)) in NAMES.into_iter().enumerate() {
            for bad in [lo - 1, hi + 1] {
                let mut s = fixture();
                s.values[n] = bad;
                assert!(Snapshot::decode(&s.encode(1, Reply::Read)).is_none());
            }
        }
    }
    #[test]
    fn draft_is_local_bounded_and_tied_to_the_previous_value() {
        let mut e = Editor::default();
        assert!(e.command(1).is_none());
        e.load(fixture());
        e.edit("next");
        e.edit("lower");
        e.edit("next");
        assert_eq!(
            e.command(3).unwrap(),
            "/flow adjust 3 -64 63 -18 gravity 100 90"
        );
        for _ in 0..10 {
            e.edit("lower");
        }
        assert_eq!(
            e.command(4).unwrap(),
            "/flow adjust 4 -64 63 -18 gravity 100 40"
        );
        e.load(fixture());
        assert!(e.command(5).is_none());
        e.edit("previous");
        e.edit("previous");
        e.edit("more");
        assert!(e.command(6).unwrap().ends_with("intensity 100 101"));
        e.edit("less");
        for _ in 0..NAMES.len() {
            e.edit("next");
            let (_, a, b) = e.display().unwrap();
            assert_eq!(a, b);
            assert!((0.0..=1.0).contains(&a));
            assert!(!e.dirty());
        }
    }
}
