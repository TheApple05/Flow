//! The soil beneath a column controls infiltration. Surplus is either
//! routed into open surface cells or recorded as curtailed precipitation.
//! All quantities are eighths of a block per sample, including snow water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub flooding: bool,
    pub drought: bool,
    pub intensity: u8,
    pub melt: u8,
    pub absorption: u8,
    pub replenishment: u8,
    pub evaporation: u8,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            flooding: false,
            drought: false,
            intensity: 1,
            melt: 1,
            absorption: 2,
            replenishment: 4,
            evaporation: 1,
        }
    }
}

impl Rules {
    pub fn tune(&mut self, name: &str, value: i32) -> Result<(), &'static str> {
        let field = match name {
            "intensity" => &mut self.intensity,
            "melt" => &mut self.melt,
            "absorption" => &mut self.absorption,
            "replenishment" => &mut self.replenishment,
            "evaporation" => &mut self.evaporation,
            _ => return Err("Choose intensity, melt, absorption, replenishment or evaporation"),
        };
        if !(0..=4).contains(&value) {
            return Err("Use an integer from 0 to 4");
        }
        *field = value as u8;
        Ok(())
    }
    pub fn encode(self) -> [u8; 6] {
        [
            u8::from(self.flooding) | (u8::from(self.drought) << 1),
            self.intensity,
            self.melt,
            self.absorption,
            self.replenishment,
            self.evaporation,
        ]
    }
    pub fn decode(data: &[u8]) -> Option<Self> {
        let &[
            flags,
            intensity,
            melt,
            absorption,
            replenishment,
            evaporation,
        ] = data
        else {
            return None;
        };
        if flags > 3 || data[1..].iter().any(|&v| v > 4) {
            return None;
        }
        Some(Self {
            flooding: flags & 1 != 0,
            drought: flags & 2 != 0,
            intensity,
            melt,
            absorption,
            replenishment,
            evaporation,
        })
    }
}

/// Soil under the *highest* accessible surface. A value of zero fails
/// closed for a roof, a covered cave, or a column still awaiting a visit.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    #[default]
    Covered,
    Rock,
    Clay,
    Earth,
    Sand,
    Gravel,
}

/// Capture the biome response while the column is loaded. Global rain
/// still falls as snow in cold highlands and misses arid biomes entirely.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Sky {
    #[default]
    Dry,
    Rain,
    Snow,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub soil: Ground,
    pub sky: Sky,
    pub temperature: i16,
}

impl Column {
    pub fn encode(self) -> [u8; 3] {
        let [lo, hi] = self.temperature.to_le_bytes();
        [self.soil as u8 | ((self.sky as u8) << 3), lo, hi]
    }
    pub fn decode([flags, lo, hi]: [u8; 3]) -> Option<Self> {
        let soil = Ground::decode(flags & 7)?;
        let sky = *[Sky::Dry, Sky::Rain, Sky::Snow].get((flags >> 3) as usize)?;
        let temperature = i16::from_le_bytes([lo, hi]);
        let c = Self {
            soil,
            sky,
            temperature,
        };
        if !(-12000..=12000).contains(&temperature)
            || soil == Ground::Covered && c != Self::default()
        {
            return None;
        }
        Some(c)
    }
}

impl Ground {
    pub fn decode(n: u8) -> Option<Self> {
        [
            Self::Covered,
            Self::Rock,
            Self::Clay,
            Self::Earth,
            Self::Sand,
            Self::Gravel,
        ]
        .get(n as usize)
        .copied()
    }
    /// Clay takes one unit every other visit. Porous deposits can take
    /// an entire storm pulse. Back pressure increases at 3/4 saturation.
    pub fn absorb(self, rules: Rules, visit: u64, rain: u8, stored: u16, capacity: u16) -> u8 {
        let permeability: u8 = match self {
            Self::Covered | Self::Rock => 0,
            Self::Clay => u8::from(visit.is_multiple_of(2)),
            Self::Earth => 2,
            Self::Sand => 3,
            Self::Gravel => 4,
        };
        let speed = (permeability * rules.absorption).div_ceil(2);
        let rate = if stored >= capacity - capacity / 4 {
            speed.div_ceil(2)
        } else {
            speed
        };
        u16::from(rain.min(rate).min(rules.replenishment)).min(capacity.saturating_sub(stored))
            as u8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balance {
    pub precipitation: u64,
    pub curtailed: u64,
    pub infiltrated: u64,
    pub runoff: u64,
    pub discharged: u64,
    pub drought_out: u64,
    pub evaporated: u64,
}

impl Balance {
    pub fn record(&mut self, change: Self) {
        self.precipitation += change.precipitation;
        self.curtailed += change.curtailed;
        self.infiltrated += change.infiltrated;
        self.runoff += change.runoff;
        self.discharged += change.discharged;
        self.drought_out += change.drought_out;
        self.evaporated += change.evaporated;
    }
    pub fn counters(self) -> [u64; 7] {
        [
            self.precipitation,
            self.curtailed,
            self.infiltrated,
            self.runoff,
            self.discharged,
            self.drought_out,
            self.evaporated,
        ]
    }
    pub fn restore(values: [u64; 7]) -> Option<Self> {
        if values.iter().any(|&v| v >= 1 << 60) {
            return None;
        }
        let [
            precipitation,
            curtailed,
            infiltrated,
            runoff,
            discharged,
            drought_out,
            evaporated,
        ] = values;
        Some(Self {
            precipitation,
            curtailed,
            infiltrated,
            runoff,
            discharged,
            drought_out,
            evaporated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_independent_switches_and_all_rates_round_trip() {
        let mut r = Rules::default();
        for flags in 0..=3 {
            r.flooding = flags & 1 != 0;
            r.drought = flags & 2 != 0;
            r.tune("replenishment", flags).unwrap();
            assert_eq!(Rules::decode(&r.encode()), Some(r));
        }
        assert!(r.tune("absorption", 5).is_err());
        assert!(r.tune("melt", -1).is_err());
        assert!(Rules::decode(&[4, 1, 1, 1, 1, 1]).is_none());
        assert!(Rules::decode(&[0, 1, 1, 5, 1, 1]).is_none());
        assert_eq!(Ground::decode(6), None);
    }
    #[test]
    fn equal_rain_distinguishes_soils_and_saturation_limits_uptake() {
        let r = Rules::default();
        let soil = [
            Ground::Covered,
            Ground::Rock,
            Ground::Clay,
            Ground::Earth,
            Ground::Sand,
            Ground::Gravel,
        ];
        assert_eq!(soil.map(|s| s.absorb(r, 2, 4, 0, 32)), [0, 0, 1, 2, 3, 4]);
        assert_eq!(soil.map(|s| s.absorb(r, 3, 4, 24, 32)), [0, 0, 0, 1, 2, 2]);
        assert_eq!(soil.map(|s| s.absorb(r, 4, 4, 32, 32)), [0; 6]);
    }
}
