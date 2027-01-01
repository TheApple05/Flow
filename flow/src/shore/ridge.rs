//! Short, read-only view for players beyond the normal shore stream.
//! Every column keeps its own surface, depth and wet/dry edge. Only the
//! material and flow direction are shared across four adjoining columns.
use super::*;

pub(super) const WIRE: &[u8] = b"FCR\x01";
const STRIDE: usize = 4;
const BINS: usize = 256 / STRIDE;
const MAX_POINTS: usize = LANES * (1 + BINS);
const MAX_BYTES: usize = 36 + N * 2 + N / 4 * 3 + 6 * MAX_POINTS;
const _: () = assert!(MAX_BYTES < 5600);

fn tiles() -> impl Iterator<Item = [usize; 4]> {
    (0..H).step_by(2).flat_map(|z| {
        (0..W).step_by(2).map(move |x| {
            let i = z * W + x;
            [i, i + W, i + W + 1, i + 1]
        })
    })
}

pub(in crate::shore) fn overview(s: &Shore) -> Vec<u8> {
    let mut out = Vec::with_capacity(MAX_BYTES);
    out.extend_from_slice(WIRE);
    write_source(s, &mut out);
    for indices in tiles() {
        let mut tint = [0.; 4];
        let mut ice = 0;
        let mut foam = 0f32;
        let mut volume = 0.;
        for i in indices {
            let c = &s.pool.cell[i];
            let y = ((c.altitude() + 8.) * 14.).round().clamp(0., 994.) as u16;
            let d = if c.mass > 0 {
                (c.mass * 4 / UNIT).clamp(1, 63) as u16
            } else {
                0
            };
            put!(out, y | d << 10);
            let [u, v] = c.velocity();
            let water = c.mass as f32;
            volume += water;
            for (a, b) in tint
                .iter_mut()
                .zip([c.fresh_fraction(), c.mix.sediment(), u, v])
            {
                *a += water * b;
            }
            if d > 0 {
                foam = foam.max(c.foam);
                ice = ice.max(c.film.ice + c.film.snow + c.film.slush / 2);
            }
        }
        let [fresh, mud, x, z] = tint.map(|v| v / volume.max(1.));
        let fraction = |f: f32| (15. * f).round().clamp(0., 15.) as u8;
        let speed = |v: f32| (1.4 * v + 7.).round().clamp(0., 14.) as u8;
        put!(
            out,
            fraction(fresh) | fraction(mud) << 4,
            speed(x) | speed(z) << 4,
            fraction(foam) | (ice.div_ceil(16).min(15) as u8) << 4
        );
    }

    // Retain the lip and the lowest real point in each four-tick interval.
    // A bit on the downstream sample records whether the intervening
    // parcels exist. An interrupted or pulsing spring must stay interrupted.
    for lane in 0..LANES {
        let mut track = [None; 256];
        for d in &s.pool.air {
            if d.lane as usize == lane && d.age > 0 {
                track[d.age.min(255) as usize] = Some(d);
            }
        }
        let mut previous = 0;
        for end in std::iter::once(1).chain((STRIDE..=256).step_by(STRIDE)) {
            let start = if end == 1 {
                1
            } else {
                (end - STRIDE + 1).max(2)
            };
            let Some(age) = (start..=end.min(255)).rev().find(|&i| track[i].is_some()) else {
                continue;
            };
            let d = track[age].unwrap();
            let linked = track[previous + 1..age].iter().all(Option::is_some);
            let [x, y, z] = d.pos;
            let width = (motion(d) >> 11) as u8;
            let flags = width | d.lane << 4 | (linked as u8) << 7;
            put!(
                out,
                age as u8,
                flags,
                (x * 6.).round() as u8,
                (z * 6.).round() as u8,
                (y * 128.).round() as i16
            );
            previous = age;
        }
    }
    debug_assert!(out.len() <= MAX_BYTES);
    out
}

pub(super) fn decode(data: &[u8]) -> Option<Picture> {
    if data.len() > MAX_BYTES - WIRE.len() {
        return None;
    }
    let mut r = Read(data);
    let Source {
        origin,
        step,
        mouth,
        gravity,
        discharge,
        impact,
    } = read_source(&mut r, true, false)?;
    let mut cells = vec![Sample::default(); N];
    for indices in tiles() {
        for i in indices {
            let v = r.u16()?;
            if v & 1023 > 994 {
                return None;
            }
            cells[i].height = (v & 1023) as f32 / 14. - 8.;
            cells[i].depth = (v >> 10) as f32 / 4.;
        }
        let mix = r.u8()?;
        let flow = r.u8()?;
        let air = r.u8()?;
        if flow & 15 == 15 || flow >> 4 == 15 {
            return None;
        }
        for i in indices {
            let c = &mut cells[i];
            if c.depth == 0. {
                continue;
            }
            c.wet = 1.;
            c.fresh = (mix & 15) as f32 / 15.;
            c.mud = (mix >> 4) as f32 / 15.;
            c.velocity = [flow & 15, flow >> 4].map(|v| (v as f32 - 7.) / 1.4);
            c.foam = (air & 15) as f32 / 15.;
            c.frost = (air >> 4) as f32 / 15.;
        }
    }
    if !r.0.len().is_multiple_of(6) || r.0.len() / 6 > MAX_POINTS {
        return None;
    }
    let mut air = Vec::with_capacity(r.0.len() / 6);
    let mut prior = [0; LANES];
    while !r.0.is_empty() {
        let age = r.u8()? as usize;
        let flags = r.u8()?;
        let x = r.count8(W * 6)? / 6.;
        let z = r.count8(H * 6)? / 6.;
        let y = r.i16()? as f32 / 128.;
        let lane = (flags >> 4) & 7;
        let jet = flags & 15;
        let linked = flags & 128 != 0;
        let last = prior.get_mut(lane as usize)?;
        if !(-16.0..=200.).contains(&y)
            || jet == 0
            || age <= *last
            || (*last > 1 && (age - 1) / STRIDE == (*last - 1) / STRIDE)
            || (linked && age - *last > STRIDE)
        {
            return None;
        }
        *last = age;
        air.push(Bead {
            age: age as u16,
            pos: [x, y, z],
            jet,
            lane,
            linked,
            speed: [0.; 3],
            spill: None,
            crest: None,
        });
    }
    Some(Picture {
        landings: None,
        airflow: None,
        hanging: Vec::new(),
        sea: None,
        distant: true,
        origin,
        step,
        cells,
        air,
        mouth,
        gravity,
        discharge,
        impact,
        ledges: BTreeMap::new(),
        color: [[0.; 4]; SWATCHES],
        celsius: [15.; TEMPERATURES],
        vapor: [0; super::SWATCHES],
    })
}
