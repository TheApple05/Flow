//! Example extra phase. A viscous film damps waves and exerts a crosswind
//! on the cells it covers. Only this mod owns the film model.
use mod_api::*;
pub mod api;

#[derive(Default)]
struct Estuary;
#[mod_api::horizon_mod]
impl Hooks for Estuary {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        api::PHASES.listen(r, Listen::priority(0), |_, step| {
            let [a, b, c] = step.origin;
            let seconds = step.tick as f32 * step.dt;
            let wind = 1.1 + 0.5 * (seconds * 0.2).sin();
            let x0 = 16. + 5. * (seconds * 0.21).sin();
            for x in 8..=24 {
                for z in 17..=23 {
                    let distance = (x as f32 - x0).hypot(z as f32 - 20.);
                    let cover = (3.5 - distance).clamp(0., 1.) * (1. - 0.45 * step.rain);
                    if cover > 0. {
                        step.interfaces.push(api::Interface {
                            pos: [a + x, b, c + z],
                            density: 0.85,
                            viscosity: 9.,
                            cover,
                            shear: [wind, 0.],
                        });
                    }
                }
            }
        });
    }
}
