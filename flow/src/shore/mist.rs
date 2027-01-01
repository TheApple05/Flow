//! Connected landing zones for the five streams leaving a waterfall lip.
//! Keep separated impacts on their own rocks. Divide a fixed layer count
//! among the zones so splitting a fall cannot multiply the spray budget.
use super::{Picture, mix3};
use crate::surf::{LANES, Landing, Landings};

#[derive(Default, Debug, Clone, Copy)]
pub(super) struct Plume {
    pub at: [f32; 3],
    pub force: f32,
    pub layers: u8,
    pub lane: usize,
    pub rock: bool,
}

fn adjacent(a: Landing, b: Landing) -> bool {
    let [x, y, z] = std::array::from_fn(|k| a.pos[k] - b.pos[k]);
    a.rock == b.rock && y.abs() < 1.2 && x * x + z * z < 2.65 * 2.65
}

fn groups(hits: Landings, limit: u8) -> [Plume; LANES] {
    let mut zones = [Plume::default(); LANES];
    let mut n = 0;
    for (i, hit) in hits.into_iter().enumerate() {
        let Some(b) = hit else {
            continue;
        };
        if i == 0 || !hits[i - 1].is_some_and(|a| adjacent(a, b)) {
            zones[n].lane = i;
            zones[n].rock = b.rock;
            n += 1;
        }
        let group = &mut zones[n - 1];
        let energy = f32::from(b.force).powi(2);
        group.force += energy;
        group.at = mix3(group.at, b.pos, energy / group.force);
        if b.force > hits[group.lane].unwrap().force {
            group.lane = i;
        }
    }
    if n == 0 {
        return zones;
    }
    let active = &mut zones[..n];
    for zone in &mut *active {
        zone.force = (zone.force.sqrt() / 80.).min(1.23);
    }
    // Give each distinct impact a layer before doubling any. With very
    // low detail and five isolated impacts show the strongest three.
    for _ in 0..limit {
        let mut best = 0;
        let score = |v: &Plume| {
            if v.layers == 0 {
                2. + v.force
            } else {
                v.force / f32::from(v.layers)
            }
        };
        for i in 1..n {
            if score(&active[i]) > score(&active[best]) {
                best = i;
            }
        }
        active[best].layers += 1;
    }
    zones
}

pub(super) fn locate(now: &Picture, inferred: Option<[f32; 3]>, low: bool) -> [Plume; LANES] {
    let layers = if low { 3 } else { 8 };
    if let Some(hits) = now.landings {
        return groups(hits, layers);
    }
    // Distant and older messages contain only the last contact. Prefer
    // the visible end of the central sheet over an off-centre splash.
    let mut zones = [Plume::default(); LANES];
    if let Some(at) = inferred.or(now.impact) {
        let fall = now.mouth.map_or(0., |p| (p[1] - at[1]).max(0.));
        let force = (fall / 100.).sqrt().min(1.23) * if now.discharge == 2 { 0.54 } else { 1. };
        zones[0] = Plume {
            at,
            force,
            layers,
            ..Plume::default()
        };
    }
    zones
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(x: f32, y: f32, force: u8) -> Option<Landing> {
        Some(Landing {
            pos: [x, y, 6.],
            force,
            rock: y > 0.,
        })
    }
    #[test]
    fn an_elevated_landing_cannot_pull_the_plunge_pool_up() {
        let a = groups(
            [
                hit(1., 0., 10),
                hit(2., 0., 20),
                hit(3., 21., 30),
                hit(4., 21., 10),
                hit(5., 0., 50),
            ],
            8,
        );
        assert_eq!(a.map(|v| v.layers).iter().sum::<u8>(), 8);
        assert_eq!(a.iter().filter(|z| z.layers > 0).count(), 3);
        assert_eq!(a[0].lane, 1);
        assert!((a[0].at[0] - 1.8).abs() < 0.0001);
        assert_eq!(a.map(|v| v.at[1]), [0., 21., 0., 0., 0.]);
        assert!(a[1].rock && !a[2].rock);
        assert!(a[2].layers > a[1].layers);
    }
    #[test]
    fn a_shadow_between_jets_stays_empty_and_budget_is_fixed() {
        let a = groups([None, hit(2., 0., 10), None, hit(4., 0., 10), None], 8);
        assert_eq!(a.map(|v| v.layers), [4, 4, 0, 0, 0]);
        let b = groups(
            std::array::from_fn(|k| hit(4. * k as f32, 0., 8 + k as u8)),
            3,
        );
        assert_eq!(b.map(|v| v.layers), [0, 0, 1, 1, 1]);
        assert!(groups([None; LANES], 8).iter().all(|v| v.layers == 0));
    }
}
