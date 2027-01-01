//! The world already saves each water level. Only the simulation boundary and
//! intentional sources need a second record. Never guess a spring from a bucket.
use crate::hydraulics::Pos;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub min: Pos,
    pub max: Pos,
    pub enabled: bool,
    pub effects: u16,
    pub hydrology: crate::runoff::Rules,
    // A spring adds up to eight units. An ocean boundary may also take water back.
    pub sources: BTreeMap<Pos, u8>,
}

impl Region {
    pub fn new(a: Pos, b: Pos) -> Option<Self> {
        let min = std::array::from_fn(|i| a[i].min(b[i]));
        let max = std::array::from_fn(|i| a[i].max(b[i]));
        let mut count = 1_i64;
        for i in 0..3 {
            if min[i] < -29999984 || max[i] > 29999984 {
                return None;
            }
            count *= i64::from(max[i]) - i64::from(min[i]) + 1;
            if count > 4096 {
                return None;
            }
        }
        if min[1] < -64 || max[1] > 319 {
            return None;
        }
        Some(Self {
            min,
            max,
            enabled: true,
            effects: 15,
            hydrology: Default::default(),
            sources: BTreeMap::new(),
        })
    }
    pub fn contains(&self, p: Pos) -> bool {
        (0..3).all(|i| (self.min[i]..=self.max[i]).contains(&p[i]))
    }
    pub fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let [x0, y0, z0] = self.min;
        let [x1, y1, z1] = self.max;
        (x0..=x1).flat_map(move |x| (z0..=z1).flat_map(move |z| (y0..=y1).map(move |y| [x, y, z])))
    }
    pub fn encode(&self) -> Vec<u8> {
        // Keep legacy regions byte-identical. Version 6 is nested inside
        // the existing policy envelope and extends only the allowed rates.
        let seasonal = self
            .sources
            .values()
            .any(|&n| crate::cycle::dry_rate(n).is_some());
        let tuned = self.hydrology != Default::default();
        let mut data = vec![
            if tuned {
                7
            } else if seasonal {
                6
            } else {
                2
            },
            u8::from(self.enabled),
        ];
        fn put(data: &mut Vec<u8>, p: Pos) {
            for x in p {
                data.extend(x.to_le_bytes());
            }
        }
        put(&mut data, self.min);
        put(&mut data, self.max);
        data.extend(self.effects.to_le_bytes());
        if tuned {
            data.extend(self.hydrology.encode());
        }
        for (&p, &rate) in &self.sources {
            put(&mut data, p);
            data.push(rate);
        }
        data
    }
    pub fn decode(data: &[u8]) -> Option<Self> {
        let (header, limit) = match data.first()? {
            1 => (26, crate::cycle::SEEP),
            2 => (28, crate::cycle::SEEP),
            6 => (28, crate::cycle::MAX_RECHARGE),
            7 => (34, crate::cycle::MAX_RECHARGE),
            _ => return None,
        };
        if !(header..=header + 13 * 128).contains(&data.len())
            || data[1] > 1
            || !(data.len() - header).is_multiple_of(13)
        {
            return None;
        }
        fn pos(d: &[u8]) -> Pos {
            std::array::from_fn(|i| i32::from_le_bytes(d[i * 4..i * 4 + 4].try_into().unwrap()))
        }
        let mut r = Self::new(pos(&data[2..]), pos(&data[14..]))?;
        r.enabled = data[1] != 0;
        if header >= 28 {
            r.effects = u16::from_le_bytes([data[26], data[27]]);
        }
        if header == 34 {
            r.hydrology = crate::runoff::Rules::decode(&data[28..34])?;
        }
        for d in data[header..].chunks_exact(13) {
            let p = pos(d);
            if !r.contains(p) || d[12] > limit || r.sources.insert(p, d[12]).is_some() {
                return None;
            }
        }
        Some(r)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selective_runoff_and_individual_feeds_round_trip_together() {
        let mut r = Region::new([0; 3], [1; 3]).unwrap();
        r.sources.insert(r.min, crate::cycle::recharge(7).unwrap());
        r.hydrology.drought = true;
        r.hydrology.tune("absorption", 3).unwrap();
        let mut bytes = r.encode();
        assert_eq!(bytes[0], 7);
        assert_eq!(Region::decode(&bytes), Some(r));
        bytes[28] = 7;
        assert!(Region::decode(&bytes).is_none());
    }
    #[test]
    fn old_saves_cannot_silently_gain_a_new_supply() {
        let mut r = Region::new([0; 3], [1; 3]).unwrap();
        for rate in 0..=u8::MAX {
            let code = crate::cycle::recharge(rate);
            assert_eq!(code.is_some(), (1..=7).contains(&rate));
            if let Some(n) = code {
                r.sources.insert(r.min, n);
                assert_eq!(crate::cycle::dry_rate(n), Some(rate));
                let mut d = r.encode();
                assert_eq!(d[0], 6);
                assert_eq!(Region::decode(&d).as_ref(), Some(&r));
                d[0] = 2;
                assert!(Region::decode(&d).is_none());
                d[0] = 6;
                *d.last_mut().unwrap() = crate::cycle::MAX_RECHARGE + 1;
                assert!(Region::decode(&d).is_none());
            }
        }
    }
    #[test]
    fn world_settings_roundtrip_and_invalid_input() {
        let mut r = Region::new([1, 0, -5], [-1, 2, 8]).unwrap();
        r.enabled = false;
        r.sources.insert([1, 1, 0], 3);
        assert_eq!(r.cells().count(), 126);
        let d = r.encode();
        assert_eq!(Region::decode(&d), Some(r));
        assert_eq!(Region::decode(&d[..d.len() - 1]), None);
        assert!(Region::new([i32::MIN; 3], [i32::MAX; 3]).is_none());
        assert!(Region::new([0; 3], [15, 16, 15]).is_none());
    }
}
