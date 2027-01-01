//! A measured transfer uses a single plain bucket and the server's actual
//! bucket raycast. No client-provided position or water count is accepted.
use crate::composition::Blend;
use crate::surf::{Column, MAX_BED, UNIT};
use crate::world::Simulation;
use mod_api::*;

const DIP: i32 = UNIT / 16;
const TAG: &str = "flow:measure_v1";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Contents {
    water: i32,
    fresh: i32,
    mix: Blend,
}
impl Contents {
    fn load(stack: &ItemStack) -> Result<Option<Self>, ()> {
        let Some(overrides) = stack.components() else {
            return Ok(None);
        };
        let values = overrides.as_nbt();
        let Some(Tag::Compound(custom)) = values.get(&"minecraft:custom_data".into()) else {
            return Ok(None);
        };
        let Some(value) = custom.get(&TAG.into()) else {
            return Ok(None);
        };
        let Tag::IntArray(v) = value else {
            return Err(());
        };
        let &[water, fresh, ref extra @ ..] = v.as_slice() else {
            return Err(());
        };
        let mix = if extra.is_empty() {
            Blend::default()
        } else {
            let words: [i32; 9] = extra.try_into().map_err(|_| ())?;
            Blend::decode(words.map(|w| f32::from_bits(w as u32))).ok_or(())?
        };
        if !(1..=UNIT).contains(&water)
            || !(0..=water).contains(&fresh)
            || stack.count() != 1
            || custom.len() != 1
            || values.len() != 3
            || !matches!(
                values.get(&"minecraft:max_stack_size".into()),
                Some(Tag::Int(1))
            )
            || !values.contains_key(&"minecraft:custom_name".into())
        {
            return Err(());
        }
        Ok(Some(Self { water, fresh, mix }))
    }
    fn label(self) -> String {
        format!(
            "Water bucket  {}/{}  ({:.1}%)",
            self.water,
            UNIT,
            100. * self.water as f32 / UNIT as f32
        )
    }
    fn store(self, stack: &mut ItemStack) -> bool {
        let values: Compound = if self.water == 0 {
            Compound::default()
        } else {
            let mut payload = vec![self.water, self.fresh];
            payload.extend(self.mix.values().map(|x| x.to_bits() as i32));
            [
                (
                    "minecraft:custom_data".into(),
                    Tag::Compound([(TAG.into(), Tag::IntArray(payload))].into()),
                ),
                ("minecraft:max_stack_size".into(), Tag::Int(1)),
                (
                    "minecraft:custom_name".into(),
                    Tag::String(self.label().as_str().into()),
                ),
            ]
            .into()
        };
        stack.set_components(values).is_ok()
    }
    fn exchange(&mut self, cell: &mut Column, draw: bool) -> i32 {
        if draw {
            let n = DIP.min(UNIT - self.water).min(cell.mass);
            if n == 0 {
                return 0;
            }
            self.fresh += cell.take(n);
            self.water += n;
            self.mix.mix(cell.mix, n as f32 / self.water as f32);
            -n
        } else {
            let n = DIP
                .min(self.water)
                .min(((MAX_BED - cell.bed) * UNIT - cell.mass).max(0));
            if n == 0 {
                return 0;
            }
            let fresh = (self.fresh * n + self.water / 2) / self.water;
            cell.receive(n, fresh, 0., self.mix);
            self.fresh -= fresh;
            self.water -= n;
            if self.water == 0 {
                self.mix = Blend::default();
            }
            n
        }
    }
}

pub fn handle(h: &mut dyn ServerHost, event: &FillBucketEvent<'_>, sim: &mut Simulation) -> Flow {
    let hand = event.stack;
    if h.item_key(&Identifier::parse("minecraft:bucket").unwrap()) != Some(hand.item()) {
        return Flow::Continue;
    }
    let Ok(contents) = Contents::load(hand) else {
        return Flow::Cancel;
    };
    let skip = if contents.is_some() {
        Flow::Cancel
    } else {
        Flow::Continue
    };
    let Some(player) = h.players().acting_player() else {
        return skip;
    };
    let draw = player.entity().is_shift_key_down(h) == Some(true);
    if contents.is_none() && (!draw || hand.count() != 1 || hand.components().is_some()) {
        return Flow::Continue;
    }
    let Some(level) = h.level("minecraft:overworld") else {
        return skip;
    };
    if player.entity().level(h) != Some(level) {
        return skip;
    }
    let Some(s) = sim.shore.as_mut() else {
        return skip;
    };
    let Some(i) = s.local(event.pos) else {
        return skip;
    };
    if !s.available()
        || sim.paused
        || sim.fault
        || sim.policy.protected(event.pos)
        || player.may_interact(h, event.pos) != Some(true)
        || player.may_build(h) != Some(true)
    {
        return Flow::Cancel;
    }
    let Some(slot) = player.selected_slot(h) else {
        return Flow::Cancel;
    };
    // The hook exposes a stack but not the hand. An identical bucket in
    // both hands is ambiguous. Never silently edit the other hand.
    let Some(inventory) = player.inventory_slots(h) else {
        return Flow::Cancel;
    };
    if !inventory
        .iter()
        .any(|(id, item)| *id == slot as u32 && item == hand)
        || inventory.iter().any(|(id, item)| *id == 40 && item == hand)
    {
        let _ = player.action_bar(h, Text::literal("Hold one bucket in your main hand only"));
        return Flow::Cancel;
    }
    let before = s.pool.cell[i];
    let low = s.origin[1] + before.bed - 1;
    let high = s.origin[1] + before.altitude().ceil() as i32;
    if !(low..=high).contains(&event.pos[1]) {
        return Flow::Cancel;
    }
    let mut after = before;
    let mut amount = contents.unwrap_or_default();
    let moved = amount.exchange(&mut after, draw);
    if moved == 0 {
        let _ = player.action_bar(
            h,
            Text::literal(if amount.water == UNIT {
                "Bucket full. Stand up to pour."
            } else {
                "No water can move here"
            }),
        );
        return Flow::Cancel;
    }
    let mut item = hand.clone();
    if !amount.store(&mut item) || player.update_inventory_slot(h, slot as u32, item).is_err() {
        return Flow::Cancel;
    }
    s.pool.cell[i] = after;
    s.pool.flow.edits += i64::from(moved);
    if !s.write(h) {
        s.pool.cell[i] = before;
        s.pool.flow.edits -= i64::from(moved);
        if player
            .update_inventory_slot(h, slot as u32, hand.clone())
            .is_err()
        {
            sim.fault = true;
        }
        let _ = player.action_bar(
            h,
            Text::literal("Cannot persist Flow water. Transfer halted."),
        );
        return Flow::Cancel;
    }
    s.pool.disturb(i, 0.18, [0., 0.]);
    let _ = player.action_bar(
        h,
        Text::literal(if amount.water == 0 {
            "Bucket empty".into()
        } else {
            amount.label()
        }),
    );
    Flow::Cancel
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_people_transfer_a_shallow_brackish_pool_without_rounding_away_water() {
        let mut a = Column {
            mass: 987,
            fresh: 457,
            mix: Blend {
                celsius: 31.,
                organic: 0.75,
                ..Blend::spring()
            },
            ..Default::default()
        };
        let mut b = Column::default();
        let mut x = Contents::default();
        let mut y = Contents::default();
        for bucket in [&mut x, &mut y] {
            for _ in 0..2 {
                bucket.exchange(&mut a, true);
            }
        }
        assert_eq!((a.mass, x.water, y.water), (0, 512, 475));
        assert_eq!(x.exchange(&mut a, true), 0);
        for bucket in [&mut x, &mut y] {
            while bucket.water > 0 {
                assert!(bucket.exchange(&mut b, false) > 0);
            }
            assert_eq!(*bucket, Contents::default());
        }
        assert_eq!((b.mass, b.fresh), (987, 457));
        assert_eq!(b.mix, a.mix);
    }
    #[test]
    fn equal_dips_blend_by_volume_and_leave_the_remainder_in_the_bucket() {
        let mut a = Column {
            mass: DIP,
            fresh: DIP,
            mix: Blend::spring(),
            ..Default::default()
        };
        let mut b = Column {
            mass: DIP,
            mix: Blend::sea(),
            ..Default::default()
        };
        let mut x = Contents::default();
        x.exchange(&mut a, true);
        x.exchange(&mut b, true);
        assert_eq!(x.mix.celsius, 13.);
        assert!((x.mix.minerals - 0.52).abs() < 1e-6);
        x.exchange(&mut a, false);
        assert_eq!((a.fresh, x.fresh), (DIP / 2, DIP / 2));
        assert_eq!(a.mix, x.mix);
    }
    #[test]
    fn a_bucket_cannot_overfill_or_pour_into_a_solid() {
        let mut a = Column {
            mass: UNIT * 2,
            ..Default::default()
        };
        let mut b = Column {
            bed: MAX_BED,
            ..Default::default()
        };
        let mut x = Contents::default();
        for _ in 0..20 {
            x.exchange(&mut a, true);
        }
        assert_eq!((a.mass, x.water), (UNIT, UNIT));
        assert_eq!(x.exchange(&mut b, false), 0);
        b.bed -= 1;
        b.mass = UNIT - 1;
        assert_eq!(x.exchange(&mut b, false), 1);
        assert_eq!((b.mass, x.water), (UNIT, UNIT - 1));
    }
}
