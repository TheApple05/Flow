//! Water pushed aside by a committed terrain edit outside the selected tank.
//! Keep it at the original position until space opens in a connected cell.
use crate::hydraulics::Pos;
use std::collections::VecDeque;

const LIMIT: usize = 4096;

#[derive(Default)]
pub struct Reserve {
    items: VecDeque<(Pos, u8)>,
}

impl Reserve {
    pub fn credit(&mut self, p: Pos, units: u8) -> bool {
        if units == 0 {
            return true;
        }
        if self.items.len() >= LIMIT {
            return false;
        }
        self.items.push_back((p, units));
        true
    }

    pub fn positions(&self) -> impl Iterator<Item = Pos> + '_ {
        self.items.iter().map(|(p, _)| *p)
    }
    pub fn empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn units(&self) -> u64 {
        self.items.iter().map(|(_, n)| u64::from(*n)).sum()
    }

    /// At most four adjacent placements per update. Rotate blocked positions
    /// rather than holding up unrelated edits. The callback returns the amount
    /// actually written after observing the current block.
    pub fn settle(&mut self, mut put: impl FnMut(Pos, u8) -> u8) {
        for _ in 0..self.items.len().min(4) {
            let Some(([x, y, z], mut n)) = self.items.pop_front() else {
                break;
            };
            for p in [
                [x, y, z],
                [x, y + 1, z],
                [x + 1, y, z],
                [x - 1, y, z],
                [x, y, z + 1],
                [x, y, z - 1],
                [x, y - 1, z],
            ] {
                if n == 0 {
                    break;
                }
                let written = put(p, n);
                n -= written;
            }
            if n != 0 {
                self.items.push_back(([x, y, z], n));
            }
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1];
        for (p, n) in &self.items {
            for v in p {
                b.extend(v.to_le_bytes());
            }
            b.push(*n);
        }
        b
    }
    pub fn decode(data: &[u8]) -> Option<Self> {
        let [1, rest @ ..] = data else {
            return None;
        };
        if !rest.len().is_multiple_of(13) || rest.len() > 13 * LIMIT {
            return None;
        }
        let mut out = Self::default();
        for chunk in rest.chunks_exact(13) {
            let p: Pos = std::array::from_fn(|i| {
                i32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap())
            });
            if !(1..=8).contains(&chunk[12])
                || !(-64..320).contains(&p[1])
                || p[0].unsigned_abs() >= 30_000_000
                || p[2].unsigned_abs() >= 30_000_000
            {
                return None;
            }
            out.credit(p, chunk[12]);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sealed_volume_survives_reload_and_debits_only_committed_water() {
        let mut q = Reserve::default();
        q.credit([7, 80, 2], 8);
        q.credit([0, 40, 0], 5);
        q.settle(|p, n| if p == [0, 41, 0] { n.min(2) } else { 0 });
        assert_eq!(q.units(), 11);
        let data = q.encode();
        let mut q = Reserve::decode(&data).unwrap();
        assert!(Reserve::decode(&data[..data.len() - 1]).is_none());
        q.settle(|p, n| if p == [7, 80, 1] { n } else { 0 });
        assert_eq!(q.units(), 3);
        q.settle(|_, n| n);
        assert_eq!(q.units(), 0);
    }
}
