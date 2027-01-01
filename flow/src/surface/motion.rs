//! Estimate local surface motion on ordinary Horizon water. This is a
//! view of the loaded surface. It never alters levels or server forces.
use super::slot;
use super::{Water, WaterScene};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    #[default]
    Pool,
    River,
    Swamp,
    Sea,
    Ice,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motion {
    pub reach: Reach,
    sky: u8,
    flowing: bool,
    pub chop: f32,
    pub swell: f32,
    pub current: [f32; 2],
}
impl Motion {
    pub fn site(biome: &str, sky: u8, flowing: bool) -> Self {
        let reach = if biome.ends_with("ocean") {
            Reach::Sea
        } else if biome.ends_with("swamp") {
            Reach::Swamp
        } else if biome.ends_with("river") {
            Reach::River
        } else if biome.ends_with("grove")
            || biome.contains("snowy")
            || biome.contains("frozen")
            || biome.contains("peaks")
        {
            Reach::Ice
        } else {
            Reach::Pool
        };
        Self {
            reach,
            sky,
            flowing,
            ..Default::default()
        }
    }

    #[cfg(test)]
    pub fn exposed() -> Self {
        Self {
            chop: 1.,
            ..Default::default()
        }
    }

    pub fn grain(self) -> f32 {
        (self.chop + self.swell * 0.38).clamp(0., 1.)
    }

    fn local(mut self, depth: f32, open: f32, gradient: [f32; 2], gust: f32, rain: f32) -> Self {
        let light = (self.sky as f32 / 15.).clamp(0., 1.);
        let wind = open * light * light;
        let slope = gradient[0].hypot(gradient[1]);
        // Estimate current only from a connected fall in surface level.
        // A flat river does not acquire a direction from its biome name.
        let run = (slope * 2.4).min(1.);
        self.current = gradient.map(|v| v * run / slope.max(0.0001));
        let disturbance = if self.flowing { 0.28 } else { 0. };
        let strength = match self.reach {
            Reach::Sea => 0.54 + 0.24 * gust,
            Reach::River => 0.14 + 0.40 * gust,
            Reach::Pool => 0.48 * gust,
            Reach::Ice => 0.26 * gust * gust,
            Reach::Swamp => 0.08 * gust,
        };
        let weather = (strength + rain * 0.71).min(1.) * wind;
        self.chop = (weather + 0.44 * run + disturbance).min(1.);
        // Swells have room to build only in deep, exposed water. Even a
        // closed pool in an ocean biome can be completely at rest.
        self.swell = if self.reach == Reach::Sea {
            (0.82 + 0.33 * rain) * wind * ((depth - 0.6) * 0.24).clamp(0., 1.)
        } else {
            0.
        };
        self
    }
}

impl WaterScene {
    pub(super) fn survey_motion(&mut self) {
        if !self.options.enabled("ripples") {
            for w in self.water.iter_mut().flatten() {
                w.motion.chop = 0.;
                w.motion.swell = 0.;
                w.motion.current = [0.; 2];
            }
            return;
        }
        let now = self.clock.rem_euclid(24000) as f64;
        // A passing gust has a front, a trailing edge and long calm intervals.
        // Keep its phase fixed to world coordinates, independent of the window.
        let phase = now * std::f64::consts::TAU / 400.;
        for (i, &(x, z)) in self.columns.iter().enumerate() {
            let Some(w) = self.water[i] else { continue };
            let at = |dx: i32, dz: i32| -> Option<Water> {
                let j = slot(self.origin, self.side, x + dx, z + dz)?;
                self.water[j].filter(|v| (v.y - w.y).abs() < 0.95)
            };
            let mut gradient = [0.; 2];
            let mut open = 0;
            for (k, (dx, dz)) in super::NEIGHBORS.into_iter().enumerate() {
                let Some(next) = at(dx, dz) else { continue };
                let drop = (w.y - next.y) as f32;
                gradient[k / 2] += if k % 2 == 0 { drop } else { -drop };
                open += 1;
                if at(dx * 2, dz * 2).is_some() {
                    open += 1;
                    if at(dx * 3, dz * 3).is_some() {
                        open += 1;
                    }
                }
            }
            let exposure = ((open as f32 - 4.) * 0.125).clamp(0., 1.);
            let gust =
                ((phase - 0.119 * x as f64 - 0.057 * z as f64).cos() as f32 * 1.4 - 0.40).max(0.);
            let motion = w
                .motion
                .local(w.optics.depth, exposure, gradient, gust, self.storm);
            self.water[i] = Some(Water { motion, ..w });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn water_can_settle_in_the_lee_of_a_wall_and_a_gust_can_cross_a_lake() {
        let quiet = Motion::site("minecraft:plains", 15, false);
        let sea = Motion::site("minecraft:deep_ocean", 15, false);
        let fen = Motion::site("minecraft:mangrove_swamp", 15, false);
        let cold = Motion::site("minecraft:snowy_slopes", 15, false);
        for w in [quiet, sea, fen, cold] {
            let sheltered = w.local(6., 0., [0.; 2], 1., 1.);
            assert_eq!((sheltered.grain(), sheltered.swell), (0., 0.));
        }
        let wake = |site: Motion, depth, gust| site.local(depth, 1., [0.; 2], gust, 0.);
        assert_eq!(wake(quiet, 4., 0.).grain(), 0.);
        assert!(wake(quiet, 4., 1.).grain() > wake(cold, 4., 1.).grain());
        assert!(wake(cold, 4., 1.).grain() > wake(fen, 4., 1.).grain());
        assert!(wake(sea, 6., 1.).swell > wake(sea, 2., 1.).swell);
        assert_eq!(wake(sea, 0.5, 1.).swell, 0.);
    }

    #[test]
    fn stream_direction_tracks_the_water_gradient_even_in_shade() {
        let creek = Motion::site("minecraft:river", 0, true);
        let a = creek.local(0.6, 1., [0.2, -0.03], 0., 0.);
        let b = creek.local(0.6, 1., [-0.2, 0.03], 1., 1.);
        assert!(a.current[0] > 0. && a.current[1] < 0.);
        assert_eq!(b.current, a.current.map(|v| -v));
        assert_eq!(a.grain(), b.grain());
        assert!(a.grain() > 0. && a.swell == 0.);
    }
}
