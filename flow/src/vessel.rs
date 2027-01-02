//! Hull motion in a boat's local frame. Metres are blocks, angles radians,
//! angular rates radians per second and linear velocity blocks per game tick.
//! Bow points along travel at zero slip. Positive roll lifts starboard.
use std::f32::consts::PI;

pub const ROCK: u8 = 1;
pub const CAPSIZE: u8 = 2;
pub const FLOOD: u8 = 4;
pub const SINK: u8 = 8;
pub const MODES: u8 = ROCK | CAPSIZE | FLOOD | SINK;
pub const CAPACITY: i32 = 3072;
pub const MAX: usize = 24;
const DT: f32 = 0.05;
const BEAM: f32 = 1.08;
const LENGTH: f32 = 1.58;

#[derive(Default, Clone, Copy, Debug)]
pub struct Trim {
    pub pitch: f32,
    pub roll: f32,
    pub pitch_rate: f32,
    pub roll_rate: f32,
    pub slip: f32,
    pub rowing: f32,
    pub riders: u8,
    pub speed: f32,
    pub inverted: bool,
    pub recovering: bool,
}

#[derive(Default, Clone, Copy)]
pub struct Support {
    pub surface: f32,
    pub flow: [f32; 2],
    pub wet: bool,
}

pub struct Load {
    pub riders: u8,
    /// Fraction of nominal hold capacity, including the chest.
    pub cargo: f32,
    pub water: i32,
}

impl Load {
    pub fn draft(&self) -> f32 {
        0.165
            + 0.043 * self.riders.min(4) as f32
            + 0.095 * self.cargo
            + 0.215 * self.water as f32 / CAPACITY as f32
    }

    pub fn fullness(&self) -> f32 {
        0.49 + 0.07 * self.riders.min(4) as f32
            + 0.12 * self.cargo
            + 0.18 * self.water as f32 / CAPACITY as f32
    }
}

pub struct Contact {
    /// Port bow, starboard bow, port stern, starboard stern.
    pub points: [Support; 4],
    pub forward: [f32; 2],
    pub velocity: [f32; 3],
    pub pilot_speed: f32,
    pub height: f32,
    pub load: Load,
    pub switches: u8,
}

#[derive(Debug, Default)]
pub struct Response {
    pub lift: f32,
    pub lateral: [f32; 2],
    pub bail: i32,
    pub fill: i32,
    pub stroke: Option<usize>,
    pub eject: bool,
    pub support_driver: bool,
    pub wet: u8,
    pub beam_mm: i32,
    pub heel_permille: i32,
}

pub fn stations([x, z]: [f32; 2], [fx, fz]: [f32; 2]) -> [[f32; 2]; 4] {
    [[1., -1.], [1., 1.], [-1., -1.], [-1., 1.]].map(|[a, b]| {
        [
            x + (a * LENGTH * fx - b * BEAM * fz) * 0.5,
            z + (a * LENGTH * fz + b * BEAM * fx) * 0.5,
        ]
    })
}

// The blade enters forward of the beam and outboard of the rail. Use
// the same water column for the solver impulse and the guest's first ring.
pub fn blade([x, z]: [f32; 2], [fx, fz]: [f32; 2], side: usize) -> [f32; 2] {
    let reach = if side == 0 { 1.24 } else { -1.24 };
    [x + 0.51 * fx + reach * fz, z + 0.51 * fz - reach * fx]
}

pub fn touches(depth: f32, above_keel: f32) -> bool {
    depth >= 0.03125 && (-0.12..1.04).contains(&above_keel)
}

impl Trim {
    pub fn right(&mut self) {
        self.inverted = false;
        self.recovering = true;
    }

    pub fn step(&mut self, c: Contact) -> Response {
        let mut out = Response::default();
        let [fx, fz] = c.forward;
        let [vx, vy, vz] = c.velocity;
        let amount = c.load.water;
        let loaded = amount as f32 / CAPACITY as f32;
        let draft = c.load.draft();
        let speed = vx.hypot(vz).min(1.);
        let accel = (speed - self.speed).clamp(-0.20, 0.20);
        self.speed = speed;
        let switches = c.switches;
        let rock = switches & ROCK != 0;
        let flood = switches & FLOOD != 0;
        let tip = switches & CAPSIZE != 0;
        let sinking = switches & SINK != 0 && loaded > 0.62;
        let wet = c.points.iter().filter(|p| p.wet).count();
        if wet == 0 {
            // In free flight there is no righting torque, paddle reaction
            // or column to receive bilge water. Carry angular momentum.
            self.riders = c.load.riders;
            out.eject = self.inverted && self.riders != 0;
            self.roll = (self.roll + self.roll_rate * DT).clamp(-PI, PI);
            self.pitch = (self.pitch + self.pitch_rate * DT).clamp(-0.9, 0.9);
            return out;
        }
        let mean = c
            .points
            .iter()
            .filter(|p| p.wet)
            .map(|p| p.surface)
            .sum::<f32>()
            / wet as f32;
        // A dry station beside a cliff carries no support. A rock top
        // must never enter the free-surface slope as a high column.
        let [pb, sb, ps, ss] = c.points.map(|p| {
            if p.wet {
                (p.surface - mean).clamp(-1.6, 1.6)
            } else {
                0.
            }
        });
        let transverse = 0.5 * ((sb - pb) + (ss - ps));
        let along = 0.5 * ((pb - ps) + (sb - ss));
        let side = c.points.map(|s| {
            if s.wet {
                -fz * s.flow[0] + fx * s.flow[1]
            } else {
                0.
            }
        });
        let beam_flow = side.iter().sum::<f32>() * 0.25;
        let cross = (beam_flow - 20. * (-fz * vx + fx * vz)).clamp(-4., 4.);
        let bow_turn = (side[0] + side[1] - side[2] - side[3]) * 0.5;
        let boarding = c.load.riders as f32 - self.riders as f32;
        self.riders = c.load.riders;
        if !tip && self.inverted {
            self.right();
        }
        if self.recovering && self.roll.abs() < 0.33 && self.roll_rate.abs() < 1. {
            self.recovering = false;
        }
        let mut bank = 0.;
        let mut pitch = 0.;
        if rock || tip {
            bank = (transverse / BEAM).atan() - 0.078 * cross;
            pitch = (along / LENGTH).atan() * 0.7 + accel * 0.6 - c.load.cargo * 0.045;
            self.roll_rate += 0.88 * boarding.clamp(-1., 1.);
        }
        const LIMIT: f32 = 1.14;
        let heel = bank.abs() + 0.13 * self.roll_rate.abs() + 0.30 * loaded;
        out.wet = wet as u8;
        out.beam_mm = (1000. * transverse).round() as i32;
        out.heel_permille = (1000. * heel / LIMIT).round() as i32;
        if tip && !self.recovering && !self.inverted && wet == 4 && heel > LIMIT {
            self.inverted = true;
        }
        if self.inverted {
            out.eject = self.riders != 0;
            bank = if self.roll < -0.04 || (self.roll.abs() <= 0.04 && bank < 0.) {
                -PI
            } else {
                PI
            };
            pitch *= 0.22;
        } else if self.recovering {
            bank = 0.;
            pitch = 0.;
        } else if !rock {
            bank = 0.;
            pitch = 0.;
        } else {
            bank = bank.clamp(-0.88, 0.88);
            pitch = pitch.clamp(-0.55, 0.55);
        }
        // Semi-implicit, damped angular response with heavier flooded rolls.
        let spring = if self.inverted || self.recovering {
            17.
        } else {
            42. - 12. * loaded
        };
        self.roll_rate =
            ((self.roll_rate + DT * spring * (bank - self.roll)) / (1. + DT * 7.6)).clamp(-5., 5.);
        self.pitch_rate =
            ((self.pitch_rate + DT * 44. * (pitch - self.pitch)) / (1. + DT * 8.)).clamp(-3., 3.);
        self.roll = (self.roll + self.roll_rate * DT).clamp(-PI, PI);
        self.pitch = (self.pitch + self.pitch_rate * DT).clamp(-0.9, 0.9);
        self.slip += (if rock {
            (bow_turn * 0.085).clamp(-0.47, 0.47)
        } else {
            0.
        } - self.slip)
            * 0.16;
        if !flood || self.inverted || self.recovering {
            out.bail = amount.min(if !flood { CAPACITY } else { 144 });
        } else {
            // Weir over the lowest gunwale. Debit only what is really
            // available from the wet side. The caller transfers its tracers.
            let above = mean - c.height
                + (0.5 * transverse.abs() + 0.36 * along.abs())
                + 0.32 * self.roll.sin().abs()
                + 0.13 * cross.abs()
                - 0.54;
            let flow = (above.max(0.).powf(1.5) * 350.).round() as i32;
            out.fill = flow.min(196).min(CAPACITY - amount);
            if above < -0.18 && speed > 0.045 {
                out.bail = amount.min(5);
            }
        }
        let buoyancy = if self.inverted { 0.12 } else { draft };
        let depth = mean - c.height;
        out.support_driver = self.riders > 0
            && wet >= 2
            && !self.inverted
            && !self.recovering
            && !sinking
            // A crest no more than three coarse levels over
            // a 9/16-block boat. A real plunge still goes under.
            && depth <= 0.5625 + 3. / 8.;
        let heave = (depth - buoyancy) * 0.095 - vy * 0.18;
        // Under a source block Horizon applies -0.04 gravity but only
        // 0.01 of the normal buoyant response. Cover the missing support
        // once the gunwale is immersed. Fade out before a crest launches
        // the hull. The cap also bounds acceleration under flowing water.
        let immersion = ((depth - 0.45) / 0.11).clamp(0., 1.);
        let recovery = (0.055 - 0.30 * vy).clamp(-0.026, 0.055);
        out.lift = heave.clamp(-0.026, 0.034);
        out.lift += (recovery - out.lift) * immersion;
        if sinking && !self.inverted {
            out.lift -= 0.064 * (loaded - 0.62) / 0.38;
        }
        let force = (0.003 * cross + 0.008 * self.slip * speed).clamp(-0.018, 0.018);
        out.lateral = [-fz * force, fx * force];
        // Water can move an occupied boat. Only accepted travel under
        // the driver's own directional input advances the blades.
        let paddle = c.pilot_speed;
        if !self.inverted && self.riders > 0 && paddle > 0.03 {
            let old = (self.rowing / PI) as usize;
            self.rowing = (self.rowing + 0.19 + paddle * 1.15).rem_euclid(2. * PI);
            let next = (self.rowing / PI) as usize;
            if old != next {
                out.stroke = Some(next);
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ride(s: [f32; 4], switches: u8, water: i32) -> Contact {
        Contact {
            points: s.map(|surface| Support {
                surface,
                flow: [0.; 2],
                wet: true,
            }),
            forward: [0., 1.],
            height: 0.,
            load: Load {
                riders: 0,
                cargo: 0.,
                water,
            },
            velocity: [0.; 3],
            pilot_speed: 0.,
            switches,
        }
    }
    #[test]
    fn a_dry_driver_uses_the_rail_without_disabling_real_capsize_or_sinking() {
        let mut t = Trim::default();
        let driven = |depth, water| {
            let mut c = ride([depth; 4], MODES, water);
            c.load.riders = 1;
            c
        };
        assert!(!t.step(ride([0.60; 4], MODES, 0)).support_driver);
        assert!(t.step(driven(0.60, 0)).support_driver);
        assert!(!t.step(driven(0.60, CAPACITY)).support_driver);
        assert!(!t.step(driven(1.30, 0)).support_driver);
        t.inverted = true;
        let r = t.step(driven(0.60, 0));
        assert!(r.eject && !r.support_driver);
    }

    #[test]
    fn stations_turn_with_hull_and_a_calm_lake_supplies_no_torque() {
        let a = stations([0., 0.], [0., 1.]);
        let b = stations([4., 5.], [-1., 0.]);
        for ([x, z], [u, v]) in a.into_iter().zip(b) {
            assert!(((4. - z) - u).abs() < 1e-5);
            assert!(((5. + x) - v).abs() < 1e-5);
        }
        let mut t = Trim::default();
        for _ in 0..200 {
            let mut c = ride([0.165; 4], MODES, 0);
            c.points[0] = Support {
                surface: 9.,
                ..Default::default()
            };
            let r = t.step(c);
            assert!(r.lift.abs() < 1e-5 && r.fill == 0 && t.roll == 0. && t.pitch == 0.);
        }
    }
    #[test]
    fn rolling_and_danger_are_independent_and_an_overturned_boat_can_be_righted() {
        let mut t = Trim::default();
        let sea = [-1.2, 1.7, -1.2, 1.7];
        for _ in 0..120 {
            t.step(ride(sea, ROCK, 0));
        }
        assert!(t.roll > 0.68 && t.roll < 1. && !t.inverted);
        let mut c = ride(sea, CAPSIZE, 0);
        c.load.riders = 1;
        let tipped = t.step(c);
        assert!(tipped.eject && tipped.heel_permille > 1000);
        assert_eq!((tipped.wet, tipped.beam_mm), (4, 2900));
        for _ in 0..100 {
            t.step(ride([0.16; 4], CAPSIZE, 0));
        }
        assert!(t.roll > 3.10 && t.inverted);
        t.right();
        let mut last = t.roll;
        for _ in 0..100 {
            t.step(ride([0.16; 4], CAPSIZE, 0));
            assert!((t.roll - last).abs() < 0.26);
            last = t.roll;
        }
        assert!(t.roll.abs() < 0.01 && !t.inverted && !t.recovering);
    }
    #[test]
    fn airborne_hulls_preserve_water_roll_and_inversion() {
        let mut t = Trim {
            roll: 0.7,
            roll_rate: 1.,
            ..Trim::default()
        };
        for i in 0..8 {
            let mut c = ride([0.; 4], MODES, 2250);
            c.points = [Support::default(); 4];
            c.load.riders = 1;
            c.velocity = [0.2, 0.3, -0.5];
            t.inverted = i >= 4;
            let r = t.step(c);
            assert_eq!((r.lift, r.lateral, r.stroke), (0., [0.; 2], None));
            assert_eq!((r.fill, r.bail, r.eject), (0, 0, i >= 4));
            assert_eq!((r.wet, r.beam_mm, r.heel_permille), (0, 0, 0));
            assert_eq!(t.inverted, i >= 4);
        }
        assert!((t.roll - 1.1).abs() < 1e-5);
    }
    #[test]
    fn loaded_trim_and_boarding_change_support_and_paddle_strokes_move_sides() {
        let mut t = Trim::default();
        let base = ride([0.17; 4], ROCK, 0);
        let draft = base.load.draft();
        let shape = base.load.fullness();
        let before = t.step(base);
        let mut c = ride([0.17; 4], ROCK, 0);
        c.load.riders = 1;
        c.load.cargo = 0.8;
        assert!(c.load.fullness() > shape && c.load.draft() > draft);
        let loaded = t.step(c);
        assert!(t.roll_rate > 0. && loaded.lift < before.lift);
        let mut strokes = vec![];
        for _ in 0..56 {
            let mut c = ride([0.1; 4], ROCK, 0);
            c.load.riders = 1;
            c.velocity[2] = 0.18;
            c.pilot_speed = 0.18;
            if let Some(s) = t.step(c).stroke {
                strokes.push(s);
            }
        }
        assert!(strokes.len() >= 5 && strokes.windows(2).all(|pair| pair[0] != pair[1]));
    }
    #[test]
    fn the_blade_reaches_outside_the_rail_but_not_down_a_drop() {
        let port = blade([0., 0.], [0., 1.], 0);
        let starboard = blade([0., 0.], [0., 1.], 1);
        assert!(port[0] > 1. && port[1] > 0.);
        assert_eq!(port, [-starboard[0], starboard[1]]);
        assert_eq!(blade([0., 0.], [-1., 0.], 0), [-port[1], port[0]]);
        assert!(touches(1., 0.25));
        assert!(!touches(0., 0.25));
        assert!(!touches(2., -0.5));
    }

    #[test]
    fn a_wave_moves_a_loaded_boat_without_making_a_stroke() {
        let mut t = Trim::default();
        for _ in 0..36 {
            let mut c = ride([0.26; 4], MODES, 0);
            c.load.riders = 1;
            c.load.cargo = 0.5;
            c.velocity[2] = 0.21;
            assert!(t.step(c).stroke.is_none());
            assert!(t.speed > 0.);
        }
        assert_eq!(t.rowing, 0.);
    }
    #[test]
    fn a_driven_boat_can_push_water_without_faking_velocity_or_changing_support() {
        let (mut driven, mut still) = (Trim::default(), Trim::default());
        let mut strokes = vec![];
        for step in 0..36 {
            let mut c = ride([0.26; 4], MODES, 0);
            c.load.riders = 1;
            c.pilot_speed = if step < 24 { 0.18 } else { 0. };
            let a = driven.step(c);
            let mut c = ride([0.26; 4], MODES, 0);
            c.load.riders = 1;
            let b = still.step(c);
            assert_eq!(
                (a.lift, a.lateral, a.support_driver),
                (b.lift, b.lateral, b.support_driver)
            );
            assert_eq!(driven.speed, 0.);
            assert_eq!((a.fill, a.bail, a.eject), (b.fill, b.bail, b.eject));
            if let Some(side) = a.stroke {
                assert!(step < 24);
                strokes.push(side);
            }
        }
        assert_eq!(strokes, vec![1, 0, 1]);
    }

    #[test]
    fn flooding_reduces_reserve_buoyancy_and_sinking_requires_its_own_switch() {
        let mut t = Trim::default();
        assert_eq!(t.step(ride([0.85; 4], SINK, 0)).fill, 0);
        let mut level = 0;
        for _ in 0..64 {
            let r = t.step(ride([0.85; 4], FLOOD, level));
            level += r.fill - r.bail;
            assert!((0..=CAPACITY).contains(&level));
        }
        assert_eq!(level, CAPACITY);
        let dry = t.step(ride([0.85; 4], FLOOD, level));
        let sink = t.step(ride([0.85; 4], FLOOD | SINK, level));
        assert!(dry.lift > 0. && sink.lift < 0.);
        assert_eq!(t.step(ride([0.85; 4], 0, level)).bail, level);
    }
    #[test]
    fn a_submerged_boat_clears_the_floor_and_returns_to_a_stable_draft() {
        // Integrate the vertical part of the stock floatBoat profile.
        // This is a model of an unoccupied boat, not the client steering path.
        fn settle(water: i32, switches: u8, inverted: bool, flowing: bool) -> f32 {
            let mut t = Trim {
                inverted,
                ..Trim::default()
            };
            let (mut depth, mut speed) = (2.89, 0.);
            for _ in 0..240 {
                let mut c = ride([depth; 4], switches, water);
                c.velocity[1] = speed;
                let r = t.step(c);
                speed += r.lift.clamp(-0.055, 0.055);
                if depth > 0.5625 && flowing {
                    speed -= 0.0007;
                } else {
                    let submerged = if depth > 0.5625 { 0.01 } else { depth / 0.5625 };
                    speed = (speed - 0.04 + submerged * (0.04 / 0.65)) * 0.75;
                }
                depth = (depth - speed).min(2.89);
                if depth >= 2.89 {
                    speed = 0.;
                }
                assert!(depth > 0., "flight from a still pool");
            }
            depth
        }
        for flowing in [false, true] {
            let empty = settle(0, ROCK, false, flowing);
            let loaded = settle(CAPACITY, FLOOD, false, flowing);
            assert!((0.15..0.38).contains(&empty));
            assert!(loaded > empty && loaded < 0.47);
            assert!(settle(0, CAPSIZE, true, flowing) < empty);
            assert_eq!(settle(CAPACITY, FLOOD | SINK, false, flowing), 2.89);
        }
    }
    #[test]
    fn crossing_currents_steer_a_moving_hull_without_capsizing_in_calm_water() {
        let mut t = Trim::default();
        for _ in 0..160 {
            let mut c = ride([0.21; 4], MODES, 0);
            for p in &mut c.points[..2] {
                p.flow[0] = 2.5;
            }
            let r = t.step(c);
            assert!(r.lateral[0] > 0. && !t.inverted);
        }
        assert!(t.slip < -0.15);
        for _ in 0..100 {
            t.step(ride([0.21; 4], 0, 0));
        }
        assert!(t.slip.abs() < 1e-4);
    }
}
