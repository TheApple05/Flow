//! Secondary free surfaces on high ledges. A cell owns only the water
//! resting immediately above one solid block. It can share a column with
//! the pool below, or with other ledges at different elevations.
use crate::surf::{Column, DT, Drop, FREE, H, MAX_AIR, MAX_BED, Pool, UNIT, W};

// Cliff films and a player-built pool can occupy the same patch. Keep
// at least half the shared packet available to water in flight.
pub const LIMIT: usize = MAX_AIR / 2;
const FACES: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
type Pos = [i32; 3];

pub fn valid([x, y, z]: Pos) -> bool {
    (0..W as i32).contains(&x) && (MAX_BED + 1..=180).contains(&y) && (0..H as i32).contains(&z)
}

fn transfer(src: &mut Column, n: i32) -> (i32, [f32; 2]) {
    let v = src.velocity();
    let fresh = src.take(n);
    let keep = src.mass as f32 / (src.mass + n) as f32;
    src.q = src.q.map(|q| q * keep);
    (fresh, v)
}

fn push(dst: &mut Column, speed: [f32; 2], n: i32) {
    let h = dst.mass as f32 / UNIT as f32;
    for (q, v) in dst.q.iter_mut().zip(speed) {
        *q = (*q + v * n as f32 / UNIT as f32).clamp(-5. * h, 5. * h);
    }
}

// A fast jet can cross a swimmer in less than one server tick. Clip its
// last step against the body, including the finite width of the stream.
fn crosses(d: &Drop, lo: [f32; 3], hi: [f32; 3]) -> bool {
    let y = d.pos[1];
    if y > hi[1] + 0.33 || y - d.v[1] * DT < lo[1] - 0.33 {
        return false;
    }
    let r = (d.mass as f32 / UNIT as f32).cbrt().min(0.65) * 0.5;
    let mut enter = 0_f32;
    let mut exit = 1_f32;
    for axis in [0, 2, 1] {
        let a = lo[axis] - r - d.pos[axis];
        let b = hi[axis] + r - d.pos[axis];
        let back = -d.v[axis] * DT;
        if back.abs() < 1e-6 {
            if a > 0. || b < 0. {
                return false;
            }
        } else {
            let (start, end) = if back > 0. {
                (a / back, b / back)
            } else {
                (b / back, a / back)
            };
            enter = enter.max(start);
            exit = exit.min(end);
        }
        if enter > exit {
            return false;
        }
    }
    true
}

impl Pool {
    pub fn samples(&self) -> usize {
        self.air.len() + self.ledges.len()
    }
    pub fn perched(&self) -> i64 {
        self.ledges.values().map(|c| i64::from(c.mass)).sum()
    }

    /// Water resting on supports inside an inclusive local selection.
    /// Independent of spray, other cliffs and the pool below.
    pub fn shelf_volume(&self, lo: Pos, hi: Pos) -> (usize, i32, i32) {
        self.ledges
            .iter()
            .filter(|(p, _)| (0..3).all(|i| (lo[i]..=hi[i]).contains(&p[i])))
            .fold((0, 0, 0), |(cells, volume, fresh), (_, c)| {
                (cells + 1, volume + c.mass, fresh + c.fresh)
            })
    }

    pub fn high_water(&self) -> f32 {
        let ledge = self.ledges.keys().map(|p| p[1] + 1).max().unwrap_or(0) as f32;
        self.air
            .iter()
            .fold(ledge.max(MAX_BED as f32), |h, d| h.max(d.pos[1] + 1.))
    }

    /// Divert parcels around a body, keeping the same water, heat and
    /// tracer inventory. Return a bounded per-tick impulse for the body.
    pub fn curtain_contact(&mut self, lo: [f32; 3], hi: [f32; 3], velocity: [f32; 3]) -> [f64; 3] {
        let mut dv = [0_f64; 3];
        for d in &mut self.air {
            if d.mass < 8 || d.v[1] > -1. || !crosses(d, lo, hi) {
                continue;
            }
            let speed = (-d.v[1] * 0.15).clamp(0.2, 4.);
            let dx = d.pos[0] - (lo[0] + hi[0]) * 0.5;
            let dz = d.pos[2] - (lo[2] + hi[2]) * 0.5;
            let r = dx.hypot(dz);
            let (nx, nz) = if r > 0.01 {
                (dx / r, dz / r)
            } else if d.age.is_multiple_of(2) {
                (1., 0.)
            } else {
                (-1., 0.)
            };
            let after = [
                (d.v[0] * 0.48 + nx * speed + velocity[0].clamp(-1., 1.)).clamp(-8., 8.),
                d.v[1] * 0.66,
                (d.v[2] * 0.48 + nz * speed + velocity[2].clamp(-1., 1.)).clamp(-8., 8.),
            ];
            for k in 0..3 {
                dv[k] += f64::from((d.v[k] - after[k]) * DT * d.mass as f32 / UNIT as f32);
            }
            d.lane = FREE;
            d.v = after;
        }
        dv.map(|v| v.clamp(-0.04, 0.04))
    }

    pub fn stir_ledge(&mut self, p: Pos, velocity: [f32; 3], area: f32) {
        let Some(c) = self.ledges.get_mut(&p) else {
            return;
        };
        let impulse = (velocity[0].hypot(velocity[2]) + velocity[1].abs() * 0.7)
            * area
            * self.tuning.impact as f32
            * 0.01;
        if impulse > 0.03 {
            let mass = c.mass;
            push(c, [velocity[0] * 2., velocity[2] * 2.], mass);
            c.foam = (c.foam + impulse * 0.35).min(1.);
        }
    }

    /// Credit a jet on first contact. A small fraction can rebound as
    /// spray. When the shelf is full, the original free parcel deflects.
    pub(super) fn catch_on_ledge(&mut self, p: Pos, d: &mut Drop) {
        if !valid(p) || d.mass == 0 {
            return;
        }
        let new = !self.ledges.contains_key(&p);
        if new && self.ledges.len() >= LIMIT {
            return;
        }
        let scatter = d.v[1] < -6. && d.mass >= 24 && (!new || self.secondary_room());
        let n = d.mass - if scatter { d.mass / 12 } else { 0 };
        let dst = self.ledges.entry(p).or_default();
        if n + dst.mass > UNIT {
            return;
        }
        let fresh = ((i64::from(d.fresh) * i64::from(n) + i64::from(d.mass / 2))
            / i64::from(d.mass)) as i32;
        let impulse = (-d.v[1] * 0.065).clamp(0., 1.);
        dst.receive(n, fresh, impulse, d.mix);
        push(dst, [d.v[0], d.v[2]], n);
        d.mass -= n;
        d.fresh -= fresh;
        if d.mass == 0 {
            self.flow.landed += 1;
        }
    }

    /// The old map determines each face flow. Only accepted transfers
    /// debit the new map. A full receiver or saturated particle budget
    /// leaves the original water in place.
    pub(super) fn ledge_step(&mut self, mut solid: impl FnMut(Pos) -> bool) {
        if self.ledges.is_empty() {
            return;
        }
        let gravity = self.tuning.gravity();
        let before = self.ledges.clone();
        let mut routes = Vec::with_capacity(before.len() * 2);
        for (&p @ [x, y, z], cell) in &before {
            if !solid([x, y - 1, z]) && !solid(p) {
                let Some(c) = self.ledges.remove(&p) else {
                    continue;
                };
                let [u, v] = c.velocity();
                self.air.push(Drop {
                    pos: [x as f32 + 0.5, y as f32 + 0.01, z as f32 + 0.5],
                    v: [u, -0.34, v],
                    mass: c.mass,
                    fresh: c.fresh,
                    mix: c.mix,
                    lane: FREE,
                    age: 0,
                });
                self.flow.launched += 1;
                continue;
            }
            // A sub-millimetre film clings to a supported block. Let
            // other drops join it before forcing a one-unit edge flux.
            // Removing the floor still releases the entire inventory.
            if cell.mass < 4 {
                let c = self.ledges.get_mut(&p).unwrap();
                c.q = [0.; 2];
                c.foam *= 0.966;
                continue;
            }
            let h = cell.mass as f32 / UNIT as f32;
            let [u, v] = cell.velocity();
            let mut head = [h; 4];
            let mut exits = [false; 4];
            let mut edges = [false; 4];
            for (k, (dx, dz)) in FACES.into_iter().enumerate() {
                let q = [x + dx, y, z + dz];
                if !valid(q) || solid(q) {
                    continue;
                }
                exits[k] = true;
                edges[k] = !solid([x + dx, y - 1, z + dz]);
                head[k] = before.get(&q).map_or(0., |c| c.mass as f32 / UNIT as f32);
            }
            let pressure = 0.5 * gravity * DT;
            let velocity = [
                u + pressure * (head[3] - head[1]),
                v + pressure * (head[2] - head[0]),
            ]
            .map(|a| (a * 0.94).clamp(-5., 5.));
            let c = self.ledges.get_mut(&p).unwrap();
            c.q = velocity.map(|v| v * h);
            c.foam *= 0.966;
            let mut remaining = cell.mass;
            let phase = (self.step as usize + x as usize + z as usize) % 4;
            for offset in 0..4 {
                let k = (offset + phase) % 4;
                if !exits[k] || remaining == 0 {
                    continue;
                }
                let (dx, dz) = FACES[k];
                let q = [x + dx, y, z + dz];
                let normal = |[u, v]: [f32; 2]| u * dx as f32 + v * dz as f32;
                let upstream = normal(velocity);
                let downstream = before.get(&q).map_or(0., |b| normal(b.velocity()));
                let wave = (gravity * h.max(head[k])).sqrt();
                let flux = 0.5 * (h * upstream + head[k] * downstream + wave * (h - head[k]));
                if flux <= 0. {
                    continue;
                }
                let mut n = (flux * DT * UNIT as f32).round() as i32;
                if edges[k] {
                    // Coalesce tiny outlet flows in time. Until emitted,
                    // that volume is still visible on the shelf.
                    let period = if self.samples() > MAX_AIR * 3 / 4 {
                        if n >= 100 { 4 } else { 12 }
                    } else if n >= 100 {
                        2
                    } else {
                        6
                    };
                    if !(self.step + x as u64 * 7 + z as u64 * 3 + k as u64).is_multiple_of(period)
                    {
                        continue;
                    }
                    n = (n * period as i32).max(1);
                }
                n = n.min(remaining);
                if n > 0 {
                    routes.push((p, q, n, edges[k], upstream.max(0.) + 0.6 * wave));
                    remaining -= n;
                }
            }
        }
        // A low drip and a full outlet can compete for the last
        // available parcel. Keep the largest discharges moving first.
        if self.samples() + routes.len() > MAX_AIR {
            routes.sort_by_key(|&(_, _, n, spill, _)| if spill { -n } else { 0 });
        }
        for (p, q, desired, spill, speed) in routes {
            let Some(a) = self.ledges.get(&p) else {
                continue;
            };
            let mut n = desired.min(a.mass);
            let new = spill || !self.ledges.contains_key(&q);
            if new
                && !self.secondary_room()
                && (!spill || n < 64 || self.samples() + 2 * crate::surf::LANES >= MAX_AIR)
            {
                continue;
            }
            if !spill {
                if new && self.ledges.len() >= LIMIT {
                    continue;
                }
                n = n.min(UNIT - self.ledges.get(&q).map_or(0, |b| b.mass));
            }
            if n == 0 {
                continue;
            }
            let src = self.ledges.get_mut(&p).unwrap();
            let (fresh, v) = transfer(src, n);
            let mix = src.mix;
            let foam = src.foam;
            let dx = (q[0] - p[0]) as f32;
            let dz = (q[2] - p[2]) as f32;
            if spill {
                let normal = speed.clamp(0.25, 5.);
                let side = (v[0] * dz - v[1] * dx) * 0.8;
                self.air.push(Drop {
                    pos: [
                        p[0] as f32 + 0.5 + dx * 0.56,
                        p[1] as f32 + 0.035,
                        p[2] as f32 + 0.5 + dz * 0.56,
                    ],
                    v: [dx * normal + dz * side, -0.17, dz * normal - dx * side],
                    mass: n,
                    fresh,
                    mix,
                    age: 0,
                    lane: FREE,
                });
                self.flow.launched += 1;
            } else {
                let dst = self.ledges.entry(q).or_default();
                dst.receive(n, fresh, foam, mix);
                push(dst, v, n);
            }
        }
        self.ledges.retain(|_, v| v.mass > 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::Blend;
    use crate::surf::N;
    fn tank() -> Pool {
        let mut pool = Pool::new(vec![
            Column {
                bed: -2,
                mass: UNIT * 2,
                ..Default::default()
            };
            N
        ]);
        pool.ocean = false;
        pool.swell = 0.;
        pool
    }
    fn pour(p: &mut Pool, n: i32) {
        p.air.push(Drop {
            pos: [12.5, 32.3, 8.5],
            v: [0., -8., 0.],
            mass: n,
            fresh: n / 2,
            age: 0,
            lane: FREE,
            mix: Blend {
                mud: 0.65,
                ..Blend::spring()
            },
        });
        p.flow.edits += i64::from(n);
    }
    #[test]
    fn a_fast_jet_hits_only_an_intersecting_body_and_keeps_its_water() {
        let mut p = tank();
        pour(&mut p, 624);
        p.air[0].lane = 2;
        p.air[0].v = [1., -60., 0.];
        let lo = [12., 33., 8.];
        let hi = [13., 34., 9.];
        assert_eq!(
            p.curtain_contact([13., 33., 8.], [14., 34., 9.], [0.; 3]),
            [0.; 3]
        );
        assert_eq!(
            p.curtain_contact([12., 31., 8.], [13., 31.9, 9.], [0.; 3]),
            [0.; 3]
        );
        assert_eq!(p.air[0].lane, 2);
        let v = p.curtain_contact(lo, hi, [0.; 3]);
        assert!(v[1] < -0.001 && v[1] >= -0.04);
        assert_eq!(p.air[0].lane, FREE);
        assert!(p.air[0].v[1] > -60.);
        assert_eq!((p.air[0].mass, p.air[0].fresh, p.error()), (624, 312, 0));
    }
    #[test]
    fn sealed_ledge_holds_a_separate_pool_and_spills_through_a_new_exit() {
        let mut pool = tank();
        pour(&mut pool, 2024);
        let well = |[x, y, z]: Pos| {
            (11..=13).contains(&x)
                && (7..=9).contains(&z)
                && (y == 31 || ((x != 12 || z != 8) && y == 32))
        };
        for _ in 0..20 {
            pool.tick_with(well);
        }
        assert_eq!(pool.error(), 0);
        assert!(pool.perched() > 1800);
        let original = pool.perched();
        let c = pool.ledges[&[12, 32, 8]];
        assert!((c.mix.mud - 0.65).abs() < 1e-4);
        assert!((c.fresh * 2 - c.mass).abs() <= 1);
        for _ in 0..45 {
            pool.tick_with(|p| well(p) && p != [13, 32, 8]);
            assert_eq!(pool.error(), 0);
        }
        assert!(pool.perched() < original);
        assert!(pool.air.iter().any(|d| d.pos[0] >= 13.5 && d.pos[1] < 31.));
        for _ in 0..180 {
            pool.tick();
        }
        assert_eq!(pool.perched(), 0);
        assert!(pool.cell.iter().any(|c| c.fresh > 0));
        assert_eq!(pool.error(), 0);
    }
    #[test]
    fn opposing_outlets_and_a_removed_floor_release_real_traced_water() {
        let mut pool = tank();
        pour(&mut pool, 3248);
        for _ in 0..19 {
            pool.tick_with(|[x, y, z]| {
                (x == 12 && y == 31 && z == 8) || (x == 12 && y == 32 && (z == 7 || z == 9))
            });
            assert_eq!(pool.error(), 0);
        }
        for sign in [-1., 1.] {
            assert!(
                pool.air
                    .iter()
                    .any(|d| d.mass >= 5 && sign * (d.pos[0] - 12.5) > 0.6)
            );
        }
        assert!(pool.perched() > 0);
        pool.tick();
        assert_eq!(pool.perched(), 0);
        let fresh: i32 = pool.air.iter().map(|d| d.fresh).sum();
        assert_eq!(fresh, 1624);
        assert_eq!(pool.error(), 0);
    }
    #[test]
    fn a_tiny_drop_clings_until_the_support_is_removed() {
        let mut p = tank();
        pour(&mut p, 3);
        for _ in 0..24 {
            p.tick_with(|pos| pos == [12, 31, 8]);
        }
        assert_eq!(p.shelf_volume([12, 32, 8], [12, 32, 8]), (1, 3, 1));
        assert_eq!(p.shelf_volume([12, 33, 8], [12, 33, 8]), (0, 0, 0));
        assert!(p.air.is_empty());
        p.tick();
        assert_eq!((p.perched(), p.air[0].mass, p.air[0].fresh), (0, 3, 1));
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn placing_a_shelf_in_the_jet_displaces_the_trapped_parcel() {
        let mut p = tank();
        pour(&mut p, 20);
        p.air[0].pos[1] = 31.9;
        p.tick_with(|pos| pos == [12, 31, 8]);
        assert_eq!((p.perched(), p.error()), (20, 0));
    }
    #[test]
    fn a_saturated_save_recovers_without_missing_a_supply_tick() {
        let mut p = tank();
        p.feed = Some([16, 112, 1]);
        for i in 0..99 {
            p.ledges.insert(
                [i % 11, 25, i / 11],
                Column {
                    mass: 3,
                    ..Default::default()
                },
            );
            p.flow.edits += 3;
        }
        for i in 0..925 {
            pour(
                &mut p,
                if i < 885 {
                    1
                } else if i < 909 {
                    2
                } else {
                    3
                },
            );
            let d = p.air.last_mut().unwrap();
            d.pos = [(i % 11) as f32 + 0.5, 25.003, ((i / 11) % 9) as f32 + 0.5];
            d.v = [0., 0.03, 0.];
            d.age = 255;
        }
        assert_eq!(p.samples(), MAX_AIR);
        for step in 1..=800 {
            p.tick_with(|[x, y, z]| {
                (y == 24 && x < 11 && z < 9)
                    || ((251..=650).contains(&step)
                        && (11..=21).contains(&x)
                        && (61..=62).contains(&y)
                        && (2..=10).contains(&z))
            });
            assert_eq!(p.flow.supplied, 885 * step);
            assert!(p.samples() <= MAX_AIR);
            assert_eq!(p.error(), 0);
            if step == 620 {
                assert!(p.shelf_volume([11, 63, 2], [21, 63, 10]).1 > UNIT);
            }
        }
        assert_eq!(p.shelf_volume([11, 63, 2], [21, 63, 10]), (0, 0, 0));
        assert!(p.impact[1] < 10.);
    }
    #[test]
    fn a_saturated_curtain_cannot_overbook_the_network_budget() {
        let mut pool = tank();
        pool.feed = Some([16, 112, 2]);
        pool.tuning.discharge = 4096;
        for _ in 0..340 {
            pool.tick_with(|[x, y, z]| (8..24).contains(&x) && (2..15).contains(&z) && y == 62);
            assert!(pool.samples() <= MAX_AIR && pool.ledges.len() <= LIMIT);
            assert_eq!(pool.error(), 0);
        }
        assert!(!pool.ledges.is_empty());
    }
}
