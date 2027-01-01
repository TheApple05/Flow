//! A parcel carries its own temperature and independent tracer concentrations.
//! Fresh and salt water volumes are tracked separately, in integer units.
//! Concentrations are normalized visual and environmental indices, not ppm.
use crate::{
    film,
    surf::{Column, UNIT},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    pub celsius: f32,
    pub minerals: f32,
    pub dissolved: f32,
    pub organic: f32,
    pub pollution: f32,
    pub still: f32,
    pub algae: f32,
    pub silt: f32,
    pub mud: f32,
}
impl Default for Blend {
    fn default() -> Self {
        Self {
            celsius: 15.,
            minerals: 0.08,
            dissolved: 0.12,
            organic: 0.,
            pollution: 0.,
            still: 0.,
            algae: 0.,
            silt: 0.,
            mud: 0.,
        }
    }
}
impl Blend {
    pub fn with_value(mut self, name: &str, value: i32) -> Result<Self, &'static str> {
        if name == "celsius" {
            if !(-5..=100).contains(&value) {
                return Err("Use -5 to 100 degrees C");
            }
            self.celsius = value as f32;
        } else {
            if !(0..=100).contains(&value) {
                return Err("Use 0 to 100 percent");
            }
            let field = match name {
                "minerals" => &mut self.minerals,
                "dissolved" => &mut self.dissolved,
                "organic" => &mut self.organic,
                "pollution" => &mut self.pollution,
                "still" => &mut self.still,
                "algae" => &mut self.algae,
                "silt" => &mut self.silt,
                "mud" => &mut self.mud,
                _ => {
                    return Err(
                        "Use celsius, minerals, dissolved, organic, pollution, still, algae, silt or mud",
                    );
                }
            };
            *field = value as f32 / 100.;
        }
        Ok(self)
    }
    pub fn rain() -> Self {
        Self {
            celsius: 9.,
            minerals: 0.,
            dissolved: 0.012,
            ..Self::default()
        }
    }
    pub fn spring() -> Self {
        Self {
            celsius: 10.,
            minerals: 0.39,
            dissolved: 0.25,
            ..Self::default()
        }
    }
    pub fn sea() -> Self {
        Self {
            celsius: 16.,
            minerals: 0.65,
            dissolved: 0.72,
            organic: 0.045,
            ..Self::default()
        }
    }
    pub fn values(self) -> [f32; 9] {
        [
            self.celsius,
            self.minerals,
            self.dissolved,
            self.organic,
            self.pollution,
            self.still,
            self.algae,
            self.silt,
            self.mud,
        ]
    }
    pub fn decode(v: [f32; 9]) -> Option<Self> {
        if !(-5.0..=100.).contains(&v[0]) || v[1..].iter().any(|x| !(0.0..=1.).contains(x)) {
            return None;
        }
        let [
            celsius,
            minerals,
            dissolved,
            organic,
            pollution,
            still,
            algae,
            silt,
            mud,
        ] = v;
        Some(Self {
            celsius,
            minerals,
            dissolved,
            organic,
            pollution,
            still,
            algae,
            silt,
            mud,
        })
    }
    pub fn mix(&mut self, incoming: Self, fraction: f32) {
        if fraction >= 1. {
            *self = incoming;
            return;
        }
        let blend = |v: &mut f32, other: f32| *v += (other - *v) * fraction;
        blend(&mut self.celsius, incoming.celsius);
        blend(&mut self.minerals, incoming.minerals);
        blend(&mut self.dissolved, incoming.dissolved);
        blend(&mut self.organic, incoming.organic);
        blend(&mut self.pollution, incoming.pollution);
        blend(&mut self.still, incoming.still);
        blend(&mut self.algae, incoming.algae);
        blend(&mut self.silt, incoming.silt);
        blend(&mut self.mud, incoming.mud);
    }
    pub fn sediment(self) -> f32 {
        (self.mud * 0.86 + self.silt * 0.72).min(1.)
    }
}

pub fn initial(c: &mut Column) {
    let mut water = if c.mass > 0 && c.fresh * 2 < c.mass {
        Blend::sea()
    } else {
        Blend::default()
    };
    water.celsius = ambient(c);
    if matches!(c.film.kind, film::SOIL | film::LEAVES) {
        water.organic = 0.21;
    }
    c.mix = water;
    c.deposit = match c.film.kind {
        film::SOIL => 0.94,
        film::SAND => 0.74,
        _ => 0.,
    };
}

fn ambient(c: &Column) -> f32 {
    if c.film.kind == film::HOT {
        99.
    } else if c.film.cold {
        -1.4
    } else if c.film.roof > 0 {
        11.
    } else if c.film.arid {
        31.
    } else {
        16.
    }
}

/// Exchange a finite store of loose particles with the water. The terrain
/// block stays intact. Deposit is concentration times volume in blocks.
pub fn settle(c: &mut Column, speed: f32) {
    if c.mass == 0 {
        return;
    }
    let volume = c.mass as f32 / UNIT as f32;
    let capacity = (1.0 - c.mix.silt).max(0.) * volume;
    let suspension = (speed * 0.54).clamp(0., 1.);
    if speed > 0.45 {
        let lifted = (0.044 * (speed - 0.45)).min(c.deposit).min(capacity);
        c.deposit -= lifted;
        c.mix.silt = (c.mix.silt + lifted / volume).min(1.);
    } else {
        let falling = c.mix.silt * 0.032 * (1. - suspension);
        c.mix.silt -= falling;
        c.deposit += falling * volume;
    }
}

/// Stagger one fifth of the columns each tick. Every wet column integrates
/// one quarter second. All coefficients describe game time.
pub fn advance(c: &mut Column, rain: f32) {
    if c.mass == 0 {
        return;
    }
    let v = c.velocity();
    let speed = v[0].hypot(v[1]);
    let target = ambient(c);
    let hot = c.film.kind == film::HOT;
    let lit = c.film.roof == 0;
    let fresh = c.fresh_fraction();
    settle(c, speed);
    let celsius = target - if lit && !hot { rain * 3. } else { 0. };
    let w = &mut c.mix;
    w.celsius += (celsius - w.celsius) * if hot { 0.041 } else { 0.0021 };
    if speed < 0.032 && c.foam < 0.04 {
        w.still += (1. - w.still) * 0.0021;
    } else {
        w.still *= 0.92;
    }
    if matches!(c.film.kind, film::SOIL | film::LEAVES) {
        w.organic += (1. - w.organic) * (0.00021 + 0.00054 * rain);
    }
    if c.film.kind == film::STONE {
        w.minerals += (1. - w.minerals) * 0.000014;
    }
    let food = (w.organic + w.dissolved * 0.15).min(1.);
    let warm = ((w.celsius - 6.) / 12.).clamp(0., 1.) * ((41. - w.celsius) / 12.).clamp(0., 1.);
    let gain = if lit {
        warm * fresh * food * w.still * (1. - w.pollution)
    } else {
        0.
    };
    w.algae = (w.algae + 0.008 * gain * (1. - w.algae)
        - w.algae * (0.00022 + 0.011 * speed.min(1.)))
    .clamp(0., 1.);
    w.organic *= 0.99991;
    w.pollution *= 0.99997;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flood_scours_a_finite_bed_and_silt_returns_when_still() {
        let mut c = Column {
            mass: UNIT * 2,
            fresh: UNIT * 2,
            deposit: 0.65,
            ..Column::default()
        };
        for _ in 0..60 {
            settle(&mut c, 3.);
        }
        assert!(c.deposit < 0.0001 && c.mix.silt > 0.32);
        for _ in 0..300 {
            settle(&mut c, 0.);
        }
        assert!(c.mix.silt < 0.001);
        assert!((c.deposit + 2. * c.mix.silt - 0.65).abs() < 0.00001);
    }
    #[test]
    fn still_warm_pond_greens_and_shade_or_a_current_suppresses_it() {
        let mut pond = Column {
            mass: UNIT,
            fresh: UNIT,
            ..Column::default()
        };
        pond.film.kind = film::SOIL;
        initial(&mut pond);
        let mut cave = pond;
        cave.film.roof = 5;
        for _ in 0..800 {
            advance(&mut pond, 0.);
            advance(&mut cave, 0.);
        }
        assert!(pond.mix.algae > 0.18 && cave.mix.algae == 0.);
        pond.q[0] = 2.;
        for _ in 0..600 {
            advance(&mut pond, 0.);
        }
        assert!(pond.mix.still < 0.001 && pond.mix.algae < 0.01);
    }
    #[test]
    fn no_tracer_can_import_a_nonfinite_or_invalid_value() {
        let mut v = Blend::default().values();
        v[4] = f32::NAN;
        assert!(Blend::decode(v).is_none());
        v[4] = 1.3;
        assert!(Blend::decode(v).is_none());
    }
}
