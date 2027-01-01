//! Air coverage follows the water flux in Column::receive. Breaking
//! currents entrain additional air here. Only the floating film has windage.
//! Neither process credits volume to the water ledger.
use super::{Column, DT, H, N, UNIT, W};

fn connected(a: &Column, b: &Column) -> bool {
    a.mass >= UNIT / 16
        && b.mass >= UNIT / 16
        && a.film.ice < 96
        && b.film.ice < 96
        && (a.bed == b.bed || (a.altitude() > b.bed as f32 && b.altitude() > a.bed as f32))
}

fn entrain(cells: &mut [Column], i: usize, j: usize, axis: usize, u: [f32; 2]) {
    let a = &cells[i];
    let b = &cells[j];
    if !connected(a, b) {
        return;
    }
    let v = b.velocity();
    // The normal component counts only compression. Cross-flow can
    // entrain air in either direction. Uniform transport produces none.
    let closing = (u[axis] - v[axis]).max(0.);
    let shear = u[1 - axis] - v[1 - axis];
    let agitation = closing * closing + 0.5 * shear * shear;
    if agitation <= 4. {
        return;
    }
    let area = (agitation - 4.).min(36.) * (0.018 * DT);
    for k in [i, j] {
        cells[k].foam += area * (1. - cells[k].foam);
    }
}

fn shift(cells: &mut [Column], i: usize, j: usize, f: f32) {
    let a = &cells[i];
    let b = &cells[j];
    if a.foam <= 0. || a.film.roof != 0 || b.film.roof != 0 || !connected(a, b) {
        return;
    }
    // A crowded cell retains the excess upstream. The ordering of
    // the sweep ensures fresh arrivals cannot cross another face.
    let carried = (a.foam * f).min((1. - b.foam).max(0.));
    cells[i].foam -= carried;
    cells[j].foam += carried;
}

fn blow(cells: &mut [Column], wind: &super::Wind) {
    for (axis, w) in wind.speed.into_iter().enumerate() {
        if w.abs() < 0.01 {
            continue;
        }
        let f = (w.abs() * 0.035 * DT).min(0.25);
        let stride = if axis == 0 { 1 } else { W };
        let links = N - stride;
        for k in 0..links {
            let i = if w > 0. { links - 1 - k } else { k };
            if axis == 0 && i % W == W - 1 {
                continue;
            }
            let j = i + stride;
            if w > 0. {
                shift(cells, i, j, f * wind.face(i, j));
            } else {
                shift(cells, j, i, f * wind.face(i, j));
            }
        }
    }
}

pub(super) fn advance(cells: &mut [Column], wind: &super::Wind) {
    for z in 0..H {
        for x in 0..W {
            let i = z * W + x;
            if cells[i].mass < UNIT / 16 {
                continue;
            }
            let v = cells[i].velocity();
            if x + 1 < W {
                entrain(cells, i, i + 1, 0, v);
            }
            if z + 1 < H {
                entrain(cells, i, i + W, 1, v);
            }
        }
    }
    blow(cells, wind);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wet() -> Column {
        Column {
            mass: UNIT,
            fresh: UNIT / 3,
            ..Column::default()
        }
    }
    #[test]
    fn wind_carries_existing_foam_without_moving_water_or_crossing_a_roof() {
        let mut cells = vec![wet(); N];
        let i = W * 4 + 4;
        cells[i].foam = 1.;
        let east = super::super::Wind::over(&cells, [10., 0.], 0, 0.);
        blow(&mut cells, &east);
        assert!(cells[i + 1].foam > 0. && cells[i + 2].foam == 0.);
        cells[i + 2].film.roof = 2;
        for _ in 0..50 {
            let east = super::super::Wind::over(&cells, [10., 0.], 0, 0.);
            blow(&mut cells, &east);
        }
        assert!(cells[i + 1].foam > cells[i].foam && cells[i + 2].foam == 0.);
        assert!((cells.iter().map(|c| c.foam).sum::<f32>() - 1.).abs() < 1e-5);
        let north = super::super::Wind::over(&cells, [0., -10.], 0, 0.);
        blow(&mut cells, &north);
        assert!(cells[i - W].foam > 0. && cells[i - 2 * W].foam == 0.);
        assert!(
            cells
                .iter()
                .all(|c| c.mass == UNIT && c.fresh == UNIT / 3 && c.q == [0.; 2])
        );
        cells[W - 1].foam = 1.;
        let east = super::super::Wind::over(&cells, [10., 0.], 0, 0.);
        blow(&mut cells, &east);
        assert_eq!(cells[W].foam, 0.);
    }
    #[test]
    fn converging_jets_and_shear_entrain_air_but_coasting_and_dry_gaps_do_not() {
        let pair = |u: [f32; 2], v: [f32; 2], bed: i32, ice: u16| {
            let mut c = vec![Column::default(); N];
            c[0] = Column { q: u, ..wet() };
            c[1] = Column { q: v, bed, ..wet() };
            c[1].film.ice = ice;
            let calm = super::super::Wind::over(&c, [0.; 2], 0, 0.);
            advance(&mut c, &calm);
            assert_eq!(c[0].foam, c[1].foam);
            c[0].foam
        };
        let a = [2.5, 0.];
        let b = [-2.5, 0.];
        assert!(pair(a, b, 0, 0) > 0.);
        assert!(pair([0., 3.], [0., -3.], 0, 0) > 0.);
        assert_eq!(pair(b, a, 0, 0), 0.);
        assert_eq!(pair(a, a, 0, 0), 0.);
        assert_eq!(pair(a, b, 1, 0), 0.);
        assert_eq!(pair(a, b, 0, 256), 0.);
    }
}
