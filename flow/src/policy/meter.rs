//! Observe successful stock water changes inside explicitly protected builds.
//! Count free water only, in the same eighths used by regional water. This
//! audit has no influence on source conversion, level updates or physics.
use super::{Policy, Pos};
use mod_api::*;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Record {
    gained: u64,
    lost: u64,
    added: u64,
    taken: u64,
    formed: u64,
    refill: u64,
}

// Bound each counter so arithmetic, including the signed net, stays exact.
const MAX: u64 = (1u64 << 56) - 1;
pub(super) const SIZE: usize = 6 * 8;

#[derive(Clone, Copy)]
struct Water {
    units: u8,
    source: bool,
}

impl Record {
    fn change(&mut self, old: Water, new: Water, fluid: bool) -> bool {
        let formation = fluid && !old.source && new.source;
        if old.units == new.units && !formation {
            return false;
        }
        let gain = u64::from(new.units.saturating_sub(old.units));
        let loss = u64::from(old.units.saturating_sub(new.units));
        if fluid {
            self.gained = (self.gained + gain).min(MAX);
            self.lost = (self.lost + loss).min(MAX);
            if formation {
                self.formed = (self.formed + 1).min(MAX);
                self.refill = (self.refill + gain).min(MAX);
            }
        } else {
            self.added = (self.added + gain).min(MAX);
            self.taken = (self.taken + loss).min(MAX);
        }
        true
    }

    pub(super) fn report(&self) -> String {
        let delta = (self.gained + self.added) as i64 - (self.lost + self.taken) as i64;
        format!(
            "flow_in={} flow_out={} other_in={} other_out={} formed={} refill={} net={} (eighths)",
            self.gained, self.lost, self.added, self.taken, self.formed, self.refill, delta
        )
    }

    // All active sites are disjoint and their counters cannot together
    // exceed the lifetime values. Fail closed if the record is inconsistent.
    pub(super) fn subtract(&mut self, other: Self) -> Option<()> {
        self.gained = self.gained.checked_sub(other.gained)?;
        self.lost = self.lost.checked_sub(other.lost)?;
        self.added = self.added.checked_sub(other.added)?;
        self.taken = self.taken.checked_sub(other.taken)?;
        self.formed = self.formed.checked_sub(other.formed)?;
        self.refill = self.refill.checked_sub(other.refill)?;
        Some(())
    }

    pub(super) fn encode(self, data: &mut Vec<u8>) {
        for n in [
            self.gained,
            self.lost,
            self.added,
            self.taken,
            self.formed,
            self.refill,
        ] {
            data.extend(n.to_le_bytes());
        }
    }

    pub(super) fn decode(data: &[u8]) -> Option<Self> {
        let mut values = [0; 6];
        if data.len() != SIZE {
            return None;
        }
        for (item, bytes) in values.iter_mut().zip(data.chunks_exact(8)) {
            *item = u64::from_le_bytes(bytes.try_into().ok()?);
            if *item > MAX {
                return None;
            }
        }
        let [gained, lost, added, taken, formed, refill] = values;
        if refill > gained || refill > 8 * formed {
            return None;
        }
        Some(Self {
            gained,
            lost,
            added,
            taken,
            formed,
            refill,
        })
    }
}

impl Policy {
    pub(crate) fn note_change(
        &mut self,
        h: &dyn LevelHost,
        p: Pos,
        e: &BlockChangedByEvent<'_>,
    ) -> bool {
        let Some(site) = self.keep.iter().find(|r| r.contains(p)) else {
            return false;
        };
        let l = &self.lifetime;
        if [l.gained, l.lost, l.added, l.taken, l.formed, l.refill]
            .into_iter()
            .any(|n| n > MAX - 8)
        {
            return false;
        }
        let read = |state| {
            if h.state_block(state) == Some("minecraft:water")
                && let Some(w) = h.state_fluid_state(state)
            {
                Water {
                    units: w.amount.min(8),
                    source: w.source && !w.falling,
                }
            } else {
                Water {
                    units: 0,
                    source: false,
                }
            }
        };
        let old = read(e.old);
        let new = read(e.new);
        let fluid = matches!(e.cause, BlockChangeCause::Fluid);
        let mut local = self.meters.get(&site.min).copied().unwrap_or_default();
        if !local.change(old, new, fluid) {
            return false;
        }
        self.meters.insert(site.min, local);
        self.lifetime.change(old, new, fluid);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refill_credits_only_the_new_water_and_never_claims_a_players_bucket() {
        let mut m = Record::default();
        let air = Water {
            units: 0,
            source: false,
        };
        let full = Water {
            units: 8,
            source: true,
        };
        let flow = Water {
            units: 7,
            source: false,
        };
        assert!(m.change(air, full, false));
        assert!(m.change(full, air, false));
        assert!(m.change(air, flow, true));
        assert!(m.change(flow, full, true));
        assert!(!m.change(full, full, true));
        assert_eq!(
            m,
            Record {
                gained: 8,
                lost: 0,
                added: 8,
                taken: 8,
                formed: 1,
                refill: 1
            }
        );
        assert!(m.change(full, flow, true));
        assert!(m.change(flow, air, true));
        assert_eq!(m.lost, 8);
        assert!(m.report().contains("net=0 "));
        let mut bytes = Vec::new();
        m.encode(&mut bytes);
        assert_eq!(Record::decode(&bytes), Some(m));
        bytes[40] = 9;
        assert!(Record::decode(&bytes).is_none());
        assert!(Record::decode(&bytes[..47]).is_none());
        assert!(Record::decode(&[255; 48]).is_none());
    }
    #[test]
    fn protected_readings_cannot_outlive_or_outgrow_their_sites() {
        use crate::region::Region;
        use crate::world::Simulation;
        let r = Region::new([3, 73, 8], [4, 74, 9]).unwrap();
        let area = Region::new([11, 73, 8], [12, 74, 9]).unwrap();
        let mut policy = Policy::default();
        policy.keep.push(r.clone());
        let record = Record {
            gained: 17,
            lost: 11,
            added: 2,
            taken: 8,
            formed: 2,
            refill: 9,
        };
        policy.lifetime = record;
        policy.meters.insert(r.min, record);
        let full = policy.encode(false, false, Some(&area));
        assert_eq!(full[0], 6);
        let s = Simulation::decode(&full).unwrap();
        assert_eq!(s.policy, policy);
        assert_eq!(s.region, Some(area));
        for n in 0..full.len() {
            assert!(Simulation::decode(&full[..n]).is_none())
        }
        let mut broken = full;
        broken[5..13].copy_from_slice(&16u64.to_le_bytes());
        assert!(Simulation::decode(&broken).is_none());
        policy.keep.clear();
        policy.meters.remove(&r.min);
        let next = Simulation::decode(&policy.encode(false, false, None)).unwrap();
        assert_eq!(next.policy.lifetime, record);
        assert!(next.policy.meters.is_empty());
        assert!(!next.policy.protected(r.min));
    }

    #[test]
    fn a_falling_column_can_become_a_source_without_creating_extra_volume() {
        let mut m = Record::default();
        assert!(m.change(
            Water {
                units: 8,
                source: false
            },
            Water {
                units: 8,
                source: true
            },
            true
        ));
        assert_eq!(
            m,
            Record {
                formed: 1,
                ..Default::default()
            }
        );
    }
}
