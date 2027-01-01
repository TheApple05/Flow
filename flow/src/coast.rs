//! Operator-selected ocean inlets. A biome, bucket or full finite cell can
//! never by itself confer permission to supply unlimited water.
use crate::{catchment::Cell, hydraulics::Pos};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, BlockState, Holder, LevelRef, ServerHost, Tag,
};
use std::collections::BTreeSet;

const MAX_INLETS: usize = 64;
const OVERWORLD: &str = "minecraft:overworld";
type Inlets = BTreeSet<Pos>;

static INLETS: AttachmentType<Inlets> = AttachmentType {
    namespace: "flow",
    name: "coastal_inlets",
    default: Inlets::new,
    copy_on_death: false,
    sync: false,
    codec: Some(AttachmentCodec {
        encode: |points| {
            let data = points.iter().flatten().copied().collect();
            Ok([("positions_v1".into(), Tag::IntArray(data))].into())
        },
        decode: |data| {
            let Some(Tag::IntArray(row)) = data.get(&"positions_v1".into()) else {
                return Err(AttachmentError::Decode);
            };
            if !row.len().is_multiple_of(3) || row.len() > 3 * MAX_INLETS {
                return Err(AttachmentError::Decode);
            }
            let mut points = Inlets::new();
            for p in row.chunks_exact(3) {
                if !points.insert([p[0], p[1], p[2]]) {
                    return Err(AttachmentError::Decode);
                }
            }
            Ok(points)
        },
    }),
};

pub struct Coast {
    pub(crate) points: Inlets,
    sea: Option<i32>,
    source: Option<BlockState>,
}

fn ocean(h: &dyn ServerHost, level: LevelRef, p: Pos) -> Option<bool> {
    let biome = level.biome_at(h, p)?;
    level.biome_in_tag(h, &biome, "minecraft:is_ocean")
}

impl Coast {
    /// Read once before the automatic catchment pass on the Overworld.
    pub fn load(h: &mut dyn ServerHost) -> Result<Self, AttachmentError> {
        let points = INLETS.get_existing(h, Holder::Level)?.unwrap_or_default();
        Ok(Self {
            sea: h.level(OVERWORLD).and_then(|level| level.sea_level(h)),
            source: if points.is_empty() {
                None
            } else {
                h.block_state_id("minecraft:water[level=0]")
            },
            points,
        })
    }

    /// An operator must choose an existing, sky-exposed ocean surface. Ask
    /// the generator about just this column at registration, never at tick
    /// time. Removing an inlet is allowed even if the chunk was unloaded.
    pub fn set(h: &mut dyn ServerHost, p: Pos, enabled: bool) -> Result<(), &'static str> {
        let mut coast = Self::load(h).map_err(|_| "Cannot read the saved ocean inlets")?;
        if enabled {
            let level = h.level(OVERWORLD).ok_or("Overworld unavailable")?;
            let sea = coast.sea.ok_or("Sea level unavailable")?;
            let [x, y, z] = p;
            if !coast.points.contains(&p) && coast.points.len() >= MAX_INLETS {
                return Err("Ocean inlet limit reached");
            }
            coast.source = h.block_state_id("minecraft:water[level=0]");
            if y.checked_add(1) != Some(sea)
                || ocean(h, level, p) != Some(true)
                || !coast.intact(h, level, p)
            {
                return Err("Choose exposed full water at sea level over another full ocean block");
            }
            let terrain = h
                .terrain_surface(OVERWORLD, &[(x, z)])
                .map_err(|_| "Cannot verify this ocean column")?;
            let Some(Some(column)) = terrain.first() else {
                return Err("No terrain evidence for this ocean column");
            };
            if column.water != Some(sea)
                || column.height >= y
                || level.biome_in_tag(h, &column.biome, "minecraft:is_ocean") != Some(true)
            {
                return Err("The generator does not show open ocean here");
            }
            coast.points.insert(p);
        } else {
            coast.points.remove(&p);
        }
        INLETS
            .set(h, Holder::Level, coast.points)
            .map_err(|_| "Cannot save the ocean inlets")
    }

    fn intact(&self, h: &dyn ServerHost, level: LevelRef, [x, y, z]: Pos) -> bool {
        let Some(full) = self.source else {
            return false;
        };
        level.block_state(h, [x, y, z]) == Some(full)
            && level.block_state(h, [x, y.saturating_sub(1), z]) == Some(full)
            && level.can_see_sky(h, [x, y.saturating_add(1), z]) == Some(true)
    }

    /// Called only for vanilla, non-falling water outside explicit regions.
    /// The receiving tile beside an inlet stays finite even when it fills.
    pub fn water(&self, h: &dyn ServerHost, level: LevelRef, p: Pos, n: u8) -> Cell {
        let Some(sea) = self.sea else {
            return Cell::Protected;
        };
        if n != 8 || p[1] >= sea {
            return Cell::Water(n);
        }
        if self.points.contains(&p) {
            return if p[1].checked_add(1) == Some(sea)
                && ocean(h, level, p) == Some(true)
                && self.intact(h, level, p)
            {
                Cell::Ocean
            } else {
                Cell::Protected
            };
        }
        if p[1].checked_add(1) == Some(sea) && !self.points.is_empty() {
            let [x, y, z] = p;
            if [
                [x.saturating_sub(1), y, z],
                [x.saturating_add(1), y, z],
                [x, y, z.saturating_sub(1)],
                [x, y, z.saturating_add(1)],
            ]
            .iter()
            .any(|q| self.points.contains(q))
            {
                return Cell::Water(n);
            }
        }
        match ocean(h, level, p) {
            Some(false) => Cell::Water(n),
            Some(true) if level.can_see_sky_from_below_water(h, p) == Some(false) => Cell::Water(n),
            _ => Cell::Protected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_permission_is_limited_to_explicit_inlets() {
        let codec = INLETS.codec.as_ref().unwrap();
        let points = Inlets::from([[-3, 62, 2], [5, 62, 0]]);
        let saved = (codec.encode)(&points).unwrap();
        assert_eq!((codec.decode)(&saved).unwrap(), points);
        let mut truncated = saved;
        truncated.insert("positions_v1".into(), Tag::IntArray(vec![-3, 62, 2, 5]));
        assert!((codec.decode)(&truncated).is_err());
    }
}
