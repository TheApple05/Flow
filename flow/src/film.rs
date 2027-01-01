//! A 2x2 contact grid per active shore column, one unit = 1/4096 of
//! a water block. Airborne beads rejoin the ordinary parcel integrator.
//! All stores here contain fresh water. Brine stays in the bulk column.
use crate::surf::{Column, Drop, FREE, MAX_AIR, MAX_BED, N, Pool, UNIT, W, around};

pub const STONE: u8 = 0;
pub const SOIL: u8 = 1;
pub const SAND: u8 = 2;
pub const GLASS: u8 = 3;
pub const LEAVES: u8 = 4;
pub const HOT: u8 = 5;

pub fn kind(name: &str) -> u8 {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if n.contains("glass") {
        GLASS
    } else if n.ends_with("_leaves") || n == "vine" {
        LEAVES
    } else if n.contains("sand") && !n.contains("stone") || n == "gravel" {
        SAND
    } else if matches!(
        n,
        "dirt"
            | "grass_block"
            | "farmland"
            | "mud"
            | "podzol"
            | "coarse_dirt"
            | "moss_block"
            | "rooted_dirt"
            | "clay"
    ) {
        SOIL
    } else if matches!(n, "lava" | "magma_block" | "campfire" | "fire") {
        HOT
    } else {
        STONE
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Contact {
    pub kind: u8,
    /// Height of rooted aquatic plants in blocks. Their surrounding water is already counted.
    pub canopy: u8,
    /// Zero is open sky. Positive values are the measured clearance
    /// below a roof. A distant unknown roof receives no local precipitation.
    pub roof: u8,
    pub cold: bool,
    pub arid: bool,
    pub corners: [u8; 4],
    pub soil: u16,
    pub groundwater: u16,
    pub snow: u16,
    pub slush: u16,
    pub ice: u16,
    pub vapor: u16,
    pub pendant: u16,
}
impl Contact {
    pub fn stored(self) -> i64 {
        self.corners.into_iter().map(i64::from).sum::<i64>()
            + [
                self.soil,
                self.groundwater,
                self.snow,
                self.slush,
                self.ice,
                self.vapor,
                self.pendant,
            ]
            .into_iter()
            .map(i64::from)
            .sum::<i64>()
    }
    pub fn replace_surface(&mut self, new: Self) {
        self.kind = new.kind;
        self.canopy = new.canopy;
        self.cold = new.cold;
        self.arid = new.arid;
        self.roof = new.roof;
    }
    fn saturated(self) -> u16 {
        match self.kind {
            SOIL => 96,
            SAND => 40,
            _ => 0,
        }
    }
    fn tension(self) -> u8 {
        match self.kind {
            GLASS => 8,
            LEAVES => 4,
            _ => 2,
        }
    }
    fn spread(&mut self, k: usize, threshold: u8) {
        let v = self.corners[k];
        let n = if self.corners[k ^ 1] < self.corners[k ^ 2] {
            k ^ 1
        } else {
            k ^ 2
        };
        if v.saturating_sub(self.corners[n]) > threshold {
            self.corners[k] -= 1;
            self.corners[n] += 1;
        }
    }
}

fn emit(pool: &mut Pool, i: usize, pos: [f32; 3], n: u16, speed: [f32; 3]) {
    pool.cell[i].wet = 1.;
    pool.air.push(Drop {
        mix: crate::composition::Blend::rain(),
        pos,
        v: speed,
        mass: i32::from(n),
        fresh: i32::from(n),
        age: 0,
        lane: FREE,
    });
    pool.flow.launched += 1;
}

fn corner(c: &mut Column, k: usize) {
    if c.mass > 0 || c.film.corners[k] == u8::MAX {
        c.receive(1, 1, 0., crate::composition::Blend::rain());
    } else {
        c.film.corners[k] += 1;
    }
    c.wet = 1.;
}

fn cycle(
    c: &mut Column,
    k: usize,
    ground: bool,
    snow: bool,
    freeze: bool,
    slow: bool,
    threshold: u8,
) {
    if c.mass > 0 && c.film.corners[k] > 0 {
        let n = i32::from(std::mem::take(&mut c.film.corners[k]));
        c.receive(n, n, 0., crate::composition::Blend::rain());
    }
    if slow && snow && !c.film.cold && c.film.snow > 0 {
        c.film.snow -= 1;
        corner(c, k);
    }
    if slow && freeze {
        if c.film.cold && c.velocity().into_iter().all(|v| v.abs() < 0.18) {
            // Freeze only fresh water. Reject salt into the remaining liquid.
            if c.fresh > 0 && c.film.slush < 256 && c.film.ice < 1024 {
                c.fresh -= 1;
                c.mass -= 1;
                c.film.slush += 1;
            }
            if c.film.slush >= 4 && c.film.ice < 1024 {
                c.film.ice += 1;
                c.film.slush -= 1;
            }
        } else if c.film.ice > 0 && c.film.slush < 256 {
            c.film.ice -= 1;
            c.film.slush += 1;
        } else if c.film.slush > 0 {
            c.film.slush -= 1;
            c.receive(
                1,
                1,
                0.,
                crate::composition::Blend {
                    celsius: 0.1,
                    ..crate::composition::Blend::rain()
                },
            );
        }
    }
    if ground && c.film.soil < c.film.saturated() && (slow || c.film.kind == SAND) {
        if c.film.corners[k] > 0 {
            c.film.corners[k] -= 1;
            c.film.soil += 1;
        } else if c.mass > 0 && c.fresh == c.mass {
            c.take(1);
            c.film.soil += 1;
        }
    }
    if ground && slow && c.film.soil > c.film.saturated() / 2 && c.film.groundwater < 4096 {
        c.film.soil -= 1;
        c.film.groundwater += 1;
    }
    c.film.spread(k, threshold);
    if c.film.corners[k] > 0 || c.film.soil > 0 {
        c.wet = c.wet.max(0.66);
    }
}

/// Advance only the selected physical effects. Turning off atmospheric
/// exchange closes the budget even if humidity remains from the prior tick.
pub fn advance(p: &mut Pool, effects: u16) {
    let snow = effects & crate::cycle::SNOWMELT != 0;
    let ground = effects & crate::cycle::GROUNDWATER != 0;
    let freeze = effects & crate::frost::FREEZE != 0;
    let step = p.step;
    for i in 0..N {
        let contact = p.cell[i].film;
        if contact.stored() == 0 && p.rain == 0. && p.evaporation == 0. && !freeze && !ground {
            continue;
        }
        let tick = step.wrapping_add((i * 37) as u64);
        let k = (tick % 4) as usize;
        let slow = (tick / 4).is_multiple_of(5);
        let random = p.hash(i + 3705);
        let c = &mut p.cell[i];
        if contact.roof == 0
            && !contact.arid
            && c.bed < MAX_BED
            && random < p.rain * 0.14
            && c.mass < 32 * UNIT
        {
            if snow && contact.cold && contact.snow < 4096 {
                c.film.snow += 1;
            } else {
                corner(c, k);
            }
            p.flow.rain += 1;
        }
        cycle(
            c,
            k,
            ground,
            snow,
            freeze,
            slow,
            p.tuning.adhesion(contact.tension()),
        );
        if contact.vapor > 0 && tick.is_multiple_of(13) {
            if contact.roof != 0 && contact.roof != 255 && c.film.pendant < 256 {
                c.film.vapor -= 1;
                c.film.pendant += 1;
            } else if p.evaporation > 0. {
                c.film.vapor -= 1;
                p.flow.evaporated += 1;
            }
        }
        if c.film.vapor < 256
            && (random > 1. - p.evaporation * 0.05 || contact.kind == HOT && p.evaporation > 0.)
        {
            if c.film.corners[k] > 0 {
                c.film.corners[k] -= 1;
                c.film.vapor += 1;
            } else if c.mass > 0 {
                c.take(1);
                c.film.vapor += 1;
            } else if c.film.soil > 0 {
                c.film.soil -= 1;
                c.film.vapor += 1;
            }
        }
        if !tick.is_multiple_of(4) {
            continue;
        }
        let x = (i % W) as f32;
        let z = (i / W) as f32;
        if c.film.pendant > 0 && c.film.roof == 0 {
            let n = i32::from(std::mem::take(&mut c.film.pendant));
            c.add(n, n, 0., 0.);
        } else if c.film.pendant >= 3
            && c.film.roof < 128
            && p.air.len() + p.ledges.len() < MAX_AIR
            && (!freeze || !c.film.cold)
        {
            let y = (c.bed + i32::from(c.film.roof)) as f32 - 0.07;
            c.film.pendant -= 3;
            emit(p, i, [x + 0.52, y, z + 0.48], 3, [0., -0.28, 0.]);
        }
        let film = p.cell[i].film;
        let tension = p.tuning.adhesion(film.tension());
        if film.groundwater == 0 && film.corners.iter().all(|&a| a <= tension) {
            continue;
        }
        let j = around(i)
            .min_by(|&a, &b| p.cell[a].altitude().total_cmp(&p.cell[b].altitude()))
            .unwrap();
        let head = p.cell[i].bed as f32 - p.cell[j].altitude();
        if ground && slow && film.groundwater > 0 && (head > 0.1 || film.groundwater > 32) {
            p.cell[i].film.groundwater -= 1;
            p.cell[j].receive(1, 1, 0., crate::composition::Blend::spring());
        }
        let high = (0..4).max_by_key(|&a| film.corners[a]).unwrap();
        let level = film.corners[high];
        if level <= tension {
            continue;
        }
        if head >= 0.5 && p.samples() < MAX_AIR {
            let dx = (j % W) as f32 - x;
            let dz = (j / W) as f32 - z;
            let n = level.min(3);
            let y = p.cell[i].bed as f32 + 0.015;
            p.cell[i].film.corners[high] -= n;
            emit(
                p,
                i,
                [x + 0.5 + dx * 0.53, y, z + 0.5 + dz * 0.53],
                u16::from(n),
                [dx * 0.12, -0.05, dz * 0.12],
            );
        } else if level > tension + 4 {
            // A bead grows into a shallow puddle. It now participates in
            // ordinary pressure and face flux like any larger body.
            p.cell[i].film.corners[high] -= level;
            p.cell[i].add(i32::from(level), i32::from(level), 0., 0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn model(contact: Contact, height: i32, water: i32) -> Pool {
        let mut cells = vec![Column::default(); N];
        cells[0] = Column {
            film: contact,
            bed: height,
            mass: water,
            fresh: water,
            ..Default::default()
        };
        let mut p = Pool::new(cells);
        p.ocean = false;
        p
    }
    #[test]
    fn glass_holds_a_bead_while_stone_releases_it_down_a_wall() {
        for material in [GLASS, STONE] {
            let mut p = model(
                Contact {
                    kind: material,
                    corners: [6, 0, 0, 0],
                    ..Default::default()
                },
                3,
                0,
            );
            advance(&mut p, 0);
            assert_eq!(p.air.is_empty(), material == GLASS);
            if material == STONE {
                assert!(p.air[0].v[1] < 0.);
                for _ in 0..28 {
                    p.tick();
                }
                assert!(p.flow.landed > 0 && p.cell[1..].iter().any(|c| c.mass > 0));
            }
            assert_eq!(p.stored(), 6);
            assert_eq!(p.error(), 0);
        }
    }
    #[test]
    fn pore_capacity_controls_runoff_and_a_seep_spends_stored_rain() {
        let mut held = Vec::new();
        for surface in ["minecraft:sand", "dirt", "glass"] {
            let mut p = model(
                Contact {
                    kind: kind(surface),
                    ..Default::default()
                },
                0,
                128,
            );
            for step in 0..60 {
                p.step = step;
                advance(&mut p, crate::cycle::GROUNDWATER);
            }
            assert_eq!(p.error(), 0);
            held.push(p.cell[0].film.soil);
        }
        assert!(held[0] > held[1] && held[1] > held[2]);
        let mut p = model(
            Contact {
                groundwater: 3,
                ..Default::default()
            },
            1,
            0,
        );
        advance(&mut p, crate::cycle::GROUNDWATER);
        assert_eq!(p.cell[0].film.groundwater, 2);
        assert_eq!(p.cell[1..].iter().map(|c| c.mass).sum::<i32>(), 1);
        assert_eq!(p.error(), 0);
    }
    #[test]
    fn a_roof_collects_vapor_and_drips_without_external_precipitation() {
        let mut p = model(
            Contact {
                vapor: 3,
                roof: 4,
                ..Default::default()
            },
            0,
            0,
        );
        for _ in 0..30 {
            p.tick();
        }
        assert_eq!(
            (p.cell[0].film.pendant, p.cell[0].film.vapor, p.air.len()),
            (2, 1, 0)
        );
        for _ in 30..40 {
            p.tick();
        }
        assert_eq!((p.flow.launched, p.air.len()), (1, 1));
        assert!(p.air[0].pos[1] > 3.);
        for _ in 0..22 {
            p.tick();
        }
        assert_eq!((p.flow.landed, p.cell[0].mass), (1, 3));
        assert_eq!((p.flow.rain, p.flow.evaporated, p.error()), (0, 0, 0));
    }
    #[test]
    fn ceiling_ice_thaws_back_into_the_pool_even_when_freezing_is_disabled_in_a_cold_biome() {
        for warm in [false, true] {
            let mut p = model(
                Contact {
                    roof: 4,
                    vapor: 6,
                    cold: true,
                    ..Default::default()
                },
                0,
                0,
            );
            for step in 1..=80 {
                p.step = step;
                advance(&mut p, crate::frost::FREEZE);
            }
            assert_eq!(
                (p.cell[0].film.pendant, p.cell[0].film.vapor, p.air.len()),
                (6, 0, 0)
            );
            assert_eq!(p.error(), 0);
            p.cell[0].film.cold = !warm;
            for step in 81..=88 {
                p.step = step;
                advance(&mut p, if warm { crate::frost::FREEZE } else { 0 });
            }
            assert_eq!((p.cell[0].film.pendant, p.air.len()), (0, 2));
            assert_eq!(p.error(), 0);
            for _ in 0..28 {
                p.tick();
            }
            assert_eq!(
                (p.flow.landed, p.flow.rain, p.flow.evaporated, p.error()),
                (2, 0, 0, 0)
            );
        }
    }
    #[test]
    fn freezing_then_thawing_preserves_salt_and_melts_all_snow() {
        let mut p = model(
            Contact {
                snow: 4,
                cold: true,
                ..Default::default()
            },
            0,
            12,
        );
        p.cell[0].fresh = 6;
        for step in 0..60 {
            p.step = step;
            advance(&mut p, crate::cycle::SNOWMELT | crate::frost::FREEZE);
        }
        let c = p.cell[0];
        assert_eq!((c.film.snow, c.mass, c.fresh), (4, 6, 0));
        assert!(c.film.ice > 0 && c.film.slush > 0);
        p.cell[0].film.cold = false;
        for step in 60..120 {
            p.step = step;
            advance(&mut p, crate::cycle::SNOWMELT | crate::frost::FREEZE);
        }
        assert_eq!((p.cell[0].mass, p.cell[0].fresh, p.error()), (16, 10, 0));
    }
    #[test]
    fn sheltered_and_dry_biomes_never_acquire_sky_rain() {
        let mut p = model(
            Contact {
                roof: 6,
                ..Default::default()
            },
            0,
            0,
        );
        p.cell[1].film.arid = true;
        p.cell[2].film.cold = true;
        p.rain = 1.;
        for step in 0..128 {
            p.step = step;
            advance(&mut p, crate::cycle::SNOWMELT);
        }
        assert_eq!((p.cell[0].film.stored(), p.cell[1].film.stored()), (0, 0));
        assert!(p.cell[2].film.snow > 0);
        assert_eq!(p.error(), 0);
    }
}
