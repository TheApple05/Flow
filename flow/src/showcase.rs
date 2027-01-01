//! Optional field site. Only the separate, newly generated showcase carries
//! this marker. Every visitor action goes through the operator command parser.
use crate::{
    region::Region,
    shore::Shore,
    world::{Palette, Simulation},
};
use mod_api::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Showcase {
    pub(crate) present: bool,
    initial: bool,
    tours: BTreeMap<u128, Tour>,
}
type Place = [f64; 3];
struct Tour {
    start: Place,
    facing: Option<[f32; 2]>,
    mode: GameMode,
    tick: usize,
    benchmark: bool,
}
const LANDING: Place = [-8.5, 69., 8.5];
const VIEWS: [(&str, Place, Place); 9] = [
    ("cove", [0., 68., 14.], [0., 69., -7.]),
    ("creek", [-84., 204., -151.], [-72., 199., -147.]),
    ("lake", [17., 201., -165.], [1., 196., -138.]),
    ("abyss", [0., 56., 88.], [0., -29., 94.]),
    ("storm", [54., 82., 79.], [50., 61., 90.]),
    ("caverns", [4., 67., -24.], [1., 66., -34.]),
    ("dam", [-91., 81., 33.], [-98., 68., 18.]),
    ("lab", [104., 84., 29.], [104., 72., 18.]),
    ("lagoon", [-85., 67., 83.], [-76., 62., 71.]),
];
// Eye motion visits the river and descends beside the fall before entering
// the water. All points are world positions, with no prerecorded video.
const COURSE: [(Place, Place); 14] = [
    ([12., 215., -168.], [0., 196., -131.]),
    ([3., 201., -143.], [0., 193., -109.]),
    ([-5., 216., -103.], [4., 185., -76.]),
    ([11., 204., -67.], [5., 184., -46.]),
    ([8., 196., -33.], [0., 172., -11.]),
    ([1., 181., -10.], [0., 129., -5.]),
    ([1., 148., 14.], [0., 112., -9.]),
    ([7., 110., 29.], [0., 98., -8.]),
    ([2., 80., 22.], [0., 77., -7.]),
    ([-1., 66., 6.], [0., 64., -5.]),
    ([-0.8, 63.6, -2.], [2., 62., -7.]),
    ([1., 59., -4.], [0., 63., 1.]),
    ([0., 65., 8.], [3., 62., 30.]),
    ([8., 74., 37.], [4., 62., 81.]),
];
const TICKS: usize = 64;
fn rotation(a: Place, b: Place) -> [f32; 2] {
    let [x, y, z] = std::array::from_fn(|i| b[i] - a[i]);
    let y = y - 1.62;
    [
        (-x).atan2(z).to_degrees() as f32,
        (-y).atan2(x.hypot(z)).to_degrees() as f32,
    ]
}
fn camera(tick: usize, benchmark: bool) -> Option<(Place, [f32; 2])> {
    let i = if benchmark {
        tick / TICKS + 7
    } else {
        tick / TICKS
    };
    if i >= COURSE.len() - 1 {
        return None;
    }
    let t = (tick % TICKS) as f64 / TICKS as f64;
    let path = [
        COURSE[i.saturating_sub(1)],
        COURSE[i],
        COURSE[i + 1],
        COURSE[(i + 2).min(COURSE.len() - 1)],
    ];
    let curve = |points: [Place; 4]| {
        std::array::from_fn(|k| {
            let [a, b, c, d] = points.map(|p| p[k]);
            b + 0.5
                * t
                * ((c - a) + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
        })
    };
    let p = curve(path.map(|a| a.0));
    let target = curve(path.map(|a| a.1));
    Some((p, rotation(p, target)))
}

impl Showcase {
    pub fn new(h: &dyn ServerHost) -> Self {
        let marker = ConfigPath::new("showcase.bin").expect("fixed marker");
        let present = h
            .world_data_files()
            .read(&marker)
            .is_ok_and(|b| b == b"FCOVE\x01");
        let initial = present
            && matches!(
                h.world_data_files().read(&crate::shore::path()),
                Err(ConfigFileError::NotFound)
            );
        Self {
            present,
            initial,
            ..Default::default()
        }
    }
    fn end(h: &mut dyn ServerHost, p: PlayerRef, t: &Tour) {
        if t.benchmark {
            let _ = h.send_payload_to_players(
                &[p],
                &crate::shore::channel(),
                PayloadBytes(b"FCSTOP".to_vec()),
            );
        }
        if p.entity().teleport_to(h, t.start, t.facing) {
            let _ = p.set_game_mode(h, t.mode);
        }
    }
    pub fn tick(&mut self, s: &mut Simulation, h: &mut dyn ServerHost, level: LevelRef) {
        if !self.present {
            return;
        }
        if level.game_time(h).unwrap_or_default().rem_euclid(40) == 0 {
            let players = h.players().server_players();
            if !players.is_empty() {
                let _ = h.send_payload_to_players(
                    &players,
                    &crate::shore::channel(),
                    PayloadBytes(b"FCOVE\x01".to_vec()),
                );
            }
        }
        if self.initial
            && !s.fault
            && s.policy.mode.physical()
            && !s.policy.blocks_shore([-16, 63, -12])
            && s.shore.is_none()
            && s.region.is_none()
            && !s.automatic
            && level.game_time(h).unwrap_or_default().rem_euclid(20) == 0
            && level
                .block_state(h, [-9, 68, 8])
                .is_some_and(|b| Some(b) == h.block_state_id("minecraft:spruce_planks"))
            && let Ok(shore) = Shore::showcase(h)
        {
            s.shore = Some(shore);
            self.initial = false;
        }
        self.tours.retain(|uuid, t| {
            let Some(p) = h.player(*uuid) else {
                return false;
            };
            if p.entity().level(h) != Some(level) || p.game_mode(h) != Some(GameMode::Spectator) {
                return false;
            }
            if let Some((pos, rot)) = camera(t.tick, t.benchmark)
                && p.entity().teleport_to(h, pos, Some(rot))
            {
                t.tick += 1;
                true
            } else {
                Self::end(h, p, t);
                false
            }
        });
    }
    pub fn run(
        &mut self,
        s: &mut Simulation,
        h: &mut dyn ServerHost,
        cmd: &CommandInvocation,
    ) -> Result<String, &'static str> {
        if !self.present {
            return Err("This command needs the separate Cascade Cove world");
        }
        let Some(CommandArgumentValue::String(name)) = cmd.argument("action") else {
            return Err("Choose a showcase action");
        };
        let action = name.as_str();
        let p = h
            .players()
            .acting_player()
            .ok_or("Enter the showcase as a player")?;
        let e = p.entity();
        if cmd.entity != Some(e) || e.level(h) != h.level("minecraft:overworld") {
            return Err("Use the showcase controls in person in the Overworld");
        }
        let id = p.uuid();
        if let Some(t) = self.tours.remove(&id) {
            Self::end(h, p, &t);
        }
        if action == "stop" {
            return Ok("Camera released".into());
        }
        if matches!(action, "cinematic" | "benchmark") {
            let start = e.position(h).ok_or("Player unavailable")?;
            let facing = e.rotation(h);
            let mode = p.game_mode(h).ok_or("Unknown game mode")?;
            if mode != GameMode::Spectator && !p.set_game_mode(h, GameMode::Spectator) {
                return Err("Cannot enter camera mode");
            }
            if action == "benchmark" {
                let _ = h.send_payload_to_players(
                    &[p],
                    &crate::shore::channel(),
                    PayloadBytes(b"FCSTART".to_vec()),
                );
            }
            self.tours.insert(
                id,
                Tour {
                    start,
                    facing,
                    mode,
                    tick: 0,
                    benchmark: action == "benchmark",
                },
            );
            return Ok("Camera running. Use /flow show stop to return early".into());
        }
        if action == "explore" {
            if !e.teleport_to(h, LANDING, Some([-145., -12.])) {
                return Err("Overlook unavailable");
            }
            if p.game_mode(h) == Some(GameMode::Spectator) {
                let _ = p.set_game_mode(h, GameMode::Creative);
            }
            return Ok("Cascade Cove · /flowmenu opens the field guide".into());
        }
        if let Some(&(_, pos, look)) = VIEWS.iter().find(|v| v.0 == action) {
            if p.game_mode(h) != Some(GameMode::Spectator)
                && !p.set_game_mode(h, GameMode::Spectator)
            {
                return Err("Cannot enter camera mode");
            }
            if !e.teleport_to(h, pos, Some(rotation(pos, look))) {
                return Err("View unavailable");
            }
            return Ok(format!(
                "Viewing {action} · Explore returns to the deck in Creative"
            ));
        }
        if matches!(action, "open" | "close" | "equalize" | "divide") {
            return operate_gate(s, h, action);
        }
        if matches!(action, "rain" | "clear" | "dusk" | "morning" | "noon") {
            let line = match action {
                "rain" => "weather thunder 120s",
                "clear" => "weather clear 600s",
                "dusk" => "time set 12200",
                "morning" => "time set 0",
                _ => "time set noon",
            };
            return if e.run_command(h, line, PermissionLevel::Gamemasters) {
                Ok(format!("Sky · {action}"))
            } else {
                Err("Cannot change sky")
            };
        }
        Err("Unknown showcase action")
    }
}

// Moving a gate is a volume-preserving transaction. Only the original
// gate material, ordinary air and water are eligible. Reject a player edit
// anywhere in the aperture instead of silently overwriting it.
pub(crate) fn fixture(r: &Region) -> bool {
    matches!(
        (r.min, r.max),
        ([-110, 65, 10], [-82, 72, 26]) | ([99, 71, 16], [109, 78, 20])
    )
}
fn operate_gate(
    s: &mut Simulation,
    h: &mut dyn ServerHost,
    action: &str,
) -> Result<String, &'static str> {
    let dam = matches!(action, "open" | "close");
    let open = matches!(action, "open" | "equalize");
    let (min, max, x, low, high, near, far, material) = if dam {
        (
            [-110, 65, 10],
            [-82, 72, 26],
            -99,
            68,
            70,
            16,
            20,
            "minecraft:spruce_planks",
        )
    } else {
        (
            [99, 71, 16],
            [109, 78, 20],
            104,
            71,
            71,
            17,
            19,
            "minecraft:cut_copper",
        )
    };
    let level = h
        .level("minecraft:overworld")
        .ok_or("Overworld unavailable")?;
    let panel = h.block_state_id(material).ok_or("Missing gate material")?;
    let palette = Palette::new(h).ok_or("Missing water states")?;
    let mut region = Region::new(min, max).ok_or("Invalid tank")?;
    if !s.policy.mode.physical() || s.policy.overlaps(&region) {
        return Err("The current world rules protect this site");
    }
    if s.automatic || s.paused || s.shore.as_ref().is_some_and(|v| v.overlaps(&region)) {
        return Err("Conflicting simulation. Release that area first");
    }
    if let Some(old) = &s.region
        && !fixture(old)
        && (old.enabled || s.basin.pending() || s.other.is_some())
    {
        return Err("Disable the other region first");
    }
    if let Some(target) = s.gate_target(min) {
        if target.basin.base.is_some() {
            return Err("Let the reservoir reload before moving the gate");
        }
        if let Some(old) = &target.region
            && fixture(old)
        {
            region = old.clone();
            region.enabled = true;
        }
    }
    let mut edits = Vec::new();
    let mut displaced = 0usize;
    for y in low..=high {
        for z in near..=far {
            let p = [x, y, z];
            let b = level.block_state(h, p).ok_or("Visit this gate first")?;
            if open {
                if b == panel {
                    edits.push((p, b, palette.levels[0]));
                } else if palette.units(b).is_none() {
                    return Err("A build obstructs the gate");
                }
            } else if b != panel {
                displaced += palette.units(b).ok_or("A build obstructs the gate")? as usize;
                edits.push((p, b, panel));
            }
        }
    }
    if edits.is_empty() {
        return Err("Gate already at that setting");
    }
    // Both reservoirs have safe headroom above the gate. Return displaced
    // water to the upstream side before closing and never discard overflow.
    let mut remaining = displaced;
    for y in low..=max[1] {
        for ix in (min[0]..x).rev() {
            for z in min[2]..=max[2] {
                if remaining == 0 {
                    break;
                }
                let p = [ix, y, z];
                let b = level
                    .block_state(h, p)
                    .ok_or("Move closer to the reservoir")?;
                let Some(n) = palette.units(b) else { continue };
                let add = (8 - n as usize).min(remaining);
                if add > 0 {
                    edits.push((p, b, palette.levels[n as usize + add]));
                    remaining -= add;
                }
            }
        }
    }
    if remaining > 0 {
        return Err("Full reservoir. No displaced water can fit");
    }
    let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::KNOWN_SHAPE;
    let data = s.policy.encode(false, false, Some(&region));
    let mut applied = 0;
    for &(p, b, new) in &edits {
        if level.block_state(h, p) != Some(b)
            || !matches!(level.set_block(h, p, new, flags), Ok(true))
        {
            break;
        }
        applied += 1;
    }
    if applied != edits.len()
        || h.world_data_files()
            .write(&crate::settings(), &data)
            .is_err()
    {
        for &(p, b, _) in edits[..applied].iter().rev() {
            if !matches!(level.set_block(h, p, b, flags), Ok(true)) {
                s.fault = true;
            }
        }
        return Err("Gate update failed. Check /flow status");
    }
    s.select_gate(&region);
    s.replace(h, region);
    // Gate closure already returned this water above the reservoir. The
    // next regional diff must not displace the previous gate contents again.
    for &(p, _, state) in &edits {
        if !s.basin.open.is_empty() && palette.units(state).is_some() {
            s.basin.open.insert(p);
        } else {
            s.basin.open.remove(&p);
        }
        if let Some(units @ 1..=8) = palette.units(state) {
            s.last.insert(p, units);
        } else {
            s.last.remove(&p);
        }
    }
    s.save_basin(h);
    if s.fault {
        return Err("Gate moved, but water storage failed. Stop and check the world backup");
    }
    Ok(format!(
        "Gate {action} · {displaced} eighths returned to the reservoir"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_camera_paths_are_bounded_and_end() {
        for (benchmark, n) in [(false, 13), (true, 6)] {
            let mut last = None;
            for step in 0..n * TICKS {
                let (pos, rot) = camera(step, benchmark).unwrap();
                assert!(rot.into_iter().all(f32::is_finite));
                assert!((-160.0..160.).contains(&pos[0]) && (-224.0..128.).contains(&pos[2]));
                if let Some(before) = last {
                    let before: Place = before;
                    for i in 0..3 {
                        assert!((pos[i] - before[i]).abs() < 1.);
                    }
                }
                last = Some(pos);
            }
            assert!(camera(n * TICKS, benchmark).is_none());
        }
    }
}
