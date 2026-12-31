//! Flow owns only explicitly selected Overworld water. The server's normal
//! block updates replicate the finite levels to players and store them in saves.
mod forces;
mod hydraulics;
mod region;
mod surface;
mod world;
use hydraulics::Pos;
use mod_api::*;
use region::Region;
use std::sync::{
    Mutex,
    atomic::{AtomicU8, Ordering},
};
use world::Simulation;

#[derive(Default)]
struct FlowMod {
    simulation: Mutex<Simulation>,
    style: AtomicU8,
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
        "effect" => {
            let Some(CommandArgumentValue::String(name)) = cmd.argument("name") else {
                return Err("Missing effect name");
            };
            let bit = match name.as_str() {
                "currents" => forces::CURRENTS,
                "boats" => forces::BOATS,
                "float" => forces::FLOAT,
                "sink" => forces::SINK,
                "undertow" => forces::UNDERTOW,
                "rain" => world::RAIN,
                _ => return Err("Choose currents, boats, float, sink, undertow or rain"),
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
        "spring" | "ocean" | "remove" => {
            let p = point(cmd, "pos")
                .filter(|&p| r.contains(p))
                .ok_or("Position outside region")?;
            if action == "remove" {
                r.sources.remove(&p);
            } else {
                if r.sources.len() >= 128 && !r.sources.contains_key(&p) {
                    return Err("Source limit reached");
                }
                r.sources.insert(p, if action == "spring" { 4 } else { 0 });
            }
        }
        _ => return Err("Unknown Flow command"),
    }
    Ok(region.unwrap())
}

impl FlowMod {
    fn command(
        &self,
        host: &mut dyn ServerHost,
        cmd: &CommandInvocation,
        action: &str,
    ) -> Result<String, &'static str> {
        if cmd.dimension != DimensionKey::OVERWORLD {
            return Err("Flow simulation currently supports the Overworld");
        }
        let mut s = self.simulation.lock().unwrap();
        if action == "status" {
            return Ok(s.report());
        }
        let next = configure(cmd, action, s.region.clone())?;
        host.world_data_files()
            .write(&settings(), &next.encode())
            .map_err(|_| "Cannot save Flow settings. No changes applied")?;
        s.replace(host, next);
        Ok(s.report())
    }
}

#[mod_api::horizon_mod]
impl Hooks for FlowMod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        surface::register(r);
    }
    fn register_render_pipelines(
        &self,
        _: &RegistrationContext,
        e: &mut RegisterRenderPipelinesEvent<'_>,
    ) {
        surface::pipelines(e);
    }
    fn client_setup(&self, h: &mut dyn ClientHost, _: &mut ClientSetupEvent) {
        surface::resolve(h);
    }
    fn client_resources_reloaded(
        &self,
        h: &mut dyn ClientHost,
        _: &mut ClientResourcesReloadedEvent,
    ) {
        surface::resolve(h);
    }
    fn client_tick_post(&self, h: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        surface::tick(h, self.style.load(Ordering::Relaxed).saturating_add(1) % 4);
    }
    fn submit_custom_geometry(&self, _: &dyn ClientHost, e: &mut SubmitCustomGeometryEvent<'_>) {
        surface::draw(e);
    }
    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        e: &mut RegisterClientCommandsEvent<'_>,
    ) {
        for usage in [
            "flowstyle smooth",
            "flowstyle realistic",
            "flowstyle voxel",
            "flowstyle off",
        ] {
            e.commands.push(Command::new(usage));
        }
    }
    fn command(&self, h: &mut dyn ClientHost, e: &mut CommandEvent<'_>) -> Flow {
        let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
            return Flow::Continue;
        };
        let [root, style] = cmd.literals.as_slice() else {
            return Flow::Continue;
        };
        if root != "flowstyle" {
            return Flow::Continue;
        }
        self.style.store(
            match style.as_str() {
                "smooth" => 0,
                "realistic" => 1,
                "voxel" => 2,
                _ => 3,
            },
            Ordering::Relaxed,
        );
        Flow::Cancel
    }
    fn register_commands(&self, _: &mut dyn ServerHost, e: &mut RegisterCommandsEvent<'_>) {
        for usage in [
            "flow region <min:block_pos> <max:block_pos>",
            "flow status",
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
    fn server_started(&self, h: &mut dyn ServerHost, _: &mut ServerStartedEvent) {
        let region = h
            .world_data_files()
            .read(&settings())
            .ok()
            .and_then(|b| Region::decode(&b));
        *self.simulation.lock().unwrap() = Simulation {
            region,
            ..Default::default()
        };
    }
    fn server_stopped(&self, _: &mut dyn ServerHost, _: &mut ServerStoppedEvent) {
        *self.simulation.lock().unwrap() = Simulation::default();
    }
    fn fluid_tick(&self, _: &dyn LevelHost, e: &mut FluidTickEvent<'_>) -> Flow {
        if e.fluid == "water" && e.dimension == LevelDimension::Overworld {
            let pos = [e.pos.x, e.pos.y, e.pos.z];
            if self.simulation.try_lock().is_ok_and(|s| {
                s.region
                    .as_ref()
                    .is_some_and(|r| r.enabled && r.contains(pos))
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
            self.simulation.lock().unwrap().update(h, e.level);
        }
    }
}
