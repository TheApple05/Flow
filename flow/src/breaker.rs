//! A steep, outward-moving face can throw a fraction of its discharge
//! into the air. Until it tears, a strip has a known launch face. Once
//! torn its parcels continue under the ordinary wind and collision rules.
use crate::surf::{DT, Drop, H, Pool, UNIT, W};

pub const FIRST: u8 = 8;
pub const LAST_AGE: u16 = 15;
pub const MAX_STRIPS: usize = 128;
// Same order as the four edges of a surface quad.
pub const NORMAL: [[i32; 2]; 4] = [[-1, 0], [0, 1], [1, 0], [0, -1]];
pub const EDGE: f32 = 0.39;

#[derive(Clone, Copy, Debug, PartialOrd, Ord, PartialEq, Eq)]
pub struct Front {
    pub cell: usize,
    pub face: usize,
}
impl Front {
    pub fn from_release(d: &Drop) -> Option<Self> {
        if !d.breaking() || d.age > LAST_AGE {
            return None;
        }
        let face = usize::from(d.lane - FIRST);
        let [dx, dz] = NORMAL[face];
        let t = d.age as f32 * DT;
        let x = d.pos[0] - d.v[0] * t - dx as f32 * EDGE;
        let z = d.pos[2] - d.v[2] * t - dz as f32 * EDGE;
        let cell = crate::surf::cell_at(x, z)?;
        if (x.fract() - 0.5).abs() > 0.003 || (z.fract() - 0.5).abs() > 0.003 {
            return None;
        }
        Some(Self { cell, face })
    }

    pub fn next(self) -> Option<usize> {
        let [dx, dz] = NORMAL[self.face];
        let x = (self.cell % W).checked_add_signed(dx as isize)?;
        let z = (self.cell / W).checked_add_signed(dz as isize)?;
        (x < W && z < H).then_some(x + z * W)
    }
}

impl Drop {
    pub fn breaking(&self) -> bool {
        (FIRST..FIRST + 4).contains(&self.lane)
    }
}

impl Pool {
    /// Return the portion of this transfer now in flight. No additional
    /// water may be withdrawn by the caller for the same parcel.
    pub(crate) fn overturn(
        &mut self,
        src: usize,
        dst: usize,
        discharge: i32,
        free: &mut usize,
    ) -> i32 {
        if discharge < 64 || *free == 0 || !self.secondary_room() {
            return 0;
        }
        let a = self.cell[src];
        let b = self.cell[dst];
        let depth = a.mass as f32 / UNIT as f32;
        let slope = a.altitude() - b.altitude();
        if !(0.14..4.2).contains(&depth)
            || slope <= 0.14
            || b.mass < UNIT / 20
            || a.film.ice > 0
            || b.film.ice > 0
        {
            return 0;
        }

        // Estimate actual transport speed from the limited face flux.
        // Keep low, subcritical swells in the height field. A rising bed
        // shortens the available water column above the sill.
        let wet = (a.altitude() - a.bed.max(b.bed) as f32).max(0.14);
        let speed = (discharge as f32 / (UNIT as f32 * DT * wet)).min(5.);
        let gravity = self.tuning.gravity();
        if speed <= 1.12 || speed * speed <= 0.32 * gravity * wet {
            return 0;
        }
        let face = match dst as isize - src as isize {
            -1 => 0,
            1 => 2,
            step if step > 0 => 1,
            _ => 3,
        };
        let front = Front { cell: src, face };
        debug_assert_eq!(front.next(), Some(dst));
        let [nx, nz] = NORMAL[face].map(|n| n as f32);
        let strength = ((slope * speed - 0.20) * 0.78).clamp(0., 1.);
        let mass = (discharge as f32 * (0.05 + 0.16 * strength)).round() as i32;
        // Redirect part of the measured velocity upward, without adding
        // launch energy. Gravity then folds the lip back toward the trough.
        let up = (speed * (0.41 + 0.31 * strength)).min((2. * gravity * slope).sqrt());
        let forward = (speed * speed - up * up).max(0.).sqrt();
        let fresh = self.cell[src].take(mass);
        self.air.push(Drop {
            mix: a.mix,
            pos: [
                (src % W) as f32 + 0.5 + nx * EDGE,
                a.altitude() + 0.012,
                (src / W) as f32 + 0.5 + nz * EDGE,
            ],
            v: [nx * forward, up, nz * forward],
            mass,
            fresh,
            age: 0,
            lane: FIRST + face as u8,
        });
        *free -= 1;
        self.flow.launched += 1;
        self.cell[src].foam = (a.foam + 0.13 * strength).min(1.);
        mass
    }
}
