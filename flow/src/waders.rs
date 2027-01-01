//! Small wakes, drag and water carried out on a body. Motion history is
//! short-lived. A departing body returns its film at the last valid contact.
//! No player or entity identifier is needed to restore a stopped world.
use crate::composition::Blend;
use crate::surf::{Column, Drop, FREE, H, MAX_BED, Pool, UNIT, W, cell_at};
use std::collections::BTreeMap;

// These switches belong to the shore. The region's separate bit field uses
// the same positions for other interactions.
pub const NO_DRAG: u16 = 16;
pub const NO_TRAILS: u16 = 128;
pub const GEAR: u16 = 32768;

#[derive(Default, Clone)]
pub struct Trails {
    wet: BTreeMap<u32, Trail>,
    marks: BTreeMap<usize, Print>,
    pub steps: u64,
    pub strokes: u64,
    pub drops: u64,
    pub prints: u64,
}
#[derive(Clone, Default)]
struct Trail {
    tick: u64,
    index: usize,
    pos: [f32; 3],
    immersed: bool,
    stride: f32,
    right: bool,
    last_drip: u64,
    mass: i32,
    fresh: i32,
    mix: Blend,
}

pub struct Contact {
    pub key: u32,
    pub pos: [f32; 3],
    pub velocity: [f32; 3],
    pub height: f32,
    pub area: f32,
    pub depth: f32,
    pub load: f32,
    pub grounded: bool,
}

/// A temporary wet sole on one exposed bank cell. The transferred water
/// lives in the column, so expiring a print never changes any volume.
#[derive(Clone, Copy, Debug)]
struct Print {
    born: u64,
    bed: i32,
    pose: u16,
    scale: u8,
}
impl Print {
    fn at(now: &Contact, tick: u64, bed: i32, [dx, dz]: [f32; 2], right: bool) -> Self {
        let side = if right { 0.128 } else { -0.128 };
        let local = |x: f32| (x.clamp(0., 1.) * 31.).round() as u16;
        let u = local(now.pos[0].fract() - dz * side);
        let v = local(now.pos[2].fract() + dx * side);
        let yaw = (dz.atan2(dx) * 64. / std::f32::consts::TAU).round() as i16;
        Self {
            born: tick,
            bed,
            pose: u | (v << 5) | ((yaw as u16 & 63) << 10),
            scale: ((now.area.sqrt() * 9.).round() as u8).clamp(3, 12),
        }
    }
}

impl Trails {
    fn imprint(&mut self, index: usize, print: Print) {
        // One contact per block is enough for a small voxel print. Replace
        // the oldest fading contact before allocating beyond the limit.
        if self.marks.len() >= 96 && !self.marks.contains_key(&index) {
            if let Some((&old, _)) = self.marks.iter().min_by_key(|(_, m)| m.born) {
                self.marks.remove(&old);
            }
        }
        self.marks.insert(index, print);
    }

    pub fn age_marks(&mut self, now: u64, cells: &[Column]) {
        self.marks.retain(|&i, p| {
            let c = &cells[i];
            now.wrapping_sub(p.born) < 128
                && c.mass <= 8
                && c.bed == p.bed
                && c.film.ice == 0
                && c.film.snow == 0
        });
    }

    pub fn mark(&self, index: usize, now: u64, bed: i32) -> Option<(u16, u8, u8)> {
        let p = self.marks.get(&index)?;
        let age = now.wrapping_sub(p.born);
        if age >= 128 || p.bed != bed {
            return None;
        }
        let wet = ((128 - age).min(96) * 255 / 96) as u8;
        Some((p.pose, p.scale, wet))
    }
}

pub type Parcel = (usize, i32, i32, Blend);

pub fn hold(held: &mut Vec<Parcel>, (at, n, fresh, mix): Parcel) {
    if n == 0 {
        return;
    }
    if let Some(v) = held.iter_mut().find(|v| v.0 == at) {
        v.1 += n;
        v.2 += fresh;
        v.3.mix(mix, n as f32 / v.1 as f32);
    } else {
        held.push((at, n, fresh, mix));
    }
}

impl Trail {
    fn remainder(&self) -> Parcel {
        (self.index, self.mass, self.fresh, self.mix)
    }

    fn dip(&mut self, c: &mut Column, amount: i32) {
        let n = (amount - self.mass).clamp(0, c.mass / 8);
        if n > 0 {
            self.fresh += c.take(n);
            self.mass += n;
            self.mix.mix(c.mix, n as f32 / self.mass as f32);
        }
    }

    fn bead(&mut self) -> i32 {
        let fresh = i32::from(self.fresh * 2 >= self.mass);
        self.mass -= 1;
        self.fresh -= fresh;
        fresh
    }

    fn travel(&mut self, now: &Contact, advance: f32) -> Option<[f32; 2]> {
        let dx = now.pos[0] - self.pos[0];
        let dz = now.pos[2] - self.pos[2];
        let d = dx.hypot(dz);
        self.stride += d;
        if d <= 0.001 || self.stride < advance {
            return None;
        }
        self.stride %= advance;
        self.right = !self.right;
        Some([dx / d, dz / d])
    }
}

impl Trails {
    pub fn stored(&self) -> i64 {
        self.wet.values().map(|v| i64::from(v.mass)).sum()
    }

    pub fn active(&self, key: u32) -> bool {
        self.wet.contains_key(&key)
    }

    pub fn for_save<'a>(&self, held: &'a [Parcel]) -> std::borrow::Cow<'a, [Parcel]> {
        if self.stored() == 0 {
            return std::borrow::Cow::Borrowed(held);
        }
        let mut result = held.to_vec();
        for film in self.wet.values() {
            hold(&mut result, film.remainder());
        }
        std::borrow::Cow::Owned(result)
    }

    pub fn finish(&mut self, now: u64, held: &mut Vec<Parcel>) {
        self.wet.retain(|_, trail| {
            if trail.tick == now {
                return true;
            }
            hold(held, trail.remainder());
            false
        });
    }
}

/// Relative wet-equipment response. Slot coverage is applied separately.
/// Unknown non-empty modded armour uses the middle fabric weight.
pub fn weight(item: &str) -> f32 {
    let path = item.rsplit(':').next().unwrap_or(item);
    if path == "air" || path.is_empty() {
        return 0.;
    }
    match path.split('_').next() {
        Some("netherite" | "golden") => 1.22,
        Some("iron" | "copper") => 1.,
        Some("diamond" | "chainmail") => 0.76,
        Some("leather" | "elytra") => 0.24,
        _ => 0.5,
    }
}

pub fn resistance(depth: f32, height: f32, load: f32) -> (f32, f32) {
    let covered = (depth / height.max(0.1)).clamp(0., 1.);
    let weight = load.clamp(0., 1.5);
    ((0.036 + 0.019 * weight) * covered, 0.005 * weight * covered)
}

/// Oppose movement relative to the local current. Convert water velocity
/// from blocks/second to the entity's blocks/tick before matching the two.
pub fn drag(body: [f32; 3], water: [f32; 2], depth: f32, height: f32, load: f32) -> [f64; 3] {
    let (drag, gravity) = resistance(depth, height, load);
    [
        ((water[0] * crate::surf::DT - body[0]) * drag).clamp(-0.015, 0.015) as f64,
        (-body[1] * drag * 0.6 - gravity).clamp(-0.019, 0.012) as f64,
        ((water[1] * crate::surf::DT - body[2]) * drag).clamp(-0.015, 0.015) as f64,
    ]
}

impl Pool {
    pub fn wade(&mut self, now: Contact) {
        let Some(i) = cell_at(now.pos[0], now.pos[2]) else {
            return;
        };
        let wet = now.depth >= 0.018 && self.cell[i].mass >= UNIT / 32;
        let previous = self.trails.wet.remove(&now.key);
        let mut track = match previous {
            Some(t) if t.tick == self.step => {
                self.trails.wet.insert(now.key, t);
                return;
            }
            Some(t)
                if t.tick.wrapping_add(1) == self.step
                    && (now.pos[0] - t.pos[0]).hypot(now.pos[2] - t.pos[2]) <= 1.6
                    && (now.pos[1] - t.pos[1]).abs() <= 2.5 =>
            {
                t
            }
            old => {
                if let Some(t) = old {
                    hold(&mut self.held, t.remainder());
                }
                if !wet || self.trails.wet.len() >= 128 {
                    return;
                }
                Trail {
                    pos: now.pos,
                    last_drip: self.step,
                    ..Trail::default()
                }
            }
        };
        let swimming = now.depth > now.height * 0.68 && !now.grounded;
        let stride = if swimming { 1.32 } else { 0.62 };
        let step = track.travel(&now, stride * now.area.sqrt().clamp(0.79, 1.5));
        let speed = now.velocity[0].hypot(now.velocity[2]).min(0.9);
        if wet {
            let depth = (now.depth / now.height.max(0.1)).min(1.);
            let amount = ((3. + depth * 12. + now.load * 4.) * now.area.sqrt())
                .round()
                .clamp(1., 24.) as i32;
            track.dip(&mut self.cell[i], amount);
            if let Some([dx, dz]) = step {
                let side = if track.right { 0.22 } else { -0.22 };
                let foot = cell_at(now.pos[0] - dz * side, now.pos[2] + dx * side)
                    .filter(|j| self.cell[*j].mass > 0)
                    .unwrap_or(i);
                let strength = (speed * 1.7 + 0.063) * now.area.sqrt() * (1.0 + now.load * 0.5);
                if swimming {
                    self.disturb(foot, strength, [-dx * 1.9, -dz * 1.9]);
                    self.trails.strokes += 1;
                } else if now.grounded {
                    self.disturb(foot, strength, [dx, dz]);
                    self.impact_spray(foot, strength.min(0.31), now.area);
                    self.trails.steps += 1;
                }
            }
        } else if track.mass > 0 {
            // An actual transfer darkens this bank. Never create a print on
            // an unseen floor several blocks below a bridge or a flying mob.
            if let Some(direction) = step
                && now.grounded
                && (now.pos[1] - self.cell[i].bed as f32).abs() < 0.18
                && self.cell[i].bed < MAX_BED
            {
                let fresh = track.bead();
                self.cell[i].receive(1, fresh, 0., track.mix);
                self.cell[i].wet = 1.;
                self.trails.prints += 1;
                self.trails.imprint(
                    i,
                    Print::at(&now, self.step, self.cell[i].bed, direction, track.right),
                );
            }
            if track.mass > 0
                && (track.immersed || self.step.wrapping_sub(track.last_drip) >= 5)
                && self.secondary_room()
            {
                let side = if track.right { 0.18 } else { -0.18 };
                let fresh = track.bead();
                self.air.push(Drop {
                    pos: [
                        (now.pos[0] + side).clamp(0.001, W as f32 - 0.001),
                        (now.pos[1] + now.height.min(2.5) * 0.59).clamp(-7.99, 177.),
                        (now.pos[2] - 0.08).clamp(0.001, H as f32 - 0.001),
                    ],
                    v: [
                        (now.velocity[0] * 7.).clamp(-4., 4.),
                        -0.32,
                        (now.velocity[2] * 7.).clamp(-4., 4.),
                    ],
                    mass: 1,
                    fresh,
                    mix: track.mix,
                    age: 0,
                    lane: FREE,
                });
                self.flow.launched += 1;
                self.trails.drops += 1;
                track.last_drip = self.step;
            }
        }
        if wet || track.mass > 0 {
            track.tick = self.step;
            track.pos = now.pos;
            track.index = i;
            track.immersed = wet;
            self.trails.wet.insert(now.key, track);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::N;
    fn bank() -> Pool {
        let mut cells = vec![Column::default(); N];
        for z in 0..H {
            for x in 0..4 {
                let c = &mut cells[x + z * W];
                c.mass = UNIT;
                c.fresh = 3 * UNIT / 4;
                c.mix.mud = 0.37;
            }
        }
        let mut pool = Pool::new(cells);
        pool.ocean = false;
        pool.swell = 0.;
        pool
    }
    fn actor(x: f32, depth: f32) -> Contact {
        Contact {
            key: 7,
            pos: [x, 0., 4.25],
            velocity: [0.28, 0., 0.],
            height: 1.72,
            area: 0.4,
            depth,
            load: 0.,
            grounded: true,
        }
    }
    #[test]
    fn exiting_water_pays_for_every_footprint_and_drip() {
        let mut p = bank();
        p.wade(actor(3.69, 0.80));
        let wet = p.trails.stored();
        assert!(wet >= 4);
        assert_eq!(p.error(), 0);
        p.step += 1;
        p.wade(actor(4.36, 0.));
        assert_eq!(p.trails.stored(), wet - 2);
        assert_eq!(p.trails.prints, 1);
        assert_eq!(p.trails.drops, 1);
        assert_eq!(p.air.len(), 1);
        assert_eq!(p.air[0].mix.mud, 0.37);
        assert_eq!(p.cell[4 + 4 * W].mass, 1);
        assert_eq!(p.cell[4 + 4 * W].wet, 1.);
        let fresh = p.air[0].fresh
            + p.cell[4 + 4 * W].fresh
            + p.trails.wet[&7].fresh
            + p.cell[3 + 4 * W].fresh;
        assert_eq!(fresh, 3 * UNIT / 4);
        assert_eq!(p.error(), 0);
        p.tick();
        p.tick();
        assert_eq!(p.trails.stored(), 0);
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn a_teleport_or_an_unloaded_swimmer_cannot_take_water_to_another_bank() {
        let mut p = bank();
        p.wade(actor(3.55, 1.2));
        let wet = p.trails.stored();
        p.step += 1;
        p.wade(actor(24.55, 0.));
        assert_eq!(p.trails.stored(), 0);
        assert_eq!(p.trails.drops + p.trails.prints, 0);
        assert_eq!(i64::from(p.held[0].1), wet);
        assert_eq!(p.held[0].0, 3 + 4 * W);
        assert_eq!(p.error(), 0);
        p.tick();
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn a_walk_and_a_swim_generate_separate_pulses_and_idle_feet_do_not() {
        let mut p = bank();
        for _ in 0..8 {
            p.wade(actor(0.5, 0.3));
            p.step += 1;
        }
        assert_eq!((p.trails.steps, p.trails.strokes), (0, 0));
        p.wade(actor(1.24, 0.3));
        assert_eq!(p.trails.steps, 1);
        p.step += 1;
        let mut stroke = actor(2.64, 1.4);
        stroke.grounded = false;
        p.wade(stroke);
        assert_eq!(p.trails.strokes, 1);
        assert!(p.cell[2 + 4 * W].foam > 0.);
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn a_full_spray_budget_defers_the_coat_without_losing_or_creating_a_drop() {
        let mut p = bank();
        p.wade(actor(3.98, 0.8));
        let wet = p.trails.stored();
        assert!(wet > 0);
        p.air = vec![
            Drop {
                pos: [2., 3., 1.],
                v: [0.; 3],
                mass: 1,
                fresh: 1,
                mix: Blend::default(),
                age: 0,
                lane: FREE
            };
            crate::surf::MAX_AIR
        ];
        p.flow.start += p.air.len() as i64;
        p.step += 1;
        p.wade(actor(4.02, 0.));
        assert_eq!(p.trails.drops, 0);
        assert_eq!(p.trails.stored(), wet);
        assert_eq!(p.error(), 0);
        p.trails.finish(p.step + 1, &mut p.held);
        assert_eq!(p.trails.stored(), 0);
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn relative_drag_and_gear_loading_are_bounded_at_both_depth_limits() {
        let rest = drag([0.1, 0., -0.05], [2., -1.], 1., 1., 0.);
        assert_eq!(rest, [0.; 3]);
        assert_eq!(drag([0.3, 0., 0.], [0.; 2], 0., 1.7, 1.), [0.; 3]);
        let loaded = drag([4., 6., -2.], [0.; 2], 2., 1.6, 1.);
        assert!(loaded[0] < 0. && loaded[1] < 0. && loaded[2] > 0.);
        assert!(loaded.into_iter().all(|x| x.abs() < 0.02));
        assert!(weight("minecraft:iron_chestplate") > weight("minecraft:leather_chestplate"));
        assert!(weight("minecraft:diamond_boots") > weight("minecraft:air"));
        let mut bare = bank();
        let mut heavy = bare.clone();
        bare.wade(actor(2.4, 0.84));
        heavy.wade(Contact {
            load: 1.,
            ..actor(2.4, 0.84)
        });
        assert!(heavy.trails.stored() > bare.trails.stored());
        assert_eq!(heavy.error(), 0);
    }
}
