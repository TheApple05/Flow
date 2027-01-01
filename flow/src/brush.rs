//! Operator edits inside an already managed, loaded volume. All additions
//! and removals use the same capacity limits and ledger as a pump.
use crate::composition::Blend;
use crate::surf::{H, N, Pool, UNIT, W};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Receipt {
    pub columns: usize,
    pub units: i64,
}

pub fn apply(
    pool: &mut Pool,
    center: usize,
    radius: i32,
    what: &str,
    value: i32,
) -> Result<Receipt, &'static str> {
    if center >= N || !(0..=8).contains(&radius) {
        return Err("Choose a shore point and radius 0 to 8");
    }
    let transfer = matches!(what, "add" | "remove");
    if transfer {
        if !(1..=UNIT).contains(&value) {
            return Err("Use 1 to 4096 units per column");
        }
    } else if what == "seawater" {
        if !(0..=100).contains(&value) {
            return Err("Use 0 to 100 percent seawater");
        }
    } else {
        Blend::default().with_value(what, value)?;
    }
    let x = center % W;
    let z = center / W;
    let r = radius as usize;
    let mut result = Receipt::default();
    for b in z.saturating_sub(r)..=(z + r).min(H - 1) {
        for a in x.saturating_sub(r)..=(x + r).min(W - 1) {
            if x.abs_diff(a).pow(2) + z.abs_diff(b).pow(2) > r * r {
                continue;
            }
            let i = b * W + a;
            if transfer {
                let (from, to) = if what == "add" {
                    (None, Some(i))
                } else {
                    (Some(i), None)
                };
                let moved = pool.pump(from, to, value as u32);
                if moved == 0 {
                    continue;
                }
                result.units += if from.is_none() {
                    i64::from(moved)
                } else {
                    -i64::from(moved)
                };
            } else {
                let c = &mut pool.cell[i];
                if c.mass == 0 {
                    continue;
                }
                if what == "seawater" {
                    // Prescribe the brine fraction in a creative brush. Do
                    // not move water, overwrite temperature or add nutrients.
                    c.fresh = ((i64::from(c.mass) * i64::from(100 - value) + 50) / 100) as i32;
                } else {
                    c.mix = c.mix.with_value(what, value)?;
                }
            }
            result.columns += 1;
        }
    }
    if result.columns == 0 {
        return Err("No eligible water or capacity in range");
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::{Column, MAX_BED};
    #[test]
    fn corner_brush_clips_to_circle_and_never_wraps_or_fills_stone() {
        let mut p = Pool::new(vec![Column::default(); N]);
        p.cell[1].bed = MAX_BED;
        assert_eq!(
            apply(&mut p, 0, 2, "add", 13),
            Ok(Receipt {
                columns: 5,
                units: 65
            })
        );
        assert_eq!(p.cell[1].mass, 0);
        assert_eq!(p.cell[W - 1].mass, 0);
        assert_eq!(p.cell[W * 2 + 1].mass, 0);
        assert_eq!(p.cell[W + 1].fresh, 13);
        assert_eq!(
            apply(&mut p, 0, 1, "silt", 42),
            Ok(Receipt {
                columns: 2,
                units: 0
            })
        );
        assert!((p.cell[W].mix.silt - 0.42).abs() < 1e-6);
        assert_eq!(p.cell[W + 1].mix.silt, 0.);
        assert_eq!(p.flow.edits, 65);
        assert_eq!(
            apply(&mut p, 0, 1, "remove", 100),
            Ok(Receipt {
                columns: 2,
                units: -26
            })
        );
        assert_eq!(p.flow.edits, 39);
        assert_eq!(p.stored(), 39);
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn changing_the_seawater_fraction_preserves_volume_and_tracers() {
        let mut p = Pool::new(vec![Column::default(); N]);
        apply(&mut p, 0, 1, "add", 13).unwrap();
        apply(&mut p, 0, 0, "celsius", 39).unwrap();
        apply(&mut p, 0, 0, "algae", 47).unwrap();
        let before = p.cell[0].mix;
        for (value, remaining) in [(50, 7), (100, 0), (69, 4), (0, 13)] {
            assert_eq!(apply(&mut p, 0, 0, "seawater", value).unwrap().units, 0);
            assert_eq!(p.cell[0].fresh, remaining);
            assert_eq!(p.cell[1].fresh, 13);
            assert_eq!(p.cell[0].mix.celsius, before.celsius);
            assert_eq!(p.cell[0].mix.algae, before.algae);
        }
        assert!(apply(&mut p, 0, 1, "seawater", 101).is_err());
        assert!(apply(&mut p, 0, 1, "seawater", -1).is_err());
        assert_eq!(p.cell[0].fresh, 13);
        assert_eq!(p.stored(), 39);
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn bad_edits_are_atomic_and_maximal_brush_is_bounded() {
        let mut p = Pool::new(vec![Column::default(); N]);
        let center = 20 * W + 16;
        for (r, kind, n) in [
            (-1, "add", 1),
            (9, "add", 1),
            (0, "remove", 0),
            (3, "add", 4097),
            (8, "pollution", 101),
            (8, "celsius", -6),
            (8, "unknown", 10),
        ] {
            assert!(apply(&mut p, center, r, kind, n).is_err());
        }
        assert_eq!(p.stored(), 0);
        assert_eq!(apply(&mut p, center, 8, "add", UNIT).unwrap().columns, 197);
        assert_eq!(p.flow.edits, 197 * i64::from(UNIT));
        assert!(apply(&mut p, center, 0, "celsius", -5).is_ok());
        assert_eq!(p.cell[center].mix.celsius, -5.);
        assert_eq!(p.error(), 0);
    }
}
