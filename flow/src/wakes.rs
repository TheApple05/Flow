//! Shared wakes preserve vanilla block states and entity movement. Use sparse
//! surface impulses only for bodies already visible to this recipient.
use mod_api::*;

const MAX_WAKES: usize = 12;
const MAGIC: &[u8; 4] = b"FWK1";

fn append(out: &mut Vec<u8>, center: [f64; 3], strength: f64) {
    for (v, scale) in center.into_iter().zip([64., 64., 64.]) {
        out.extend(((v * scale).round() as i32).to_le_bytes());
    }
    out.push((strength.clamp(0., 1.5) * 160.).round() as u8);
}

pub fn consume(bytes: &[u8]) -> Option<bool> {
    let body = bytes.strip_prefix(MAGIC)?;
    if body.len() > MAX_WAKES * 13 || !body.len().is_multiple_of(13) {
        return Some(false);
    }
    let mut values = Vec::with_capacity(body.len() / 13);
    for item in body.chunks_exact(13) {
        let p: [f64; 3] = std::array::from_fn(|j| {
            f64::from(i32::from_le_bytes(
                item[4 * j..4 * j + 4].try_into().unwrap(),
            )) / 64.
        });
        if p[0].abs() > 30_000_000.
            || p[2].abs() > 30_000_000.
            || !(-64.0..=320.).contains(&p[1])
            || item[12] > 240
        {
            return Some(false);
        }
        values.push((p, f64::from(item[12]) / 160.));
    }
    crate::surface::incoming(&values);
    Some(true)
}

pub fn share(h: &mut dyn ServerHost, level: LevelRef, tick: u64) {
    // Rotate over the audience so a crowded server has a fixed budget.
    let audience = h.players().server_players();
    if audience.is_empty() {
        return;
    }
    let first = (tick as usize / 4).wrapping_mul(8) % audience.len();
    for &p in audience[first..].iter().chain(&audience[..first]).take(8) {
        let me = p.entity();
        if me.level(h) != Some(level) {
            continue;
        }
        let Some([x, y, z]) = me.position(h) else {
            continue;
        };
        let vehicle = me.vehicle(h);
        let Some(near) =
            level.entities_in(h, [x - 17., y - 12., z - 17.], [x + 17., y + 12., z + 17.])
        else {
            continue;
        };
        let mut out = MAGIC.to_vec();
        let first = (tick as usize / 4).wrapping_mul(32) % near.len().max(1);
        for &e in near[first..].iter().chain(&near[..first]).take(32) {
            if e == me
                || vehicle == Some(e)
                || e.is_passenger(h) == Some(true)
                || e.is_in_water(h) != Some(true)
                || e.is_invisible(h) != Some(false)
                || e.spectator(h) == Some(true)
                || !matches!(e.visible_to(h, p), Ok(true))
            {
                continue;
            }
            let (Some([x, y, z]), Some([vx, vy, vz])) = (e.position(h), e.velocity(h)) else {
                continue;
            };
            let speed = vx.hypot(vz);
            if ![x, y, z, vx, vy, vz].into_iter().all(f64::is_finite)
                || (speed < 0.025 && vy.abs() < 0.14)
            {
                continue;
            }
            let mut surface = None;
            let mut block = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
            let Some(water) = h.block_key("minecraft:water") else {
                continue;
            };
            for dy in -1..=2 {
                block[1] = y.floor() as i32 + dy;
                if level
                    .block_state(h, block)
                    .is_some_and(|b| b.block() == water)
                {
                    surface = Some(f64::from(block[1]) + 0.89)
                } else if surface.is_some() {
                    break;
                }
            }
            let Some(top) = surface.filter(|v| (y - *v).abs() < 1.7) else {
                continue;
            };
            let Some(k) = e.kind(h) else { continue };
            let id = k.id(h);
            let hull = id.ends_with("_boat") || id.ends_with("_raft");
            let scale = if hull {
                1.35
            } else if h.item_entity(e).is_some() {
                0.34
            } else {
                0.85
            };
            let impulse = ((speed * 2.8 + (-vy).max(0.) * 1.4) * scale).clamp(0.07, 1.5);
            if hull && speed > 0.03 && out.len() + 26 <= 4 + MAX_WAKES * 13 {
                for side in [-0.56, 0.56] {
                    append(
                        &mut out,
                        [
                            x - (vx * 0.48 + vz * side) / speed,
                            top,
                            z + (vx * side - vz * 0.48) / speed,
                        ],
                        impulse,
                    );
                }
            } else {
                append(&mut out, [x, top, z], impulse);
            }
            if out.len() >= 4 + MAX_WAKES * 13 {
                break;
            }
        }
        if out.len() > 4 {
            let _ = h.send_payload_to_players(&[p], &crate::shore::channel(), PayloadBytes(out));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unbounded_and_truncated_wakes_before_accepting_any() {
        let mut p = MAGIC.to_vec();
        append(&mut p, [-29_999_980.6, 63.89, 29_999_984.1], 1.5);
        assert_eq!(consume(&p), Some(true));
        assert_eq!(consume(&p[..16]), Some(false));
        *p.last_mut().unwrap() = 245;
        assert_eq!(consume(&p), Some(false));
        let too_many = [&MAGIC[..], &[0u8; 13 * (MAX_WAKES + 1)]].concat();
        assert_eq!(consume(&too_many), Some(false));
        assert_eq!(consume(b"shore"), None);
    }
}
