//! The server owns the water. Draw only the volume collected against a
//! known ceiling, at the same release point used for falling drops.
use super::{Material, Mesh, Picture, W};
use crate::surf::UNIT;

fn dimensions(units: u16, frozen: bool) -> (f32, f32) {
    let volume = f32::from(units) / UNIT as f32;
    // Square pyramid in ice (density relative to liquid ~0.917).
    // The liquid approximation is a rounded bead of the same volume.
    if frozen {
        let length = (3. * volume / (4. * 0.17 * 0.17 * 0.917)).cbrt();
        (length, length * 0.17)
    } else {
        let r = (volume * 0.75 / std::f32::consts::PI).cbrt();
        (1.6 * r, r)
    }
}

impl Mesh {
    pub(super) fn pendants(&mut self, p: &Picture, mat: Material) -> [usize; 2] {
        let mut drawn = [0usize; 2];
        if p.hanging.is_empty() || !mat.builtin {
            return drawn;
        }
        let beads = crate::surface::effect("droplets") || !mat.optics;
        let eye: [f32; 3] = std::array::from_fn(|k| (mat.eye[k] - mat.origin[k]) as f32);
        let limit = match mat.quality {
            4 => 8,
            1 => 16,
            2 => 32,
            _ => 64,
        };
        for h in &p.hanging {
            if !h.frozen && !beads {
                continue;
            }
            let x = (h.i % W) as f32 + 0.52;
            let z = (h.i / W) as f32 + 0.48;
            let y = h.y as f32;
            let (len, rad) = dimensions(h.units, h.frozen);
            let d2 = (eye[0] - x).powi(2) + (eye[1] - y).powi(2) + (eye[2] - z).powi(2);
            if d2 > (len * 100.).min(35.).powi(2) {
                continue;
            }
            let s = self.cell[h.i];
            let clearance = y - s.height;
            if clearance <= 0.01 {
                continue;
            }
            let drop = len.min(clearance);
            let corners = |offset: f32, r: f32| {
                [
                    [x - r, y - offset, z - r],
                    [x + r, y - offset, z - r],
                    [x + r, y - offset, z + r],
                    [x - r, y - offset, z + r],
                ]
            };
            let cap = corners(0., rad);
            let end = corners(drop, rad);
            if self.hidden(&[cap[0], cap[1], end[2], end[3]])
                && self.hidden(&[end[0], end[1], cap[2], cap[3]])
            {
                continue;
            }
            let frozen = h.frozen;
            let bands: &[(f32, f32)] = if frozen {
                &[(0., 1.), (1., 0.018)]
            } else {
                &[(0., 0.77), (0.55, 1.), (1., 0.15)]
            };
            let params = [1., if frozen { 1. } else { 0. }, (len / 1.23).min(1.), 0.];
            for pair in bands.windows(2) {
                let (a, ra) = pair[0];
                let (b, rb) = pair[1];
                if a * len >= drop {
                    break;
                }
                let t = b.min(drop / len);
                let upper = corners(a * len, ra * rad);
                let lower = corners(t * len, (ra + (rb - ra) * (t - a) / (b - a)) * rad);
                // A negative local V distinguishes pendant ice from
                // horizontal frost in the built-in ice material.
                let uv = [[0., -1. - a], [1., -1. - a], [1., -1. - t], [0., -1. - t]];
                for j in 0..4 {
                    let k = (j + 1) % 4;
                    self.quads.push(mat.quad(
                        [upper[j], upper[k], lower[k], lower[j]],
                        uv,
                        6,
                        params,
                    ));
                }
            }
            drawn[usize::from(frozen)] += 1;
            if drawn[0] + drawn[1] >= limit {
                break;
            }
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deposit_mass_controls_length_in_all_phases() {
        for frozen in [false, true] {
            let (mut prev, _) = dimensions(0, frozen);
            for units in 1..=256 {
                let (len, r) = dimensions(units, frozen);
                let volume = if frozen {
                    4. * r * r * len * 0.917 / 3.
                } else {
                    4. * std::f32::consts::PI * r.powi(3) / 3.
                };
                assert!((volume * UNIT as f32 - f32::from(units)).abs() < 0.001);
                assert!(prev < len && len < 1.24);
                prev = len;
            }
        }
    }
}
