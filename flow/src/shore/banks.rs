//! Client-side high-water lines on the vertical faces of the shore.
//! Observe server samples, never turn a stain into a water source.
use super::{H, Material, N, Picture, PipelineQuad, Rim, Sample, W};

#[derive(Clone, Copy)]
struct Line {
    i: usize,
    side: usize,
    material: u8,
    floor: f32,
    wall: f32,
    high: f32,
    when: u64,
}
#[derive(Default)]
pub(super) struct Banks {
    last: Option<([i32; 3], u64)>,
    live: Vec<Line>,
    next: Vec<Line>,
}
fn neighbour(i: usize, side: usize) -> Option<usize> {
    match side {
        0 if !i.is_multiple_of(W) => Some(i - 1),
        1 if i / W + 1 < H => Some(i + W),
        2 if i % W + 1 < W => Some(i + 1),
        3 => i.checked_sub(W),
        _ => None,
    }
}
fn lifetime(material: u8) -> u64 {
    use crate::film::*;
    match material {
        GLASS => 130,
        HOT => 24,
        SAND => 230,
        SOIL => 620,
        LEAVES => 210,
        _ => 420,
    }
}

impl Banks {
    // Both lists are in cell and side order. Retain no history across
    // a teleport, a world change, missing frames or a distant estimate.
    pub(super) fn see(&mut self, picture: &Picture) {
        let step = picture.step;
        if picture.distant {
            self.live.clear();
            self.last = None;
            return;
        }
        if !self
            .last
            .is_some_and(|(origin, t)| origin == picture.origin && t < step && step - t <= 20)
        {
            self.live.clear();
        }
        self.last = Some((picture.origin, step));
        self.next.clear();
        let mut old = self.live.iter().peekable();
        for i in 0..N {
            let c = picture.cells[i];
            if c.depth <= 0. && c.wet == 0. {
                continue;
            }
            let floor = (c.height - c.depth).round();
            for side in 0..4 {
                let Some(j) = neighbour(i, side) else {
                    continue;
                };
                let w = picture.cells[j];
                if w.depth > 0. || w.height <= floor || w.height >= crate::surf::MAX_BED as f32 {
                    continue;
                }
                while old.peek().is_some_and(|p| (p.i, p.side) < (i, side)) {
                    old.next();
                }
                let current = c.height.min(w.height);
                let line = old.peek().filter(|p| {
                    (p.i, p.side) == (i, side)
                        && p.floor == floor
                        && p.wall == w.height
                        && p.material == w.substrate
                        && step - p.when < lifetime(p.material)
                        && p.high > current
                });
                if let Some(p) = line {
                    self.next.push(**p);
                } else if c.depth > 0. && current > floor {
                    self.next.push(Line {
                        i,
                        side,
                        material: w.substrate,
                        floor,
                        wall: w.height,
                        high: current,
                        when: step,
                    });
                }
            }
        }
        std::mem::swap(&mut self.live, &mut self.next);
    }

    pub(super) fn draw(
        &self,
        cells: &[Sample],
        rims: &[[Rim; 4]],
        mat: Material,
        out: &mut Vec<PipelineQuad>,
    ) {
        let Some((_, now)) = self.last else { return };
        let allowance = match mat.quality {
            4 => 40,
            1 => 90,
            2 => 160,
            5 => 480,
            _ => 260,
        };
        let budget = out.len() + allowance;
        let range = match mat.quality {
            4 => 8.,
            1 => 13.,
            2 => 20.,
            5 => 46.,
            _ => 30.,
        };
        let eye: [f32; 3] = std::array::from_fn(|i| (mat.eye[i] - mat.origin[i]) as f32);
        for &Line {
            i,
            side,
            material,
            floor,
            wall,
            high,
            when,
        } in &self.live
        {
            if out.len() >= budget {
                break;
            }
            let (x, z) = ((i % W) as f32, (i / W) as f32);
            let d2 = (x + 0.5 - eye[0]).powi(2) + (z + 0.5 - eye[2]).powi(2);
            if d2 > range * range || eye[1] < floor - 2. || eye[1] > wall + range {
                continue;
            }
            let fade = ((1. - d2 / (range * range)) * 3.).min(1.);
            let c = cells[i];
            let [dx, dz] = [[-1., 0.], [0., 1.], [1., 0.], [0., -1.]][side];
            let rim = |k: usize| {
                let [u, v] = [[x, z], [x, z + 1.], [x + 1., z + 1.], [x + 1., z]][k];
                let h = if c.depth > 0. {
                    rims[i][k].point[1]
                } else {
                    floor + 0.008
                };
                [u - dx * 0.004, h, v - dz * 0.004]
            };
            let (a, b) = (rim(side), rim((side + 1) % 4));
            let id = ((i * 41 + side * 97) % 251) as f32 / 251.;
            let glass = material == crate::film::GLASS;
            let substrate = material as f32 / 5.;
            let lift = if glass { 0.041 } else { 0.023 };
            let cap = wall - 0.004;
            if a[1].max(b[1]) > cap {
                continue;
            }
            let inner = |[u, y, v]: [f32; 3]| [u - dx * 0.056, y + 0.002, v - dz * 0.056];
            let rise = |[u, y, v]: [f32; 3]| [u, (y + lift).min(cap), v];
            let (m, n) = if c.depth > 0. && c.frost < 0.65 && a[1].max(b[1]) + 0.004 < cap {
                let (m, n) = (rise(a), rise(b));
                out.push(mat.quad(
                    [inner(a), m, n, inner(b)],
                    [[44., 0.], [44., 1.], [45., 1.], [45., 0.]],
                    3,
                    [fade, substrate, id, c.foam],
                ));
                (m, n)
            } else {
                (a, b)
            };
            let top = high.min(cap);
            let wet = fade * (1. - (now - when) as f32 / lifetime(material) as f32);
            let span = top - m[1].min(n[1]);
            if out.len() >= budget || wet < 0.028 || top <= m[1].max(n[1]) + 0.012 {
                continue;
            }
            out.push(mat.quad(
                [m, [m[0], top, m[2]], [n[0], top, n[2]], n],
                [[42., 0.], [42., 1.], [43., 1.], [43., 0.]],
                3,
                [wet, substrate, id, (span / 8.).min(1.)],
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::water_scene;
    use super::*;

    #[test]
    fn stone_holds_a_waterline_longer_than_glass_and_a_removed_wall_holds_none() {
        let (mut f, mat) = water_scene();
        let mut banks = Banks::default();
        let p = &mut f.now;
        p.cells.fill(Sample::default());
        let i = 8 * W + 1;
        p.cells[i] = Sample {
            height: 0.75,
            depth: 0.75,
            ..Default::default()
        };
        p.cells[i - 1] = Sample {
            height: 1.,
            substrate: crate::film::GLASS,
            ..Default::default()
        };
        p.cells[i + 1].height = 1.;
        let mut seen = Vec::new();
        let rims = vec![[Rim::default(); 4]; N];
        banks.see(p);
        assert_eq!(banks.live.len(), 2);
        p.cells[i] = Sample {
            wet: 0.8,
            ..Default::default()
        };
        for advance in 1..=44 {
            p.step += 3;
            banks.see(p);
            seen.clear();
            banks.draw(&p.cells, &rims, mat, &mut seen);
            assert_eq!(seen.len(), if advance <= 42 { 2 } else { 1 });
            for q in &seen {
                assert_eq!(q.corners[1][1], mat.origin[1] + 0.75);
                assert!(q.corners[0][1] < mat.origin[1] + 0.01);
            }
        }
        p.cells[i + 1].height = 0.;
        p.step += 3;
        banks.see(p);
        assert!(banks.live.is_empty());
        assert!(neighbour(W - 1, 2).is_none() && neighbour(W, 0).is_none());
    }
    #[test]
    fn a_missing_or_distant_frame_does_not_paint_a_bank_on_return() {
        let (mut f, _) = water_scene();
        let mut banks = Banks::default();
        let p = &mut f.now;
        p.cells[1] = Sample {
            height: 1.,
            ..Default::default()
        };
        banks.see(p);
        assert!(!banks.live.is_empty());
        p.distant = true;
        banks.see(p);
        assert!(banks.live.is_empty());
        p.distant = false;
        p.step += 3;
        banks.see(p);
        p.step += 100;
        p.cells.fill(Sample {
            wet: 1.,
            ..Default::default()
        });
        banks.see(p);
        assert!(banks.live.is_empty());
    }
}
