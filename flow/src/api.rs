//! Flow v1. Include this file unchanged in native or WebAssembly add-ons.
//! World coordinates use blocks. The sole volume unit is 1/4096 block^3.
use mod_api::{HookClient, ModHook, ServerHost, ServiceKey};

#[derive(Clone, Default, Debug, mod_api::Wire)]
pub struct Sample {
    pub tick: u64,
    pub height: f32,
    pub depth: f32,
    pub velocity: [f32; 3],
    pub head: f32,
    pub temperature: Option<f32>,
    pub fresh: f32,
    pub sediment: f32,
    pub air: f32,
    pub rain: f32,
    pub thunder: f32,
    pub loaded: bool,
}

#[derive(Clone, Debug, Default, mod_api::Wire)]
pub struct Body {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub occupancy: f32,
    pub velocity: [f32; 3],
}

#[mod_api::extension]
pub trait FlowV1: Send + Sync {
    fn sample(&self, host: &mut dyn ServerHost, position: [i32; 3]) -> Option<Sample>;
    fn permits_changes(&self, host: &mut dyn ServerHost) -> bool;
    fn transfer(
        &self,
        host: &mut dyn ServerHost,
        from: Option<[i32; 3]>,
        to: Option<[i32; 3]>,
        units: u32,
    ) -> u32;
    fn stir(&self, host: &mut dyn ServerHost, position: [i32; 3], impulse: [f32; 2]) -> bool;
    fn displace(&self, host: &mut dyn ServerHost, hull: Body) -> f32;
}
pub const WATER: ServiceKey<dyn FlowV1> = ServiceKey::new("flow:water_v1");

/// Read-only v1 tracer query. Celsius is local water temperature. All other
/// channels are normalized from zero to one. None means dry or unavailable.
#[derive(Clone, Debug, Default, mod_api::Wire)]
pub struct Composition {
    pub tick: u64,
    pub celsius: f32,
    pub fresh: f32,
    pub minerals: f32,
    pub dissolved: f32,
    pub organic: f32,
    pub pollution: f32,
    pub still: f32,
    pub algae: f32,
    pub silt: f32,
    pub mud: f32,
}

#[mod_api::extension]
pub trait CompositionV1: Send + Sync {
    fn composition(&self, host: &mut dyn ServerHost, position: [i32; 3]) -> Option<Composition>;
}
pub const CHEMISTRY: ServiceKey<dyn CompositionV1> = ServiceKey::new("flow:composition_v1");

/// Client post. Fluid state is a read-only snapshot. A listener may edit only
/// the optical controls and spawn local particles using the supplied host.
#[derive(Clone, Debug, mod_api::Wire)]
pub struct Optics {
    pub pipeline: String,
    pub center: [f64; 3],
    pub wet: bool,
    pub fresh: f32,
    pub air: f32,
    pub sediment: f32,
    pub reflection: f32,
    pub clarity: f32,
    pub foam: f32,
    pub tint: [f32; 3],
    pub fog_distance: f32,
}
pub static OPTICS: ModHook<Optics, HookClient> =
    ModHook::<Optics, HookClient>::client("flow:optics_v1");

/// A server add-on can own extra phases and advance its own model. It returns
/// bounded exchanges with water. Flow does not take ownership of add-on mass.
#[derive(Clone, Debug, mod_api::Wire)]
pub struct Interface {
    pub pos: [i32; 3],
    pub density: f32,
    pub viscosity: f32,
    pub cover: f32,
    pub shear: [f32; 2],
}
#[derive(Clone, Debug, mod_api::Wire)]
pub struct Step {
    pub origin: [i32; 3],
    pub tick: u64,
    pub rain: f32,
    pub dt: f32,
    pub interfaces: Vec<Interface>,
}
pub static PHASES: ModHook<Step> = ModHook::<Step>::server("flow:phases_v1").collecting();
