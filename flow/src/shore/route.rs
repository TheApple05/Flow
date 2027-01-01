//! Temporary, operator-requested directions through an existing stream.
//! No solver calls, block writes, save entries or automatic subscriptions.
use crate::{
    menu::Moment,
    region::Region,
    survey::{Node, around},
};
use mod_api::*;
use std::sync::Mutex;

const TAG: &[u8; 4] = b"FTR1";
const LIMIT: usize = 4096;
const LIFE: f32 = 20.;
const SOURCE: u32 = 0xffffdf72;
const BRANCH: u32 = 0xff46eed2;
const JOIN: u32 = 0xffff9854;

// Origin and one triple per successive cell. Each parent precedes the child.
// The first 12 bits hold its index, the next 3 its direction, and the top
// bit marks terrain also reachable downstream from a second spring.
fn encode(nodes: &[Node]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + 3 * nodes.len());
    out.extend(TAG);
    let Some(root) = nodes.first() else {
        return out;
    };
    out.extend((nodes.len() as u16).to_le_bytes());
    for v in root.at {
        out.extend(v.to_le_bytes());
    }
    for node in &nodes[1..] {
        let dir = around(nodes[node.parent].at)
            .iter()
            .position(|&v| v == node.at)
            .expect("adjacent survey cells");
        let code = node.parent as u16 | (dir as u16) << 12 | u16::from(node.shared) << 15;
        out.extend(code.to_le_bytes());
        out.push(node.units);
    }
    out
}

fn decode(packet: &[u8]) -> Option<Vec<Node>> {
    let body = packet.strip_prefix(TAG)?;
    if body.is_empty() {
        return Some(Vec::new());
    }
    let (count, stream) = body.split_at_checked(2)?;
    let len = usize::from(u16::from_le_bytes(count.try_into().ok()?));
    let (source, links) = stream.split_at_checked(12)?;
    if !(1..=LIMIT).contains(&len) || links.len() != (len - 1) * 3 {
        return None;
    }
    let root =
        std::array::from_fn(|k| i32::from_le_bytes(source[k * 4..k * 4 + 4].try_into().unwrap()));
    let mut range = Region::new(root, root)?;
    let mut cells = std::collections::BTreeSet::from([root]);
    let mut nodes = Vec::with_capacity(1 + links.len() / 3);
    nodes.push(Node {
        at: root,
        parent: 0,
        units: 8,
        shared: false,
    });
    for link in links.chunks_exact(3) {
        let code = u16::from_le_bytes([link[0], link[1]]);
        let parent = usize::from(code & 4095);
        let direction = usize::from((code >> 12) & 7);
        let units = link[2];
        if !(1..=8).contains(&units) || direction >= 5 {
            return None;
        }
        let at = around(nodes.get(parent)?.at)[direction];
        if !cells.insert(at) {
            return None;
        }
        if !range.contains(at) {
            range = Region::new(
                std::array::from_fn(|i| range.min[i].min(at[i])),
                std::array::from_fn(|i| range.max[i].max(at[i])),
            )?;
        }
        nodes.push(Node {
            at,
            parent,
            units,
            shared: code & 0x8000 != 0,
        });
    }
    Some(nodes)
}

pub fn send(
    h: &mut dyn ServerHost,
    cmd: &CommandInvocation,
    nodes: &[Node],
) -> Result<String, &'static str> {
    let p = h
        .players()
        .acting_player()
        .ok_or("Trace a preview as a player")?;
    if cmd.entity != Some(p.entity())
        || p.permission_level(h).unwrap_or_default() < 2
        || p.entity().level(h) != h.level("minecraft:overworld")
    {
        return Err("Trace your own preview as an operator in the Overworld");
    }
    let sent = h.send_payload_to_players(&[p], &super::channel(), PayloadBytes(encode(nodes)));
    if !sent.first().is_some_and(Result::is_ok) {
        return Err("Could not deliver this route");
    }
    let Some(start) = nodes.first() else {
        return Ok("Flow route hidden".into());
    };
    let shared = nodes.iter().filter(|n| n.shared).count();
    let low = nodes.iter().map(|n| n.at[1]).min().unwrap_or(start.at[1]);
    Ok(format!(
        "Flow route {:?} • {} cells, {} shared, {} blocks down. Preview for 20s. Gold source, teal branch, orange shared. /flowpath hide",
        start.at,
        nodes.len(),
        shared,
        start.at[1] - low
    ))
}

struct Trace {
    since: Moment,
    lines: Vec<WorldLine>,
    wave: Vec<(u8, u32)>,
    shown: usize,
}
fn point(node: Node) -> [f64; 3] {
    let [x, y, z] = node.at.map(f64::from);
    [x + 0.5, y + f64::from(node.units) / 8. + 0.065, z + 0.5]
}
impl Trace {
    fn new(nodes: &[Node]) -> Option<Self> {
        let [x, y, z] = point(*nodes.first()?);
        let mut lines = Vec::with_capacity(nodes.len() + 3);
        let mut wave = Vec::with_capacity(nodes.len());
        let line = |a, b, c, w| WorldLine::new(a, b, c, w, WorldDepth::ThroughWalls);
        // A raised diamond remains recognizable when looking straight down.
        let ring = [
            [x - 0.47, y, z],
            [x, y + 0.42, z - 0.47],
            [x + 0.47, y, z],
            [x, y + 0.42, z + 0.47],
        ];
        for i in 0..4 {
            lines.push(line(ring[i], ring[(i + 1) % 4], SOURCE, 3.));
        }
        wave.push((0, SOURCE));
        for &node in &nodes[1..] {
            let color = if node.shared { JOIN } else { BRANCH };
            wave.push(((wave[node.parent].0 + 1) % 7, color));
            let a = point(nodes[node.parent]);
            lines.push(line(
                a,
                point(node),
                color,
                if node.shared { 3. } else { 2. },
            ));
        }
        Some(Self {
            since: Moment::now(),
            lines,
            wave,
            shown: 0,
        })
    }
    fn pulse(&mut self, phase: u8) {
        for (line, &(offset, color)) in self.lines[4..].iter_mut().zip(&self.wave[1..]) {
            line.color = if phase == offset { 0xffffffff } else { color };
        }
    }
}
static ACTIVE: Mutex<Option<Trace>> = Mutex::new(None);
pub fn clear() {
    if let Ok(mut trace) = ACTIVE.lock() {
        *trace = None;
    }
}
pub fn accept(packet: &[u8]) -> Option<bool> {
    if !packet.starts_with(TAG) {
        return None;
    }
    let Some(nodes) = decode(packet) else {
        return Some(false);
    };
    let Ok(mut trace) = ACTIVE.lock() else {
        return Some(false);
    };
    *trace = Trace::new(&nodes);
    Some(true)
}
pub fn register(e: &mut RegisterClientCommandsEvent<'_>) {
    e.commands.push(Command::new("flowpath"));
    e.commands.push(Command::new("flowpath hide"));
}
pub fn inspect(h: &mut dyn ClientHost, e: &CommandEvent<'_>) -> bool {
    let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
        return false;
    };
    match cmd.literals.as_slice() {
        [key, hide] if key == "flowpath" && hide == "hide" => clear(),
        [key] if key == "flowpath" => {}
        _ => return false,
    }
    let detail = ACTIVE
        .lock()
        .ok()
        .and_then(|g| {
            g.as_ref().map(|t| {
                format!(
                    "Flow path cells={} lines={}/{} • inferred from preview",
                    t.wave.len(),
                    t.shown,
                    t.lines.len()
                )
            })
        })
        .unwrap_or_else(|| "Flow path hidden".into());
    let _ = h.chat_line_tagged("route", Text::literal(detail));
    true
}
pub fn draw(e: &mut RenderLevelStageEvent<'_>) {
    if e.stage != RenderLevelStage::AfterLevel {
        return;
    }
    let Ok(mut guard) = ACTIVE.try_lock() else {
        return;
    };
    let Some(t) = guard.as_mut() else { return };
    let age = t.since.elapsed().as_secs_f32();
    if age >= LIFE {
        *guard = None;
        return;
    }
    let budget = e.draw.usage();
    let count = (budget.line_capacity.saturating_sub(budget.lines) as usize).min(t.lines.len());
    t.pulse((age * 5.) as u8 % 7);
    t.shown = if count > 0 && e.draw.lines(&t.lines[..count]).is_ok() {
        count
    } else {
        0
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Node> {
        vec![
            Node {
                at: [-4, 10, -90],
                parent: 0,
                units: 8,
                shared: false,
            },
            Node {
                at: [-3, 10, -90],
                parent: 0,
                units: 7,
                shared: false,
            },
            Node {
                at: [-3, 9, -90],
                parent: 1,
                units: 8,
                shared: true,
            },
            Node {
                at: [-5, 10, -90],
                parent: 0,
                units: 6,
                shared: false,
            },
        ]
    }
    #[test]
    fn paths_are_bounded_adjacent_and_acyclic() {
        let nodes = sample();
        let bytes = encode(&nodes);
        assert_eq!(decode(&bytes).unwrap(), nodes);
        assert_eq!(decode(TAG).unwrap().len(), 0);
        for i in 5..bytes.len() {
            assert!(decode(&bytes[..i]).is_none());
        }
        for (i, b) in [
            (18, 1),
            (19, 0x50),
            (20, 9),
            (20, 0),
            (21, 4),
            (22, 0),
            (25, 0x10),
        ] {
            let mut bad = bytes.clone();
            bad[i] = b;
            assert!(decode(&bad).is_none(), "{i} {b}");
        }
        let mut out = bytes.clone();
        out[6..10].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(decode(&out).is_none());
        let mut packet = encode(&[nodes[0]]);
        packet.resize(18 + LIMIT * 3, 0);
        assert!(decode(&packet).is_none());
    }
    #[test]
    fn pulse_follows_both_split_arms_before_the_shared_drop() {
        let mut trace = Trace::new(&sample()).unwrap();
        assert_eq!(trace.lines.len(), 7);
        trace.pulse(1);
        assert_eq!(trace.lines[4].color, 0xffffffff);
        assert_eq!(trace.lines[5].color, JOIN);
        assert_eq!(trace.lines[6].color, 0xffffffff);
        trace.pulse(2);
        assert_eq!(trace.lines[4].color, BRANCH);
        assert_eq!(trace.lines[5].color, 0xffffffff);
        assert_eq!(trace.lines[5].from, trace.lines[4].to);
        assert!(trace.lines[5].to[1] < trace.lines[5].from[1]);
    }
}
