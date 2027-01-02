//! Flow owns operator-enabled Overworld water. The server's normal
//! block updates replicate the finite levels to players and store them in saves.
const SHORE_RECEIVER: bool = true;
mod aperture;
pub mod api;
mod automatic;
mod basin;
mod breaker;
mod brush;
mod bucket;
mod catchment;
mod coast;
mod composition;
mod craft;
mod cycle;
mod dial;
mod film;
mod forces;
mod forcing;
mod frost;
mod hydraulics;
mod integrations;
mod ledge;
mod menu;
mod meter;
mod policy;
mod profile;
mod region;
mod reserve;
mod runoff;
mod school;
mod shore;
mod showcase;
mod soundscape;
mod spill;
mod surf;
mod surface;
mod surge;
mod survey;
mod terrain;
mod vessel;
mod waders;
mod wakes;
mod world;
use hydraulics::Pos;
use mod_api::*;
use region::Region;
use std::sync::Mutex;
use world::Simulation;

#[derive(Default)]
struct FlowMod {
    simulation: std::sync::Arc<Mutex<Simulation>>,
    showcase: Mutex<showcase::Showcase>,
    meter: Mutex<meter::Meter>,
    underwater: std::sync::OnceLock<ParticleKey>,
}

fn reserve_path() -> ConfigPath {
    ConfigPath::new("displaced.bin").expect("fixed reserve path")
}
fn settings() -> ConfigPath {
    ConfigPath::new("region.bin").expect("fixed mod data name")
}

fn point(cmd: &CommandInvocation, name: &str) -> Option<Pos> {
    match cmd.argument(name) {
        Some(CommandArgumentValue::BlockPos(pos)) => Some(*pos),
        _ => None,
    }
}

fn configure(
    cmd: &CommandInvocation,
    action: &str,
    mut region: Option<Region>,
) -> Result<Region, &'static str> {
    if action == "region" {
        return Region::new(
            point(cmd, "min").ok_or("Invalid start")?,
            point(cmd, "max").ok_or("Invalid end")?,
        )
        .ok_or("Use up to 4096 cells in the Overworld build range");
    }
    let r = region
        .as_mut()
        .ok_or("First select a volume with /flow region <min> <max>")?;
    match action {
        "enable" => r.enabled = true,
        "disable" => r.enabled = false,
        "climate" => {
            let (
                Some(CommandArgumentValue::String(key)),
                Some(CommandArgumentValue::Integer(value)),
            ) = (cmd.argument("name"), cmd.argument("value"))
            else {
                return Err("Specify a climate setting and integer value");
            };
            r.hydrology.tune(key, *value)?;
        }
        "effect" => {
            let Some(CommandArgumentValue::String(name)) = cmd.argument("name") else {
                return Err("Missing effect name");
            };
            if matches!(name.as_str(), "flooding" | "drought") {
                let Some(CommandArgumentValue::Boolean(enabled)) = cmd.argument("enabled") else {
                    return Err("Use true or false");
                };
                if name == "flooding" {
                    r.hydrology.flooding = *enabled;
                } else {
                    r.hydrology.drought = *enabled;
                }
                return Ok(region.unwrap());
            }
            let bit = match name.as_str() {
                "currents" => forces::CURRENTS,
                "boats" => forces::BOATS,
                "float" => forces::FLOAT,
                "sink" => forces::SINK,
                "undertow" => forces::UNDERTOW,
                "freeze" => frost::FREEZE,
                "rain" => cycle::RAIN,
                "snowmelt" => cycle::SNOWMELT,
                "groundwater" => cycle::GROUNDWATER,
                "evaporation" => cycle::EVAPORATION,
                "surge" => surge::SURGE,
                "rocking" => forces::ROCKING,
                "capsize" => forces::CAPSIZE,
                "drowning" => forces::DROWNING,
                "pressure" => forces::PRESSURE,
                _ => {
                    return Err(
                        "Choose currents, boats, float, sink, undertow, rain, snowmelt, groundwater, evaporation, flooding, drought, surge, rocking, capsize, drowning, freeze or pressure",
                    );
                }
            };
            let Some(CommandArgumentValue::Boolean(enabled)) = cmd.argument("enabled") else {
                return Err("Use true or false");
            };
            if *enabled {
                r.effects |= bit;
            } else {
                r.effects &= !bit;
            }
        }
        "spring" | "ocean" | "seep" | "remove" | "rate" | "recharge" => {
            let p = point(cmd, "pos")
                .filter(|&p| r.contains(p))
                .ok_or("Position outside region")?;
            if action == "remove" {
                r.sources.remove(&p);
            } else {
                if r.sources.len() >= 128 && !r.sources.contains_key(&p) {
                    return Err("Source limit reached");
                }
                r.sources.insert(
                    p,
                    match action {
                        "spring" => 4,
                        "recharge" => match cmd.argument("rate") {
                            Some(CommandArgumentValue::Integer(n)) => {
                                u8::try_from(*n).ok().and_then(cycle::recharge).ok_or(
                                    "Use a protected dry rate of 1 to 7 eighths every four ticks",
                                )?
                            }
                            _ => return Err("Specify the dry rate after the position"),
                        },
                        "rate" => match cmd.argument("rate") {
                            Some(CommandArgumentValue::Integer(n)) if (1..=8).contains(n) => {
                                *n as u8
                            }
                            _ => {
                                return Err("Use a supply rate of 1 to 8 eighths every four ticks");
                            }
                        },
                        "seep" => cycle::SEEP,
                        _ => 0,
                    },
                );
            }
        }
        _ => return Err("Unknown Flow command"),
    }
    Ok(region.unwrap())
}

impl FlowMod {
    fn save_reserve(&self, h: &mut dyn ServerHost) {
        if let Ok(mut s) = self.simulation.try_lock() {
            s.save_basin(h);
            if s.meter_dirty && !s.fault {
                let data = s.policy.encode(s.automatic, s.paused, s.region.as_ref());
                if h.world_data_files().write(&settings(), &data).is_ok() {
                    s.meter_dirty = false;
                } else {
                    s.fault = true;
                }
            }
        }
        if let Ok(mut sim) = self.simulation.try_lock()
            && let Some(shore) = &mut sim.shore
        {
            shore.save(h);
        }
        if let Ok(mut sim) = self.simulation.try_lock()
            && sim.reserve_dirty
        {
            if h.world_data_files()
                .write(&reserve_path(), &sim.managed.encode(&sim.reserve))
                .is_ok()
            {
                sim.reserve_dirty = false;
            } else {
                sim.fault = true;
            }
        }
    }
    fn command(
        &self,
        host: &mut dyn ServerHost,
        cmd: &CommandInvocation,
        action: &str,
    ) -> Result<String, &'static str> {
        if cmd.dimension != DimensionKey::OVERWORLD {
            return Err("Flow simulation currently supports the Overworld");
        }
        if action == "graph" {
            return self
                .meter
                .try_lock()
                .map_err(|_| "Flow timing is busy")?
                .command(host, cmd);
        }
        if action == "composition" {
            let p = point(cmd, "pos").ok_or("Missing point")?;
            let service = api::CHEMISTRY
                .get(host)
                .ok_or("Composition service unavailable")?;
            let w = service
                .composition(host, p)
                .ok_or("Choose a wet column in an active shore")?;
            return Ok(format!(
                "Water composition {p:?} tick={} celsius={:.2} fresh={:.3} minerals={:.3} dissolved={:.3} organic={:.3} pollution={:.3} still={:.3} algae={:.3} silt={:.3} mud={:.3}",
                w.tick,
                w.celsius,
                w.fresh,
                w.minerals,
                w.dissolved,
                w.organic,
                w.pollution,
                w.still,
                w.algae,
                w.silt,
                w.mud,
            ));
        }
        if action == "sample" {
            let p = point(cmd, "pos").ok_or("Missing point")?;
            let water = api::WATER
                .get(host)
                .ok_or("Flow query service unavailable")?;
            let t = water
                .sample(host, p)
                .ok_or("No managed water sample at this position")?;
            return Ok(format!(
                "Flow gauge {p:?} tick={} depth={:.3} surface={:.3} velocity={:.2?} head={:.3} biome={:?} fresh={:.2} sediment={:.2} air={:.2} rain={:.2} thunder={:.2} loaded={}",
                t.tick,
                t.depth,
                t.height,
                t.velocity,
                t.head,
                t.temperature,
                t.fresh,
                t.sediment,
                t.air,
                t.rain,
                t.thunder,
                t.loaded
            ));
        }
        let mut s = self.simulation.lock().unwrap();
        if s.fault && action != "status" {
            return Err(
                "Flow stopped due to a data error. Check the world backup before continuing",
            );
        }
        if action == "owner" {
            let p = point(cmd, "pos").ok_or("Missing position")?;
            let name = if s.policy.protected(p) {
                "Horizon (protected build)"
            } else if s.shore.as_ref().is_some_and(|a| a.contains(p)) {
                "Flow shore"
            } else if s
                .region
                .iter()
                .chain(s.other.as_ref().and_then(|v| v.region.as_ref()))
                .any(|r| r.enabled && r.contains(p))
            {
                "Flow basin"
            } else if s.automatic && s.managed.inlets.contains(&p) {
                "Flow ocean inlet (supply requires an intact connection)"
            } else if s.automatic && s.managed.owns(p) {
                "Flow finite water"
            } else {
                "Horizon"
            };
            return Ok(format!("Water owner {p:?} {name}"));
        }
        if action == "show" {
            return self.showcase.lock().unwrap().run(&mut s, host, cmd);
        }
        if matches!(action, "mix" | "brush") {
            if s.paused || !s.policy.mode.physical() {
                return Err("Resume physical water first");
            }
            let p = point(cmd, "pos").ok_or("Missing point")?;
            let a = s
                .shore
                .as_mut()
                .filter(|a| a.available() && a.contains(p))
                .ok_or("Choose a wet column in an active shore")?;
            let i = a.local(p).ok_or("Outside the active shore")?;
            let radius = match (action, cmd.argument("radius")) {
                ("mix", _) => 0,
                ("brush", Some(CommandArgumentValue::Integer(r))) => *r,
                _ => return Err("Missing brush radius"),
            };
            let Some(CommandArgumentValue::String(name)) = cmd.argument("name") else {
                return Err("Missing tracer");
            };
            let Some(CommandArgumentValue::Integer(value)) = cmd.argument("value") else {
                return Err("Missing value");
            };
            if action == "mix" && matches!(name.as_str(), "add" | "remove") {
                return Err("Use a brush for volume changes");
            }
            let mut proposed = a.pool.clone();
            let receipt = brush::apply(&mut proposed, i, radius, name, *value)?;
            if proposed.error() != 0 {
                return Err("Brush would unbalance the water supply");
            }
            std::mem::swap(&mut a.pool, &mut proposed);
            if !a.write(host) {
                a.pool = proposed;
                return Err("Could not save the change");
            }
            return Ok(format!(
                "Updated {name} at {p:?} columns={} units={}",
                receipt.columns, receipt.units
            ));
        }
        if action == "extensions" {
            let Some(CommandArgumentValue::Boolean(enabled)) = cmd.argument("enabled") else {
                return Err("Use true or false");
            };
            let mut policy = s.policy.clone();
            policy.extensions = *enabled;
            host.world_data_files()
                .write(
                    &settings(),
                    &policy.encode(s.automatic, s.paused, s.region.as_ref()),
                )
                .map_err(|_| "Cannot save the extension policy")?;
            s.policy = policy;
            if !*enabled && let Some(shore) = &mut s.shore {
                shore.hulls.clear();
            }
            return Ok(format!(
                "Flow server extension writes={enabled}. Queries stay read-only"
            ));
        }
        if matches!(
            action,
            "preview"
                | "inspect"
                | "proposal"
                | "route"
                | "feed"
                | "keep"
                | "release"
                | "kept"
                | "mode"
                | "rules"
        ) {
            return s.survey(host, cmd, action);
        }
        let confirm_feeds = action == "adoptfeeds";
        let action = if confirm_feeds { "adopt" } else { action };
        if action == "shore" && point(cmd, "origin").is_some_and(|p| s.policy.blocks_shore(p)) {
            return Err("Shore overlaps a protected build");
        }
        if !s.policy.mode.physical() && !matches!(action, "status" | "apply" | "adopt") {
            return Err("This world preserves vanilla mechanics. Use /flow mode or /flow adopt");
        }
        if s.shore.is_some()
            && s.region.is_none()
            && !s.automatic
            && !s.paused
            && !matches!(
                action,
                "region" | "auto" | "adopt" | "apply" | "coast" | "wake"
            )
            || matches!(
                action,
                "shore"
                    | "unshore"
                    | "surf"
                    | "fall"
                    | "dryfall"
                    | "tide"
                    | "waves"
                    | "splash"
                    | "shoreeffect"
                    | "hull"
                    | "physics"
                    | "panel"
                    | "adjust"
                    | "tune"
                    | "event"
                    | "calm"
                    | "phases"
                    | "shelf"
            )
        {
            if (s.paused && !matches!(action, "surf" | "phases" | "hull" | "physics" | "shelf"))
                || (action == "shore" && s.region.as_ref().is_some_and(|r| r.enabled))
            {
                return Err("Disable the current water simulation first");
            }
            if action == "shore"
                && let Some(origin) = point(cmd, "origin")
                && !s.shore_free(origin)
            {
                return Err("An automatic pool, inlet or held water overlaps this shore");
            }
            if action == "shore"
                && let Some(r) = &s.region
                && let Some([x, y, z]) = point(cmd, "origin")
            {
                let end = [
                    x.saturating_add(surf::W as i32 - 1),
                    y.saturating_add(surf::MAX_BED),
                    z.saturating_add(surf::H as i32 - 1),
                ];
                let start = [x, y.saturating_add(surf::MIN_BED), z];
                if (0..3).all(|k| r.min[k] <= end[k] && start[k] <= r.max[k]) {
                    return Err("Choose a shore outside the existing region");
                }
            }
            return shore::Shore::command(&mut s.shore, host, cmd, action);
        }
        if action == "status" {
            return Ok(s.report());
        }
        if action == "weather" {
            let r = s.region.as_ref().ok_or("Select a region first")?;
            let rules = r.hydrology;
            let b = s.basin.balance;
            let exposed = s
                .basin
                .ground
                .iter()
                .filter(|x| x.soil != runoff::Ground::Covered)
                .count();
            return Ok(format!(
                "Flow weather flooding={} drought={} intensity={} melt={} absorption={} replenishment={} evaporation={} exposed={} samples={} precipitation={} curtailed={} infiltrated={} runoff={} discharged={} drought_out={} evaporated={}",
                rules.flooding,
                rules.drought,
                rules.intensity,
                rules.melt,
                rules.absorption,
                rules.replenishment,
                rules.evaporation,
                exposed,
                s.basin.ground.len(),
                b.precipitation,
                b.curtailed,
                b.infiltrated,
                b.runoff,
                b.discharged,
                b.drought_out,
                b.evaporated
            ));
        }
        if action == "coast" {
            let p = point(cmd, "pos").ok_or("Missing ocean location")?;
            let Some(CommandArgumentValue::Boolean(enabled)) = cmd.argument("enabled") else {
                return Err("Use true or false");
            };
            if *enabled && s.shore.as_ref().is_some_and(|a| a.local(p).is_some()) {
                return Err("A coast must be outside the detailed shore");
            }
            if s.policy.protected(p) && *enabled {
                return Err("This point has vanilla protection");
            }
            if s.region
                .as_ref()
                .is_some_and(|r| r.enabled && r.contains(p))
            {
                return Err("A coast must be outside the selected region");
            }
            coast::Coast::set(host, p, *enabled)?;
            if s.automatic {
                if *enabled {
                    s.reserve_dirty |= s.managed.release(p);
                    s.managed.inlets.insert(p);
                } else {
                    s.managed.inlets.remove(&p);
                }
                s.catchment.wake(p);
                s.catchment.prioritize(p);
            }
            return Ok(format!(
                "Flow coast at {p:?}: {enabled}. Automatic mode: {}",
                s.automatic
            ));
        }
        if action == "wake" {
            let p = point(cmd, "pos").ok_or("Missing position")?;
            if s.policy.protected(p) {
                return Err("This point has vanilla protection");
            }
            if !s.automatic {
                return Err("First use /flow auto true on a disposable world");
            }
            if !s.catchment.wake(p) {
                return Err("Queue full. Retry shortly");
            }
            s.catchment.prioritize(p);
            return Ok(s.report());
        }
        let mut automatic = s.automatic;
        let mut paused = s.paused;
        let mut policy = s.policy.clone();
        let next = match action {
            "apply" => {
                let (mode, next) = s.apply_mode(cmd)?;
                automatic = false;
                paused = false;
                policy.mode = mode;
                next
            }
            "adopt" => {
                let (mode, site) = s.adopt(host, cmd, confirm_feeds)?;
                automatic = false;
                paused = false;
                policy.mode = mode;
                Some(site)
            }
            "auto" => {
                let Some(CommandArgumentValue::Boolean(enabled)) = cmd.argument("enabled") else {
                    return Err("Use true or false");
                };
                if *enabled && s.other.is_some() {
                    return Err(
                        "Finish the showcase experiments before enabling automatic physics",
                    );
                }
                automatic = *enabled;
                paused = false;
                s.region.clone()
            }
            "disable" | "enable" => {
                if action == "disable" {
                    paused |= automatic;
                    automatic = false;
                } else {
                    automatic |= paused;
                    paused = false;
                }
                if s.region.is_none() && !automatic && !paused {
                    return Err("Select a region or enable automatic mode first");
                }
                s.region
                    .as_ref()
                    .map(|r| configure(cmd, action, Some(r.clone())))
                    .transpose()?
            }
            _ => Some(configure(cmd, action, s.region.clone())?),
        };
        if s.leaving_pending(next.as_ref()) {
            return Err(
                "Return to this region and release any sealed displacement before replacing it",
            );
        }
        if action == "apply" && !policy.mode.physical() && s.basin.pending() {
            return Err(
                "Return to the region and release stored displacement before changing physics",
            );
        }
        if next.as_ref().is_some_and(|r| policy.overlaps(r)) {
            return Err("This area includes a protected build. Choose a separate region");
        }
        if matches!(action, "region" | "adopt")
            && s.other
                .as_ref()
                .is_some_and(|v| v.basin.pending() || v.region.as_ref().is_some_and(|r| r.enabled))
        {
            return Err(
                "The showcase gates have active water. Settle both sites and disable before selecting another region",
            );
        }
        if matches!(action, "effect" | "climate") {
            policy.mode = policy::Mode::Custom;
        }
        let data = policy.encode(automatic, paused, next.as_ref());
        if let Some(a) = &s.shore {
            if next.as_ref().is_some_and(|r| a.overlaps(r)) {
                return Err(
                    "Choose a separate region or /flow unshore before changing simulations",
                );
            }
            if automatic && !s.automatic {
                if !a.active() && action != "enable" {
                    return Err("Resume the detailed shore first with /flow enable");
                }
                let coast =
                    coast::Coast::load(host).map_err(|_| "Cannot inspect existing ocean inlets")?;
                if !s.shore_free(a.origin) || coast.points.iter().any(|&p| a.local(p).is_some()) {
                    return Err(
                        "Release overlapping inlets and held water before enabling automatic flow",
                    );
                }
            }
        }
        let previous = if matches!(action, "disable" | "enable")
            && let Some(shore) = &mut s.shore
        {
            let old = shore.active();
            shore.pause(host, action == "disable")?;
            Some(old)
        } else {
            None
        };
        if host.world_data_files().write(&settings(), &data).is_err() {
            if let (Some(old), Some(shore)) = (previous, &mut s.shore)
                && shore.pause(host, !old).is_err()
            {
                s.fault = true;
            }
            return Err("Cannot save Flow settings. Check /flow status");
        }
        if action == "disable"
            && let Some(shore) = &s.shore
        {
            shore.relinquish(host);
        }
        s.review = None;
        s.pending_mode = None;
        s.policy = policy;
        if matches!(action, "region" | "adopt") {
            s.other = None;
        }
        if matches!(action, "enable" | "disable")
            && let Some(other) = s.other.as_mut()
            && let Some(mut r) = other.region.clone()
        {
            r.enabled = action == "enable";
            other.replace(host, r);
        }
        if let Some(next) = next {
            s.replace(host, next);
        }
        s.mode(host, automatic, paused);
        s.save_basin(host);
        if s.fault {
            return Err("Cannot update region storage");
        }
        Ok(s.report())
    }
}

#[mod_api::horizon_mod]
impl Hooks for FlowMod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        surface::register(r);
        terrain::register(r);
        shore::register(r, &self.underwater);
        integrations::register(r, self.simulation.clone());
    }
    fn register_runtime_sprites(
        &self,
        _: &RegistrationContext,
        e: &mut RegisterRuntimeSpritesEvent<'_>,
    ) {
        terrain::material::register(e);
    }
    fn texture_atlas_stitched(&self, h: &mut dyn ClientHost, e: &mut TextureAtlasStitchedEvent) {
        terrain::material::stitched(h, e);
    }
    fn add_section_geometry(&self, _: &RegistrationContext, e: &mut AddSectionGeometryEvent<'_>) {
        terrain::geometry(e);
    }
    fn register_render_pipelines(
        &self,
        _: &RegistrationContext,
        e: &mut RegisterRenderPipelinesEvent<'_>,
    ) {
        surface::pipelines(e);
        shore::view::pipelines(e);
    }
    fn client_chunk_load(&self, h: &mut dyn ClientHost, e: &mut ClientChunkLoadEvent<'_>) {
        terrain::column(h, e.dimension, e.chunk);
    }
    fn client_chunk_unload(&self, _: &mut dyn ClientHost, e: &mut ClientChunkUnloadEvent<'_>) {
        terrain::forget(e.chunk);
    }
    fn client_block_changed(&self, _: &dyn ClientHost, e: &mut ClientBlockChangedEvent<'_>) {
        terrain::changed(e.pos, e.new);
        surface::invalidate(e.pos.x, e.pos.z);
    }
    fn setting_changed(&self, h: &mut dyn ClientHost, e: &mut SettingChangedEvent<'_>) {
        surface::controls::changed(h, e);
    }
    fn client_setup(&self, h: &mut dyn ClientHost, _: &mut ClientSetupEvent) {
        terrain::ready();
        surface::resolve(h);
        shore::view::resolve(h);
    }
    fn client_level_unload(
        &self,
        _: &mut dyn ClientHost,
        _: &mut mod_api::ClientLevelUnloadEvent<'_>,
    ) {
        shore::view::clear();
        shore::route::clear();
        terrain::unload();
        soundscape::unload();
        menu::unload();
        profile::clear();
        surface::unload();
    }
    fn client_resources_reloaded(
        &self,
        h: &mut dyn ClientHost,
        _: &mut ClientResourcesReloadedEvent,
    ) {
        surface::resolve(h);
        shore::view::resolve(h);
    }
    fn client_tick_post(&self, h: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        surface::tick(h);
        shore::view::extend(h);
        surface::visibility(h);
        soundscape::tick(h);
        menu::tick(h);
    }
    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        e: &mut RegisterClientCommandsEvent<'_>,
    ) {
        surface::commands(e);
        menu::commands(e);
        shore::hulls::register(e);
        shore::route::register(e);
    }
    fn command(&self, h: &mut dyn ClientHost, e: &mut CommandEvent<'_>) -> Flow {
        if menu::open(h, e) || shore::hulls::inspect(h, e) || shore::route::inspect(h, e) {
            return Flow::Cancel;
        }
        surface::command(h, e)
    }
    fn screen_widgets(&self, h: &dyn ClientHost, e: &mut ScreenWidgetsEvent<'_>) {
        menu::widgets(h, e);
    }
    fn screen_widget_click(
        &self,
        h: &dyn ClientHost,
        e: &mut ScreenWidgetClickEvent<'_>,
    ) -> Option<bool> {
        menu::click(h, e)
    }
    fn screen_render_background(
        &self,
        h: &dyn ClientHost,
        e: &mut ScreenRenderBackgroundEvent<'_>,
    ) {
        menu::draw(h, e);
    }
    fn camera_submersion(&self, _: &dyn ClientHost, e: &mut CameraSubmersionEvent<'_>) {
        shore::view::submersion(e);
        surface::immersion(e);
    }
    fn render_fog(&self, _: &dyn ClientHost, e: &mut RenderFogEvent<'_>) {
        if !shore::view::fog(e) {
            surface::fog(e);
        }
    }
    fn render_level_stage(&self, h: &dyn ClientHost, e: &mut RenderLevelStageEvent<'_>) {
        menu::frame(h, e);
        if e.stage == RenderLevelStage::AfterOpaqueBlocks {
            profile::boundary(true);
        }
        shore::view::stage(h, e);
        surface::stage(h, e);
        shore::route::draw(e);
        if e.stage == RenderLevelStage::AfterLevel {
            profile::boundary(false);
        }
    }
    fn register_commands(&self, _: &mut dyn ServerHost, e: &mut RegisterCommandsEvent<'_>) {
        for usage in [
            "flow region <min:block_pos> <max:block_pos>",
            "flow preview <min:block_pos> <max:block_pos>",
            "flow inspect <index:integer>",
            "flow proposal <index:integer>",
            "flow route <index:integer>",
            "flow adopt <mode:word>",
            "flow adoptfeeds <mode:word>",
            "flow mode <mode:word>",
            "flow apply <mode:word>",
            "flow rules",
            "flow extensions <enabled:boolean>",
            "flow keep",
            "flow kept <index:integer>",
            "flow release <pos:block_pos>",
            "flow feed <index:integer>",
            "flow rate <pos:block_pos> <rate:integer>",
            "flow recharge <pos:block_pos> <rate:integer>",
            "flow weather",
            "flow climate <name:word> <value:integer>",
            "flow status",
            "flow graph <enabled:boolean>",
            "flow owner <pos:block_pos>",
            "flow sample <pos:block_pos>",
            "flow composition <pos:block_pos>",
            "flow mix <pos:block_pos> <name:word> <value:integer>",
            "flow brush <pos:block_pos> <radius:integer> <name:word> <value:integer>",
            "flow shore <origin:block_pos>",
            "flow show <action:word>",
            "flow surf",
            "flow phases",
            "flow shelf <min:block_pos> <max:block_pos>",
            "flow shoreeffect <name:word> <enabled:boolean>",
            "flow hull <pos:block_pos>",
            "flow physics",
            "flow panel <ticket:integer>",
            "flow adjust <ticket:integer> <origin:block_pos> <name:word> <before:integer> <value:integer>",
            "flow tune <name:word> <value:integer>",
            "flow event <type:word> <pos:block_pos> <radius:integer> <strength:integer> <duration:integer>",
            "flow calm",
            "flow unshore",
            "flow fall <pos:block_pos>",
            "flow dryfall",
            "flow tide <enabled:boolean>",
            "flow waves <percent:integer>",
            "flow splash <pos:block_pos>",
            "flow auto <enabled:boolean>",
            "flow coast <pos:block_pos> <enabled:boolean>",
            "flow wake <pos:block_pos>",
            "flow seep <pos:block_pos>",
            "flow effect <name:word> <enabled:boolean>",
            "flow enable",
            "flow disable",
            "flow spring <pos:block_pos>",
            "flow ocean <pos:block_pos>",
            "flow remove <pos:block_pos>",
        ] {
            e.commands.push(Command::op(usage, 2));
        }
    }
    fn client_particle_added(
        &self,
        _: &dyn LoopContext,
        event: &mut ClientParticleAddedEvent<'_>,
    ) -> Flow {
        if self.underwater.get() == Some(&event.options.ty)
            && event.velocity == [0.; 3]
            && shore::view::suspended_at(event.position)
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }
    fn run_mod_command(&self, h: &mut dyn ServerHost, e: &mut RunModCommandEvent<'_>) -> Flow {
        let [root, action] = e.command.literals.as_slice() else {
            return Flow::Continue;
        };
        if root != "flow" {
            return Flow::Continue;
        }
        let line = self
            .command(h, e.command, action)
            .unwrap_or_else(|s| format!("Flow: {s}"));
        let _ = h.commands().feedback(Text::literal(line));
        Flow::Cancel
    }
    // Integrated worlds use server chunk hooks. On a dedicated server
    // client setup never runs, so no terrain palette is requested.
    fn chunk_load(&self, h: &mut dyn ServerHost, e: &mut ChunkLoadEvent<'_>) {
        terrain::column(h, e.dimension, e.chunk);
    }
    fn chunk_unload(&self, _: &mut dyn ServerHost, e: &mut ChunkUnloadEvent<'_>) {
        terrain::forget(e.chunk);
    }
    fn server_started(&self, h: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        let mut sim = match h.world_data_files().read(&settings()) {
            Ok(data) => Simulation::decode(&data),
            Err(ConfigFileError::NotFound) => Some(Simulation::default()),
            Err(_) => None,
        }
        .unwrap_or_else(|| {
            let mut state = Simulation::default();
            state.fault = true;
            state
        });
        match h.world_data_files().read(&reserve_path()) {
            Ok(bytes) => match automatic::Managed::decode(&bytes) {
                Some((managed, reserve)) => {
                    sim.reserve = reserve;
                    if sim.automatic {
                        sim.managed = managed;
                    } else {
                        sim.reserve_dirty |= managed.len() != 0;
                    }
                }
                None => sim.fault = true,
            },
            Err(ConfigFileError::NotFound) => {}
            Err(_) => sim.fault = true,
        }
        if sim.automatic {
            sim.read_inlets(h);
        }
        match shore::Shore::load(h) {
            Ok(None) => {}
            Ok(Some(shore))
                if sim.policy.mode.physical()
                    && !sim.policy.blocks_shore(shore.origin)
                    && (!sim.automatic || (shore.active() && sim.shore_free(shore.origin)))
                    && (!sim.paused || !shore.active())
                    && !sim.region.as_ref().is_some_and(|r| shore.overlaps(r)) =>
            {
                sim.shore = Some(shore)
            }
            _ => sim.fault = true,
        }
        let show = showcase::Showcase::new(h);
        sim.load_basin(h, show.present);
        *self.simulation.lock().unwrap() = sim;
        *self.showcase.lock().unwrap() = show;
    }
    fn level_save(&self, h: &mut dyn ServerHost, e: &mut LevelSaveEvent<'_>) {
        if e.dimension == "minecraft:overworld" {
            self.save_reserve(h);
        }
    }
    fn server_stopping(&self, h: &mut dyn ServerHost, _: &mut ServerStoppingEvent) {
        self.save_reserve(h);
    }
    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        *self.meter.lock().unwrap() = meter::Meter::default();
        *self.simulation.lock().unwrap() = Simulation::default();
        *self.showcase.lock().unwrap() = showcase::Showcase::default();
    }
    fn explosion_prime(&self, h: &mut dyn ServerHost, e: &mut ExplosionPrimeEvent) {
        if let Ok(mut s) = self.simulation.try_lock() {
            surge::prime(&mut s, h.dimension(), e);
        }
    }
    fn explosion_knockback(&self, h: &mut dyn ServerHost, e: &mut ExplosionKnockbackEvent<'_>) {
        if let Ok(s) = self.simulation.try_lock() {
            forces::pressure(h, e, &s);
        }
    }
    fn living_fluid_travel(&self, context: &dyn LoopContext, e: &mut LivingFluidTravelEvent<'_>) {
        shore::travel::travel(&self.simulation, context.side(), e);
    }
    fn living_breathe(&self, h: &mut dyn ServerHost, e: &mut LivingBreatheEvent) {
        if !e.can_breathe
            && e.consume == 1
            && let Ok(s) = self.simulation.try_lock()
        {
            forces::breathe(h, e, &s);
        }
    }
    // The server hook observes bucket, gate and command edits. Writes made
    // during our own commit already have follow-ups and hold the mutex.
    fn block_changed_by(&self, h: &dyn LevelHost, e: &mut BlockChangedByEvent<'_>) {
        terrain::changed(e.pos, e.new);
        if e.dimension == LevelDimension::Overworld
            && let Ok(mut s) = self.simulation.try_lock()
        {
            let p = [e.pos.x, e.pos.y, e.pos.z];
            if !s.fault && s.policy.note_change(h, p, e) {
                s.meter_dirty = true;
            }
            // Our phase writes already hold the simulation lock. Any other
            // edit ends ownership, including replacing ice with decorative ice.
            s.basin.ice.remove(&p);
            if let Some(other) = &mut s.other {
                other.basin.ice.remove(&p);
            }
            if let Some(shore) = &mut s.shore {
                shore.overhead(p, || h.state_block(e.new));
                if shore.contains(p) {
                    shore.touch(p);
                    return;
                }
            }
            // A natural water update on an old save is not a request to
            // convert that river. New buckets and explicit water placement
            // outside reviewed sites become finite. A replacement retires
            // the old witness, including when a player empties a bucket.
            let mut displaced = false;
            if s.automatic
                && !s.policy.protected(p)
                && !s
                    .region
                    .as_ref()
                    .is_some_and(|r| r.enabled && r.contains(p))
            {
                if s.managed.release(p) {
                    s.reserve_dirty = true;
                    displaced = true;
                }
                if matches!(
                    e.cause,
                    BlockChangeCause::Player { .. } | BlockChangeCause::Command
                ) && h.state_block(e.new) == Some("minecraft:water")
                    && let Some(f) = h.state_fluid_state(e.new)
                    && !f.falling
                    && f.amount > 0
                    && !s.managed.inlets.contains(&p)
                {
                    if s.managed.mark(p, f.amount) {
                        s.reserve_dirty = true;
                    } else {
                        s.skipped += 1;
                    }
                }
            }
            if s.touch(p)
                && matches!(
                    e.cause,
                    BlockChangeCause::Player { .. }
                        | BlockChangeCause::Command
                        | BlockChangeCause::Piston
                        | BlockChangeCause::Explosion { .. }
                )
            {
                s.catchment.prioritize(p);
            }
            // Do not re-create bucket pickups, falling columns, frozen
            // water, waterlogged placements or replacement fluids.
            if displaced
                && !matches!(
                    e.cause,
                    BlockChangeCause::Fluid
                        | BlockChangeCause::Natural
                        | BlockChangeCause::Explosion { .. }
                        | BlockChangeCause::Fire
                )
                && h.state_block(e.old) == Some("minecraft:water")
                && let Some(old) = h.state_fluid_state(e.old)
                && !old.falling
                && old.amount > 0
                && let Some(name) = h.state_block(e.new)
                && !matches!(
                    name,
                    "minecraft:air"
                        | "minecraft:cave_air"
                        | "minecraft:void_air"
                        | "minecraft:ice"
                        | "minecraft:frosted_ice"
                )
                && h.state_fluid_state(e.new).is_some_and(|f| f.is_empty())
            {
                if s.reserve.credit(p, old.amount) {
                    s.reserve_dirty = true;
                } else {
                    s.fault = true;
                }
            }
        }
    }
    fn render_non_living_pre(
        &self,
        _: &dyn ClientHost,
        e: &mut RenderNonLivingPreEvent<'_>,
    ) -> Flow {
        shore::hulls::draw(e)
    }
    fn player_input(&self, _: &mut dyn ServerHost, e: &mut PlayerInputEvent<'_>) {
        if let Some(shore) = self.simulation.lock().unwrap().shore.as_mut() {
            shore.paddlers.input(e.player, e.flags);
        }
    }
    fn player_logged_out(&self, _: &mut dyn ServerHost, e: &mut PlayerLoggedOutEvent<'_>) {
        if let Some(shore) = self.simulation.lock().unwrap().shore.as_mut() {
            shore.paddlers.input(e.player, 0);
        }
    }
    fn entity_mount(&self, h: &mut dyn ServerHost, e: &mut EntityMountEvent<'_>) -> Flow {
        if e.mounting
            && (e.vehicle_kind.ends_with("_boat") || e.vehicle_kind.ends_with("_raft"))
            && let Some(id) = h.entity(e.vehicle).and_then(|v| v.known_uuid(h))
            && self.simulation.try_lock().is_ok_and(|s| {
                !s.paused
                    && !s.fault
                    && s.shore.as_ref().is_some_and(|a| {
                        a.active() && a.effects & forces::BOATS != 0 && a.pool.fleet.inverted(id)
                    })
            })
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }
    fn entity_interact(
        &self,
        host: HostSide<'_>,
        e: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        if e.hand != Hand::Main
            || e.stack.is_some()
            || !(e.kind.ends_with("_boat") || e.kind.ends_with("_raft"))
        {
            return None;
        }
        let net = u32::try_from(e.entity).ok()?;
        let HostSide::Server(h) = host else {
            return shore::hulls::recovering(net).then_some(InteractionResult::Success);
        };
        let key = h.entity(net)?.known_uuid(h)?;
        let mut sim = self.simulation.try_lock().ok()?;
        if sim.fault || sim.paused {
            return None;
        }
        let a = sim.shore.as_mut()?;
        if !a.active() || a.effects & forces::BOATS == 0 {
            return None;
        }
        let t = &mut a.pool.fleet.boats.get_mut(&key)?.trim;
        if !t.inverted {
            return None;
        }
        t.right();
        Some(InteractionResult::Success)
    }
    fn fill_bucket(&self, h: &mut dyn ServerHost, e: &mut FillBucketEvent<'_>) -> Flow {
        if e.cancelled {
            return Flow::Cancel;
        }
        match self.simulation.try_lock() {
            Ok(mut s) => bucket::handle(h, e, &mut s),
            Err(_) => Flow::Cancel,
        }
    }
    fn fluid_tick(&self, _: &dyn LevelHost, e: &mut FluidTickEvent<'_>) -> Flow {
        if e.fluid == "water" && e.dimension == LevelDimension::Overworld {
            let pos = [e.pos.x, e.pos.y, e.pos.z];
            if self.simulation.try_lock().is_ok_and(|mut s| {
                !s.fault && (s.shore.as_ref().is_some_and(|v| v.contains(pos)) || s.water_tick(pos))
            }) {
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }
    fn level_tick_post(&self, host: HostSide, e: &mut LevelTickPostEvent) {
        if let HostSide::Server(h) = host
            && e.level.dimension() == DimensionKey::OVERWORLD
        {
            let mut s = self.simulation.lock().unwrap();
            let time = e.level.game_time(h);
            if !s.begin_tick(time) {
                return;
            }
            let mut meter = self.meter.try_lock().ok();
            let start = meter.as_deref().and_then(meter::Meter::begin);
            self.showcase.lock().unwrap().tick(&mut s, h, e.level);
            s.update(h, e.level);
            if !s.fault
                && (s.policy.mode == policy::Mode::Enhanced
                    || s.automatic
                    || s.region.as_ref().is_some_and(|r| r.enabled)
                    || s.shore.as_ref().is_some_and(|r| r.active()))
                && let Some(tick) = time
                && tick.rem_euclid(4) == 0
            {
                wakes::share(h, e.level, tick as u64);
            }
            if let (Some(m), Some(start)) = (meter.as_deref_mut(), start) {
                m.finish(h, e.level, start);
            }
        }
    }
}
