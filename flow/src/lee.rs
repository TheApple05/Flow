//! Local wind at the water surface. Reconstruct this from the site and
//! weather on every windy step. It adds no stored water or persistent state.
use super::{Column, DT, H, N, UNIT, W};

pub(crate) struct Wind {
    pub speed: [f32; 2],
    // Fraction of the incident speed at the water. Empty in calm air.
    scale: Vec<u8>,
}

impl Wind {
    pub fn over(cells: &[Column], speed: [f32; 2], step: u64, rain: f32) -> Self {
        let mut wind = Self {
            speed,
            scale: Vec::new(),
        };
        if speed == [0.; 2] {
            return wind;
        }
        let [u, v] = speed;
        let along_x = u.abs() >= v.abs();
        let (major, minor, rows, cols, stride, cross) = if along_x {
            (u, v, W, H, 1, W)
        } else {
            (v, u, H, W, W, 1)
        };
        let ratio = (minor / major).abs();
        let distance = (1. + ratio * ratio).sqrt();
        let mut fetch = [0f32; if W > H { W } else { H }];
        let mut next = fetch;
        wind.scale.resize(N, 0);
        // A single upwind sweep. A bank one block above still water
        // loses its shelter over 40 blocks downwind. Interpolate across
        // the upwind row so a diagonal gust bends around the headland.
        let mut first = true;
        for k in 0..rows {
            let row = if major < 0. { rows - 1 - k } else { k };
            // Only storm gusts have a moving front. A steady imposed
            // breeze stays steady and still air never seeds a ripple.
            let front = if rain > 0. {
                let t = (step % 720_000) as f32 * DT;
                let phase = t - k as f32 / major.abs().max(1.);
                1. - 0.18 * rain.min(1.) * (1. - (phase * 1.37).cos())
            } else {
                1.
            };
            for col in 0..cols {
                let i = row * stride + col * cross;
                let c = &cells[i];
                let surface = c.bed as f32 + c.mass as f32 / UNIT as f32;
                let other = if minor < 0. {
                    col + 1
                } else {
                    col.wrapping_sub(1)
                };
                let height = if first {
                    f32::NEG_INFINITY
                } else {
                    let a = fetch[col];
                    let b = if other < cols {
                        fetch[other]
                    } else {
                        surface.min(a)
                    };
                    a + ratio * (b - a) - distance * 0.025
                };
                let rise = (height - surface).max(0.);
                let roof = c.film.roof;
                let exposure = if roof != 0 {
                    0.
                } else {
                    front / (1. + rise * 2.)
                };
                wind.scale[i] = (exposure * 255.).round() as u8;
                // A small measured overhang breaks local airflow. A high
                // unknown roof shelters only its own column. Do not cast a
                // 255-block shadow over the whole site.
                let ridge = if (1..=32).contains(&roof) {
                    let gap = c.bed as f32 + f32::from(roof) - surface;
                    surface + (1. - gap * 0.10).clamp(0., 0.93)
                } else {
                    c.bed as f32
                };
                next[col] = height.max(ridge);
            }
            std::mem::swap(&mut next, &mut fetch);
            first = false;
        }
        wind
    }

    #[inline]
    pub fn at(&self, i: usize) -> f32 {
        self.scale.get(i).map_or(1., |&s| f32::from(s) / 255.)
    }

    #[inline]
    pub fn face(&self, i: usize, j: usize) -> f32 {
        self.at(i).min(self.at(j))
    }

    // Spray near the ground follows the lee. Drops falling well above
    // the trees see the undiminished crosswind.
    pub fn air(&self, cells: &[Column], pos: [f32; 3]) -> [f32; 2] {
        let [x, y, z] = pos;
        let Some(i) = super::cell_at(x, z) else {
            return self.speed;
        };
        let c = &cells[i];
        let height = y - c.altitude();
        let sheltered = self.at(i);
        let a = sheltered + (1. - sheltered) * ((height - 0.65) / 5.).clamp(0., 1.);
        self.speed.map(|v| v * a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surf::Pool;
    fn lake() -> Vec<Column> {
        vec![
            Column {
                mass: UNIT,
                fresh: UNIT,
                ..Column::default()
            };
            N
        ]
    }
    #[test]
    fn shore_casts_a_directional_lee_and_foam_and_spray_follow_it() {
        let mut cells = lake();
        let i = 17 * W + 7;
        let cross = Wind::over(&cells, [8., 0.], 0, 0.);
        assert_eq!(cross.at(i), 1.);
        for row in 0..H {
            cells[row * W + 6] = Column {
                bed: 2,
                ..Column::default()
            };
        }
        let east = Wind::over(&cells, [8., 0.], 0, 0.);
        let west = Wind::over(&cells, [-8., 0.], 0, 0.);
        assert!(east.at(i) < 0.36 && east.at(i + 17) > east.at(i));
        assert_eq!(west.at(i), 1.);
        assert!(west.at(i - 2) < 0.36 && east.at(i - 2) == 1.);
        assert!(east.air(&cells, [7.5, 1.25, 17.5])[0] < 3.);
        assert_eq!(east.air(&cells, [7.5, 8., 17.5]), cross.speed);
        let mut exposed = lake();
        cells[i].foam = 1.;
        exposed[i].foam = 1.;
        super::super::foam::advance(&mut cells, &east);
        super::super::foam::advance(&mut exposed, &cross);
        assert!(cells[i + 1].foam > 0. && cells[i + 1].foam < exposed[i + 1].foam * 0.36);
        let mut open = Pool::new(exposed);
        let mut lee = Pool::new(cells);
        for p in [&mut open, &mut lee] {
            p.ocean = false;
            p.tuning.windx = 80;
            p.tick();
            assert_eq!(p.error(), 0);
        }
        assert!(lee.cell[i].q[0] > 0. && lee.cell[i].q[0] < open.cell[i].q[0] * 0.14);
    }
    #[test]
    fn gusts_cross_open_water_without_shaking_a_roofed_pool() {
        let mut water = lake();
        let i = W * 12 + 14;
        water[i].film.roof = 4;
        let calm = Wind::over(&water, [0.; 2], 4, 0.);
        assert!(calm.scale.is_empty());
        let wind = Wind::over(&water, [6., 6.], 0, 0.);
        assert_eq!(wind.at(i), 0.);
        assert!(wind.at(i + W + 1) < 0.5 && wind.at(i + W - 1) == 1.);
        let start = Wind::over(&water, [8., 0.], 0, 1.);
        let next = Wind::over(&water, [8., 0.], 20, 1.);
        assert_eq!(start.at(2 * W), next.at(2 * W + 8));
        assert!(next.at(2 * W) < start.at(2 * W));
        for c in &mut water {
            c.film.roof = 4;
        }
        let mut p = Pool::new(water);
        p.ocean = false;
        p.tuning.windz = -100;
        for _ in 0..60 {
            p.tick();
        }
        assert!(p.cell.iter().all(|c| c.mass == UNIT && c.q == [0.; 2]));
        assert_eq!(p.error(), 0);
    }
}
