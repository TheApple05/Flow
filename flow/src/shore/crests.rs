//! Stitch only parcels the solver actually put in the air. Adjacent
//! launch faces share a seam. A missing age or a collision tears it.
use super::{Frame, Material, Mesh, mix3};
use crate::breaker::{Front, NORMAL};
use crate::surf::{DT, H, W};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Strip {
    center: [f32; 3],
    bead: usize,
    thickness: u8,
}

fn near(a: [f32; 3], b: [f32; 3], sideways: bool) -> bool {
    let limit = if sideways { 1.38 } else { 0.68 };
    (a[0] - b[0]).hypot(a[2] - b[2]) <= limit && (a[1] - b[1]).abs() < 0.76
}

fn edges(path: &BTreeMap<(Front, u16), Strip>, f: Front, age: u16, d: Strip) -> [[f32; 3]; 2] {
    let [nx, nz] = NORMAL[f.face];
    [-1, 1].map(|side| {
        let (dx, dz) = (nz * side, -nx * side);
        let x = (f.cell % W) as i32 + dx;
        let z = (f.cell / W) as i32 + dz;
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&z) {
            let key = Front {
                cell: x as usize + W * z as usize,
                ..f
            };
            if let Some(other) = path.get(&(key, age))
                && near(d.center, other.center, true)
            {
                return mix3(d.center, other.center, 0.5);
            }
        }
        // A thinner airborne cross section pinches toward the exposed edge.
        let width = (0.24 + 0.073 * d.thickness as f32) / (1. + 0.021 * age as f32);
        [
            d.center[0] + dx as f32 * width,
            d.center[1],
            d.center[2] + dz as f32 * width,
        ]
    })
}

impl Mesh {
    pub(super) fn crests(&mut self, frame: &Frame, mat: Material, alpha: f32) {
        self.connected.clear();
        let air = &frame.now.air;
        if !air.iter().any(|b| b.crest.is_some()) {
            return;
        }
        self.connected.resize(air.len(), false);
        let mut prior = BTreeMap::new();
        let mut path = BTreeMap::new();
        if let Some(prev) = &frame.prev {
            for b in &prev.air {
                if let Some(f) = b.crest {
                    prior.insert((f, b.age), b.pos);
                }
            }
        }
        for (i, b) in air.iter().enumerate() {
            let Some(f) = b.crest else { continue };
            let mut center = b.pos;
            if let Some(&at) = prior.get(&(f, b.age)) {
                // Continuous discharge. Interpolate the shape at equal ages.
                center = mix3(at, b.pos, alpha);
            } else if let Some(p) = &frame.prev
                && let Ok(elapsed) = u16::try_from(frame.now.step.saturating_sub(p.step))
                && let Some(age) = b.age.checked_sub(elapsed)
                && let Some(&at) = prior.get(&(f, age))
            {
                // A detached strip follows the same parcel across the two
                // observations. Add the sagitta of its ballistic trajectory.
                let dt = elapsed as f32 * DT;
                center = mix3(at, b.pos, alpha);
                center[1] += 4.905 * frame.now.gravity * dt * dt * alpha * (1. - alpha);
            }
            path.insert(
                (f, b.age),
                Strip {
                    center,
                    bead: i,
                    thickness: b.jet,
                },
            );
        }
        for (&(f, age), &d) in &path {
            let cell = self.cell[f.cell];
            let [a, b] = if age == 1 {
                let rim = &self.rims[f.cell];
                let start = [rim[f.face].point, rim[(f.face + 1) % 4].point];
                if cell.depth <= 0. || !near(mix3(start[0], start[1], 0.5), d.center, false) {
                    continue;
                }
                start
            } else if let Some(&prev) = path.get(&(f, age - 1))
                && near(prev.center, d.center, false)
            {
                self.connected[prev.bead] = true;
                edges(&path, f, age - 1, prev)
            } else {
                continue;
            };
            self.connected[d.bead] = true;
            let [c, e] = edges(&path, f, age, d);
            let points = [a, b, e, c];
            let aeration = cell.foam.max((0.08 + 0.034 * age as f32) * mat.foam);
            self.quads.push(mat.quad(
                points,
                points.map(|p| [p[0], p[2]]),
                4,
                [
                    aeration,
                    cell.fresh,
                    cell.mud,
                    air[d.bead].speed[0].hypot(air[d.bead].speed[2]) / 5.,
                ],
            ));
        }
    }
}
