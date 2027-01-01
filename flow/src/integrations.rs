//! Implementation behind the public, side-specific v1 contracts.
use crate::{
    api::{Body, FlowV1, OPTICS, PHASES, Sample, Step, WATER},
    hydraulics::Pos,
    shore::Shore,
    surf::{DT, H, UNIT, W},
    world::Simulation,
};
use mod_api::*;
use std::sync::{Arc, Mutex};

struct Service(Arc<Mutex<Simulation>>);

pub fn register(r: &mut dyn Registrar, s: Arc<Mutex<Simulation>>) {
    let c = s.clone();
    r.declare_service(&crate::api::CHEMISTRY);
    r.provide_service(&crate::api::CHEMISTRY, move || Box::new(Service(c.clone())));
    r.declare_service(&WATER);
    r.provide_service(&WATER, move || Box::new(Service(s.clone())));
    OPTICS.declare_hook(r);
    PHASES.declare_hook(r);
}
fn eligible(s: &Simulation) -> bool {
    s.policy.extensions
        && s.policy.mode.physical()
        && !s.fault
        && s.shore
            .as_ref()
            .is_some_and(|a| a.available() && a.requests < 64)
}
fn basin(s: &Simulation, p: Pos) -> Option<Sample> {
    if let Some(a) = &s.shore
        && a.contains(p)
    {
        let c = a.pool.cell[a.local(p)?];
        let top = c.altitude() + a.origin[1] as f32;
        let [u, v] = c.velocity();
        return Some(Sample {
            tick: a.pool.step,
            height: top,
            depth: c.mass as f32 / UNIT as f32,
            head: (top - p[1] as f32).clamp(0., c.mass as f32 / UNIT as f32),
            velocity: [u, 0., v],
            fresh: c.fresh_fraction(),
            sediment: c.mix.sediment(),
            air: c.foam,
            loaded: a.available(),
            ..Default::default()
        });
    }
    if let Some(r) = s.region.as_ref().filter(|r| r.enabled && r.contains(p)) {
        let [x, y, z] = p;
        let amount = |x, y, z| s.last.get(&[x, y, z]).copied().unwrap_or(0) as f32 / 8.;
        let mut top = y;
        let mut low = y;
        let wet = amount(x, y, z) > 0.;
        if wet {
            while top < r.max[1] && amount(x, top, z) == 1. && amount(x, top + 1, z) > 0. {
                top += 1;
            }
            while low > r.min[1] && amount(x, low - 1, z) == 1. {
                low -= 1;
            }
        }
        let height = top as f32 + amount(x, top, z);
        let face = |a: Pos| {
            if s.basin.open.contains(&a) {
                amount(a[0], a[1], a[2])
            } else {
                amount(x, y, z)
            }
        };
        let velocity = if wet {
            [
                (face([x - 1, y, z]) - face([x + 1, y, z])) * 2.5,
                (face([x, y - 1, z]) - 1.) * 5.,
                (face([x, y, z - 1]) - face([x, y, z + 1])) * 2.5,
            ]
        } else {
            [0.; 3]
        };
        return Some(Sample {
            tick: s.ticks,
            height,
            depth: height - low as f32,
            head: height - y as f32,
            fresh: if wet && !r.sources.values().any(|n| *n == 0) {
                1.
            } else {
                0.
            },
            velocity,
            loaded: s.basin.base.is_none() && !s.waiting && !s.basin.open.is_empty(),
            ..Default::default()
        });
    }
    s.other.as_deref().and_then(|other| basin(other, p))
}
fn local(hull: &Body, origin: Pos) -> Option<([f32; 3], [f32; 3])> {
    if !hull.occupancy.is_finite()
        || !(0.01..=1.).contains(&hull.occupancy)
        || !hull
            .velocity
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 64.)
    {
        return None;
    }
    let convert = |p: [f64; 3]| std::array::from_fn(|i| (p[i] - f64::from(origin[i])) as f32);
    let lo: [f32; 3] = convert(hull.lo);
    let hi: [f32; 3] = convert(hull.hi);
    if !(0..3).all(|k| {
        (0.001..=24.).contains(&(hi[k] - lo[k]))
            && lo[k] < [W as f32, 10., H as f32][k]
            && hi[k] > [0., -8., 0.][k]
    }) {
        return None;
    }
    Some((lo, hi))
}
impl Service {
    fn apply<T: Default>(&self, act: impl FnOnce(&mut Shore) -> T) -> T {
        let Ok(mut s) = self.0.try_lock() else {
            return T::default();
        };
        if !eligible(&s) {
            return T::default();
        }
        let Some(shore) = s.shore.as_mut() else {
            return T::default();
        };
        shore.requests += 1;
        act(shore)
    }
}
impl crate::api::CompositionV1 for Service {
    fn composition(&self, _: &mut dyn ServerHost, p: Pos) -> Option<crate::api::Composition> {
        let state = self.0.try_lock().ok()?;
        let a = state.shore.as_ref()?;
        if state.fault || !a.available() || !a.contains(p) {
            return None;
        }
        let c = a.pool.cell[a.local(p)?];
        if c.mass == 0 {
            return None;
        }
        let w = c.mix;
        Some(crate::api::Composition {
            tick: a.pool.step,
            celsius: w.celsius,
            fresh: c.fresh_fraction(),
            minerals: w.minerals,
            dissolved: w.dissolved,
            organic: w.organic,
            pollution: w.pollution,
            still: w.still,
            algae: w.algae,
            silt: w.silt,
            mud: w.mud,
        })
    }
}
impl FlowV1 for Service {
    fn sample(&self, h: &mut dyn ServerHost, p: Pos) -> Option<Sample> {
        let mut data = {
            let state = self.0.try_lock().ok()?;
            if state.fault {
                return None;
            }
            basin(&state, p)?
        };
        let level = h.level("minecraft:overworld")?;
        if data.loaded {
            data.temperature = level.temperature_at(h, p).filter(|v| v.is_finite());
        }
        (data.rain, data.thunder) = level.weather(h).unwrap_or_default();
        Some(data)
    }
    fn permits_changes(&self, _: &mut dyn ServerHost) -> bool {
        self.0.try_lock().is_ok_and(|s| eligible(&s))
    }
    fn transfer(
        &self,
        _: &mut dyn ServerHost,
        from: Option<Pos>,
        to: Option<Pos>,
        units: u32,
    ) -> u32 {
        self.apply(|s| {
            let a = from.and_then(|p| s.local(p));
            let b = to.and_then(|p| s.local(p));
            if a.is_some() != from.is_some() || b.is_some() != to.is_some() {
                return 0;
            }
            s.pool.pump(a, b, units)
        })
    }
    fn stir(&self, _: &mut dyn ServerHost, pos: Pos, impulse: [f32; 2]) -> bool {
        self.apply(|s| {
            let Some(i) = s.local(pos) else { return false };
            let v = impulse[0].hypot(impulse[1]);
            if !(0.001..=4.).contains(&v) || s.pool.cell[i].mass == 0 {
                return false;
            }
            s.pool.disturb(i, v, impulse.map(|x| x / v));
            true
        })
    }
    fn displace(&self, _: &mut dyn ServerHost, hull: Body) -> f32 {
        self.apply(|s| {
            if s.hulls.len() >= 16 {
                return 0.;
            }
            let Some((lo, hi)) = local(&hull, s.origin) else {
                return 0.;
            };
            let n = s.pool.occupy(lo, hi, hull.occupancy);
            if n > 0. {
                s.hulls.push(hull);
            }
            n
        })
    }
}

pub fn advance(shore: &mut Shore, h: &mut dyn ServerHost) {
    let pool = &mut shore.pool;
    for body in shore.hulls.drain(..) {
        let Some((lo, hi)) = local(&body, shore.origin) else {
            continue;
        };
        let displaced = pool.occupy(lo, hi, body.occupancy);
        let [u, _, v] = body.velocity;
        let speed = u.hypot(v);
        if let Some(i) = crate::surf::cell_at((lo[0] + hi[0]) * 0.5, (lo[2] + hi[2]) * 0.5)
            && displaced > 0.
            && speed > 0.05
        {
            pool.disturb(
                i,
                (speed * displaced.sqrt() * 0.12).min(2.),
                [u / speed, v / speed],
            );
        }
    }
    if !PHASES.listened(h) {
        return;
    }
    let mut event = Step {
        origin: shore.origin,
        tick: pool.step,
        rain: pool.rain,
        dt: DT,
        interfaces: Vec::new(),
    };
    if PHASES.post(h, &mut event).is_err() {
        return;
    }
    for film in event.interfaces.into_iter().take(128) {
        if !(0.01..=32.).contains(&film.density)
            || !(0.0..=64.).contains(&film.viscosity)
            || !(0.0..=1.).contains(&film.cover)
            || !film.shear.iter().all(|d| d.is_finite() && d.abs() <= 8.)
        {
            continue;
        }
        let [x, y, z] = film.pos;
        let [a, b, c] = shore.origin;
        if !(-8..=10).contains(&y.saturating_sub(b)) {
            continue;
        }
        let Some(i) = crate::surf::cell_at(x.saturating_sub(a) as f32, z.saturating_sub(c) as f32)
        else {
            continue;
        };
        let column = &mut pool.cell[i];
        if column.mass == 0 {
            continue;
        }
        let fraction = film.cover * film.density / (1. + film.density);
        let drag = (-film.viscosity * fraction * DT).exp();
        for (flow, shear) in column.q.iter_mut().zip(film.shear) {
            *flow = (*flow * drag + shear * fraction * DT).clamp(-18., 18.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_hull_range_and_nonfinite_input() {
        let origin = [0, 63, 0];
        let mut v = Body {
            lo: [1., 62., 1.],
            hi: [2., 64., 2.],
            occupancy: 0.75,
            velocity: [0.; 3],
        };
        assert_eq!(local(&v, origin).unwrap().0, [1., -1., 1.]);
        v.velocity[0] = f32::NAN;
        assert!(local(&v, origin).is_none());
        v.velocity = [0.; 3];
        v.hi[0] = 200.;
        assert!(local(&v, origin).is_none());
        v.hi[0] = 1.;
        assert!(local(&v, origin).is_none());
    }
    #[test]
    fn a_gauge_sees_the_connected_column_and_dry_cave_separately() {
        let mut s = Simulation::default();
        s.region = crate::region::Region::new([0, 0, 0], [3, 8, 2]);
        for y in [1, 2, 3, 6] {
            s.last.insert([1, y, 0], if y == 3 { 2 } else { 8 });
        }
        let gauge = basin(&s, [1, 2, 0]).unwrap();
        assert_eq!(gauge.depth, 2.25);
        assert_eq!(gauge.head, 1.25);
        assert_eq!(basin(&s, [1, 4, 0]).unwrap().depth, 0.);
        assert!(basin(&s, [-1, 2, 0]).is_none());
    }
}
