//! Water inside a boat is held separately from the surface. The tank
//! belongs to a persistent entity UUID. Network IDs only last one session.
use crate::surf::{Column, Pool, UNIT, W, cell_at};
use crate::vessel::{self, Contact, Load, Support, Trim};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};

// The server receives PlayerInput on changes, including the release.
// Keep only active directions in memory. Treat a passenger's directions
// independently of the driver. No input goes on the wire or into saves.
#[derive(Clone, Default)]
pub(crate) struct Paddlers(BTreeSet<u128>);

impl Paddlers {
    pub fn input(&mut self, player: u128, flags: i32) {
        // Opposite keys cancel on each axis. Jump, sneak and sprint
        // alone cannot turn an oar.
        if matches!(flags & 3, 1 | 2) || matches!(flags & 12, 4 | 8) {
            self.0.insert(player);
        } else {
            self.0.remove(&player);
        }
    }
    fn speed(&self, player: Option<u128>, travel: [f32; 2]) -> f32 {
        if player.is_some_and(|id| self.0.contains(&id)) {
            travel[0].hypot(travel[1])
        } else {
            0.
        }
    }
}

#[derive(Clone, Default)]
pub struct Boat {
    pub trim: Trim,
    pub tank: Column,
    pub cell: usize,
    pub net: Option<u32>,
    pub last: u64,
    pub cargo: f32,
    // Local diagnostics only. Recomputed at contact after load.
    pub wet: u8,
    pub beam_mm: i32,
    pub heel_permille: i32,
    // Only used for surface contact. A network driver moves by position
    // packets, while Horizon deliberately keeps the hull velocity at zero.
    // Never write this displacement back to the boat or its buoyancy.
    pub(super) helm: Option<(u32, [f32; 2])>,
    pub strokes: u32,
}

impl Boat {
    fn advance(&mut self, now: u64, id: u32, driver: Option<u32>, at: [f32; 2]) -> [f32; 2] {
        let from = self.helm;
        self.helm = driver.map(|rider| (rider, at));
        let continuous = self.net == Some(id) && self.last.checked_add(1) == Some(now);
        self.net = Some(id);
        self.last = now;
        if continuous
            && let Some((old, p)) = from
            && Some(old) == driver
        {
            let dx = at[0] - p[0];
            let dz = at[1] - p[1];
            // At 20 Hz, a correction over a block in one step is not a
            // rowing stroke. The accepted position still seeds the next step.
            if dx * dx + dz * dz <= 1. {
                return [dx, dz];
            }
        }
        [0.; 2]
    }
}

#[derive(Clone)]
pub struct Fleet {
    pub options: u8,
    pub boats: BTreeMap<u128, Boat>,
    pub announced: bool,
}

impl Default for Fleet {
    fn default() -> Self {
        Self {
            options: vessel::ROCK,
            boats: BTreeMap::new(),
            announced: false,
        }
    }
}

impl Fleet {
    pub fn saved(&self) -> bool {
        self.options != vessel::ROCK || !self.boats.is_empty()
    }
    pub fn stored(&self) -> i64 {
        self.boats.values().map(|b| i64::from(b.tank.mass)).sum()
    }
    pub fn inverted(&self, id: u128) -> bool {
        self.boats
            .get(&id)
            .is_some_and(|b| b.trim.inverted || b.trim.recovering)
    }
    pub fn closest(&self, i: usize) -> Option<u128> {
        self.boats
            .iter()
            .filter_map(|(&key, b)| {
                let d = (i % W).abs_diff(b.cell % W).pow(2) + (i / W).abs_diff(b.cell / W).pow(2);
                (d <= 16).then_some((d, key))
            })
            .min()
            .map(|(_, key)| key)
    }
    pub fn describe(&self, key: u128, now: u64) -> String {
        let b = &self.boats[&key];
        let t = b.trim;
        let draft = Load {
            riders: t.riders,
            cargo: b.cargo,
            water: b.tank.mass,
        }
        .draft();
        format!(
            "Flow hull riders={} cargo={} water={} pitch={} roll={} slip={} inverted={} recovery={} draft_mm={} modes={} wet={} beam_mm={} heel_permille={} age={} strokes={} oar_mrad={}",
            t.riders,
            (b.cargo * 100.).round() as i32,
            b.tank.mass,
            t.pitch.to_degrees().round() as i32,
            t.roll.to_degrees().round() as i32,
            t.slip.to_degrees().round() as i32,
            t.inverted,
            t.recovering,
            (1000. * draft).round() as i32,
            self.options,
            b.wet,
            b.beam_mm,
            b.heel_permille,
            now.saturating_sub(b.last),
            b.strokes,
            (t.rowing * 1000.).round() as i32
        )
    }
    pub fn switch(&mut self, name: &str, on: bool) -> bool {
        let bit = match name {
            "rocking" => vessel::ROCK,
            "capsize" => vessel::CAPSIZE,
            "flooding" => vessel::FLOOD,
            "sinking" => vessel::SINK,
            _ => return false,
        };
        if on {
            self.options |= bit;
        } else {
            self.options &= !bit;
        }
        if !on && bit == vessel::CAPSIZE {
            for b in self.boats.values_mut().filter(|b| b.trim.inverted) {
                b.trim.right();
            }
        }
        true
    }
}

fn exchange(src: &mut Column, dst: &mut Column, limit: i32) {
    let n = limit.min(src.mass);
    if n > 0 {
        let fresh = src.take(n);
        dst.receive(n, fresh, 0.7, src.mix);
    }
}

fn return_water(cells: &mut [Column], b: &mut Boat, amount: i32) {
    // Use a neighboring cell if a newly placed block fills the old berth.
    for j in std::iter::once(b.cell).chain(crate::surf::around(b.cell)) {
        let c = &mut cells[j];
        let room = (crate::surf::MAX_BED - c.bed) * UNIT - c.mass;
        if room > 0 {
            exchange(&mut b.tank, c, amount.min(room));
            return;
        }
    }
}

impl Pool {
    /// If the last berth is blocked, keep the displaced water until an
    /// opening exists. Missing chunks never run this part of the simulation.
    pub fn leave_boats(&mut self) {
        self.fleet.boats.retain(|_, b| {
            if self.step.saturating_sub(b.last) < 4 {
                return true;
            }
            b.net = None;
            return_water(&mut self.cell, b, vessel::CAPACITY);
            b.tank.mass > 0
        })
    }
}

fn cargo(e: EntityRef, h: &mut dyn ServerHost) -> f32 {
    let Some(slots) = e.capability(h, &ENTITY_ITEMS, ()) else {
        return 0.10;
    };
    let count = slots.size(h).min(27);
    let mut load = 0.;
    for i in 0..count {
        let amount = slots.amount(h, i).min(64);
        if amount > 0 {
            let density = slots
                .resource(h, i)
                .map_or(1., |r| crate::forces::density(&r.item().id(h)) as f32);
            load += (amount as f32 / 64.) * density.clamp(0.35, 3.);
        }
    }
    (0.10 + 0.90 * load / count.max(1) as f32).min(1.)
}

pub struct Hull {
    pub at: [f32; 3],
    pub motion: [f32; 3],
    pub center: usize,
    pub submerged: bool,
    pub chest: bool,
    pub riders: u8,
    pub currents: bool,
}

impl Hull {
    /// A broadside can leave the keel in a trough with one rail still
    /// supported. A hull already in the pool can also be thrown clear of
    /// the surface. Keep its UUID and ballast during a short flight.
    fn supports(
        &self,
        cells: &[Column],
        anchors: [[f32; 2]; 4],
        known: bool,
    ) -> Option<[Support; 4]> {
        let height = self.at[1];
        let sample = |i: usize| {
            let c = cells[i];
            // Never count our own displacement as additional support.
            let surface = c.bed as f32 + c.mass as f32 / UNIT as f32;
            let water = c.mass >= UNIT / 32 && (c.bed as f32) < height + 0.55;
            let near = water && surface + 2.5 >= height;
            (
                Support {
                    surface,
                    flow: if self.currents { c.velocity() } else { [0.; 2] },
                    wet: water && surface + 0.35 >= height,
                },
                near,
            )
        };
        let mut retain = self.submerged || (known && sample(self.center).1);
        let points = anchors.map(|[x, z]| {
            let Some(i) = cell_at(x, z) else {
                return Support::default();
            };
            let (p, near) = sample(i);
            retain |= p.wet || (known && near);
            p
        });
        retain.then_some(points)
    }
}

#[derive(Clone, Copy)]
pub struct Drive {
    pub shape: f32,
    pub push: [f64; 3],
    pub support_driver: bool,
    pub travel: [f32; 2],
}

pub fn drive(
    p: &mut Pool,
    h: &mut dyn ServerHost,
    e: EntityRef,
    hull: Hull,
    paddlers: &Paddlers,
) -> Option<Drive> {
    let key = e.known_uuid(h).or_else(|| e.uuid(h))?;
    let known = p.fleet.boats.contains_key(&key);
    if !known && p.fleet.boats.len() >= vessel::MAX {
        return None;
    }
    let [x, height, z] = hull.at;
    let [yaw, _] = e.rotation(h)?;
    if !yaw.is_finite() {
        return None;
    }
    let (s, c) = yaw.to_radians().sin_cos();
    let fwd = [-s, c];
    let anchors = vessel::stations([x, z], fwd);
    let points = hull.supports(&p.cell, anchors, known)?;
    let boat = p.fleet.boats.entry(key).or_default();
    if hull.chest && (boat.net != Some(e.id()) || (p.step + u64::from(e.id())).is_multiple_of(20)) {
        boat.cargo = cargo(e, h);
    }
    let driver = if hull.riders == 0 {
        None
    } else {
        e.controlling_passenger(h)
    };
    let travel = boat.advance(p.step, e.id(), driver.map(|p| p.entity().id()), [x, z]);
    let pilot = driver.and_then(|p| p.player(h)).map(|p| p.uuid());
    boat.cell = hull.center;
    let load = Load {
        riders: hull.riders,
        cargo: boat.cargo,
        water: boat.tank.mass,
    };
    let shape = load.fullness();
    let r = boat.trim.step(Contact {
        points,
        forward: fwd,
        velocity: hull.motion,
        pilot_speed: paddlers.speed(pilot, travel),
        height,
        load,
        switches: p.fleet.options,
    });
    boat.wet = r.wet;
    boat.beam_mm = r.beam_mm;
    boat.heel_permille = r.heel_permille;
    if r.eject {
        let _ = e.eject_passengers(h);
    }
    if r.fill > 0 {
        let j = points
            .iter()
            .enumerate()
            .filter(|(_, s)| s.wet)
            .max_by(|(_, a), (_, b)| a.surface.total_cmp(&b.surface))
            .and_then(|(k, _)| cell_at(anchors[k][0], anchors[k][1]))
            .unwrap_or(hull.center);
        exchange(&mut p.cell[j], &mut boat.tank, r.fill);
    }
    if r.bail > 0 {
        return_water(&mut p.cell, boat, r.bail);
    }
    if let Some(k) = r.stroke {
        let [a, b] = vessel::blade([x, z], fwd, k);
        if let Some(i) = cell_at(a, b)
            && vessel::touches(
                p.cell[i].mass as f32 / UNIT as f32,
                p.cell[i].altitude() - height,
            )
        {
            boat.strokes = boat.strokes.saturating_add(1);
            p.disturb(i, 0.46, [-fwd[0] * 1.6, -fwd[1] * 1.6]);
        }
    }
    let [dx, dz] = if hull.currents { r.lateral } else { [0.; 2] };
    Some(Drive {
        shape,
        push: [dx.into(), r.lift.into(), dz.into()],
        support_driver: r.support_driver && driver.is_some(),
        travel,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passenger_drift_or_released_key_cannot_row_the_boat() {
        let mut keys = Paddlers::default();
        let travel = [0., 0.19];
        keys.input(17, 1);
        assert_eq!(keys.speed(None, travel), 0.);
        assert_eq!(keys.speed(Some(7), travel), 0.);
        for input in [1, 2, 4, 8, 9, 0x41] {
            keys.input(7, input);
            assert_eq!(keys.speed(Some(7), travel), 0.19);
            assert_eq!(keys.speed(Some(7), [0.; 2]), 0.);
            keys.input(7, 0);
            assert_eq!(keys.speed(Some(7), travel), 0.);
        }
        for input in [3, 12, 15, 16, 32, 64] {
            keys.input(7, input);
            assert_eq!(keys.speed(Some(7), travel), 0.);
        }
        assert_eq!(keys.speed(Some(17), travel), 0.19);
    }
    #[test]
    fn accepted_travel_requires_one_continuous_driver_and_two_close_samples() {
        let mut b = Boat::default();
        let idle = [0.; 2];
        assert_eq!(b.advance(5, 13, Some(3), [4., 1.]), idle);
        assert_eq!(b.advance(6, 13, Some(3), [4., 1.125]), [0., 0.125]);
        assert_eq!(b.advance(7, 13, Some(3), [4., 1.125]), idle);
        assert_eq!(b.advance(9, 13, Some(3), [4., 1.25]), idle);
        assert_eq!(b.advance(10, 13, Some(4), [4., 1.5]), idle);
        assert_eq!(b.advance(11, 14, Some(4), [4., 1.75]), idle);
        assert_eq!(b.advance(12, 14, Some(4), [27., 18.]), idle);
        assert_eq!(b.advance(13, 14, Some(4), [26.75, 18.]), [-0.25, 0.]);
        assert_eq!(b.advance(14, 14, None, [26.5, 18.]), idle);
        assert_eq!(b.advance(15, 14, Some(4), [26.25, 18.]), idle);
        assert_eq!(b.advance(16, 14, Some(4), [f32::NAN, 17.]), idle);
    }

    #[test]
    fn dry_keel_with_a_wet_rail_and_a_jump_over_the_crest() {
        let mut cells = vec![Column::default(); crate::surf::N];
        let mut hull = Hull {
            at: [5.5, 0.9, 7.5],
            center: cell_at(5.5, 7.5).unwrap(),
            motion: [0.; 3],
            submerged: false,
            chest: false,
            riders: 0,
            currents: true,
        };
        let anchors = vessel::stations([5.5, 7.5], [0., 1.]);
        let [u, v] = anchors[1];
        let rail = cell_at(u, v).unwrap();
        assert_ne!(rail, hull.center);
        cells[rail].mass = UNIT;
        cells[rail].occupied = 0.8;
        let support = hull.supports(&cells, anchors, false).unwrap();
        assert_eq!(support.map(|s| s.wet), [false, true, false, false]);
        assert_eq!(support[1].surface, 1.);
        hull.at[1] = 2.;
        assert!(hull.supports(&cells, anchors, false).is_none());
        let flight = hull.supports(&cells, anchors, true).unwrap();
        assert!(flight.iter().all(|s| !s.wet));
        hull.at[1] = 4.;
        assert!(hull.supports(&cells, anchors, true).is_none());
        cells[rail].mass = 0;
        hull.at[1] = 0.1;
        assert!(hull.supports(&cells, anchors, true).is_none());
    }
}
