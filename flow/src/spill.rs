//! Short-lived evidence of actual gravity transfers in finite regions.
//! A full water level does not say whether the water is moving. Observe
//! committed transport without changing the projected blocks or save data.
use crate::{hydraulics::Pos, terrain::falls::Spill};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};

const TAG: &[u8; 4] = b"FDP1";
const LIMIT: usize = 48;
const SIZE: usize = 11;

#[derive(Default)]
pub(crate) struct Drops(Vec<(Pos, u8)>);

impl Drops {
    pub fn observe(&mut self, a: Pos, b: Pos, units: u8) {
        // Pressure can connect distant cells. Only the face immediately
        // below a cell gives us a measured downward transport.
        if self.0.len() < LIMIT * 3 && a == [b[0], b[1] + 1, b[2]] && units > 0 {
            self.0.push((b, units));
        }
    }

    fn exposed(&self, open: &BTreeSet<Pos>, water: &BTreeMap<Pos, u8>) -> BTreeMap<Pos, u8> {
        let mut result = BTreeMap::new();
        for &([x, y, z], units) in &self.0 {
            for h in [y, y + 1] {
                let p = [x, h, z];
                if !water.contains_key(&p) {
                    continue;
                }
                let mut sides = 0;
                for (i, [dx, dz]) in crate::terrain::SIDES.into_iter().enumerate() {
                    let q = [x + dx, h, z + dz];
                    if open.contains(&q) && !water.contains_key(&q) {
                        sides |= 1 << i;
                    }
                }
                if sides != 0 {
                    // The strongest of the two faces, never double count
                    // the same water arriving and leaving a cell.
                    let v = result.entry(p).or_insert(0u8);
                    *v = (*v).max((sides << 4) | units);
                    if result.len() == LIMIT {
                        return result;
                    }
                }
            }
        }
        result
    }

    pub fn share(
        &self,
        h: &mut dyn ServerHost,
        level: LevelRef,
        step: u64,
        open: &BTreeSet<Pos>,
        water: &BTreeMap<Pos, u8>,
    ) {
        if self.0.is_empty() {
            return;
        }
        let cells = self.exposed(open, water);
        if cells.is_empty() {
            return;
        }
        let players = h.players().server_players();
        if players.is_empty() {
            return;
        }
        let first = (step as usize).wrapping_mul(8) % players.len();
        for &p in players[first..].iter().chain(&players[..first]).take(8) {
            let entity = p.entity();
            if entity.level(h) != Some(level) {
                continue;
            }
            let Some(pos) = entity.position(h) else {
                continue;
            };
            let mut bytes = Vec::new();
            for (&cell, &data) in &cells {
                if !pos
                    .into_iter()
                    .zip(cell)
                    .all(|(a, b)| (a - f64::from(b)).abs() <= 24.)
                {
                    continue;
                }
                if bytes.is_empty() {
                    bytes.extend(TAG);
                }
                let [x, y, z] = cell;
                bytes.extend(x.to_le_bytes());
                bytes.extend((y as i16).to_le_bytes());
                bytes.extend(z.to_le_bytes());
                bytes.push(data);
            }
            if !bytes.is_empty() {
                let _ =
                    h.send_payload_to_players(&[p], &crate::shore::channel(), PayloadBytes(bytes));
            }
        }
    }
}

pub(crate) fn consume(bytes: &[u8]) -> Option<bool> {
    let body = bytes.strip_prefix(TAG)?;
    if body.is_empty() || body.len() > LIMIT * SIZE || !body.len().is_multiple_of(SIZE) {
        return Some(false);
    }
    let mut batch = Vec::with_capacity(body.len() / SIZE);
    for row in body.chunks_exact(SIZE) {
        let x = i32::from_le_bytes(row[0..4].try_into().unwrap());
        let y = i32::from(i16::from_le_bytes(row[4..6].try_into().unwrap()));
        let z = i32::from_le_bytes(row[6..10].try_into().unwrap());
        let units = row[10] & 15;
        let sides = row[10] >> 4;
        if x.unsigned_abs() > 29_999_984
            || z.unsigned_abs() > 29_999_984
            || !(-64..=319).contains(&y)
            || !(1..=8).contains(&units)
            || sides == 0
        {
            return Some(false);
        }
        batch.push(Spill {
            p: [x, y, z],
            sides,
            units,
        });
    }
    crate::surface::incoming_spills(&batch);
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_water_that_travelled_down_an_exposed_step_marks_a_sheet() {
        let mut drops = Drops::default();
        let p = |y| [0, y, 1];
        let mut open: BTreeSet<_> = (0..=3).map(p).collect();
        let mut wet: BTreeMap<_, _> = [(p(0), 8), (p(1), 4), (p(2), 1)].into();
        drops.observe(p(2), p(0), 3);
        drops.observe(p(1), p(2), 1);
        drops.observe([1, 2, 1], p(2), 1);
        assert!(drops.0.is_empty());
        drops.observe(p(2), p(1), 2);
        drops.observe(p(1), p(0), 3);
        assert!(drops.exposed(&open, &wet).is_empty());
        open.insert([1, 1, 1]);
        assert_eq!(drops.exposed(&open, &wet), [(p(1), 0x43)].into());
        wet.insert([1, 1, 1], 8);
        assert!(drops.exposed(&open, &wet).is_empty());
    }

    #[test]
    fn reject_incomplete_or_out_of_range_sheets() {
        let mut msg = TAG.to_vec();
        assert_eq!(consume(&msg), Some(false));
        msg.extend([0u8; SIZE - 1]);
        assert_eq!(consume(&msg), Some(false));
        msg.push(0x41);
        assert_eq!(consume(&msg), Some(true));
        msg[4..8].copy_from_slice(&i32::MIN.to_le_bytes());
        assert_eq!(consume(&msg), Some(false));
        msg[4..8].copy_from_slice(&1i32.to_le_bytes());
        *msg.last_mut().unwrap() = 0x39;
        assert_eq!(consume(&msg), Some(false));
        msg.resize(4 + SIZE * (LIMIT + 1), 0);
        assert_eq!(consume(&msg), Some(false));
    }
}
