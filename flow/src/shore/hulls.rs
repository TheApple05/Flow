//! The server owns orientation and flooding. Only network IDs and
//! quantized angles / amounts reach the nearby players.
use crate::craft::Fleet;
use crate::menu::Moment;
use crate::vessel::{CAPACITY, MAX};
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

const TAG: &[u8] = b"FHV\x01";
const ROW: usize = 15;

pub fn message(f: &mut Fleet, enabled: bool) -> Option<PayloadBytes> {
    if (!enabled || f.boats.is_empty()) && !f.announced {
        return None;
    }
    let mut bytes = Vec::with_capacity(5 + f.boats.len() * ROW);
    bytes.extend_from_slice(TAG);
    bytes.push(0);
    if enabled {
        for b in f.boats.values() {
            let Some(id) = b.net else { continue };
            bytes.extend_from_slice(&id.to_le_bytes());
            for a in [b.trim.pitch, b.trim.roll, b.trim.slip, b.trim.rowing] {
                bytes.extend_from_slice(&((a * 4096.).round() as i16).to_le_bytes());
            }
            bytes.extend_from_slice(&(b.tank.mass as u16).to_le_bytes());
            bytes.push(b.trim.inverted as u8 | ((b.trim.recovering as u8) << 1));
            bytes[4] += 1;
        }
    }
    let live = bytes[4] > 0;
    if !live && !f.announced {
        return None;
    }
    f.announced = live;
    Some(PayloadBytes(bytes))
}

#[derive(Clone, Copy, Default)]
struct Pose {
    pitch: f32,
    roll: f32,
    slip: f32,
    stroke: f32,
    effort: f32,
    water: f32,
    unsafe_to_board: bool,
}
impl Pose {
    fn toward(self, to: Self, t: f32) -> Self {
        let blend = |a: f32, b: f32| a + (b - a) * t;
        Self {
            pitch: blend(self.pitch, to.pitch),
            roll: blend(self.roll, to.roll),
            slip: blend(self.slip, to.slip),
            stroke: self.stroke + ((to.stroke - self.stroke + PI).rem_euclid(TAU) - PI) * t,
            effort: blend(self.effort, to.effort),
            water: blend(self.water, to.water),
            unsafe_to_board: to.unsafe_to_board,
        }
    }
}
struct History {
    from: Pose,
    to: Pose,
    stamp: Moment,
    drawn: Option<(super::keel::Hull, Moment)>,
    blade: Option<(f32, Moment)>,
}
impl History {
    fn sample(&self) -> Option<Pose> {
        let age = self.stamp.elapsed().as_secs_f32();
        (age <= 1.2).then(|| self.from.toward(self.to, (age / 0.15).min(1.)))
    }
}

// The server dips one blade on each forward half-turn.
// Track the angle used by the displayed paddles. Never replay an old
// stroke on a new observer, an occlusion or a backwards correction.
fn entry(previous: f32, angle: f32) -> Option<usize> {
    let arc = (angle - previous).rem_euclid(TAU);
    let side = |a: f32| usize::from(a.rem_euclid(TAU) >= PI);
    (arc < PI && side(previous) != side(angle)).then(|| side(angle))
}

fn decode(raw: &[u8]) -> Option<BTreeMap<u32, Pose>> {
    let (&count, data) = raw.split_first()?;
    if count as usize > MAX || data.len() != ROW * count as usize {
        return None;
    }
    let mut out = BTreeMap::new();
    for row in data.chunks_exact(ROW) {
        let id = u32::from_le_bytes(row[0..4].try_into().ok()?);
        let angle = |i: usize| f32::from(i16::from_le_bytes([row[i], row[i + 1]])) / 4096.;
        let amount = u16::from_le_bytes([row[12], row[13]]);
        let p = Pose {
            pitch: angle(4),
            roll: angle(6),
            slip: angle(8),
            stroke: angle(10),
            effort: 0.,
            water: f32::from(amount) / CAPACITY as f32,
            unsafe_to_board: row[14] != 0,
        };
        if row[14] > 2
            || p.pitch.abs() > 0.901
            || p.roll.abs() > PI + 0.001
            || p.slip.abs() > 0.481
            || !(0.0..=TAU + 0.001).contains(&p.stroke)
            || p.water > 1.
            || out.insert(id, p).is_some()
        {
            return None;
        }
    }
    Some(out)
}

#[derive(Default)]
struct Deck {
    poses: BTreeMap<u32, History>,
    models: BTreeMap<String, Option<Model>>,
    pending: BTreeSet<String>,
    draws: u64,
}
static DECK: LazyLock<Mutex<Deck>> = LazyLock::new(Default::default);
static PRESENT: AtomicBool = AtomicBool::new(false);

pub fn accept(b: &[u8]) -> Option<bool> {
    let data = b.strip_prefix(TAG)?;
    let Some(rows) = decode(data) else {
        return Some(false);
    };
    if let Ok(mut d) = DECK.lock() {
        let stamp = Moment::now();
        d.poses = rows
            .into_iter()
            .map(|(id, mut to)| {
                // A new observer starts at the saved angle. Interpolating
                // from zero can replay a stroke that happened before login.
                let history = d.poses.get(&id);
                let from = history.and_then(History::sample).unwrap_or(to);
                if !to.unsafe_to_board && history.is_some_and(|h| h.to.stroke != to.stroke) {
                    to.effort = 1.;
                }
                let blade = d
                    .poses
                    .get(&id)
                    .and_then(|h| h.blade)
                    .filter(|_| !to.unsafe_to_board);
                let drawn = d
                    .poses
                    .get(&id)
                    .and_then(|h| h.drawn)
                    .filter(|_| !to.unsafe_to_board);
                (
                    id,
                    History {
                        from,
                        to,
                        stamp,
                        drawn,
                        blade,
                    },
                )
            })
            .collect();
        PRESENT.store(!d.poses.is_empty(), Ordering::Relaxed);
    }
    Some(true)
}
pub fn clear() {
    if let Ok(mut d) = DECK.lock() {
        *d = Deck::default();
        PRESENT.store(false, Ordering::Relaxed);
    }
}
// Only replace the water patch on a frame that actually used the
// replacement renderer. The stock model supplies a patch of its own.
pub(super) fn take_drawn(mut accept: impl FnMut(super::keel::Hull)) {
    if PRESENT.load(Ordering::Relaxed)
        && let Ok(mut deck) = DECK.try_lock()
    {
        for history in deck.poses.values_mut() {
            if let Some((hull, stamp)) = history.drawn.take()
                && stamp.elapsed().as_secs_f32() < 0.20
            {
                accept(hull);
            }
        }
    }
}

pub fn reset_models() {
    if let Ok(mut d) = DECK.lock() {
        d.models.clear();
        d.pending.clear();
    }
}
pub fn recovering(id: u32) -> bool {
    DECK.try_lock()
        .ok()
        .and_then(|d| d.poses.get(&id)?.sample())
        .is_some_and(|p| p.unsafe_to_board)
}
pub fn register(e: &mut RegisterClientCommandsEvent<'_>) {
    e.commands.push(Command::new("flowboats"));
}
pub fn inspect(h: &mut dyn ClientHost, e: &CommandEvent<'_>) -> bool {
    let Some(cmd) = h.client_session().client_command_invocation(e.command) else {
        return false;
    };
    if !matches!(cmd.literals.as_slice(),[s] if s=="flowboats") {
        return false;
    }
    let _ = h.chat_line_tagged("vessels", Text::literal(diagnostics()));
    true
}
fn diagnostics() -> String {
    DECK.try_lock().map_or_else(
        |_| "Flow boats busy".into(),
        |d| {
            let mut s = format!(
                "Flow boats frames={} loaded={} failed={} active={}",
                d.draws,
                d.models.values().filter(|v| v.is_some()).count(),
                d.models.values().filter(|v| v.is_none()).count(),
                d.poses.len()
            );
            if let Some(p) = d.poses.values().next().and_then(History::sample) {
                s += &format!(
                    " roll={} pitch={} tank={} boarding={} oar_mrad={}",
                    p.roll.to_degrees().round() as i32,
                    p.pitch.to_degrees().round() as i32,
                    (p.water * CAPACITY as f32).round() as i32,
                    !p.unsafe_to_board,
                    (p.stroke.rem_euclid(TAU) * 1000.).round() as i32
                );
            }
            s
        },
    )
}

struct Model {
    key: KeptModel,
    sprite: String,
    paddles: Vec<PartOverride>,
}
pub(super) fn kind(id: &str) -> Option<(&str, &str)> {
    let name = id.strip_prefix("minecraft:")?;
    let boat = name
        .strip_suffix("_boat")
        .or_else(|| name.strip_suffix("_raft"))?;
    let (wood, base) = boat
        .strip_suffix("_chest")
        .map_or((boat, "boat"), |w| (w, "chest_boat"));
    if !matches!(
        wood,
        "oak"
            | "spruce"
            | "birch"
            | "jungle"
            | "acacia"
            | "cherry"
            | "dark_oak"
            | "pale_oak"
            | "mangrove"
            | "bamboo"
    ) {
        return None;
    }
    Some((base, wood))
}
fn bake(h: &mut dyn ClientHost, id: &str) -> Option<Model> {
    let (family, wood) = kind(id)?;
    let part = h.bake_layer(&format!("minecraft:{family}/{wood}#main"))?;
    let mut paddles = vec![];
    for key in ["left_paddle", "right_paddle"] {
        if let (Some(ix), Some(p)) = (part.part_index(key), part.get_child(key)) {
            paddles.push(PartOverride::new(ix, p.store_pose(), true));
        }
    }
    let key = h
        .keep_model(
            &Identifier::parse(&format!("flow:{family}/{wood}")).ok()?,
            &part,
        )
        .ok()?;
    Some(Model {
        key,
        sprite: format!("entity/{family}/{wood}"),
        paddles,
    })
}

pub fn prepare(h: &mut dyn ClientHost) {
    if !PRESENT.load(Ordering::Relaxed) {
        return;
    }
    let Some(id) = DECK.try_lock().ok().and_then(|mut d| d.pending.pop_first()) else {
        return;
    };
    // Resolve one requested hull per tick. A tree never crosses the
    // WebAssembly bridge on a draw call. Unavailable assets stay stock.
    let model = bake(h, &id);
    if let Ok(mut d) = DECK.lock() {
        d.models.insert(id, model);
    }
}
pub fn draw(e: &mut RenderNonLivingPreEvent<'_>) -> Flow {
    if !PRESENT.load(Ordering::Relaxed)
        || kind(e.kind).is_none()
        || crate::surface::selection().0 == "off"
    {
        return Flow::Continue;
    }
    let Ok(mut deck) = DECK.try_lock() else {
        return Flow::Continue;
    };
    let Some(p) = deck.poses.get(&e.entity.id).and_then(History::sample) else {
        return Flow::Continue;
    };
    let Some(slot) = deck.models.get_mut(e.kind) else {
        deck.pending.insert(e.kind.to_owned());
        return Flow::Continue;
    };
    let Some(m) = slot else { return Flow::Continue };
    for (index, part) in m.paddles.iter_mut().enumerate() {
        // Alternate the blades with the two half-turns that feed the
        // server's water. Reach forward for entry, pull back underwater
        // and lift the blade above the rail on its return.
        let phase = p.stroke + index as f32 * PI - 0.44;
        let (pull, reach) = phase.sin_cos();
        // Match the stock resting pose when the last pull finishes.
        // Blend the wood back without running the water clock backwards.
        let idle = -5. * PI / 24.;
        let rest = 1_f32.sin() * PI / 4.;
        part.pose.x_rot = idle + (-0.32 - 0.51 * pull - idle) * p.effort;
        let arc = rest + (0.62 * reach - rest) * p.effort;
        part.pose.y_rot = if index == 0 { arc } else { PI - arc };
    }
    let draw = &mut *e.draw;
    draw.push();
    draw.translate([0., 0.375, 0.]);
    draw.rotate_about(
        [0., 1., 0.],
        180. - e.entity.yaw + p.slip.to_degrees(),
        [0.; 3],
    );
    draw.rotate_about([1., 0., 0.], p.pitch.to_degrees(), [0.; 3]);
    draw.rotate_about([0., 0., 1.], p.roll.to_degrees(), [0.; 3]);
    draw.scale([-1., -1., 1.]);
    draw.rotate_about([0., 1., 0.], 90., [0.; 3]);
    let shown = draw.kept_model(m.key, &m.paddles, &m.sprite, 0xffffff);
    draw.pop();
    if !shown {
        return Flow::Continue;
    }
    if p.water > 0.01 && !p.unsafe_to_board && !e.kind.ends_with("_raft") {
        draw.push();
        draw.translate([0., 0.135 + p.water * 0.25, 0.]);
        draw.rotate_about(
            [0., 1., 0.],
            180. - e.entity.yaw + p.slip.to_degrees(),
            [0.; 3],
        );
        draw.rotate_about([1., 0., 0.], p.pitch.to_degrees() * 0.65, [0.; 3]);
        draw.rotate_about([0., 0., 1.], p.roll.to_degrees() * 0.65, [0.; 3]);
        let _ = draw.quad(
            "block/water_still",
            [
                [-0.39, 0., -0.60],
                [-0.39, 0., 0.60],
                [0.39, 0., 0.60],
                [0.39, 0., -0.60],
            ],
            [0., 0., 16., 16.],
            0x448caf,
        );
        draw.pop();
    }
    if !p.unsafe_to_board
        && !e.kind.ends_with("_raft")
        && let Some(transform) = draw.entity_transform()
        && let Some(history) = deck.poses.get_mut(&e.entity.id)
    {
        let stamp = Moment::now();
        let blade = history
            .blade
            .replace((p.stroke, stamp))
            .filter(|(_, then)| then.elapsed().as_secs_f32() < 0.35)
            .and_then(|(prev, _)| entry(prev, p.stroke));
        let hull = super::keel::Hull {
            blade,
            position: transform.position_at(e.entity.partial),
            travel: [0, 2].map(|k| (transform.position[k] - transform.previous_position[k]) as f32),
            yaw: e.entity.yaw.to_radians() - p.slip,
            pitch: p.pitch,
            roll: p.roll,
            water: p.water,
        };
        if hull.position.iter().all(|x| x.is_finite())
            && hull.yaw.is_finite()
            && hull.travel.iter().all(|x| x.is_finite())
        {
            history.drawn = Some((hull, stamp));
        }
    }
    deck.draws = deck.draws.saturating_add(1);
    Flow::Cancel
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paddle_entry_uses_one_side_even_when_the_interpolated_angle_wraps() {
        assert_eq!(entry(PI - 0.08, PI + 0.04), Some(1));
        assert_eq!(entry(TAU - 0.09, 0.07), Some(0));
        assert_eq!(entry(-0.09, 0.07), Some(0));
        assert_eq!(entry(0.07, TAU - 0.09), None);
        assert_eq!(entry(0.07, 0.07), None);
        assert_eq!(entry(PI + 0.01, PI + 0.16), None);
    }

    #[test]
    fn network_rows_are_bounded_and_duplicate_boat_ids_are_refused() {
        let mut fleet = Fleet::default();
        assert!(message(&mut fleet, true).is_none());
        for k in 0..MAX {
            let mut b = crate::craft::Boat {
                net: Some(k as u32),
                ..Default::default()
            };
            b.trim.roll = -PI;
            b.trim.inverted = true;
            b.tank.mass = CAPACITY;
            fleet.boats.insert(k as u128, b);
        }
        let row = message(&mut fleet, true).unwrap().0;
        assert_eq!(row.len(), 5 + MAX * ROW);
        let rows = decode(&row[4..]).unwrap();
        assert!(rows[&0].unsafe_to_board && rows[&0].water == 1.);
        assert!((rows[&0].roll + PI).abs() < 0.001);
        assert!(decode(&row[4..row.len() - 1]).is_none());
        let mut bad = row.clone();
        bad.copy_within(5..9, 5 + ROW);
        assert!(decode(&bad[4..]).is_none());
        bad = row;
        bad[5 + 14] = 3;
        assert!(decode(&bad[4..]).is_none());
        assert_eq!(message(&mut fleet, false).unwrap().0, [TAG, &[0]].concat());
        assert!(message(&mut fleet, false).is_none());
    }
    #[test]
    fn paddling_interpolates_over_the_wrap_and_resource_keys_are_bounded() {
        let a = Pose {
            stroke: TAU - 0.2,
            ..Default::default()
        };
        assert!((a.toward(Pose { stroke: 0.2, ..a }, 0.5).stroke - TAU).abs() < 0.001);
        assert_eq!(
            kind("minecraft:dark_oak_chest_boat"),
            Some(("chest_boat", "dark_oak"))
        );
        assert_eq!(kind("minecraft:bamboo_raft"), Some(("boat", "bamboo")));
        assert!(kind("other:oak_boat").is_none());
        assert!(kind("minecraft:unknown_boat").is_none());
    }
}
