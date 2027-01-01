//! Bounded server impulses for entities touching Flow water. Velocities are
//! blocks per game tick. Each call covers four game ticks of water changes.
use crate::world::Simulation;
use mod_api::{EntityRef, ExplosionKnockbackEvent, LevelRef, LivingBreatheEvent, ServerHost};
use std::collections::BTreeMap;

pub const CURRENTS: u16 = 1;
pub const BOATS: u16 = 2;
pub const FLOAT: u16 = 4;
pub const SINK: u16 = 8;
pub const UNDERTOW: u16 = 16;
pub const ROCKING: u16 = 128;
pub const CAPSIZE: u16 = 256;
pub const DROWNING: u16 = 512;
pub const PRESSURE: u16 = 1024;

type Pos = [i32; 3];
type Water = BTreeMap<Pos, u8>;
const MAX_VISITS: usize = 128;

mod current;
pub(crate) use current::Currents;

// Only the most recent four-tick interval, owned by this simulation.
#[derive(Default)]
pub struct Hazards(Vec<u128>);

fn units(water: &Water, p: Pos) -> u8 {
    water.get(&p).copied().unwrap_or_default()
}

// Sample the water touching a hull, never a separate pool above a dry gap.
// Heights are relative to the block containing the bottom of the boat.
fn surface(water: &Water, [x, y, z]: Pos) -> Option<f64> {
    let n = units(water, [x, y, z]);
    if n == 0 {
        let lower = units(water, [x, y - 1, z]);
        return (lower > 0).then_some(f64::from(lower) / 9.0 - 1.0);
    }
    let top = units(water, [x, y + 1, z]);
    Some(if n == 8 && top > 0 {
        1.0 + f64::from(top) / 9.0
    } else {
        f64::from(n) / 9.0
    })
}

#[derive(Default)]
struct Hull {
    sway: [f64; 3],
    steepness: f64,
}

// The stock boat's server handle accepts impulses but rejects set_rotation.
// Sample the moving pressure gradient at opposite edges and resolve it into
// side slip and heave. The current module turns unoccupied hulls separately.
fn hull(water: &Water, previous: &Water, [min, max]: [[f64; 3]; 2]) -> Hull {
    let mut motion = Hull::default();
    let mid = [
        ((min[0] + max[0]) * 0.5).floor() as i32,
        min[1].floor() as i32,
        ((min[2] + max[2]) * 0.5).floor() as i32,
    ];
    for axis in [0, 2] {
        let mut a = mid;
        let mut b = mid;
        a[axis] = (min[axis] + 0.04).floor() as i32;
        b[axis] = (max[axis] - 0.04).floor() as i32;
        if a == b {
            continue;
        }
        let (Some(left), Some(right), Some(old_left), Some(old_right)) = (
            surface(water, a),
            surface(water, b),
            surface(previous, a),
            surface(previous, b),
        ) else {
            continue;
        };
        let slope = left - right;
        let change = slope - (old_left - old_right);
        motion.sway[axis] = 0.045 * change.clamp(-1.0, 1.0);
        motion.sway[1] += 0.022 * ((left - old_left) + (right - old_right)).clamp(-1.0, 1.0);
        // The wave must be steep AND changing. A steady bank, a tiny ripple
        // or a boat in a stationary waterfall cannot eject its occupants.
        motion.steepness = motion.steepness.max(slope.abs().min(change.abs()));
    }
    motion
}

fn enabled(sim: &Simulation, effect: u16) -> bool {
    !sim.waiting
        && !sim.fault
        && sim
            .region
            .as_ref()
            .is_some_and(|r| r.enabled && r.effects & effect != 0)
}

fn immersed(water: &Water, at: [f64; 3]) -> bool {
    if at.iter().any(|x| !x.is_finite() || x.abs() > 30_000_000.0) {
        return false;
    }
    let p = at.map(|x| x.floor() as i32);
    surface(water, p).is_some_and(|top| at[1] - f64::from(p[1]) < top)
}

/// Increase air consumption only on vanilla consumption ticks for swimmers
/// caught in a strong current. Keep breathing, enchantments and damage under
/// control of the engine. Never write the player's air counter directly.
pub fn breathe(h: &dyn ServerHost, event: &mut LivingBreatheEvent, sim: &Simulation) {
    if !event.can_breathe
        && event.consume == 1
        && !sim.hazards.0.is_empty()
        && enabled(sim, DROWNING)
        && h.dimension() == "minecraft:overworld"
        && let Some(player) = event.entity.player(h)
        && sim.hazards.0.contains(&player.uuid())
        && player
            .abilities(h)
            .is_some_and(|a| !a.flying && !a.invulnerable)
        && player
            .entity()
            .eye_position(h)
            .is_some_and(|p| immersed(&sim.last, p))
    {
        event.consume = 2;
    }
}

// Follow the segment from explosion to target through contiguous wet cells,
// visiting one face at a time. Eight blocks is at most 24 axis crossings.
// The vanilla impulse already incorporates entity exposure and resistance.
fn transmission(water: &Water, from: [f64; 3], to: [f64; 3]) -> f64 {
    if !immersed(water, from) || !immersed(water, to) {
        return 0.0;
    }
    let d = [0, 1, 2].map(|i| to[i] - from[i]);
    let distance = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    if distance >= 8.0 {
        return 0.0;
    }
    let mut p = from.map(|v| v.floor() as i32);
    let end = to.map(|v| v.floor() as i32);
    let mut entered = 0.0;
    for _ in 0..24 {
        let mut t = 1.0;
        let mut axis = 0;
        for i in 0..3 {
            if p[i] != end[i] {
                let boundary = p[i] + i32::from(d[i] > 0.0);
                let crossing = (f64::from(boundary) - from[i]) / d[i];
                if crossing <= t {
                    t = crossing;
                    axis = i;
                }
            }
        }
        // Both ends of this piece of the ray must be submerged. A shallow
        // puddle connecting two pools cannot transmit a blast above its top.
        let high = from[1] + d[1] * if d[1] > 0.0 { t } else { entered };
        if surface(water, p).is_none_or(|top| high > f64::from(p[1]) + top + 1e-8) {
            return 0.0;
        }
        if p == end {
            return 1.0 - distance / 8.0;
        }
        entered = t;
        p[axis] += if d[axis] > 0.0 { 1 } else { -1 };
    }
    0.0
}

fn amplify(v: &mut [f64; 3], gain: f64) {
    let speed = v.iter().map(|n| n * n).sum::<f64>().sqrt();
    if speed.is_finite() && speed > 0.0 {
        let factor = 1.0 + (0.4 * gain).min(0.08 / speed);
        for axis in v {
            *axis *= factor;
        }
    }
}

/// Modify only a knockback the host is already applying. Do not add damage
/// or restore zero knockback suppressed by the game or another mod.
pub fn pressure(h: &dyn ServerHost, e: &mut ExplosionKnockbackEvent<'_>, sim: &Simulation) {
    if e.dimension != "minecraft:overworld"
        || !enabled(sim, PRESSURE)
        || !immersed(&sim.last, e.center)
    {
        return;
    }
    let target = match e.entity {
        Some(id) => h.entity(id),
        None => h.players().acting_player().map(|p| p.entity()),
    };
    let Some(target) = target else {
        return;
    };
    if target.spectator(h) == Some(true)
        || target.no_physics(h) == Some(true)
        || h.living(target)
            .and_then(|l| l.player(h))
            .and_then(|player| player.abilities(h))
            .is_some_and(|a| a.flying || a.invulnerable)
    {
        return;
    }
    let Some([lo, hi]) = target.bounding_box(h) else {
        return;
    };
    let center = [0, 1, 2].map(|i| (lo[i] + hi[i]) * 0.5);
    amplify(
        e.knockback_velocity,
        transmission(&sim.last, e.center, center),
    );
}

// Pressure through a distant pipe, apertures and surge fronts can transfer
// volume outside the face sweep. Only infer these from matching changes
// where the solver did not already report movement.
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

impl Contact {
    // The inferred motion is weighted by the immersed share of the body.
    // Require at least two blocks per second while mostly under water.
    fn hazardous(&self) -> bool {
        self.fraction > 0.75
            && self.velocity.iter().map(|speed| speed * speed).sum::<f64>() >= 0.10 * 0.10
    }
}

// Sample at the body's centre line. An adjacent water cell outside the dry
// bank must never accelerate someone walking next to the channel.
fn sample(
    water: &Water,
    previous: &Water,
    currents: &Currents<'_>,
    bounds: [[f64; 3]; 2],
) -> Option<Contact> {
    let [min, max] = bounds;
    if !(0..3)
        .all(|i| min[i].abs() <= 30_000_000.0 && max[i].abs() <= 30_000_000.0 && min[i] < max[i])
    {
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
        if !previous.is_empty() || currents.moving() {
            let velocity = currents
                .velocity(p, water, previous)
                .unwrap_or_else(|| transfer(water, previous, p));
            for (v, flow) in wet.velocity.iter_mut().zip(velocity) {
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
pub(crate) fn density(id: &str) -> f64 {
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
    currents: &Currents<'_>,
    options: u16,
    hazards: &mut Hazards,
) {
    hazards.0.clear();
    if options == 0 || water.is_empty() {
        return;
    }
    let moving = currents.moving()
        || (!previous.is_empty()
            && options & (CURRENTS | UNDERTOW | ROCKING | CAPSIZE | DROWNING) != 0
            && water != previous);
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
        let Some(wet) = sample(water, previous, currents, bounds) else {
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
        if options & DROWNING != 0
            && matches!(body, Body::Swimmer)
            && wet.hazardous()
            && let Some(player) = host.living(e).and_then(|living| living.player(host))
        {
            hazards.0.push(player.uuid());
        }
        if matches!(body, Body::Boat) {
            currents.steer(host, e, bounds, v, water, previous);
        }
        let boat = moving && matches!(body, Body::Boat) && options & (ROCKING | CAPSIZE) != 0;
        let mut delta = impulse(wet, body, v, options);
        if boat {
            let motion = hull(water, previous, bounds);
            if options & ROCKING != 0 {
                for i in 0..3 {
                    if v[i].abs() < 0.35 || motion.sway[i] * v[i] <= 0.0 {
                        delta[i] = (delta[i] + motion.sway[i]).clamp(-0.10, 0.10);
                    }
                }
            }
            // The stock API permits rider ejection, not hull inversion.
            if options & CAPSIZE != 0
                && motion.steepness >= 0.75
                && e.is_vehicle(host) == Some(true)
            {
                let _ = e.eject_passengers(host);
            }
        }
        if delta.iter().any(|d| d.abs() > 0.0001) {
            // The host may decline a stale handle or a locally controlled player.
            let _ = e.push(host, delta);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(water: &Water, previous: &Water, bounds: [[f64; 3]; 2]) -> Option<Contact> {
        sample(water, previous, &Currents::default(), bounds)
    }

    #[test]
    fn a_crossing_crest_rocks_the_hull_but_still_water_and_dry_banks_do_not() {
        let hull_bounds = [[-0.3, 0.3, 0.1], [1.3, 0.9, 0.9]];
        let flat = Water::from([([-1, 0, 0], 4), ([0, 0, 0], 4), ([1, 0, 0], 4)]);
        let wave = Water::from([([-1, 0, 0], 8), ([0, 0, 0], 4), ([1, 0, 0], 1)]);
        let rise = hull(&wave, &flat, hull_bounds);
        assert!(rise.sway[0] > 0.0 && rise.steepness >= 0.75);
        assert!(hull(&flat, &wave, hull_bounds).sway[0] < 0.0);
        let steady = hull(&wave, &wave, hull_bounds);
        assert_eq!(steady.sway, [0.0; 3]);
        assert_eq!(steady.steepness, 0.0);
        let mut bank = wave.clone();
        bank.remove(&[1, 0, 0]);
        assert_eq!(hull(&bank, &flat, hull_bounds).sway, [0.0; 3]);
    }

    #[test]
    fn pressure_is_attenuated_in_water_and_blocked_by_a_dry_voxel() {
        let mut water = (-2..=7).map(|x| ([x, 0, 0], 8)).collect::<Water>();
        let start = [-1.8, 0.3, 0.5];
        let near = transmission(&water, start, [-0.8, 0.3, 0.5]);
        let far = transmission(&water, start, [3.2, 0.3, 0.5]);
        assert!(near > far && far > 0.0);
        assert_eq!(transmission(&water, start, [7.0, 0.3, 0.5]), 0.0);
        water.insert([0, 0, 0], 1);
        assert_eq!(transmission(&water, start, [3.2, 0.3, 0.5]), 0.0);
        assert!(transmission(&water, [-1.8, 0.05, 0.5], [3.2, 0.05, 0.5]) > 0.0);
        water.remove(&[0, 0, 0]);
        assert_eq!(transmission(&water, start, [3.2, 0.3, 0.5]), 0.0);
        assert_eq!(transmission(&water, [f64::NAN, 0.0, 0.0], start), 0.0);
    }

    #[test]
    fn wading_and_still_pools_do_not_trigger_the_breath_penalty() {
        let from = Water::from([([-1, 0, 0], 8), ([-1, 1, 0], 8)]);
        let to = Water::from([([0, 0, 0], 8), ([0, 1, 0], 8)]);
        let submerged = [[0.2, 0.0, 0.2], [0.8, 1.8, 0.8]];
        assert!(contact(&to, &from, submerged).unwrap().hazardous());
        assert!(!contact(&to, &to, submerged).unwrap().hazardous());
        let wading = [[0.2, 1.0, 0.2], [0.8, 2.8, 0.8]];
        assert!(!contact(&to, &from, wading).unwrap().hazardous());
    }

    #[test]
    fn blast_increment_is_capped_and_respects_zero_knockback() {
        let mut v = [0.0; 3];
        amplify(&mut v, 1.0);
        assert_eq!(v, [0.0; 3]);
        let mut v = [0.6, -0.8, 0.0];
        amplify(&mut v, 1.0);
        assert!((v[0] - 0.648).abs() < 1e-9 && (v[1] + 0.864).abs() < 1e-9);
    }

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
