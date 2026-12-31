//! Bounded server impulses for entities touching Flow water. Velocities are
//! blocks per game tick. Each call covers four game ticks of water changes.
use mod_api::{EntityRef, LevelRef, ServerHost};
use std::collections::BTreeMap;

pub const CURRENTS: u16 = 1;
pub const BOATS: u16 = 2;
pub const FLOAT: u16 = 4;
pub const SINK: u16 = 8;
pub const UNDERTOW: u16 = 16;

type Pos = [i32; 3];
type Water = BTreeMap<Pos, u8>;
const MAX_VISITS: usize = 128;

fn units(water: &Water, p: Pos) -> u8 {
    water.get(&p).copied().unwrap_or_default()
}

// Two volume snapshots cannot recover exact face fluxes. Only infer motion
// between a local loss and a matching gain. An isolated source has no direction.
fn transfer(water: &Water, previous: &Water, p: Pos) -> [f64; 3] {
    let change = |q| f64::from(units(water, q)) - f64::from(units(previous, q));
    let here = change(p);
    let mut direction = [0.0; 3];
    let mut volume = 0.0;
    if here == 0.0 {
        // A submerged gate can stay full while water crosses it. Count balanced
        // changes on opposite sides, only across a currently wet centre cell.
        let capacity = f64::from(units(water, p));
        if capacity == 0.0 {
            return direction;
        }
        for axis in 0..3 {
            let mut a = p;
            let mut b = p;
            a[axis] -= 1;
            b[axis] += 1;
            let (left, right) = (change(a), change(b));
            if left * right < 0.0 {
                let overlap = left.abs().min(right.abs());
                direction[axis] = right.signum() * overlap;
                volume += overlap;
            }
        }
        let scale = capacity / volume.max(capacity);
        return direction.map(|v| v * scale / 32.0);
    }
    for axis in 0..3 {
        for sign in [-1, 1] {
            let mut q = p;
            q[axis] += sign;
            let there = change(q);
            if here * there < 0.0 {
                let overlap = here.abs().min(there.abs());
                direction[axis] += f64::from(sign) * there.signum() * overlap;
                volume += overlap;
            }
        }
    }
    let scale = here.abs() / volume.max(here.abs());
    // Eight units moving by a block during one solver interval is 0.25 blocks/tick.
    direction.map(|v| v * scale / 32.0)
}

#[derive(Default)]
struct Contact {
    fraction: f64,
    velocity: [f64; 3],
}

// Sample at the body's centre line. An adjacent water cell outside the dry
// bank must never accelerate someone walking next to the channel.
fn contact(water: &Water, previous: &Water, bounds: [[f64; 3]; 2]) -> Option<Contact> {
    let [min, max] = bounds;
    if !(0..3).all(|i| min[i].is_finite() && max[i].is_finite() && min[i] < max[i]) {
        return None;
    }
    let x = ((min[0] + max[0]) * 0.5).floor() as i32;
    let z = ((min[2] + max[2]) * 0.5).floor() as i32;
    let mut wet = Contact::default();
    let height = (max[1] - min[1]).min(4.0);
    let bottom = min[1];
    let top = bottom + height;
    for y in bottom.floor() as i32..top.ceil() as i32 {
        let p = [x, y, z];
        let n = units(water, p);
        if n == 0 {
            continue;
        }
        // Vanilla water's exposed surface is n/9 above its block base. An
        // unbroken column has no air gap between two filled blocks.
        let depth = if n == 8 && units(water, [x, y + 1, z]) > 0 {
            1.0
        } else {
            f64::from(n) / 9.0
        };
        let overlap = top.min(f64::from(y) + depth) - bottom.max(f64::from(y));
        if overlap <= 0.0 {
            continue;
        }
        let share = overlap / height;
        wet.fraction += share;
        if !previous.is_empty() {
            for (v, flow) in wet.velocity.iter_mut().zip(transfer(water, previous, p)) {
                *v += flow * share;
            }
        }
    }
    (wet.fraction > 0.0).then_some(wet)
}

enum Body {
    Boat,
    Swimmer,
    Drop(f64),
}

// Relative game-material density classes. Unknown and modded drops retain
// their normal vertical motion. Count scales displaced volume and mass alike.
fn density(id: &str) -> f64 {
    let Some(path) = id.strip_prefix("minecraft:") else {
        return 1.0;
    };
    match path {
        "feather" | "paper" | "wheat" | "dried_kelp" => 0.2,
        "stick" | "bamboo" | "bowl" | "apple" => 0.55,
        "sand" | "red_sand" | "gravel" | "clay_ball" | "brick" => 1.7,
        "stone" | "cobblestone" | "granite" | "andesite" | "diorite" | "deepslate" | "obsidian"
        | "flint" | "diamond" | "emerald" => 2.6,
        "iron_block" | "copper_block" | "gold_block" | "anvil" | "gold_nugget" | "iron_nugget"
        | "copper_nugget" => 7.8,
        _ if path.ends_with("_ingot") => 7.8,
        _ if path.ends_with("_wool") || path.ends_with("_leaves") => 0.25,
        _ if path.ends_with("_planks")
            || path.ends_with("_log")
            || path.ends_with("_wood")
            || path.ends_with("_boat")
            || path.ends_with("_raft") =>
        {
            0.6
        }
        _ => 1.0,
    }
}

fn body(host: &dyn ServerHost, e: EntityRef) -> Option<Body> {
    if let Some(item) = host.item_entity(e) {
        return Some(Body::Drop(density(&item.stack(host)?.item().id(host))));
    }
    let id = e.kind(host)?.id(host);
    if id.starts_with("minecraft:") && (id.ends_with("_boat") || id.ends_with("_raft")) {
        return Some(Body::Boat);
    }
    let living = host.living(e)?;
    if id == "minecraft:armor_stand"
        || living
            .player(host)
            .and_then(|p| p.abilities(host))
            .is_some_and(|a| a.flying)
    {
        return None;
    }
    Some(Body::Swimmer)
}

fn impulse(wet: Contact, body: Body, velocity: [f64; 3], options: u16) -> [f64; 3] {
    let mut delta = [0.0; 3];
    for axis in 0..3 {
        let target = wet.velocity[axis];
        let gate = if axis == 1 && target < 0.0 {
            UNDERTOW
        } else {
            CURRENTS
        };
        // Do not brake a player swimming faster downstream or amplify a
        // pre-existing launch. Only accelerate toward the observed current.
        if options & gate != 0 && (target - velocity[axis]) * target > 0.0 {
            delta[axis] =
                target.signum() * (target - velocity[axis]).abs().min(target.abs()) * 0.38;
        }
    }
    let vy = velocity[1];
    let lift = match body {
        Body::Boat if options & BOATS != 0 => {
            // Damped heave about a shallow draft. Never set rotation or unseat riders.
            (wet.fraction - 0.30) * 0.115 - vy * 0.30
        }
        Body::Drop(rho) if rho < 1.0 && options & FLOAT != 0 && vy < 0.10 => {
            ((wet.fraction - rho) * 0.10 - vy * 0.22).max(0.0)
        }
        Body::Drop(rho) if rho > 1.0 && options & SINK != 0 && vy > -0.16 => {
            -(wet.fraction * (1.0 - 1.0 / rho) * 0.105).min(vy + 0.16)
        }
        _ => 0.0,
    };
    delta[1] = (delta[1] + lift).clamp(-0.09, 0.09);
    delta
}

/// Run only after a successful region update, before replacing the previous
/// volume snapshot. The read-only maps contain wet cells of this region only.
pub fn apply(
    host: &mut dyn ServerHost,
    level: LevelRef,
    water: &Water,
    previous: &Water,
    options: u16,
) {
    if options == 0 || water.is_empty() {
        return;
    }
    let moving = !previous.is_empty() && options & (CURRENTS | UNDERTOW) != 0 && water != previous;
    if options & (BOATS | FLOAT | SINK) == 0 && !moving {
        return;
    }
    let still = Water::new();
    let previous = if moving { previous } else { &still };
    let mut lo = [i32::MAX; 3];
    let mut hi = [i32::MIN; 3];
    for p in water.keys() {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let Some(entities) = level.entities_in(host, lo.map(f64::from), hi.map(|v| f64::from(v) + 1.0))
    else {
        return;
    };
    if entities.is_empty() {
        return;
    }
    let start = if entities.len() > MAX_VISITS {
        (level.game_time(host).unwrap_or_default() as usize / 4).wrapping_mul(MAX_VISITS)
            % entities.len()
    } else {
        0
    };
    for e in entities[start..]
        .iter()
        .chain(&entities[..start])
        .copied()
        .take(MAX_VISITS)
    {
        let Some(bounds) = e.bounding_box(host) else {
            continue;
        };
        let Some(wet) = contact(water, previous, bounds) else {
            continue;
        };
        if e.is_passenger(host) == Some(true)
            || e.no_physics(host) == Some(true)
            || e.spectator(host) == Some(true)
        {
            continue;
        }
        let Some(body) = body(host, e) else { continue };
        let Some(v) = e.velocity(host).filter(|v| v.iter().all(|n| n.is_finite())) else {
            continue;
        };
        let delta = impulse(wet, body, v, options);
        if delta.iter().any(|d| d.abs() > 0.0001) {
            // The host may decline a stale handle or a locally controlled player.
            let _ = e.push(host, delta);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draining_basin_pushes_toward_the_new_water_only_while_it_moves() {
        let upstream = [0, 0, 0];
        let downstream = [1, 0, 0];
        let first = Water::from([(upstream, 8)]);
        let second = Water::from([(upstream, 5), (downstream, 3)]);
        for p in [upstream, downstream] {
            let [x, y, z] = transfer(&second, &first, p);
            assert!(x > 0.0 && y == 0.0 && z == 0.0);
            assert_eq!(transfer(&second, &second, p), [0.0; 3]);
        }
        let isolated = Water::from([([3, 0, 0], 3)]);
        assert_eq!(transfer(&isolated, &first, [3, 0, 0]), [0.0; 3]);
    }

    #[test]
    fn full_gate_transmits_a_current_but_a_wall_does_not() {
        let gate = [0, 0, 0];
        let mut first = Water::from([([-1, 0, 0], 8), (gate, 8)]);
        let mut second = Water::from([([-1, 0, 0], 5), (gate, 8), ([1, 0, 0], 3)]);
        assert!(transfer(&second, &first, gate)[0] > 0.0);
        first.remove(&gate);
        second.remove(&gate);
        assert_eq!(transfer(&second, &first, gate), [0.0; 3]);
    }

    #[test]
    fn dry_bank_and_entity_above_the_surface_are_unaffected() {
        let water = Water::from([([-1, -1, 0], 4)]);
        let bounds = [[-0.75, -0.53, 0.25], [-0.25, 0.47, 0.75]];
        assert!(contact(&water, &water, bounds).is_none());
        let bank = [[-0.05, -0.9, 0.25], [0.45, 0.1, 0.75]];
        assert!(contact(&water, &water, bank).is_none());
        let submerged = [[-0.75, -1.0, 0.25], [-0.25, 0.0, 0.75]];
        let wet = contact(&water, &water, submerged).unwrap();
        assert!(wet.fraction > 0.44 && wet.fraction < 0.45);
    }

    #[test]
    fn descending_current_needs_explicit_undertow_permission() {
        let above = Water::from([([0, 1, 0], 8)]);
        let below = Water::from([([0, 0, 0], 8)]);
        let swimmer = |flags| {
            let wet = contact(&below, &above, [[0.1, 0.0, 0.1], [0.9, 1.6, 0.9]]).unwrap();
            impulse(wet, Body::Swimmer, [0.0; 3], flags)
        };
        assert_eq!(swimmer(CURRENTS), [0.0; 3]);
        let down = swimmer(UNDERTOW)[1];
        assert!(down < 0.0 && down >= -0.09);
    }

    #[test]
    fn buoyancy_and_sinking_are_separately_switchable() {
        let vertical = |body, flags| {
            impulse(
                Contact {
                    fraction: 1.0,
                    ..Contact::default()
                },
                body,
                [0.0; 3],
                flags,
            )[1]
        };
        let wood = || Body::Drop(density("minecraft:oak_log"));
        let metal = || Body::Drop(density("minecraft:iron_ingot"));
        assert!(vertical(wood(), FLOAT) > 0.0);
        assert!(vertical(metal(), SINK) < 0.0);
        assert!(vertical(Body::Boat, BOATS) > 0.0);
        assert_eq!(vertical(wood(), SINK), 0.0);
        assert_eq!(vertical(metal(), FLOAT), 0.0);
        assert_eq!(vertical(Body::Boat, CURRENTS), 0.0);
        assert_eq!(
            vertical(Body::Drop(density("other:oak_log")), SINK | FLOAT),
            0.0
        );
    }
}
