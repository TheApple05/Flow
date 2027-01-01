//! Per-step transport through the six faces of a regional water cell.
//! Nothing here is persisted or used to advance the water.
use super::{BOATS, CURRENTS, Contact, DROWNING, Pos, UNDERTOW, Water, sample, units};
use crate::region::Region;
use mod_api::{EntityRef, PermissionLevel, ServerHost};

#[derive(Default)]
struct Passage {
    volume: [i16; 3],
    through: i16,
}

#[derive(Default)]
pub(crate) struct Currents<'a> {
    region: Option<&'a Region>,
    // At most 4096 cells (32 KiB). Still regions never allocate.
    cells: Vec<Passage>,
}

impl<'a> Currents<'a> {
    pub fn new(r: &'a Region) -> Self {
        Self {
            region: (r.effects & (CURRENTS | UNDERTOW | DROWNING) != 0).then_some(r),
            ..Self::default()
        }
    }

    pub fn moving(&self) -> bool {
        !self.cells.is_empty()
    }

    fn index(r: &Region, p: Pos) -> usize {
        let size = |i: usize| (r.max[i] - r.min[i] + 1) as usize;
        let off = |i: usize| (p[i] - r.min[i]) as usize;
        (off(0) * size(2) + off(2)) * size(1) + off(1)
    }

    pub fn observe(&mut self, from: Pos, to: Pos, n: u8) {
        let Some(r) = self.region else { return };
        if n == 0 || !r.contains(from) || !r.contains(to) {
            return;
        }
        if self.cells.is_empty() {
            self.cells
                .resize_with(Self::index(r, r.max) + 1, Passage::default);
        }
        let axis = if from[0] != to[0] {
            0
        } else if from[1] != to[1] {
            1
        } else {
            2
        };
        let signed = (to[axis] - from[axis]) as i16 * i16::from(n);
        debug_assert_eq!(signed.abs(), i16::from(n));
        for p in [from, to] {
            let cell = &mut self.cells[Self::index(r, p)];
            cell.volume[axis] += signed;
            cell.through += i16::from(n);
        }
    }

    pub(super) fn velocity(&self, p: Pos, water: &Water, old: &Water) -> Option<[f64; 3]> {
        let r = self.region?;
        if self.cells.is_empty() || !r.contains(p) {
            return None;
        }
        let q = &self.cells[Self::index(r, p)];
        if q.through == 0 {
            return None;
        }
        // The two faces and the two endpoint depths both count a steady
        // through-flow twice. Normalize by wet volume and limit a newly wet
        // or multiply swept cell to one block per four game ticks.
        let depth = i16::from(units(water, p)) + i16::from(units(old, p));
        Some(
            q.volume
                .map(|v| f64::from(v) / (4.0 * f64::from(depth.max(q.through)))),
        )
    }
}

// A pair of wet stations sees the lateral velocity of the water relative
// to the boat. Opposing forces at the two ends create a yaw moment. Equal
// forces translate the hull. One dry end alone cannot turn it against a bank.
fn turn(
    yaw: f32,
    speed: [f64; 3],
    mut sample_at: impl FnMut([f64; 2]) -> Option<Contact>,
) -> Option<f32> {
    if !yaw.is_finite() {
        return None;
    }
    let (s, c) = f64::from(yaw).to_radians().sin_cos();
    let mut moment = 0.0;
    let mut inertia = 0.0;
    for (axis, arm) in [([-s, c], 0.62), ([c, s], 0.47)] {
        let end = axis.map(|a| arm * a);
        let (Some(a), Some(b)) = (sample_at(end), sample_at(end.map(|v| -v))) else {
            continue;
        };
        if [a.velocity, b.velocity]
            .into_iter()
            .all(|v| v[0] == 0.0 && v[2] == 0.0)
        {
            continue;
        }
        let slip = |p: &Contact| {
            -axis[1] * (p.velocity[0] - p.fraction * speed[0])
                + axis[0] * (p.velocity[2] - p.fraction * speed[2])
        };
        moment += arm * (slip(&a) - slip(&b));
        inertia += 2.0 * arm * arm;
    }
    if inertia == 0.0 {
        return None;
    }
    // Four ticks of angular motion, damped to a third of no-slip coupling.
    let radians = (4.0 * moment / (3.0 * inertia)).clamp(-0.12, 0.12);
    (radians.abs() >= 0.003)
        .then(|| (yaw + radians.to_degrees() as f32 + 180.0).rem_euclid(360.0) - 180.0)
}

impl Currents<'_> {
    pub(super) fn steer(
        &self,
        host: &mut dyn ServerHost,
        e: EntityRef,
        bounds: [[f64; 3]; 2],
        speed: [f64; 3],
        water: &Water,
        previous: &Water,
    ) {
        if !self.moving()
            || !self
                .region
                .is_some_and(|r| r.effects & (CURRENTS | BOATS) == (CURRENTS | BOATS))
            || e.is_vehicle(host) != Some(false)
            || e.is_passenger(host) != Some(false)
        {
            return;
        }
        let Some([yaw, _]) = e.rotation(host) else {
            return;
        };
        let [lo, hi] = bounds;
        let Some(next) = turn(yaw, speed, |[dx, dz]| {
            let x = (lo[0] + hi[0]) * 0.5 + dx;
            let z = (lo[2] + hi[2]) * 0.5 + dz;
            sample(
                water,
                previous,
                self,
                [[x - 0.01, lo[1], z - 0.01], [x + 0.01, hi[1], z + 0.01]],
            )
        }) else {
            return;
        };
        // Native set_rotation only targets living entities on this nightly.
        // A boat's own rotate command updates the server yaw without a teleport.
        // Only a finite angle is formatted. No player input, target or pitch.
        if next.is_finite() {
            let _ = e.run_command_silent(
                host,
                &format!("rotate @s {next:.3} ~"),
                PermissionLevel::Gamemasters,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hydraulics;

    #[test]
    fn a_full_column_carries_a_current_between_unchanged_cells() {
        let region = Region::new([3, -3, -2], [3, 1, -2]).unwrap();
        let open = region.cells().collect();
        let before: Water = region.cells().skip(1).map(|p| (p, 8)).collect();
        let mut water = before.clone();
        let mut currents = Currents::new(&region);
        hydraulics::transport(&mut water, &open, 3, |a, b, n| currents.observe(a, b, n));
        let gate = [3, -1, -2];
        // The old two-snapshot estimate cannot see the falling water.
        assert_eq!(super::super::transfer(&water, &before, gate), [0.0; 3]);
        assert_eq!(
            currents.velocity(gate, &water, &before),
            Some([0.0, -0.25, 0.0])
        );
        let wet = sample(
            &water,
            &before,
            &currents,
            [[3.1, -1.0, -1.9], [3.8, -0.2, -1.2]],
        )
        .unwrap();
        assert!(wet.hazardous());
        assert_eq!(water, region.cells().take(4).map(|p| (p, 8)).collect());
        assert_eq!(currents.velocity([4, -1, -2], &water, &before), None);
        let mut still = Currents::new(&region);
        hydraulics::transport(&mut water, &open, 4, |a, b, n| still.observe(a, b, n));
        assert!(!still.moving());
    }

    #[test]
    fn sampling_does_not_reroute_a_gate_or_add_pressure_shortcuts() {
        let mut region = Region::new([-5, 1, -2], [5, 3, 2]).unwrap();
        let open = region
            .cells()
            .filter(|p| p[0] != 0 || (p[1] == 1 && p[2] == 0))
            .collect();
        let mut observed: Water = region
            .cells()
            .filter(|p| p[0] < 0)
            .map(|p| (p, 8))
            .collect();
        let mut reference = observed.clone();
        let mut crossed = false;
        for phase in 0..64 {
            let mut currents = Currents::new(&region);
            hydraulics::step(&mut reference, &open, phase);
            hydraulics::transport(&mut observed, &open, phase, |a, b, n| {
                assert!(open.contains(&a) && open.contains(&b));
                assert_eq!((0..3).map(|i| a[i].abs_diff(b[i])).sum::<u32>(), 1);
                crossed |= a == [0, 1, 0] && b == [1, 1, 0];
                currents.observe(a, b, n);
            });
            assert_eq!(observed, reference);
            assert_eq!(observed.values().map(|&v| u32::from(v)).sum::<u32>(), 600);
        }
        assert!(crossed);
        region.effects = BOATS;
        let mut off = Currents::new(&region);
        off.observe([0, 1, 0], [1, 1, 0], 2);
        assert!(!off.moving());
    }

    #[test]
    fn opposed_jets_cancel_and_a_wetting_front_has_bounded_speed() {
        let region = Region::new([-1, 0, 0], [1, 0, 0]).unwrap();
        let mut current = Currents::new(&region);
        let center = [0, 0, 0];
        let wet = Water::from([(center, 1)]);
        let dry = Water::new();
        current.observe([-1, 0, 0], center, 2);
        assert_eq!(current.velocity(center, &wet, &dry), Some([0.25, 0.0, 0.0]));
        current.observe([1, 0, 0], center, 2);
        assert_eq!(current.velocity(center, &wet, &dry), Some([0.0; 3]));
    }

    #[test]
    fn shear_turns_a_boat_in_opposite_directions_without_forcing_a_uniform_drift() {
        let wet = |vx| Contact {
            fraction: 0.5,
            velocity: [vx, 0.0, 0.0],
        };
        let flowing = |s| turn(0.0, [0.01, 0.0, 0.0], |[_, z]| Some(wet(0.08 + s * z)));
        assert_eq!(flowing(0.0), None);
        let a = flowing(0.1).unwrap();
        let b = flowing(-0.1).unwrap();
        assert!(a < -1.0 && a > -7.0 && (a + b).abs() < 0.001);
        assert_eq!(
            turn(0.0, [0.0; 3], |[_, z]| (z > 0.0).then(|| wet(-0.2))),
            None
        );
        assert_eq!(turn(f32::NAN, [0.0; 3], |_| panic!()), None);
    }
}
