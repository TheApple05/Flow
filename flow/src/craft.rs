//! Water inside a boat is held separately from the surface. The tank
//! belongs to a persistent entity UUID. Network IDs only last one session.
use crate::surf::{Column, Pool, UNIT, W, cell_at};
use crate::vessel::{self, Contact, Load, Support, Trim};
use mod_api::*;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub struct Boat {
    pub trim: Trim,
    pub tank: Column,
    pub cell: usize,
    pub net: Option<u32>,
    pub last: u64,
    pub cargo: f32,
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
    pub fn describe(&self, key: u128) -> String {
        let b = &self.boats[&key];
        let t = b.trim;
        let draft = Load {
            riders: t.riders,
            cargo: b.cargo,
            water: b.tank.mass,
        }
        .draft();
        format!(
            "Flow hull riders={} cargo={} water={} pitch={} roll={} slip={} inverted={} recovery={} draft_mm={} modes={}",
            t.riders,
            (b.cargo * 100.).round() as i32,
            b.tank.mass,
            t.pitch.to_degrees().round() as i32,
            t.roll.to_degrees().round() as i32,
            t.slip.to_degrees().round() as i32,
            t.inverted,
            t.recovering,
            (1000. * draft).round() as i32,
            self.options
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
    pub chest: bool,
    pub riders: u8,
    pub currents: bool,
}

pub fn drive(
    p: &mut Pool,
    h: &mut dyn ServerHost,
    e: EntityRef,
    hull: Hull,
) -> Option<(f32, [f64; 3])> {
    let key = e.known_uuid(h).or_else(|| e.uuid(h))?;
    if !p.fleet.boats.contains_key(&key) && p.fleet.boats.len() >= vessel::MAX {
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
    let points = anchors.map(|[ux, uz]| {
        let Some(i) = cell_at(ux, uz) else {
            return Support::default();
        };
        let c = p.cell[i];
        // Exclude the additional head of the hull itself. Supporting
        // the displacement twice would allow a boat to climb its own wake.
        let surface = c.bed as f32 + c.mass as f32 / UNIT as f32;
        Support {
            surface,
            flow: if hull.currents { c.velocity() } else { [0.; 2] },
            wet: c.mass >= UNIT / 32 && surface + 0.35 >= height && (c.bed as f32) < height + 0.55,
        }
    });
    let boat = p.fleet.boats.entry(key).or_default();
    if hull.chest && (boat.net != Some(e.id()) || (p.step + u64::from(e.id())).is_multiple_of(20)) {
        boat.cargo = cargo(e, h);
    }
    boat.net = Some(e.id());
    boat.cell = hull.center;
    boat.last = p.step;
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
        height,
        load,
        switches: p.fleet.options,
    });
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
        let [a, b] = anchors[k + 2];
        if let Some(i) = cell_at(a, b) {
            p.disturb(i, 0.46, [-fwd[0] * 1.6, -fwd[1] * 1.6]);
        }
    }
    let [dx, dz] = if hull.currents { r.lateral } else { [0.; 2] };
    Some((shape, [dx.into(), r.lift.into(), dz.into()]))
}
