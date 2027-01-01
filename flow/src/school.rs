//! Only the water and moved sediment persist. Live entity numbers have
//! meaning for this visit, so reactions and cooldowns expire locally.
use crate::surf::{Column, Pool, UNIT, W, cell_at};
use std::collections::VecDeque;

pub fn fish(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:cod" | "minecraft:salmon" | "minecraft:tropical_fish" | "minecraft:pufferfish"
    )
}

#[derive(Clone, Copy)]
struct Signal {
    step: u64,
    cell: usize,
    strength: f32,
    // A startled neighbor relays its heading once. This prevents a
    // startled school from sustaining itself in undisturbed water.
    heading: Option<[f32; 2]>,
}

#[derive(Clone, Default)]
pub struct School {
    signals: VecDeque<Signal>,
    recent: VecDeque<(u32, u64)>,
    pub wakes: u64,
    pub turns: u64,
}

fn center(i: usize) -> [f32; 2] {
    [(i % W) as f32 + 0.5, (i / W) as f32 + 0.5]
}

fn connected(cells: &[Column], i: usize, j: usize) -> bool {
    let a = cells[i];
    let b = cells[j];
    let sill = a.bed.max(b.bed);
    a.mass - (sill - a.bed) * UNIT >= UNIT / 8 && b.mass - (sill - b.bed) * UNIT >= UNIT / 8
}

// Follow the line of the disturbance through connected water. A diagonal
// touch between the corners of two pools cannot transmit a signal.
fn reaches(cells: &[Column], from: usize, to: usize) -> bool {
    let [x, z] = center(from);
    let [tx, tz] = center(to);
    let steps = (tx - x).abs().max((tz - z).abs()) as usize;
    let mut prev = from;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        let Some(next) = cell_at(x + (tx - x) * t, z + (tz - z) * t) else {
            return false;
        };
        let dx = prev % W != next % W;
        let dz = prev / W != next / W;
        if dx && dz {
            let corners = [prev / W * W + next % W, next / W * W + prev % W];
            if !corners
                .into_iter()
                .any(|j| connected(cells, prev, j) && connected(cells, j, next))
            {
                return false;
            }
        } else if !connected(cells, prev, next) {
            return false;
        }
        prev = next;
    }
    true
}

impl School {
    pub fn alert(&mut self, step: u64, cell: usize, strength: f32) {
        if strength < 0.12 {
            return;
        }
        if let Some(s) = self
            .signals
            .iter_mut()
            .rev()
            .find(|s| s.cell == cell && s.heading.is_none() && step.wrapping_sub(s.step) < 5)
        {
            s.strength = s.strength.max(strength);
            return;
        }
        self.add(Signal {
            step,
            cell,
            strength,
            heading: None,
        });
    }
    fn add(&mut self, s: Signal) {
        // A crowd leaving one cell passes on one heading. Otherwise the
        // first 32 fish can evict the very splash the others should hear.
        if s.heading.is_some()
            && self.signals.iter().rev().any(|old| {
                old.cell == s.cell && old.heading.is_some() && s.step.wrapping_sub(old.step) < 3
            })
        {
            return;
        }
        if self.signals.len() == 32 {
            // At capacity, preserve direct disturbances ahead of second-hand
            // signals. Removing in place keeps expiration ordered by step.
            if let Some(i) = self.signals.iter().position(|old| old.heading.is_some()) {
                self.signals.remove(i);
            } else if s.heading.is_some() {
                return;
            } else {
                self.signals.pop_front();
            }
        }
        self.signals.push_back(s);
    }
    pub fn turn(&mut self, cells: &[Column], step: u64, key: u32, i: usize) -> [f32; 2] {
        while self
            .signals
            .front()
            .is_some_and(|s| step.wrapping_sub(s.step) > 12)
        {
            self.signals.pop_front();
        }
        while self
            .recent
            .front()
            .is_some_and(|e| step.wrapping_sub(e.1) > 28)
        {
            self.recent.pop_front();
        }
        if self.signals.is_empty()
            || cells[i].mass < UNIT / 8
            || self.recent.iter().any(|e| e.0 == key)
        {
            return [0.; 2];
        }
        let [x, z] = center(i);
        let delay = 1 + u64::from(key % 3);
        let mut choice = None;
        let mut best = 0.;
        for s in &self.signals {
            let age = step.wrapping_sub(s.step);
            if age < delay {
                continue;
            }
            let [sx, sz] = center(s.cell);
            let (dx, dz) = (x - sx, z - sz);
            let range = if s.heading.is_some() {
                3.1
            } else {
                2. + s.strength.min(1.) * 5.
            };
            let d2 = dx * dx + dz * dz;
            if d2 > range * range {
                continue;
            }
            let d = d2.sqrt();
            let weight = s.strength / (1. + 0.44 * d + 0.08 * age as f32);
            if weight <= best || age < delay + (d * 0.65) as u64 || !reaches(cells, s.cell, i) {
                continue;
            }
            let aim = s.heading.unwrap_or_else(|| {
                if d > 0. {
                    [dx / d, dz / d]
                } else {
                    let a = (key % 29) as f32 * 2.39996;
                    [a.cos(), a.sin()]
                }
            });
            best = weight;
            choice = Some((aim, s.heading.is_none()));
        }
        let Some(([dx, dz], direct)) = choice else {
            return [0.; 2];
        };
        let sign = if key % 2 == 0 { 1. } else { -1. };
        for [u, v] in [[dx, dz], [-sign * dz, sign * dx], [sign * dz, -sign * dx]] {
            let Some(target) = cell_at(x + u, z + v) else {
                continue;
            };
            if !reaches(cells, i, target) {
                continue;
            }
            if direct {
                self.add(Signal {
                    step,
                    cell: i,
                    strength: 0.21,
                    heading: Some([u, v]),
                });
            }
            if self.recent.len() == 128 {
                self.recent.pop_front();
            }
            self.recent.push_back((key, step));
            let impulse = 0.021 + 0.031 * best.min(1.);
            self.turns = self.turns.saturating_add(1);
            return [u * impulse, v * impulse];
        }
        [0.; 2]
    }
}

impl Pool {
    /// Alternate the side of each tail stroke. The wake is strongest near
    /// the surface and advects with the water. A stroke near the bottom
    /// resuspends some of the finite bed deposit, even without whitewater.
    pub fn tail(&mut self, key: u32, i: usize, feet: f32, depth: f32, v: [f32; 3], area: f32) {
        let phase = self.step.wrapping_add(u64::from(key));
        if phase % 3 != 0 {
            return;
        }
        let c = &mut self.cell[i];
        let [vx, vz] = c.velocity();
        let (x, z) = (v[0] * 20. - vx, v[2] * 20. - vz);
        let speed = x.hypot(z);
        if speed < 0.18 || c.mass < UNIT / 16 || depth <= 0. {
            return;
        }
        let beat = (speed * area.sqrt()).min(1.6) * self.tuning.impact as f32 * 0.01;
        if beat <= 0. {
            return;
        }
        let side = if phase % 6 == 0 { 0.8 } else { -0.8 };
        let jet = 0.093 * beat / (1. + depth * depth) / speed;
        c.q[0] = (c.q[0] - (x + side * z) * jet).clamp(-18., 18.);
        c.q[1] = (c.q[1] - (z - side * x) * jet).clamp(-18., 18.);
        let gap = (feet - c.bed as f32).max(0.);
        if gap < 0.48 && c.deposit > 0. {
            crate::composition::settle(c, 0.45 + beat * (1. - gap / 0.48));
        }
        self.school.wakes = self.school.wakes.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::N;
    const I: usize = 10 * W + 10;

    fn pond() -> Pool {
        let mut p = Pool::new(vec![
            Column {
                bed: -2,
                mass: 2 * UNIT,
                deposit: 0.6,
                ..Default::default()
            };
            N
        ]);
        p.ocean = false;
        p
    }
    #[test]
    fn schools_react_in_order_and_relay_once() {
        let mut p = pond();
        p.disturb(I, 0.22, [0.; 2]);
        let s = &mut p.school;
        assert_eq!(s.turn(&p.cell, 0, 3, I + 2), [0.; 2]);
        assert_eq!(s.turn(&p.cell, 2, 4, I + 2), [0.; 2]);
        assert_eq!(s.turn(&p.cell, 2, 3, I + 4), [0.; 2]);
        assert!(s.turn(&p.cell, 2, 3, I + 2)[0] > 0.);
        assert_eq!(s.turn(&p.cell, 3, 3, I + 2), [0.; 2]);
        assert!(s.turn(&p.cell, 4, 6, I + 4)[0] > 0.);
        assert_eq!(s.turn(&p.cell, 9, 9, I + 6), [0.; 2]);
        assert_eq!(s.turn(&p.cell, 18, 12, I + 3), [0.; 2]);
        assert_eq!(s.turns, 2);
    }
    #[test]
    fn banks_stop_startle_and_fish_turn_along_a_wall() {
        let mut p = pond();
        p.disturb(I, 1., [0.; 2]);
        p.cell[I + 1].mass = 0;
        p.cell[I + W].mass = 0;
        assert_eq!(p.school.turn(&p.cell, 7, 4, I + W + 1), [0.; 2]);
        assert_eq!(p.school.turn(&p.cell, 7, 4, I + 2), [0.; 2]);
        p.cell[I + 1].bed = 0;
        p.cell[I + 1].mass = UNIT;
        assert_eq!(p.school.turn(&p.cell, 7, 4, I + 2), [0.; 2]);
        p.cell[I + 1].bed = -1;
        let [x, z] = p.school.turn(&p.cell, 7, 4, I - W);
        assert_eq!(x, 0.);
        assert!(z < 0.);
        p.cell[I + 2].mass = 0;
        let [x, z] = p.school.turn(&p.cell, 7, 6, I + 1);
        assert_eq!(x, 0.);
        assert!(z > 0.);
    }
    #[test]
    fn fish_tail_alternates_and_bed_silt_stays_finite() {
        let mut p = pond();
        p.tail(0, I, -2., 2., [0.; 3], 0.35);
        assert_eq!(p.cell[I].q, [0.; 2]);
        let mut other = p.clone();
        let v = [0.12, 0., 0.];
        p.tail(0, I, -0.4, 0.4, v, 0.35);
        other.tail(3, I, -0.4, 0.4, v, 0.35);
        assert!(p.cell[I].q[0] < 0. && p.cell[I].q[1] > 0.);
        assert_eq!(p.cell[I].q[1], -other.cell[I].q[1]);
        assert_eq!(p.cell[I].mix.silt, 0.);
        p.tail(0, I + 1, -1.97, 1.97, v, 0.35);
        let c = p.cell[I + 1];
        assert!(c.mix.silt > 0. && c.q[0].abs() < p.cell[I].q[0].abs());
        assert!((c.deposit + 2. * c.mix.silt - 0.6).abs() < 1e-6);
        assert_eq!(p.school.wakes, 2);
        assert!(p.school.signals.is_empty());
        for _ in 0..25 {
            p.tick();
        }
        assert_eq!(p.error(), 0);
        assert_eq!(p.trails.steps, 0);
    }
    #[test]
    fn a_school_shares_a_heading_without_drowning_out_the_next_splash() {
        let mut p = pond();
        p.school.alert(0, I, 0.8);
        for key in 0..40 {
            assert!(p.school.turn(&p.cell, 5, key, I + 1)[0] > 0.);
        }
        assert_eq!(p.school.signals.len(), 2);
        assert!(p.school.turn(&p.cell, 8, 41, I + 3)[0] > 0.);
        for i in 0..31 {
            p.school.alert(8, i, 0.8);
        }
        assert_eq!(p.school.signals.len(), 32);
        assert!(p.school.signals.iter().all(|s| s.heading.is_none()));
        assert_eq!(p.school.signals.front().unwrap().cell, I);
        p.school.alert(9, I + 4, 0.9);
        assert_eq!(p.school.signals.back().unwrap().cell, I + 4);
        assert_eq!(p.school.signals.front().unwrap().cell, 0);
    }

    #[test]
    fn a_crowded_pool_bounds_alerts_and_keeps_non_fish_on_land_rules() {
        let mut p = pond();
        for i in 0..N {
            p.school.alert(0, i, 0.8);
        }
        assert_eq!(p.school.signals.len(), 32);
        for id in 0..400 {
            let _ = p.school.turn(&p.cell, 5, id, N - W - 4);
        }
        assert_eq!(p.school.turns, 400);
        assert_eq!(p.school.recent.len(), 128);
        assert_eq!(p.school.recent.front(), Some(&(272, 5)));
        assert_eq!(p.school.turn(&p.cell, 6, 399, N - W - 4), [0.; 2]);
        assert_eq!(p.school.turn(&p.cell, 40, 399, N - W - 4), [0.; 2]);
        assert!(p.school.recent.is_empty() && p.school.signals.is_empty());
        assert!(fish("minecraft:cod") && fish("minecraft:salmon"));
        assert!(!fish("example:salmon") && !fish("minecraft:player"));
    }
}
