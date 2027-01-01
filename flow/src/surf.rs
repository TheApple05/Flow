//! Server-owned near-shore water. Each column is one block wide. A face
//! stores discharge in blocks^3/s, a column stores integer volume. Ejecting
//! a parcel debits its parent, and landing credits the receiving column.
//! This module has no Horizon or GPU dependencies.
use crate::composition::Blend;
#[path = "foam.rs"]
mod foam;
#[path = "lee.rs"]
mod lee;
pub(crate) use lee::Wind;
pub const W: usize = 32;
pub const H: usize = 40;
pub const N: usize = W * H;
pub const UNIT: i32 = 4096;
pub const DT: f32 = 0.05;
pub const MAX_AIR: usize = 1024;
const MAX_DEPTH: i32 = 32 * UNIT;
pub const MAX_BED: i32 = 10;
pub const MIN_BED: i32 = -8;

#[derive(Clone, Copy, Default, Debug)]
pub struct Column {
    pub film: crate::film::Contact,
    pub bed: i32,
    pub mass: i32,
    pub fresh: i32,
    pub foam: f32,
    pub mix: Blend,
    pub deposit: f32,
    pub wet: f32,
    pub q: [f32; 2],
    // Body volume is a boundary condition, never water in the ledger.
    pub occupied: f32,
}
impl Column {
    pub fn altitude(self) -> f32 {
        self.bed as f32
            + self.mass as f32 / UNIT as f32
            + self.occupied.min(self.mass as f32 / UNIT as f32)
    }
    pub fn fresh_fraction(self) -> f32 {
        self.fresh as f32 / self.mass.max(1) as f32
    }
    pub fn velocity(self) -> [f32; 2] {
        self.q
            .map(|q| (q * UNIT as f32 / self.mass.max(UNIT / 4) as f32).clamp(-5., 5.))
    }
    pub(crate) fn take(&mut self, n: i32) -> i32 {
        debug_assert!(n >= 0 && n <= self.mass);
        let fresh = ((i64::from(n) * i64::from(self.fresh) + i64::from(self.mass / 2))
            / i64::from(self.mass.max(1))) as i32;
        self.mass -= n;
        self.fresh -= fresh;
        fresh
    }
    pub(crate) fn add(&mut self, n: i32, fresh: i32, foam: f32, mud: f32) {
        self.receive(
            n,
            fresh,
            foam,
            Blend {
                mud,
                ..Blend::default()
            },
        );
    }
    pub(crate) fn receive(&mut self, n: i32, fresh: i32, foam: f32, mix: Blend) {
        let share = n as f32 / (self.mass + n).max(1) as f32;
        self.mass += n;
        self.fresh += fresh;
        self.foam += (foam - self.foam) * share;
        self.mix.mix(mix, share);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub mix: Blend,
    pub pos: [f32; 3],
    pub v: [f32; 3],
    pub mass: i32,
    pub fresh: i32,
    pub age: u16,
    // The feed travels as an ordered set of adjacent threads. A thread
    // detaches from the curtain on contact with an obstruction.
    pub lane: u8,
}
pub const FREE: u8 = 255;
pub const LANES: usize = 5;

/// A transient observation of a real collision. Separate lanes can land
/// on a shelf and in the pool during the same step. The water itself
/// stays in the regular column, shelf and droplet accounts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub pos: [f32; 3],
    pub force: u8,
    pub rock: bool,
}
pub type Landings = [Option<Landing>; LANES];

#[derive(Default, Debug, Clone)]
pub struct Ledger {
    pub start: i64,
    pub supplied: i64,
    pub received: i64,
    pub returned: i64,
    pub rain: i64,
    pub evaporated: i64,
    pub edits: i64,
    pub launched: u64,
    pub landed: u64,
    pub impacts: u64,
}
#[derive(Clone)]
pub struct Pool {
    pub fleet: crate::craft::Fleet,
    pub trails: crate::waders::Trails,
    pub school: crate::school::School,
    pub tuning: crate::forcing::Tuning,
    pub cell: Vec<Column>,
    pub air: Vec<Drop>,
    pub ledges: std::collections::BTreeMap<[i32; 3], Column>,
    pub flow: Ledger,
    pub step: u64,
    pub ocean: bool,
    pub swell: f32,
    pub feed: Option<[i32; 3]>,
    pub rain: f32,
    pub evaporation: f32,
    pub held: Vec<(usize, i32, i32, Blend)>,
    pub impact: [f32; 3],
    pub landings: Landings,
}

pub fn cell_at(x: f32, z: f32) -> Option<usize> {
    if (0.0..W as f32).contains(&x) && (0.0..H as f32).contains(&z) {
        Some(z as usize * W + x as usize)
    } else {
        None
    }
}

impl Pool {
    pub fn new(cell: Vec<Column>) -> Self {
        assert_eq!(cell.len(), N);
        Self {
            fleet: Default::default(),
            trails: Default::default(),
            school: Default::default(),
            tuning: Default::default(),
            flow: Ledger {
                start: cell
                    .iter()
                    .map(|c| i64::from(c.mass) + c.film.stored())
                    .sum(),
                ..Ledger::default()
            },
            cell,
            air: Vec::with_capacity(MAX_AIR),
            ledges: Default::default(),
            step: 0,
            ocean: true,
            swell: 0.84,
            feed: None,
            rain: 0.,
            evaporation: 0.,
            held: Vec::new(),
            impact: [0.; 3],
            landings: [None; LANES],
        }
    }
    pub fn stored(&self) -> i64 {
        self.cell
            .iter()
            .map(|c| i64::from(c.mass) + c.film.stored())
            .sum::<i64>()
            + self.air.iter().map(|d| i64::from(d.mass)).sum::<i64>()
            + self.perched()
            + self.fleet.stored()
            + self.trails.stored()
            + self.held.iter().map(|r| i64::from(r.1)).sum::<i64>()
    }
    /// An absent end means a deliberate external source or sink. A pump
    /// moving water within the patch is a closed transfer with no edit.
    pub fn pump(&mut self, from: Option<usize>, to: Option<usize>, requested: u32) -> u32 {
        if from == to || from.is_some_and(|i| i >= N) || to.is_some_and(|i| i >= N) {
            return 0;
        }
        let room = to.map_or(UNIT, |i| {
            let c = self.cell[i];
            ((MAX_BED - c.bed) * UNIT)
                .min(MAX_DEPTH)
                .saturating_sub(c.mass)
                .max(0)
        });
        let n = (requested.min(UNIT as u32) as i32)
            .min(room)
            .min(from.map_or(UNIT, |i| self.cell[i].mass));
        if n <= 0 {
            return 0;
        }
        let (fresh, foam, composition) = if let Some(i) = from {
            let c = &mut self.cell[i];
            (c.take(n), c.foam, c.mix)
        } else {
            self.flow.edits += i64::from(n);
            (n, 0., Blend::default())
        };
        if let Some(i) = to {
            self.cell[i].receive(n, fresh, foam, composition);
        } else {
            self.flow.edits -= i64::from(n);
        }
        n as u32
    }
    pub fn error(&self) -> i64 {
        let f = &self.flow;
        self.stored()
            - (f.start + f.supplied + f.received + f.rain + f.edits - f.returned - f.evaporated)
    }

    /// A rock takes up space, water does not disappear into the rock.
    /// Retain what does not fit until it can enter a lower adjacent column.
    pub fn set_bed(&mut self, i: usize, height: i32) {
        let c = &mut self.cell[i];
        let moved = (height - c.bed).max(0) * UNIT;
        let n = moved.min(c.mass);
        if n > 0 {
            let f = c.take(n);
            crate::waders::hold(&mut self.held, (i, n, f, c.mix));
            c.foam = 1.;
        }
        c.bed = height;
        c.q = [0.; 2];
    }
    fn release(&mut self) {
        self.held.retain_mut(|(i, n, f, mix)| {
            let mut dst = *i;
            for j in around(*i) {
                if self.cell[j].altitude() < self.cell[dst].altitude() {
                    dst = j;
                }
            }
            let c = &mut self.cell[dst];
            if c.bed >= MAX_BED || c.altitude() >= MAX_BED as f32 - 1.0 {
                return true;
            }
            let added = (*n).min(UNIT / 3);
            let a = (i64::from(*f) * i64::from(added) / i64::from(*n)) as i32;
            c.receive(added, a, 1., *mix);
            *n -= added;
            *f -= a;
            *n > 0
        });
    }

    // Flexible shoots expose less frontal area as they bend. At the same
    // speed, a short meadow offers less resistance in deep water. Count only
    // the wet portion above the shared sill, including the downstream roots.
    fn meadow(a: Column, b: Column, sill: f32, depth: f32, speed: f32) -> f32 {
        if a.film.canopy | b.film.canopy == 0 || depth <= 0. || speed == 0. {
            return 0.;
        }
        let exposed = |c: Column| {
            let wet = (c.mass as f32 / UNIT as f32).min(f32::from(c.film.canopy));
            (c.bed as f32 + wet - sill).max(0.)
        };
        let cover = 0.5 * (exposed(a) + exposed(b)) / depth;
        DT * 0.6 * cover * speed / (1. + (speed / 0.85).powi(2)).cbrt()
    }

    // All accelerations see the SAME water surface. Using the rise just
    // produced by another face here creates a growing checkerboard wave.
    fn predict(&mut self, i: usize, j: usize, dir: usize, breeze: f32) {
        let a = self.cell[i];
        let b = self.cell[j];
        let sill = a.bed.max(b.bed) as f32;
        let da = (a.altitude() - sill).max(0.);
        let db = (b.altitude() - sill).max(0.);
        let wet = da.max(db).min(8.);
        let drag = 0.004 + 0.021 / (1. + wet * 4.) + 0.008 * a.q[dir].abs() / wet.max(0.25);
        let resistance = 1.
            + self.tuning.viscosity as f32 * 0.01 * drag
            + Self::meadow(a, b, sill, da.max(db), a.q[dir].abs() / wet.max(0.25));
        let wind = if a.film.roof == 0 && b.film.roof == 0 {
            breeze * breeze.abs() * 0.0018 * wet.min(1.)
        } else {
            0.
        };
        self.cell[i].q[dir] = ((a.q[dir] + DT * (self.tuning.gravity() * wet * (da - db) + wind))
            / resistance)
            .clamp(-wet * 5., wet * 5.);
    }
    // Advect a single donor's composition in the same transaction as water.
    // Never take a neighbor's whole column on the strength of a dry face.
    fn exchange(&mut self, i: usize, j: usize, dir: usize, slots: &mut usize) {
        let q = self.cell[i].q[dir];
        let (src, dst) = if q >= 0. { (i, j) } else { (j, i) };
        let from = self.cell[src];
        let to = self.cell[dst];
        let available = from.mass - (from.bed.max(to.bed) - from.bed) * UNIT;
        let n = ((q.abs() * DT * UNIT as f32).round() as i32)
            .min(available.max(0) / 3)
            .min(((MAX_BED - to.bed) * UNIT - to.mass).max(0));
        if n > 0 {
            let surface = n - self.overturn(src, dst, n, slots);
            let f = self.cell[src].take(surface);
            self.cell[dst].receive(surface, f, from.foam, from.mix);
        }
        let max_q = (available.max(0) as f32) / (3. * UNIT as f32 * DT);
        self.cell[i].q[dir] = q.clamp(-max_q, max_q);
    }
    fn edges(&mut self, air: &Wind) {
        let wind = air.speed;
        self.force();
        for i in 0..N {
            if i % W != W - 1 {
                self.predict(i, i + 1, 0, wind[0] * air.face(i, i + 1));
            }
            if i < N - W {
                self.predict(i, i + W, 1, wind[1] * air.face(i, i + W));
            }
        }
        // Alternating sweep order avoids systematic left/right bias.
        let mut slots = crate::breaker::MAX_STRIPS
            .saturating_sub(self.air.iter().filter(|d| d.breaking()).count());
        let reverse = self.step % 2 == 0;
        for k in 0..N {
            let i = if reverse { N - 1 - k } else { k };
            if i % W != W - 1 {
                self.exchange(i, i + 1, 0, &mut slots);
            }
            if i < N - W {
                self.exchange(i, i + W, 1, &mut slots);
            }
        }
        if !self.ocean {
            return;
        }
        let sea = crate::forcing::Sea::new(self, wind);
        for x in 0..W {
            let c = &mut self.cell[N - W + x];
            if c.bed >= 2 {
                continue;
            }
            let target = sea.target(crate::forcing::Sea::phases(self.step, x as f32).map(f32::sin));
            let difference = ((target - c.altitude()) * UNIT as f32 * 0.55).round() as i32;
            if difference > 0 {
                let n = difference.min(UNIT);
                c.receive(n, 0, 0., Blend::sea());
                self.flow.received += i64::from(n);
            } else {
                let n = (-difference).min(c.mass).min(UNIT);
                c.take(n);
                self.flow.returned += i64::from(n);
            }
        }
    }

    pub(crate) fn hash(&self, i: usize) -> f32 {
        let mut x = (self.step as u32)
            .wrapping_mul(747796405)
            .wrapping_add((i as u32).wrapping_mul(2891336453));
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        ((x ^ (x >> 16)) >> 8) as f32 / 16777216.
    }
    pub fn disturb(&mut self, index: usize, speed: f32, direction: [f32; 2]) {
        let amp = (speed * self.tuning.impact as f32 * 0.01).clamp(0., 4.);
        let c = &mut self.cell[index];
        if c.mass == 0 {
            return;
        }
        if amp >= 0.12 {
            self.school.alert(self.step, index, amp);
        }
        let factor = (c.mass as f32 / UNIT as f32).min(2.);
        c.foam = (c.foam + amp * 0.42).min(1.);
        let load = if c.film.kind == crate::film::SOIL {
            0.31
        } else {
            0.048
        };
        c.mix.mud = (c.mix.mud + amp * load / (1. + factor)).min(1.);
        for (v, delta) in c.q.iter_mut().zip(direction) {
            *v = (*v + delta.clamp(-1., 1.) * amp * factor).clamp(-18., 18.);
        }
        for neighbor in around(index) {
            let dir = usize::from(index.abs_diff(neighbor) == W);
            let q = &mut self.cell[index.min(neighbor)].q[dir];
            *q = (*q
                + if index < neighbor {
                    amp * factor
                } else {
                    -amp * factor
                })
            .clamp(-18., 18.);
        }
    }
    /// Intersect the submerged portion of a hull or body with every wet
    /// footprint cell. Excluding this space raises head and drives real flow.
    pub fn occupy(&mut self, lo: [f32; 3], hi: [f32; 3], shape: f32) -> f32 {
        let mut displaced = 0.;
        let bounds = |k: usize, end: usize| {
            let a = (lo[k].floor().max(0.) as usize).min(end);
            let b = (hi[k].ceil().max(0.) as usize).min(end);
            a..b
        };
        let overlap = |k: usize, a: f32, b: f32| (hi[k].min(b) - lo[k].max(a)).max(0.);
        for z in bounds(2, H) {
            for x in bounds(0, W) {
                let c = &mut self.cell[z * W + x];
                if c.mass == 0 {
                    continue;
                }
                let floor = c.bed as f32;
                let depth = c.mass as f32 / UNIT as f32;
                let height = overlap(1, floor, floor + depth);
                let surface =
                    overlap(0, x as f32, (x + 1) as f32) * overlap(2, z as f32, (z + 1) as f32);
                let moved = (height * surface * shape.clamp(0., 1.))
                    .min((depth * 0.8 - c.occupied).max(0.));
                c.occupied += moved;
                displaced += moved;
            }
        }
        displaced
    }
    pub fn impact_spray(&mut self, i: usize, speed: f32, size: f32) {
        let strength = (speed * size.sqrt()).clamp(0., 1.8);
        let n = (strength * 12.).round() as usize;
        for j in 0..n {
            let dir = self.hash(i * 73 + j) * std::f32::consts::TAU;
            let kick = (1.6 + strength * 3.4) * (0.55 + 0.66 * self.hash(j));
            self.launch(
                i,
                [0.56 * kick * dir.cos(), kick, 0.56 * kick * dir.sin()],
                (strength * 11.).round() as i32 + 2,
            );
        }
    }
    /// New spray and spill paths share one budget. A full primary jet
    /// needs five slots each tick while earlier parcels finish landing.
    pub(super) fn secondary_room(&self) -> bool {
        let reserve = if self.feed.is_some() { 12 * LANES } else { 0 };
        self.samples() < MAX_AIR - reserve
    }
    /// Combine only water in one open voxel moving the same way
    /// vertically. An emergency pass may compact a single curtain lane
    /// inside that voxel. Never mix lanes, detached spray or breaking crests.
    fn join_drops(&mut self, curtain: bool) {
        let mut by_cell = std::collections::BTreeMap::<_, usize>::new();
        for i in 0..self.air.len() {
            let d = self.air[i];
            let eligible = if curtain {
                (d.lane as usize) < LANES
            } else {
                d.lane == FREE
            };
            if !eligible {
                continue;
            }
            let key = (d.pos.map(|v| v.floor() as i32), d.v[1] > 0., d.lane);
            let first = by_cell.entry(key).or_insert(i);
            if *first == i {
                continue;
            }
            let dst = &mut self.air[*first];
            if dst.mass + d.mass > UNIT {
                *first = i;
                continue;
            }
            dst.mass += d.mass;
            dst.fresh += d.fresh;
            let share = d.mass as f32 / dst.mass as f32;
            dst.mix.mix(d.mix, share);
            for k in 0..3 {
                dst.pos[k] += (d.pos[k] - dst.pos[k]) * share;
                dst.v[k] += (d.v[k] - dst.v[k]) * share;
            }
            dst.age = dst.age.max(d.age);
            self.air[i].mass = 0;
        }
        self.air.retain(|d| d.mass > 0);
    }
    fn launch(&mut self, i: usize, v: [f32; 3], n: i32) {
        if !self.secondary_room() || self.cell[i].mass < n * 2 {
            return;
        }
        let pos = [
            (i % W) as f32 + 0.5,
            self.cell[i].altitude() + 0.04,
            (i / W) as f32 + 0.5,
        ];
        let f = self.cell[i].take(n);
        self.air.push(Drop {
            mix: self.cell[i].mix,
            pos,
            v,
            mass: n,
            fresh: f,
            age: 0,
            lane: FREE,
        });
        self.flow.launched += 1;
    }
    fn fall(&mut self) {
        if let Some([x, y, z]) = self.feed {
            let rate = self.tuning.discharge as i32;
            let period = match rate {
                1..=4 => 6,
                5..=14 => 3,
                _ => 1,
            };
            if !self.step.is_multiple_of(period) {
                return;
            }
            let supply = rate * period as i32;
            let wide = rate >= 355;
            let outer = if wide { supply * 90 / 885 } else { 0 };
            let middle = if wide {
                supply * 235 / 885
            } else if rate >= 85 {
                supply / 4
            } else {
                0
            };
            let weights = [outer, middle, supply - 2 * (outer + middle), middle, outer];
            let drive = (rate as f32 / 885.).sqrt().clamp(0.11, 1.7);
            let count = weights.iter().filter(|&&n| n > 0).count();
            if self.samples() + count > MAX_AIR {
                // Removing a large shelf can leave the secondary runoff
                // spread across hundreds of unique cells. Near the lip,
                // consecutive observations still occupy the same block.
                self.join_drops(true);
                if self.samples() + count > MAX_AIR {
                    return;
                }
            }
            for (lane, n) in weights.into_iter().enumerate() {
                if n == 0 {
                    continue;
                }
                let u = lane as f32 - 2.;
                let pos = [
                    x as f32 + 0.5 + u * 1.13 * drive.min(1.17),
                    y as f32,
                    z as f32 + 0.5,
                ];
                let v = [
                    drive * (u * 0.162 + 0.07 * ((self.step % 720000) as f32 * 0.043 + u).sin()),
                    -1.,
                    drive * (1.48 + 0.18 * ((self.step % 720000) as f32 * 0.053 + u * 0.7).sin()),
                ];
                self.flow.supplied += i64::from(n);
                self.air.push(Drop {
                    mix: Blend::spring(),
                    pos,
                    v,
                    mass: n,
                    fresh: n,
                    age: 0,
                    lane: lane as u8,
                });
            }
        }
    }

    fn record_landing(&mut self, d: &Drop, pos: [f32; 3], rock: bool) {
        let Some(slot) = self.landings.get_mut(d.lane as usize) else {
            return;
        };
        self.impact = pos;
        self.flow.impacts += 1;
        // Square root of vertical kinetic energy relative to the default
        // 885-unit discharge falling 100 blocks. Ignore horizontal glancing
        // motion. Multiple arrivals in a lane keep the strongest contact.
        let force = ((-d.v[1]).max(0.) * (d.mass as f32 / (885. * 1962.)).sqrt() * 80.)
            .round()
            .clamp(1., 127.) as u8;
        if slot.is_none_or(|p| p.force < force) {
            *slot = Some(Landing { pos, force, rock });
        }
    }

    // Substep long ballistic trajectories so a drop cannot tunnel through a shelf.
    fn fly(&mut self, mut solid: impl FnMut([i32; 3]) -> bool, breeze: &Wind) {
        self.landings = [None; LANES];
        let mut count = self.air.len();
        'drops: while count > 0 {
            count -= 1;
            let mut d = self.air[count];
            // Smaller drops turn into the wind more quickly. Preserve the
            // calm-air trajectory when the patch has no crosswind.
            if d.breaking() && d.age >= crate::breaker::LAST_AGE {
                d.lane = FREE;
            }
            if breeze.speed != [0.; 2] && !d.breaking() {
                let wind = breeze.air(&self.cell, d.pos);
                let response = DT * (0.04 + 0.82 / (d.mass as f32).sqrt());
                for (axis, w) in [(0, wind[0]), (2, wind[1])] {
                    d.v[axis] += (w - d.v[axis]) * response;
                }
            }
            d.age = (d.age + 1).min(255);
            let speed = d.v.into_iter().map(f32::abs).fold(0., f32::max);
            let steps = (speed * DT * 2.).ceil().clamp(1., 18.) as u32;
            let dt = DT / steps as f32;
            let mut landed = None;
            for _ in 0..steps {
                let before = d.pos;
                d.v[1] -= self.tuning.gravity() * dt;
                for k in 0..3 {
                    d.pos[k] += d.v[k] * dt;
                }
                for (dir, limit) in [(0, W), (2, H)] {
                    if !(0.0..limit as f32).contains(&d.pos[dir]) {
                        d.pos[dir] = d.pos[dir].clamp(0.001, limit as f32 - 0.001);
                        d.v[dir] *= -0.42;
                        if d.breaking() {
                            d.lane = FREE;
                        }
                    }
                }
                let i = cell_at(d.pos[0], d.pos[2]).expect("bounded parcel");
                if d.pos[1] >= MAX_BED as f32 {
                    let p = d.pos.map(|v| v.floor() as i32);
                    if solid(p) {
                        // A player can bridge the channel at any elevation.
                        // Deflect laterally at a wall or fan out across a shelf.
                        // A trapped droplet stays in storage until it can leave.
                        let vy = d.v[1];
                        let landing = [p[0], p[1] + 1, p[2]];
                        // Newly placed blocks can enclose a parcel that was
                        // already in flight. Displace it to the open top of
                        // its own block, never through another solid.
                        let top = (before[1] >= landing[1] as f32
                            || before.map(|v| v.floor() as i32) == p)
                            && !solid(landing);
                        // Preserve tangential travel along a full shelf.
                        // Rolling back all three axes on every contact
                        // pins rebounding drops to the same horizontal spot.
                        let hit = d.pos;
                        d.pos = before;
                        self.record_landing(&d, before, true);
                        d.lane = FREE;
                        if top {
                            self.catch_on_ledge(landing, &mut d);
                            if d.mass == 0 {
                                self.air.swap_remove(count);
                                continue 'drops;
                            }
                            let theta = (self.hash(count + i) - 0.5) * 3.1;
                            let out = (vy.abs() * 0.21).clamp(0.8, 6.);
                            d.pos = [hit[0], landing[1] as f32 + 0.003, hit[2]];
                            d.v = [
                                (d.v[0] * 0.7 + theta.sin() * out).clamp(-8., 8.),
                                (vy.abs() * 0.07).min(2.4),
                                (d.v[2] * 0.7 + theta.cos() * out).clamp(-8., 8.),
                            ];
                        } else {
                            for k in [0, 2] {
                                if before[k].floor() as i32 != p[k] {
                                    d.v[k] *= -0.6;
                                }
                            }
                            d.v[1] = vy.clamp(-35., 0.);
                        }
                        break;
                    }
                }
                if d.pos[1] > self.cell[i].altitude() {
                    continue;
                }
                // A crest meeting a newly raised bank must not teleport
                // to its top or remain connected through a solid face.
                if d.breaking()
                    && self.cell[i].bed as f32 > d.pos[1]
                    && let Some(at) = cell_at(before[0], before[2])
                    && at != i
                {
                    d.pos = before;
                    d.v[0] *= -0.52;
                    d.v[2] *= -0.52;
                    d.v[1] = d.v[1].max(0.) * 0.35;
                    d.lane = FREE;
                    self.cell[i].wet = 1.;
                    break;
                }
                if d.mass > 4 && self.cell[i].mass < UNIT / 16 && d.age < 212 {
                    // Rebound from rock toward the next free edge. Preserve
                    // horizontal momentum down a ledge, fan out on contact.
                    let next = around(i)
                        .min_by(|a, b| {
                            self.cell[*a]
                                .altitude()
                                .total_cmp(&self.cell[*b].altitude())
                        })
                        .unwrap();
                    let dx = (next % W) as f32 - (i % W) as f32;
                    let dz = (next / W) as f32 - (i / W) as f32;
                    let out = (d.v[1].abs() * 0.25).clamp(1., 6.);
                    let side = (self.hash(count) * 2. - 1.) * out;
                    d.pos = before;
                    d.pos[1] = self.cell[i].altitude() + 0.04;
                    d.v = [dx * out + dz * side, out * 0.66, dz * out - dx * side];
                    d.lane = FREE;
                    break;
                }
                landed = Some(i);
                break;
            }
            let Some(i) = landed else {
                self.air[count] = d;
                continue;
            };
            self.air.swap_remove(count);
            // Only a fraction of vertical momentum becomes a horizontal
            // wave. Spread it over the four faces. A tiny drop must not
            // generate a minimum impulse every time it falls back in.
            let energy = (-d.v[1] * d.mass as f32 / UNIT as f32 * 0.24).clamp(0., 1.8);
            self.cell[i].receive(d.mass, d.fresh, 1., d.mix);
            if d.breaking() {
                self.cell[i].foam = (self.cell[i].foam + energy.min(0.38)).min(1.);
            }
            self.flow.landed += 1;
            self.disturb(i, energy, [d.v[0] * 0.3, d.v[2] * 0.3]);
            self.record_landing(&d, d.pos, false);
            if d.v[1] < -5. && d.mass >= 12 && d.age < 190 {
                for b in 0..2 {
                    let theta = self.hash(i + count + b) * std::f32::consts::TAU;
                    let u = (0.22 * -d.v[1]).min(6.) * (0.42 + 0.55 * self.hash(i + 43 + b));
                    self.launch(
                        i,
                        [theta.cos() * u, u, theta.sin() * u],
                        (d.mass / 8).max(1),
                    );
                }
            }
        }
    }

    fn whitewater(&mut self, breeze: &Wind) {
        foam::advance(&mut self.cell, breeze);
        for i in 0..N {
            let cell = self.cell[i];
            let depth = cell.mass as f32 / UNIT as f32;
            self.cell[i].wet = if depth > 0.02 {
                1.
            } else {
                (cell.wet - 0.0014).max(0.)
            };
            self.cell[i].foam *= 0.973;
            self.cell[i].mix.mud *= 0.997;
            if (i as u64 + self.step % 5).is_multiple_of(5) {
                crate::composition::advance(&mut self.cell[i], self.rain);
            }
            if depth < 0.10 || depth > 4.8 {
                continue;
            }
            let v = cell.velocity();
            let speed = v[0].hypot(v[1]);
            if speed < 0.42 {
                continue;
            }
            let (dx, dz) = (v[0] / speed, v[1] / speed);
            let ahead = cell_at((i % W) as f32 + 0.5 + dx, (i / W) as f32 + 0.5 + dz);
            let Some(j) = ahead else {
                continue;
            };
            let slope = cell.altitude() - self.cell[j].altitude();
            let collision = self.cell[j].bed as f32 >= cell.altitude();
            let shallow = speed / (self.tuning.gravity() * depth).sqrt();
            if (shallow > 0.52 && slope > 0.115) || collision {
                self.cell[i].foam = (cell.foam + 0.065 * speed).min(1.);
                if self.hash(i) < (0.06 * speed).min(0.3) {
                    let up = if collision {
                        speed * 1.52
                    } else {
                        speed * 0.78
                    };
                    self.launch(
                        i,
                        [dx * speed * 1.25, up.clamp(0.87, 4.5), dz * speed * 1.25],
                        18,
                    );
                }
            }
        }
    }
    #[cfg(test)]
    pub fn tick(&mut self) {
        self.tick_with(|_| false);
        crate::film::advance(self, 0);
    }
    pub fn tick_with(&mut self, mut solid: impl FnMut([i32; 3]) -> bool) {
        self.trails.finish(self.step, &mut self.held);
        self.trails.age_marks(self.step, &self.cell);
        self.step = self.step.wrapping_add(1);
        self.release();
        let wind = Wind::over(
            &self.cell,
            self.tuning.wind(self.step, self.rain),
            self.step,
            self.rain,
        );
        self.edges(&wind);
        if self.samples() + LANES > MAX_AIR
            || (self.samples() >= MAX_AIR * 7 / 8 && self.step.is_multiple_of(6))
        {
            self.join_drops(false);
        }
        if self.feed.is_some() && (self.ocean || self.stored() < (N as i64 * UNIT as i64 * 8)) {
            self.fall();
        }
        self.fly(&mut solid, &wind);
        self.ledge_step(solid);
        self.whitewater(&wind);
    }
}
pub fn around(i: usize) -> impl Iterator<Item = usize> {
    [
        i.checked_sub(W),
        if i % W > 0 { Some(i - 1) } else { None },
        (i % W + 1 < W).then_some(i + 1),
        (i + W < N).then_some(i + W),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_preserves_tracers_and_charges_only_the_open_endpoint() {
        let mut pool = Pool::new(vec![Column::default(); N]);
        assert_eq!(pool.pump(None, Some(0), 8192), 4096);
        pool.cell[0].fresh = 2000;
        pool.cell[0].mix.celsius = 52.;
        pool.cell[0].mix.pollution = 0.35;
        assert_eq!(pool.pump(Some(0), Some(1), 2048), 2048);
        assert_eq!(pool.cell[0].fresh, 1000);
        assert_eq!(pool.cell[1].fresh, 1000);
        assert_eq!(pool.cell[1].mix, pool.cell[0].mix);
        assert_eq!(pool.flow.edits, 4096);
        assert_eq!(pool.pump(Some(1), Some(N), 1), 0);
        assert_eq!(pool.pump(Some(1), Some(1), 1), 0);
        assert_eq!(pool.pump(Some(1), None, 3000), 2048);
        assert_eq!(pool.error(), 0);
        pool.set_bed(1, MAX_BED);
        assert_eq!(pool.pump(Some(0), Some(1), 10), 0);
        assert_eq!(pool.stored(), 2048);
        assert_eq!(pool.error(), 0);
    }
    fn tank(depth: i32) -> Pool {
        let mut p = Pool::new(vec![
            Column {
                bed: -depth,
                mass: depth * UNIT,
                ..Column::default()
            };
            N
        ]);
        p.ocean = false;
        p
    }
    #[test]
    fn two_arrivals_one_step_one_water_balance() {
        let mut p = tank(2);
        for (lane, x, y) in [(1, 6.5, 24.09), (3, 8.5, 0.09)] {
            p.air.push(Drop {
                pos: [x, y, 7.5],
                v: [0., -16., 0.],
                mass: 110,
                fresh: 110,
                mix: Blend::spring(),
                age: 20,
                lane,
            });
            p.flow.supplied += 110;
        }
        let wind = Wind::over(&p.cell, [0.; 2], p.step, p.rain);
        p.fly(|block| block == [6, 23, 7], &wind);
        let a = p.landings[1].unwrap();
        let b = p.landings[3].unwrap();
        assert!(a.rock && a.pos[1] >= 24. && !b.rock && b.pos[1] <= 0.1);
        assert_eq!(p.flow.impacts, 2);
        assert_eq!(p.error(), 0);
        p.fly(|block| block == [6, 23, 7], &wind);
        assert_eq!(p.landings, [None; LANES]);
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn rooted_grass_slows_both_directions_and_yields_to_the_current() {
        let face = |roots: [u8; 2], depth: i32, speed: f32| {
            let mut p = tank(depth);
            p.cell[0].film.canopy = roots[0];
            p.cell[1].film.canopy = roots[1];
            p.cell[0].q[0] = speed * depth as f32;
            p.predict(0, 1, 0, 0.);
            p.cell[0].velocity()[0]
        };
        let open = face([0, 0], 1, 1.);
        let grass = face([1, 1], 1, 1.);
        let fringe = face([1, 0], 1, 1.);
        assert!(0. < grass && grass < fringe && fringe < open);
        assert_eq!(fringe, -face([0, 1], 1, -1.));
        assert!(grass < face([1, 1], 4, 1.));
        assert!(face([4, 4], 4, 1.) < face([1, 1], 4, 1.));
        assert_eq!(face([1, 1], 1, 0.), 0.);
        let extra = |v| v / face([1, 1], 1, v) - v / face([0, 0], 1, v);
        assert!(extra(4.) > extra(1.) && extra(4.) < 4. * extra(1.));
    }
    #[test]
    fn stems_below_a_sill_leave_the_face_clear_and_never_store_water() {
        let mut p = tank(1);
        p.cell[0].bed = -3;
        p.cell[0].mass = 3 * UNIT;
        p.flow.start = p.stored();
        p.cell[0].q[0] = 1.;
        let mut bare = p.clone();
        p.cell[0].film.canopy = 2;
        p.predict(0, 1, 0, 0.);
        bare.predict(0, 1, 0, 0.);
        assert_eq!(p.cell[0].q, bare.cell[0].q);
        p.cell[0].film.canopy = 3;
        for _ in 0..100 {
            p.tick();
            assert_eq!(p.error(), 0);
        }
    }
    #[test]
    fn a_breaker_spends_the_face_flux_and_lands_outside_its_column() {
        let src = 10 * W + 10;
        for dst in [src - 1, src + W, src + 1, src - W] {
            let mut p = tank(1);
            p.pump(None, Some(src), (UNIT / 2) as u32);
            p.cell[src].mix.mud = 0.37;
            let axis = usize::from(dst.abs_diff(src) == W);
            let (i, j) = (src.min(dst), src.max(dst));
            p.cell[i].q[axis] = if i == src { 5. } else { -5. };
            let mut surface_only = p.clone();
            surface_only.exchange(i, j, axis, &mut 0);
            assert!(surface_only.air.is_empty());
            let mut slots = 1;
            p.exchange(i, j, axis, &mut slots);
            assert_eq!((slots, p.air.len(), p.error()), (0, 1, 0));
            let d = p.air[0];
            assert!(d.breaking() && d.v[1] > 0.);
            assert_eq!(d.mix.mud, 0.37);
            assert_eq!(p.cell[src].mass, surface_only.cell[src].mass);
            assert_eq!(p.cell[dst].mass + d.mass, surface_only.cell[dst].mass);
            assert_eq!(p.cell[src].fresh + p.cell[dst].fresh + d.fresh, UNIT / 2);
            let mut high = d.pos[1];
            let mut crossed = false;
            for _ in 0..24 {
                p.fly(
                    |_| false,
                    &Wind::over(&p.cell, p.tuning.wind(p.step, p.rain), p.step, p.rain),
                );
                assert_eq!(p.error(), 0);
                let Some(d) = p.air.first() else { break };
                let front = crate::breaker::Front::from_release(d).unwrap();
                assert_eq!((front.cell, front.next()), (src, Some(dst)));
                crossed |= cell_at(d.pos[0], d.pos[2]) != Some(src) && d.v[1] < 0.;
                high = high.max(d.pos[1]);
            }
            assert!(high > d.pos[1] + 0.18 && crossed);
            assert!(p.air.is_empty());
            assert_eq!((p.flow.launched, p.flow.landed, p.flow.impacts), (1, 1, 0));
            assert_eq!(p.cell.iter().map(|c| c.fresh).sum::<i32>(), UNIT / 2);
        }
    }

    #[test]
    fn a_new_wall_breaks_the_sheet_without_lifting_water_to_the_roof() {
        let mut p = tank(1);
        let i = W * 7 + 4;
        p.pump(None, Some(i), (UNIT / 2) as u32);
        p.cell[i].q[0] = 5.;
        p.exchange(i, i + 1, 0, &mut 1);
        p.set_bed(i + 1, 6);
        p.fly(
            |_| false,
            &Wind::over(&p.cell, p.tuning.wind(p.step, p.rain), p.step, p.rain),
        );
        let d = p.air[0];
        assert_eq!(d.lane, FREE);
        assert!(d.pos[0] < 5. && d.v[0] < 0. && d.pos[1] < 1.);
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn compaction_keeps_momentum_heat_salinity_and_curtain_boundaries() {
        let mut p = tank(2);
        let a = Drop {
            pos: [4.25, 18.5, 1.5],
            v: [4., -2., 1.],
            mass: 10,
            fresh: 0,
            mix: Blend {
                celsius: 20.,
                ..Blend::sea()
            },
            lane: FREE,
            age: 250,
        };
        let b = Drop {
            pos: [4.75, 18.5, 1.5],
            v: [0., -6., -1.],
            mass: 30,
            fresh: 30,
            mix: Blend {
                celsius: 12.,
                ..Blend::spring()
            },
            age: 20,
            ..a
        };
        p.air.extend([
            a,
            b,
            Drop {
                pos: [5., 18.5, 1.5],
                ..b
            },
            Drop {
                v: [0., 1., 0.],
                ..b
            },
            Drop { lane: 3, ..a },
            Drop { mass: UNIT, ..b },
        ]);
        let before = p.stored();
        p.join_drops(false);
        assert_eq!((p.air.len(), p.stored()), (5, before));
        let joined = p.air[0];
        assert_eq!((joined.mass, joined.fresh, joined.age), (40, 30, 250));
        assert_eq!(joined.mix.celsius, 14.);
        assert_eq!(joined.v, [1., -5., -0.5]);
        assert_eq!(joined.pos, [4.625, 18.5, 1.5]);
        assert_eq!(p.air[3].lane, 3);
    }
    #[test]
    fn full_runoff_cannot_interrupt_a_density_limited_spring() {
        // Two young parcels of each lane, all remaining slots occupied
        // by detached runoff in distinct voxels. Nothing can be gained
        // by coalescing detached water. Every lane must supply this tick.
        let mut p = Pool::new(vec![Column::default(); N]);
        p.feed = Some([16, 112, 1]);
        p.fall();
        p.step += 1;
        p.fall();
        for (i, d) in p.air.iter_mut().enumerate() {
            d.pos[1] -= if i < LANES { 0.18 } else { 0.08 };
            d.age = if i < LANES { 2 } else { 1 };
        }
        for i in 0..MAX_AIR - 2 * LANES {
            p.air.push(Drop {
                pos: [(i % W) as f32 + 0.5, 31.5, (i / W) as f32 + 0.5],
                v: [0., -1., 0.],
                mass: 6,
                fresh: 3,
                age: 48,
                lane: FREE,
                mix: Blend::sea(),
            });
            p.flow.edits += 6;
        }
        let seeded = p.flow.supplied;
        assert_eq!((seeded, p.samples(), p.error()), (1770, MAX_AIR, 0));
        p.join_drops(false);
        assert_eq!(p.samples(), MAX_AIR);
        p.step += 1;
        p.fall();
        assert_eq!(
            (p.flow.supplied, p.error(), p.samples()),
            (seeded + 885, 0, MAX_AIR)
        );
        for (lane, rate) in [90, 235, 235, 235, 90].into_iter().enumerate() {
            let mut drops = p.air.iter().filter(|d| d.lane as usize == lane);
            let older = drops.next().unwrap();
            let fresh = drops.next().unwrap();
            assert_eq!(
                (older.mass, older.fresh, older.age),
                (2 * rate, 2 * rate, 2)
            );
            assert!((older.pos[1] - 111.87).abs() < 0.0001);
            assert_eq!((fresh.mass, fresh.age), (rate, 0));
            assert!(drops.next().is_none());
        }
    }

    #[test]
    fn waves_do_not_amplify_into_a_grid_instability() {
        let mut p = tank(3);
        p.ocean = true;
        p.feed = Some([16, 112, 1]);
        let mut peak = 0f32;
        for _ in 0..800 {
            p.tick();
            peak = p
                .cell
                .iter()
                .map(|c| c.altitude().abs())
                .fold(peak, f32::max);
        }
        assert!(peak < 2.8, "peak excursion {peak}");
        assert_eq!(p.error(), 0);
        assert!(p.flow.impacts > 0 && p.flow.returned > 0);
    }
    #[test]
    fn resting_water_stays_flat_over_different_depths() {
        let mut p = tank(4);
        for i in 0..N / 2 {
            p.cell[i].bed = -1;
            p.cell[i].mass = UNIT;
        }
        for _ in 0..60 {
            p.tick();
        }
        assert!(p.cell.iter().all(|c| c.altitude() == 0. && c.q == [0., 0.]));
        assert!(p.air.is_empty());
    }
    #[test]
    fn submersion_raises_head_without_crediting_phantom_water() {
        let mut p = tank(2);
        let start = p.stored();
        let lo = [15.5, -0.7, 13.5];
        let hi = [16.5, 1.2, 14.5];
        let small = p.occupy(lo, hi, 0.4);
        assert!((small - 0.28).abs() < 1e-5);
        let i = 14 * W + 16;
        let first = p.cell[i].altitude();
        assert!((first - 0.07).abs() < 1e-5);
        p.tick();
        assert!(p.cell[i].mass < 2 * UNIT);
        for c in &mut p.cell {
            c.occupied = 0.;
        }
        assert!(p.occupy([14., -1., 12.], hi, 0.6) > small * 4.);
        p.impact_spray(i, 1.1, 1.);
        assert!(!p.air.is_empty());
        assert_eq!(p.stored(), start);
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn a_sub_eighth_drop_joins_the_right_pool() {
        let mut p = tank(1);
        p.launch(43, [4., 2., 0.], 11);
        assert_eq!(
            p.flow.start - p.cell.iter().map(|c| i64::from(c.mass)).sum::<i64>(),
            11
        );
        assert_eq!(p.error(), 0);
        for _ in 0..12 {
            p.tick();
        }
        assert_eq!(p.flow.landed, 1);
        assert!(p.cell[44..46].iter().any(|c| c.mass > UNIT));
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn discharge_controls_real_volume_and_the_number_of_threads() {
        for (rate, lanes) in [
            (1, 1),
            (14, 1),
            (84, 1),
            (85, 3),
            (354, 3),
            (355, 5),
            (885, 5),
            (4096, 5),
        ] {
            let mut p = tank(3);
            p.feed = Some([16, 112, 1]);
            p.tuning.discharge = rate;
            for _ in 0..30 {
                p.tick();
            }
            let mouths = p
                .air
                .iter()
                .filter(|d| (d.lane as usize) < LANES && d.age == 1)
                .count();
            assert_eq!(mouths, lanes);
            assert_eq!(p.flow.supplied, i64::from(rate) * 30);
            assert_eq!(p.error(), 0);
            assert!(p.air.iter().all(|d| d.fresh == d.mass && d.mass <= UNIT));
        }
    }
    #[test]
    fn wind_bends_a_thin_fall_and_gravity_changes_arrival_time() {
        let path = |gravity, windx| {
            let mut p = tank(3);
            p.tuning.discharge = 54;
            p.tuning.gravity = gravity;
            p.tuning.windx = windx;
            p.feed = Some([16, 112, 1]);
            for _ in 0..190 {
                p.tick();
                if p.flow.impacts > 0 {
                    assert_eq!(p.error(), 0);
                    println!(
                        "gravity={gravity} windx={windx} arrival={} impact={:.4?} supplied={} stored={}",
                        p.step,
                        p.impact,
                        p.flow.supplied,
                        p.stored()
                    );
                    return (p.impact[0], p.step);
                }
            }
            panic!("jet never landed")
        };
        let still = path(100, 0);
        let east = path(100, 70);
        let west = path(100, -70);
        assert!(east.0 > still.0 + 2. && west.0 < still.0 - 2.);
        assert!(path(150, 0).1 < still.1 && path(40, 0).1 > still.1);
    }
    #[test]
    fn redirected_rainfall_and_surf_balance_while_water_is_airborne() {
        let mut p = tank(3);
        p.ocean = true;
        p.feed = Some([16, 112, 2]);
        p.rain = 1.;
        p.evaporation = 0.7;
        for i in 0..200 {
            if i == 100 {
                for x in 13..19 {
                    p.set_bed(8 * W + x, 4);
                }
            }
            p.tick();
            assert_eq!(p.error(), 0);
            assert!(p.cell.iter().all(|c| (0..=c.mass).contains(&c.fresh)));
        }
        assert!(p.flow.impacts > 0 && p.flow.received > 0 && p.flow.returned > 0);
        assert!(p.flow.launched > 0 && p.flow.rain > 0 && p.flow.evaporated > 0);
        let after = p.flow.supplied;
        p.feed = None;
        p.ocean = false;
        p.rain = 0.;
        p.evaporation = 0.;
        let closed = p.stored();
        for _ in 0..140 {
            p.tick();
        }
        assert_eq!(p.flow.supplied, after);
        assert_eq!(p.stored(), closed);
    }
    #[test]
    fn high_bridge_splits_curtain_then_releases_the_retained_water() {
        let mut scene = tank(2);
        scene.feed = Some([15, 112, 2]);
        let obstruction =
            |[x, y, z]: [i32; 3]| (9..22).contains(&x) && y == 62 && (3..12).contains(&z);
        for _ in 0..81 {
            scene.tick_with(obstruction);
        }
        assert!(scene.impact[1] >= 63.);
        assert!(scene.air.iter().any(|d| d.lane == FREE && d.pos[1] >= 63.));
        assert!(
            !scene
                .air
                .iter()
                .any(|d| (d.lane as usize) < LANES && d.pos[1] < 63.)
        );
        assert_eq!(scene.error(), 0);
        scene.feed = None;
        let stored = scene.stored();
        for _ in 0..340 {
            scene.tick();
        }
        assert_eq!(scene.stored(), stored);
        assert_eq!(scene.error(), 0);
        assert!(scene.air.iter().all(|d| d.pos[1] < 10.));
    }
    #[test]
    fn rock_intercepts_and_splits_the_jet() {
        let mut clear = tank(2);
        clear.feed = Some([16, 14, 2]);
        let mut blocked = clear.clone();
        for z in 3..=5 {
            for x in 12..21 {
                blocked.set_bed(z * W + x, 5);
            }
        }
        for _ in 0..75 {
            clear.tick();
            blocked.tick();
        }
        assert!(clear.flow.impacts > 0);
        assert!(blocked.flow.impacts < clear.flow.impacts / 2);
        assert!(blocked.cell.iter().any(|c| c.fresh > 0));
        assert_eq!(blocked.error(), 0);
    }
}
