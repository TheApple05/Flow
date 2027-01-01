//! A read-only gauge plus an explicit one-shot metered pump. No player
//! packet handler, no block edits and no direct access to Flow's state.
use mod_api::*;
pub mod api;

#[derive(Default)]
struct Lockkeeper;

fn position(cmd: &CommandInvocation, key: &str) -> Option<[i32; 3]> {
    if let Some(CommandArgumentValue::BlockPos(p)) = cmd.argument(key) {
        Some(*p)
    } else {
        None
    }
}

fn execute(h: &mut dyn ServerHost, cmd: &CommandInvocation, action: &str) -> Option<String> {
    let water = api::WATER.get(h)?;
    let source = position(cmd, "source")?;
    if action == "chemistry" {
        let w = api::CHEMISTRY.get(h)?.composition(h, source)?;
        return Some(format!(
            "Lockkeeper celsius={:.2} fresh={:.3} minerals={:.3} silt={:.3} algae={:.3} pollution={:.3}",
            w.celsius, w.fresh, w.minerals, w.silt, w.algae, w.pollution
        ));
    }
    let s = water.sample(h, source)?;
    if action == "gauge" {
        return Some(format!(
            "Lockkeeper head={:.4} depth={:.4} fresh={:.3} loaded={}",
            s.head, s.depth, s.fresh, s.loaded
        ));
    }
    if !s.loaded || !water.permits_changes(h) {
        return Some("Lockkeeper read-only".into());
    }
    let target = position(cmd, "target")?;
    let Some(CommandArgumentValue::Integer(amount)) = cmd.argument("amount") else {
        return None;
    };
    if !(1..=4096).contains(amount) {
        return Some("Pump 1 to 4096 units".into());
    }
    let sent = water.transfer(h, Some(source), Some(target), *amount as u32);
    if sent > 0 {
        let _ = water.stir(h, target, [0.24, 0.04]);
    }
    Some(format!("Lockkeeper moved={sent} units"))
}

#[mod_api::horizon_mod]
impl Hooks for Lockkeeper {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        api::WATER.required(r);
        api::CHEMISTRY.required(r);
    }
    fn register_commands(&self, _: &mut dyn ServerHost, e: &mut RegisterCommandsEvent<'_>) {
        e.commands
            .push(Command::op("lockkeeper gauge <source:block_pos>", 2));
        e.commands
            .push(Command::op("lockkeeper chemistry <source:block_pos>", 2));
        e.commands.push(Command::op(
            "lockkeeper pump <source:block_pos> <target:block_pos> <amount:integer>",
            2,
        ));
    }
    fn run_mod_command(&self, h: &mut dyn ServerHost, e: &mut RunModCommandEvent<'_>) -> Flow {
        let [root, action] = e.command.literals.as_slice() else {
            return Flow::Continue;
        };
        if root != "lockkeeper" {
            return Flow::Continue;
        }
        let text = if e.command.dimension == DimensionKey::OVERWORLD {
            execute(h, e.command, action).unwrap_or_else(|| "No managed water at the gauge".into())
        } else {
            "Visit the Overworld".into()
        };
        let _ = h.commands().feedback(Text::literal(text));
        Flow::Cancel
    }
}
