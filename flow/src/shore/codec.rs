//! The durable state and the render message intentionally have separate formats.
//! The latter never accepts a command, a filename or a replacement server state.
use super::{Pos, Shore, valid};
use crate::breaker::{Front, NORMAL};
use crate::composition::Blend;
use crate::surf::{
    Column, Drop, FREE, H, LANES, Ledger, MAX_AIR, MAX_BED, MIN_BED, N, Pool, UNIT, W,
};
use std::collections::{BTreeMap, BTreeSet};

const SAVE: &[u8] = b"FCS\x04";
const WIRE: &[u8] = b"FCV\x05";
const SAVE_LEDGES: &[u8] = b"FCS\x05";
const SAVE_BOATS: &[u8] = b"FCS\x06";
const SAVE_MAP: &[u8] = b"FCS\x07";
const WIRE_LEDGES: &[u8] = b"FCV\x06";
const WIRE_SPILLS: &[u8] = b"FCV\x07";
const WIRE_TRACKS: &[u8] = b"FCV\x08";
const SAVE_CREST: &[u8] = b"FCS\x08";
const SAVE_PLANTS: &[u8] = b"FCS\x09";
const WIRE_CREST: &[u8] = b"FCV\x09";
const WIRE_VAPOR: &[u8] = b"FCV\x0a";
const WIRE_SEA: &[u8] = b"FCV\x0b";
const WIRE_HANGING: &[u8] = b"FCV\x0c";
const WIRE_LANDINGS: &[u8] = b"FCV\x0e";
const WIRE_AIRFLOW: &[u8] = b"FCV\x0d";
pub(super) const SHADE: u8 = 0x10;
pub(super) const COLD: u8 = 0x20;
pub(super) const ARID: u8 = 0x40;
pub(super) const HOT: u8 = 0x80;
const PULL: [i16; 8] = [40, 55, 70, 85, 100, 115, 130, 150];
const TILE: usize = 4;
pub(super) const SWATCHES: usize = (W / TILE) * (H / TILE);
pub(super) const TEMPERATURES: usize = SWATCHES / 4;
const COLOR_BYTES: usize = SWATCHES * 2 + TEMPERATURES / 2;

struct Read<'a>(&'a [u8]);
macro_rules! read_num {
    ($t:ident) => {
        fn $t(&mut self) -> Option<$t> {
            let (x, rest) = self.0.split_at_checked(size_of::<$t>())?;
            self.0 = rest;
            Some($t::from_le_bytes(x.try_into().ok()?))
        }
    };
}
impl Read<'_> {
    read_num!(u8);
    read_num!(u16);
    read_num!(u64);
    read_num!(u128);
    read_num!(i16);
    read_num!(i32);
    read_num!(i64);
    read_num!(f32);

    fn bit(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    fn real(&mut self, min: f32, max: f32) -> Option<f32> {
        self.f32().filter(|x| (min..=max).contains(x))
    }
    fn count(&mut self, max: usize) -> Option<usize> {
        let n = self.u16()? as usize;
        (n <= max).then_some(n)
    }
    fn position(&mut self) -> Option<Pos> {
        let p = [self.i32()?, self.i32()?, self.i32()?];
        valid(p).then_some(p)
    }
    fn counter(&mut self) -> Option<i64> {
        self.i64().filter(|x| x.unsigned_abs() < 1 << 56)
    }
    fn amount(&mut self, max: i32) -> Option<(i32, i32)> {
        let m = self.i32()?;
        let f = self.i32()?;
        ((0..=max).contains(&m) && (0..=m).contains(&f)).then_some((m, f))
    }
    fn lane(&mut self, crests: bool) -> Option<u8> {
        self.u8().filter(|&k| {
            k == FREE
                || (k as usize) < LANES
                || (crests && (crate::breaker::FIRST..crate::breaker::FIRST + 4).contains(&k))
        })
    }
}
macro_rules! put {
    ($buf:ident, $($x:expr),+ $(,)?) => {{
        $($buf.extend_from_slice(&($x).to_le_bytes());)+
    }}
}

pub(super) fn save(s: &Shore) -> Vec<u8> {
    let p = &s.pool;
    // An offline body has no reliable entity handle. Queue any coating at
    // its last contact exactly once, using the existing displacement format.
    let held = p.trails.for_save(&p.held);
    let mut out = Vec::with_capacity(256 + N * 94 + p.air.len() * 71 + held.len() * 46);
    let boats = p.fleet.saved();
    if let Some(cursor) = s.growth {
        out.extend_from_slice(SAVE_PLANTS);
        put!(out, cursor as u16);
        out.extend(p.cell.iter().map(|c| c.film.canopy));
    }
    if s.relief.ready() || s.relief.ticks != 0 {
        out.extend_from_slice(SAVE_MAP);
        put!(out, s.relief.ticks, u8::from(s.relief.ready()));
        if let Some(rows) = s.relief.packed() {
            for word in rows {
                put!(out, word);
            }
        }
    }
    if p.air.iter().any(Drop::breaking) {
        out.extend_from_slice(SAVE_CREST);
    }
    out.extend_from_slice(if boats {
        SAVE_BOATS
    } else if p.ledges.is_empty() {
        SAVE
    } else {
        SAVE_LEDGES
    });
    for x in s.origin {
        put!(out, x);
    }
    put!(
        out,
        s.enabled as u8,
        s.effects,
        p.step,
        p.ocean as u8,
        p.swell,
        p.rain,
        p.evaporation,
        p.feed.is_some() as u8
    );
    if let Some(feed) = p.feed {
        for x in feed {
            put!(out, x);
        }
    }
    for x in p.impact {
        put!(out, x);
    }
    let f = &p.flow;
    put!(
        out,
        f.start,
        f.supplied,
        f.received,
        f.returned,
        f.rain,
        f.evaporated,
        f.edits,
        f.launched,
        f.landed,
        f.impacts
    );
    for (c, last) in p.cell.iter().zip(&s.last_water) {
        put!(
            out, c.bed, c.mass, c.fresh, c.foam, c.mix.mud, c.wet, c.q[0], c.q[1], *last
        );
    }
    put!(out, p.air.len() as u16);
    for d in &p.air {
        for x in d.pos.into_iter().chain(d.v) {
            put!(out, x);
        }
        put!(out, d.mass, d.fresh, d.age, d.lane);
    }
    put!(out, held.len() as u16);
    for &(i, n, f, _) in held.iter() {
        put!(out, i as u16, n, f);
    }
    put!(out, s.offset as u16, s.dirty.len() as u16);
    for &i in &s.dirty {
        put!(out, i as u16);
    }
    for c in &p.cell {
        let t = c.film;
        out.extend([t.kind, t.roof, t.cold as u8, t.arid as u8]);
        out.extend(t.corners);
        put!(
            out,
            t.soil,
            t.groundwater,
            t.snow,
            t.slush,
            t.ice,
            t.vapor,
            t.pendant
        );
    }
    // The stable prefix keeps the water counters and volume layout readable.
    // The final word in a column is the bed store. Its mud is already saved.
    for c in &p.cell {
        let mut v = c.mix.values();
        v[8] = c.deposit;
        for x in v {
            put!(out, x);
        }
    }
    for sample in p.air.iter().map(|d| d.mix).chain(held.iter().map(|v| v.3)) {
        for x in sample.values() {
            put!(out, x);
        }
    }
    for n in p.tuning.words() {
        put!(out, n);
    }
    if boats || !p.ledges.is_empty() {
        put!(out, p.ledges.len() as u16);
        for (&[x, y, z], c) in &p.ledges {
            put!(
                out, x as u8, y as u8, z as u8, c.mass, c.fresh, c.q[0], c.q[1], c.foam
            );
            for f in c.mix.values() {
                put!(out, f);
            }
        }
    }
    if boats {
        put!(out, p.fleet.options, p.fleet.boats.len() as u16);
        for (&key, b) in &p.fleet.boats {
            put!(out, key, b.cell as u16, b.tank.mass, b.tank.fresh);
            for v in b.tank.mix.values() {
                put!(out, v);
            }
            let t = b.trim;
            put!(
                out,
                t.pitch,
                t.roll,
                t.pitch_rate,
                t.roll_rate,
                t.slip,
                t.rowing,
                t.speed,
                b.cargo,
                t.riders,
                t.inverted as u8,
                t.recovering as u8
            );
        }
    }
    out
}

pub(super) fn restore(bytes: &[u8]) -> Option<Shore> {
    let (bytes, plants) = if let Some(rest) = bytes.strip_prefix(SAVE_PLANTS) {
        let mut r = Read(rest);
        let cursor = r.count(N)?;
        let (counts, tail) = r.0.split_at_checked(N)?;
        (tail, Some((cursor, counts)))
    } else {
        (bytes, None)
    };
    // Fixed-size optional collision record, followed by one ordinary save.
    // A partially observed map may never be used to continue a waterfall.
    let (bytes, remote, map) = if let Some(rest) = bytes.strip_prefix(SAVE_MAP) {
        let mut r = Read(rest);
        let ticks = r.u64()?;
        let map = if r.bit()? {
            let (words, tail) = r.0.split_at_checked(4 * super::relief::ROWS)?;
            r.0 = tail;
            Some(words)
        } else if ticks > 0 {
            None
        } else {
            return None;
        };
        if ![SAVE, SAVE_LEDGES, SAVE_BOATS, SAVE_CREST]
            .iter()
            .any(|m| r.0.starts_with(m))
        {
            return None;
        }
        (r.0, ticks, map)
    } else {
        (bytes, 0, None)
    };
    let crests = bytes.starts_with(SAVE_CREST);
    let bytes = bytes.strip_prefix(SAVE_CREST).unwrap_or(bytes);
    if crests
        && ![SAVE, SAVE_LEDGES, SAVE_BOATS]
            .iter()
            .any(|m| bytes.starts_with(m))
    {
        return None;
    }
    let legacy = bytes.starts_with(b"FCS\x01");
    let boats = bytes.starts_with(SAVE_BOATS);
    let shelves = boats || bytes.starts_with(SAVE_LEDGES);
    let tuned = shelves || bytes.starts_with(SAVE);
    if plants.is_some() && !tuned {
        return None;
    }
    let chemistry = tuned || bytes.starts_with(b"FCS\x03");
    let magic: &[u8] = if legacy {
        b"FCS\x01"
    } else if boats {
        SAVE_BOATS
    } else if shelves {
        SAVE_LEDGES
    } else if tuned {
        SAVE
    } else if chemistry {
        b"FCS\x03"
    } else {
        b"FCS\x02"
    };
    let mut r = Read(bytes.strip_prefix(magic)?);
    let origin = r.position()?;
    let enabled = r.bit()?;
    let effects = r.u16()?;
    let step = r.u64().filter(|&x| x < (1 << 56))?;
    let ocean = r.bit()?;
    let swell = r.real(0., 2.5)?;
    let rain = r.real(0., 1.)?;
    let evaporation = r.real(0., 1.)?;
    let feed = if r.bit()? {
        let [x, y, z] = [r.i32()?, r.i32()?, r.i32()?];
        if !(4..W as i32 - 4).contains(&x)
            || !(1..H as i32 - 5).contains(&z)
            || !(3..=176).contains(&y)
            || y + origin[1] > 319
        {
            return None;
        }
        Some([x, y, z])
    } else {
        None
    };
    let impact = [
        r.real(0., W as f32)?,
        r.real(-16., 200.)?,
        r.real(0., H as f32)?,
    ];
    let flow = Ledger {
        start: r.counter()?,
        supplied: r.counter()?,
        received: r.counter()?,
        returned: r.counter()?,
        rain: r.counter()?,
        evaporated: r.counter()?,
        edits: r.counter()?,
        launched: r.u64()?,
        landed: r.u64()?,
        impacts: r.u64()?,
    };
    if [
        flow.start,
        flow.supplied,
        flow.received,
        flow.returned,
        flow.rain,
        flow.evaporated,
    ]
    .iter()
    .any(|&n| n < 0)
        || [flow.launched, flow.landed, flow.impacts]
            .iter()
            .any(|&n| n > 1 << 60)
    {
        return None;
    }
    let mut cell = Vec::with_capacity(N);
    let mut last_water = Vec::with_capacity(N);
    for _ in 0..N {
        let bed = r.i32().filter(|v| (MIN_BED..=MAX_BED).contains(v))?;
        let (mass, fresh) = r.amount(64 * UNIT)?;
        cell.push(Column {
            film: Default::default(),
            bed,
            mass,
            fresh,
            occupied: 0.,
            foam: r.real(0., 1.001)?,
            mix: Blend {
                mud: r.real(0., 1.001)?.min(1.),
                ..Blend::default()
            },
            deposit: 0.,
            wet: r.real(0., 1.001)?,
            q: [r.real(-64., 64.)?, r.real(-64., 64.)?],
        });
        last_water.push(
            r.i32()
                .filter(|v| (MIN_BED * 8..=MAX_BED * 8).contains(v))?,
        );
    }
    let mut air = Vec::with_capacity(MAX_AIR);
    for _ in 0..r.count(MAX_AIR)? {
        let pos = [
            r.real(0., W as f32)?,
            r.real(-16., 200.)?,
            r.real(0., H as f32)?,
        ];
        let v = [
            r.real(-100., 100.)?,
            r.real(-175., 100.)?,
            r.real(-100., 100.)?,
        ];
        let (mass, fresh) = r.amount(UNIT)?;
        if mass == 0 {
            return None;
        }
        air.push(Drop {
            mix: Blend::default(),
            pos,
            v,
            mass,
            fresh,
            age: r.u16().filter(|&a| a <= 255)?,
            lane: r.lane(crests)?,
        });
    }
    if crests {
        let mut count = 0;
        for d in air.iter().filter(|d| d.breaking()) {
            let f = Front::from_release(d)?;
            f.next()?;
            if d.age == 0 || crest_bits(d).is_none() || d.v[0].hypot(d.v[2]) > 5.01 {
                return None;
            }
            count += 1;
        }
        if !(1..=crate::breaker::MAX_STRIPS).contains(&count) {
            return None;
        }
    }
    let mut held = Vec::new();
    let mut used = BTreeSet::new();
    for _ in 0..r.count(N)? {
        let i = r.count(N - 1)?;
        let (n, f) = r.amount(1 << 27)?;
        if n == 0 || !used.insert(i) {
            return None;
        }
        held.push((i, n, f, Blend::default()));
    }
    let pool = Pool {
        fleet: Default::default(),
        trails: Default::default(),
        school: Default::default(),
        tuning: Default::default(),
        ledges: BTreeMap::new(),
        cell,
        air,
        flow,
        step,
        ocean,
        swell,
        feed,
        rain,
        evaporation,
        held,
        impact,
        landings: [None; LANES],
    };
    let mut s = Shore::new(origin, pool);
    if remote > s.pool.step {
        return None;
    }
    s.relief.ticks = remote;
    if let Some(words) = map {
        s.relief.restore(words)?;
    }
    s.enabled = enabled;
    s.effects = effects;
    s.last_water = last_water;
    s.offset = r.count(N - 1)?;
    for _ in 0..r.count(N)? {
        if !s.dirty.insert(r.count(N - 1)?) {
            return None;
        }
    }
    if !legacy {
        for c in &mut s.pool.cell {
            c.film = crate::film::Contact {
                kind: r.u8().filter(|&m| m <= crate::film::HOT)?,
                canopy: 0,
                roof: r.u8().filter(|&v| v == 255 || v <= 32)?,
                cold: r.bit()?,
                arid: r.bit()?,
                corners: [r.u8()?, r.u8()?, r.u8()?, r.u8()?],
                soil: r.u16().filter(|&a| a <= 96)?,
                groundwater: r.u16().filter(|&a| a <= 4096)?,
                snow: r.u16().filter(|&a| a <= 4096)?,
                slush: r.u16().filter(|&a| a <= 256)?,
                ice: r.u16().filter(|&a| a <= 1024)?,
                vapor: r.u16().filter(|&a| a <= 256)?,
                pendant: r.u16().filter(|&a| a <= 256)?,
            };
        }
    } else {
        // Re-measure materials exactly once when upgrading an existing patch.
        s.dirty.extend(0..N);
    }
    if let Some((cursor, counts)) = plants {
        s.growth = Some(cursor);
        for (c, &height) in s.pool.cell.iter_mut().zip(counts) {
            if c.bed + i32::from(height) > MAX_BED {
                return None;
            }
            c.film.canopy = height;
        }
    }
    if chemistry {
        for c in &mut s.pool.cell {
            let mut v = c.mix.values();
            for x in &mut v[..8] {
                *x = r.f32()?;
            }
            c.mix = Blend::decode(v)?;
            c.deposit = r.real(0., 1.0e8)?;
        }
        for sample in s
            .pool
            .air
            .iter_mut()
            .map(|d| &mut d.mix)
            .chain(s.pool.held.iter_mut().map(|v| &mut v.3))
        {
            let mut v = [0.; 9];
            for x in &mut v {
                *x = r.f32()?;
            }
            *sample = Blend::decode(v)?;
        }
    } else {
        for c in &mut s.pool.cell {
            let mud = c.mix.mud;
            crate::composition::initial(c);
            c.mix.mud = mud;
        }
    }
    if tuned {
        let mut w = [0; crate::forcing::WORDS];
        for n in &mut w {
            *n = r.i16()?;
        }
        s.pool.tuning = crate::forcing::Tuning::read(w)?;
    }
    if shelves {
        let n = r.count(crate::ledge::LIMIT)?;
        if (!boats && n == 0) || n + s.pool.air.len() > MAX_AIR {
            return None;
        }
        for _ in 0..n {
            let pos = [r.u8()?, r.u8()?, r.u8()?].map(i32::from);
            if !crate::ledge::valid(pos) || s.pool.ledges.contains_key(&pos) {
                return None;
            }
            let (mass, fresh) = r.amount(UNIT)?;
            if mass == 0 {
                return None;
            }
            let q = [r.real(-5., 5.)?, r.real(-5., 5.)?];
            let foam = r.real(0., 1.)?;
            let mut fields = [0.; 9];
            for f in &mut fields {
                *f = r.f32()?;
            }
            s.pool.ledges.insert(
                pos,
                Column {
                    mass,
                    fresh,
                    q,
                    foam,
                    mix: Blend::decode(fields)?,
                    ..Default::default()
                },
            );
        }
    }
    if boats {
        use crate::vessel::{self, Trim};
        use std::f32::consts::{PI, TAU};
        let fleet = &mut s.pool.fleet;
        fleet.options = r.u8().filter(|v| v & !vessel::MODES == 0)?;
        for _ in 0..r.count(vessel::MAX)? {
            let key = r.u128()?;
            let cell = r.count(N - 1)?;
            let (mass, fresh) = r.amount(vessel::CAPACITY)?;
            let mut fields = [0.; 9];
            for v in &mut fields {
                *v = r.f32()?;
            }
            let tank = Column {
                mass,
                fresh,
                mix: Blend::decode(fields)?,
                ..Default::default()
            };
            let trim = Trim {
                pitch: r.real(-0.9, 0.9)?,
                roll: r.real(-PI, PI)?,
                pitch_rate: r.real(-3., 3.)?,
                roll_rate: r.real(-5., 5.)?,
                slip: r.real(-0.48, 0.48)?,
                rowing: r.real(0., TAU)?,
                speed: r.real(0., 1.)?,
                ..Default::default()
            };
            let cargo = r.real(0., 1.)?;
            let trim = Trim {
                riders: r.u8().filter(|&n| n <= 4)?,
                inverted: r.bit()?,
                recovering: r.bit()?,
                ..trim
            };
            if (trim.inverted && (trim.recovering || fleet.options & vessel::CAPSIZE == 0))
                || fleet.boats.contains_key(&key)
            {
                return None;
            }
            if trim.riders > 0 {
                s.rails.reopen(cell);
            }
            fleet.boats.insert(
                key,
                crate::craft::Boat {
                    tank,
                    cell,
                    trim,
                    last: step,
                    cargo,
                    net: None,
                    ..Default::default()
                },
            );
        }
        if !fleet.saved() {
            return None;
        }
    }
    (r.0.is_empty() && s.pool.error() == 0).then_some(s)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Sample {
    pub print: Option<(u16, u8)>,
    pub beads: [u8; 4],
    pub substrate: u8,
    pub frost: f32,
    pub height: f32,
    pub depth: f32,
    pub foam: f32,
    pub wet: f32,
    pub fresh: f32,
    pub mud: f32,
    pub velocity: [f32; 2],
}
impl Sample {
    #[inline]
    pub(super) fn touches(&self, other: &Self) -> bool {
        // Depth is quantized in sixteenths. Heights retain 1/512.
        self.height + 0.063 >= other.height - other.depth
            && other.height + 0.063 >= self.height - self.depth
    }
}
#[derive(Clone, Copy)]
pub(super) struct Bead {
    pub pos: [f32; 3],
    pub age: u16,
    pub lane: u8,
    pub jet: u8,
    /// Link only when every intervening age was actually present.
    pub linked: bool,
    pub speed: [f32; 3],
    pub spill: Option<Spill>,
    pub crest: Option<Front>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Spill {
    pub cell: Pos,
    pub face: usize,
}

impl Spill {
    // Keep the same order as the rim in Mesh::ledges.
    pub const DIR: [[i32; 2]; 4] = [[-1, 0], [0, 1], [1, 0], [0, -1]];

    pub fn lip(self) -> [f32; 3] {
        let [x, y, z] = self.cell;
        let [dx, dz] = Self::DIR[self.face];
        [
            x as f32 + 0.5 + dx as f32 * 0.56,
            y as f32 + 0.035,
            z as f32 + 0.5 + dz as f32 * 0.56,
        ]
    }

    fn offset(p: [f32; 3]) -> Pos {
        p.map(|a| ((a * 128.).round() / 128.).floor() as i32)
    }

    /// Identify the start of a short ballistic spill. A bounce, submerged
    /// drop, missing pool or strong wind breaks the association immediately.
    fn motion(p: &Pool, d: &Drop) -> Option<u16> {
        if d.lane != FREE
            || d.age > 30
            || d.mass < 6
            || d.pos[1] < 3.
            || p.ledges.is_empty()
            || d.v[0].abs() > 7.
            || d.v[2].abs() > 7.
        {
            return None;
        }
        let dt = crate::surf::DT;
        let t = d.age as f32 * dt;
        let g = p.tuning.gravity();
        if (d.v[1] + 0.17 + g * t).abs() > 0.035 {
            return None;
        }
        let start = [
            d.pos[0] - t * d.v[0],
            d.pos[1] + 0.17 * t + 0.5 * g * t * (t + dt),
            d.pos[2] - t * d.v[2],
        ];
        let [x, y, z] = Self::offset(d.pos);
        for (face, [dx, dz]) in Self::DIR.into_iter().enumerate() {
            let cell = [
                (start[0] - dx as f32 * 0.56).floor() as i32,
                start[1].round() as i32,
                (start[2] - dz as f32 * 0.56).floor() as i32,
            ];
            let a = Self { cell, face };
            if a.lip()
                .into_iter()
                .zip(start)
                .any(|(u, v)| (u - v).abs() > 0.105)
            {
                continue;
            }
            let [sx, sy, sz] = cell;
            if d.v[0] * dx as f32 + d.v[2] * dz as f32 <= 0.
                || !p.ledges.contains_key(&cell)
                || p.ledges.contains_key(&[sx + dx, sy, sz + dz])
            {
                return None;
            }
            let [u, v, w] = [sx - x + 4, sy - y, sz - z + 4];
            if [u, v, w].iter().any(|a| !(0..8).contains(a)) {
                return None;
            }
            // Reserved lanes 6 and 7 carry the releasing face, its offset
            // from this parcel and the same two-bit size as an ordinary drop.
            let size = match d.mass {
                6..=32 => 1,
                33..=130 => 2,
                _ => 3,
            };
            return Some(
                0x600
                    | (u | (w << 3)
                        | ((face as i32) << 6)
                        | (v << 11)
                        | ((size & 1) << 8)
                        | ((size >> 1) << 14)) as u16,
            );
        }
        None
    }

    fn decode(pos: [f32; 3], bits: u16, g: f32) -> Option<Bead> {
        let [x, y, z] = Self::offset(pos);
        let cell = [
            x + (bits & 7) as i32 - 4,
            y + ((bits >> 11) & 7) as i32,
            z + ((bits >> 3) & 7) as i32 - 4,
        ];
        let jet = (((bits >> 8) & 1) | ((bits >> 13) & 2)) as u8;
        if !crate::ledge::valid(cell) || jet == 0 {
            return None;
        }
        let spill = Self {
            cell,
            face: ((bits >> 6) & 3) as usize,
        };
        let lip = spill.lip();
        let h = lip[1] - pos[1];
        if !(-0.01..=7.05).contains(&h) {
            return None;
        }
        let a = 0.17 + 0.5 * g * crate::surf::DT;
        let t = (((a * a + 2. * g * h.max(0.)).sqrt() - a) / g).max(0.);
        let speed = if t > 0.01 {
            [(pos[0] - lip[0]) / t, -0.17 - g * t, (pos[2] - lip[2]) / t]
        } else {
            [0., -0.17, 0.]
        };
        if speed[0].abs() > 32. || speed[2].abs() > 32. {
            return None;
        }
        Some(Bead {
            linked: true,
            pos,
            jet,
            lane: FREE,
            age: (t / crate::surf::DT).round() as u16,
            speed,
            spill: Some(spill),
            crest: None,
        })
    }
}
// The five curtain lanes always have nonzero width. A zero width
// with one of four directions leaves one byte for flight age, thickness
// and the number of grid faces crossed since leaving the donor.
fn crest_bits(d: &Drop) -> Option<u16> {
    let f = Front::from_release(d)?;
    let [dx, dz] = NORMAL[f.face];
    let [x, _, z] = Spill::offset(d.pos);
    let along = (x - (f.cell % W) as i32) * dx + (z - (f.cell / W) as i32) * dz;
    if !(0..=3).contains(&along) || d.age == 0 {
        return None;
    }
    let thickness = match d.mass {
        ..=18 => 0,
        19..=52 => 1,
        53..=120 => 2,
        _ => 3,
    };
    Some((f.face as u16) << 8 | (along as u16) << 6 | thickness << 4 | d.age)
}

fn read_crest(pos: [f32; 3], bits: u16) -> Option<Bead> {
    let age = bits & 15;
    let face = (bits >> 8) as usize;
    let [dx, dz] = *NORMAL.get(face)?;
    let [x, _, z] = Spill::offset(pos);
    let steps = ((bits >> 6) & 3) as i32;
    let (x, z) = (x - dx * steps, z - dz * steps);
    if age == 0 || !(0..W as i32).contains(&x) || !(0..H as i32).contains(&z) {
        return None;
    }
    let f = Front {
        cell: x as usize + z as usize * W,
        face,
    };
    f.next()?;
    let u = pos[0] - (x as f32 + 0.5);
    let w = pos[2] - (z as f32 + 0.5);
    let distance = u * dx as f32 + w * dz as f32 - crate::breaker::EDGE;
    let time = age as f32 * crate::surf::DT;
    if (u * dz as f32 - w * dx as f32).abs() > 0.008
        || !(-0.005..=time * 5. + 0.005).contains(&distance)
    {
        return None;
    }
    Some(Bead {
        pos,
        age,
        lane: FREE,
        jet: ((bits >> 4) & 3) as u8,
        linked: true,
        speed: [dx as f32 * distance / time, 0., dz as f32 * distance / time],
        spill: None,
        crest: Some(f),
    })
}

// Include the largest measured deposits first. A full update can drop
// this entire drawing hint without removing water from the model.
const MAX_HANGING: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pendant {
    pub i: usize,
    pub y: i32,
    pub units: u16,
    pub frozen: bool,
}

fn pendants(s: &Shore, bytes: &mut Vec<u8>) {
    let cap = ((17_999usize.saturating_sub(bytes.len() + 5)) / 4).min(MAX_HANGING);
    if cap == 0 {
        return;
    }
    let mut top = Vec::new();
    for (i, c) in s.pool.cell.iter().enumerate() {
        let f = c.film;
        if f.pendant != 0 && (1..=32).contains(&f.roof) {
            top.push((std::cmp::Reverse(f.pendant), i));
        }
    }
    if top.is_empty() {
        return;
    }
    if top.len() > cap {
        top.select_nth_unstable(cap);
        top.truncate(cap);
    }
    top.sort_unstable();
    let n = 5 + top.len() * 4;
    bytes.extend_from_slice(WIRE_HANGING);
    bytes.push(top.len() as u8);
    for (_, i) in top {
        let c = &s.pool.cell[i];
        let f = c.film;
        let frozen = f.cold && s.effects & crate::frost::FREEZE != 0;
        let key = i as u16 | (u16::from(frozen) << 15);
        bytes.extend_from_slice(&key.to_le_bytes());
        bytes.push((c.bed + i32::from(f.roof) - MIN_BED) as u8);
        bytes.push((f.pendant - 1) as u8);
    }
    bytes.rotate_right(n);
}

fn read_pendants(bytes: &[u8]) -> Option<(&[u8], Vec<Pendant>)> {
    let Some(header) = bytes.strip_prefix(WIRE_HANGING) else {
        return Some((bytes, Vec::new()));
    };
    if bytes.len() >= 18_000 {
        return None;
    }
    let mut data = Read(header);
    let count = data.u8()? as usize;
    if !(1..=MAX_HANGING).contains(&count) {
        return None;
    }
    let mut hanging = Vec::with_capacity(count);
    let mut seen = [0u64; N.div_ceil(64)];
    for _ in 0..count {
        let key = data.u16()?;
        let i = (key & 0x7fff) as usize;
        let y = MIN_BED + i32::from(data.u8()?);
        if i >= N
            || !(MIN_BED + 1..=MAX_BED + 32).contains(&y)
            || seen[i / 64] & (1u64 << (i % 64)) != 0
        {
            return None;
        }
        seen[i / 64] |= 1u64 << (i % 64);
        hanging.push(Pendant {
            i,
            y,
            units: 1 + u16::from(data.u8()?),
            frozen: key & 0x8000 != 0,
        });
    }
    Some((data.0, hanging))
}

// A transmitted wind map is a drawing hint. The surface solver uses
// the full grid, and never consumes client weather or these averages.
#[derive(Clone, Copy)]
pub(super) struct Airflow {
    pub base: [f32; 2],
    pub exposure: [u8; SWATCHES],
}

impl Airflow {
    pub fn over(&self, x: f32, z: f32) -> [f32; 2] {
        self.at((z as usize).min(H - 1) / TILE * (W / TILE) + (x as usize).min(W - 1) / TILE)
    }
    pub fn at(&self, k: usize) -> [f32; 2] {
        let scale = f32::from(self.exposure[k]) / 255.;
        self.base.map(|v| v * scale)
    }
}

fn airflow(p: &Pool, bytes: &mut Vec<u8>) {
    let speed = p.tuning.wind(p.step, p.rain);
    const LEN: usize = 6 + SWATCHES;
    if speed == [0.; 2] || bytes.len() + LEN >= 18_000 {
        return;
    }
    let wind = crate::surf::Wind::over(&p.cell, speed, p.step, p.rain);
    bytes.extend_from_slice(WIRE_AIRFLOW);
    bytes.extend(speed.map(|v| (v * 4.).round() as i8 as u8));
    for k in 0..SWATCHES {
        let start = (k / (W / TILE)) * TILE * W + (k % (W / TILE)) * TILE;
        let mut total = 0.;
        let mut wet = 0;
        for z in 0..TILE {
            for x in 0..TILE {
                let i = start + z * W + x;
                if p.cell[i].mass > 0 {
                    total += wind.at(i);
                    wet += 1;
                }
            }
        }
        bytes.push((total * 255. / wet.max(1) as f32).round() as u8);
    }
    bytes.rotate_right(LEN);
}

fn read_airflow(bytes: &[u8]) -> Option<(&[u8], Option<Airflow>)> {
    let Some(data) = bytes.strip_prefix(WIRE_AIRFLOW) else {
        return Some((bytes, None));
    };
    if bytes.len() >= 18_000 {
        return None;
    }
    let (data, rest) = data.split_at_checked(2 + SWATCHES)?;
    let base = [data[0], data[1]].map(|v| f32::from(v as i8) * 0.25);
    // 12 blocks/s from the controls and at most 14.4 from a storm.
    if base.into_iter().any(|s| s.abs() > 26.5) {
        return None;
    }
    Some((
        rest,
        Some(Airflow {
            base,
            exposure: data[2..].try_into().ok()?,
        }),
    ))
}

// Mask in lane order, then a seven-byte observation for each active impact.
// No extra packets and no saved render history. If a busy scene has no
// space the receiver can still place the original single plume.
fn encode_landings(p: &Pool, bytes: &mut Vec<u8>) {
    if p.feed.is_none() || p.flow.impacts == 0 {
        return;
    }
    let mut mask = 0u8;
    for (i, hit) in p.landings.iter().enumerate() {
        if hit.is_some() {
            mask |= 1 << i;
        }
    }
    let len = 5 + 7 * mask.count_ones() as usize;
    if bytes.len() + len >= 18_000 {
        return;
    }
    bytes.extend_from_slice(WIRE_LANDINGS);
    bytes.push(mask);
    for hit in p.landings.iter().flatten() {
        for x in hit.pos {
            put!(bytes, (x * 128.).round() as i16);
        }
        bytes.push(hit.force | ((hit.rock as u8) << 7));
    }
    bytes.rotate_right(len);
}
fn read_landings(bytes: &[u8]) -> Option<(&[u8], Option<crate::surf::Landings>)> {
    let Some(data) = bytes.strip_prefix(WIRE_LANDINGS) else {
        return Some((bytes, None));
    };
    if bytes.len() >= 18_000 {
        return None;
    }
    let mut r = Read(data);
    let mask = r.u8()?;
    if mask >> LANES != 0 {
        return None;
    }
    let mut hits = [None; LANES];
    for (lane, entry) in hits.iter_mut().enumerate() {
        if mask & (1 << lane) == 0 {
            continue;
        }
        let pos = read_vector(&mut r)?;
        let v = r.u8()?;
        if v & 127 == 0 {
            return None;
        }
        *entry = Some(crate::surf::Landing {
            pos,
            force: v & 127,
            rock: v & 128 != 0,
        });
    }
    Some((r.0, Some(hits)))
}

pub(super) struct Picture {
    pub landings: Option<crate::surf::Landings>,
    pub airflow: Option<Airflow>,
    pub hanging: Vec<Pendant>,
    pub sea: Option<crate::forcing::Sea>,
    pub distant: bool,
    pub origin: Pos,
    pub step: u64,
    pub cells: Vec<Sample>,
    pub color: [[f32; 4]; SWATCHES],
    pub celsius: [f32; TEMPERATURES],
    /// Four bits of peak vapor, shelter, freezing climate, aridity and hot floor.
    pub vapor: [u8; SWATCHES],
    pub air: Vec<Bead>,
    pub ledges: BTreeMap<Pos, Sample>,
    pub mouth: Option<[f32; 3]>,
    pub gravity: f32,
    pub discharge: u8,
    pub impact: Option<[f32; 3]>,
}

// A detached drop doesn't need a curtain lane or an age on the client.
// In the same two bytes send its approximate velocity and volume class.
// Never use this display estimate for transfers or the conservation ledger.
fn motion(d: &Drop) -> u16 {
    if (d.lane as usize) < LANES {
        let diameter = ((d.mass as f32 / 235.).sqrt() * 8.).round().clamp(1., 15.) as u16;
        return diameter << 11 | u16::from(d.lane) << 8 | d.age.min(255);
    }
    let [x, y, z] = d.v;
    let side = |v: f32| (v.round() + 8.).clamp(0., 15.) as u16;
    let vertical = ((y * 0.5).round() + 24.).clamp(0., 31.) as u16;
    let size = match d.mass {
        ..=5 => 0,
        6..=32 => 1,
        33..=130 => 2,
        _ => 3,
    };
    0x8000 | (size << 13) | (vertical << 8) | (side(z) << 4) | side(x)
}

fn read_vector(r: &mut Read<'_>) -> Option<[f32; 3]> {
    let pos = [r.i16()?, r.i16()?, r.i16()?].map(|v| v as f32 / 128.);
    ((0.0..=W as f32).contains(&pos[0])
        && (-16.0..=200.).contains(&pos[1])
        && (0.0..=H as f32).contains(&pos[2]))
    .then_some(pos)
}

// Project dissolved material onto a coarser plane. This keeps 1,024
// independent airborne parcels within the original packet budget. Use
// volume weighting so a shallow stain cannot recolor a deep adjacent pool.
fn pigment(cells: &[Column], start: usize, thermal: &mut [f32; 2], climate: &mut u8) -> [u8; 2] {
    let mut vapor = 0u16;
    let mut wet = 0;
    let mut shade = 0;
    let mut cold = 0;
    let mut dry = 0;
    let mut hot = false;
    let mut sums = [0.; 4];
    let mut volume = 0.;
    for row in 0..TILE {
        let offset = start + row * W;
        for c in &cells[offset..offset + TILE] {
            if c.mass <= 0 {
                continue;
            }
            let site = &c.film;
            wet += 1;
            shade += i32::from(site.roof > 0);
            cold += i32::from(site.cold);
            dry += i32::from(site.arid);
            hot |= site.kind == crate::film::HOT;
            vapor = vapor.max(site.vapor);
            let amount = c.mass as f32;
            volume += amount;
            let w = c.mix;
            thermal[0] += amount * w.celsius;
            sums[0] += w.algae * amount;
            sums[1] += w.organic * amount;
            sums[2] += w.pollution * amount;
            sums[3] += (w.minerals * 0.75 + w.dissolved * 0.25) * amount;
        }
    }
    if wet > 0 {
        // A single very hot block can produce a plume. Larger-scale traits
        // follow the majority of the wet columns in this small tile.
        *climate = vapor.min(15) as u8
            | u8::from(2 * shade >= wet) * SHADE
            | u8::from(2 * cold >= wet) * COLD
            | u8::from(2 * dry >= wet) * ARID
            | u8::from(hot) * HOT;
    }
    thermal[1] += volume;
    let [green, amber, stain, mineral] =
        sums.map(|sum| ((sum / volume.max(1.)) * 15.).round().clamp(0., 15.) as u8);
    [green | amber << 4, stain | mineral << 4]
}

#[path = "ridge.rs"]
mod ridge;
pub(super) use ridge::overview;

fn write_source(s: &Shore, out: &mut Vec<u8>) {
    let p = &s.pool;
    for x in s.origin {
        put!(out, x);
    }
    put!(out, p.step, p.feed.is_some() as u8);
    if let Some([x, y, z]) = p.feed {
        // X and Z span only 32 and 40 columns. Use the spare bits for
        // approximate gravity and flow without dropping any flight samples.
        let g = PULL
            .iter()
            .enumerate()
            .min_by_key(|(_, v)| v.abs_diff(p.tuning.gravity))
            .unwrap()
            .0 as u8;
        let rate = match p.tuning.discharge {
            1..=14 => 0,
            15..=84 => 1,
            85..=354 => 2,
            _ => 3,
        };
        put!(out, x as u8 | g << 5, y as u8, z as u8 | rate << 6);
    }
    let hit = p.feed.is_some() && p.flow.impacts > 0;
    put!(out, hit as u8);
    if hit {
        for x in p.impact {
            put!(out, (x * 128.).round() as i16);
        }
    }
}

pub(super) fn snapshot(s: &Shore) -> Vec<u8> {
    let p = &s.pool;
    let mut out = Vec::with_capacity(37 + N * 7 + N / 2 + 8 * p.air.len() + COLOR_BYTES);
    out.extend_from_slice(if p.ledges.is_empty() {
        WIRE
    } else {
        WIRE_LEDGES
    });
    write_source(s, &mut out);
    for (i, c) in p.cell.iter().enumerate() {
        if c.mass <= 8
            && let Some((pose, scale, wet)) = p.trails.mark(i, p.step, c.bed)
        {
            // A damp print has no bulk velocity. Reuse the dry-film bytes
            // for its centre and angle instead of adding a per-actor stream.
            out[..4].copy_from_slice(WIRE_TRACKS);
            put!(
                out,
                (c.bed * 512) as i16,
                0u8,
                wet,
                128u8 | (scale << 3) | c.film.kind,
                pose
            );
            continue;
        }
        let y = (c.altitude() * 512.).round() as i16;
        let d = if c.mass > 8 {
            (c.mass * 16 / UNIT).clamp(1, 255) as u8
        } else {
            0
        };
        let foam = if d > 0 { c.foam } else { c.wet };
        if d == 0 {
            // A dry face has no bulk velocity or salinity. Use the same
            // three bytes for the material and four corner bead counts.
            // The smallest isolated beads are below the depth precision of
            // the mesh. Never expand them to a whole 1/16-block water face.
            let [a, b, e, f] = c.film.corners.map(|n| n.min(15));
            let a = a.max(c.mass as u8);
            put!(
                out,
                y,
                d,
                (foam * 255.).round() as u8,
                c.film.kind,
                a | (b << 4),
                e | (f << 4)
            );
            continue;
        }
        let mix = ((c.fresh_fraction() * 15.).round() as u8) << 4
            | ((c.mix.sediment() * 15.).round() as u8);
        let [a, b] = c.velocity().map(|v| (v * 25.).round() as i8);
        put!(out, y, d, (foam * 255.).round() as u8, mix, a, b);
    }
    for pair in p.cell.chunks_exact(2) {
        let frost =
            |c: &Column| ((c.film.ice + c.film.snow + c.film.slush / 2).div_ceil(16)).min(15) as u8;
        out.push(frost(&pair[0]) | (frost(&pair[1]) << 4));
    }
    put!(out, p.samples() as u16);
    for d in &p.air {
        for x in d.pos {
            put!(out, (x * 128.).round() as i16);
        }
        let bits = if let Some(crest) = crest_bits(d) {
            out[..4].copy_from_slice(WIRE_CREST);
            crest
        } else if let Some(spill) = Spill::motion(p, d) {
            if !out.starts_with(WIRE_TRACKS) && !out.starts_with(WIRE_CREST) {
                out[..4].copy_from_slice(WIRE_SPILLS);
            }
            spill
        } else {
            motion(d)
        };
        put!(out, bits);
    }
    // Reserved lane 5 describes a secondary surface. Position fractions
    // carry fresh water, aeration and sediment. Twelve bits carry the
    // exact 1..4096 units. These use the existing eight-byte parcel budget.
    for (&pos, c) in &p.ledges {
        for (x, v) in pos.into_iter().zip([c.fresh_fraction(), c.foam, c.mix.mud]) {
            put!(
                out,
                (x as i16) * 128 + (v.clamp(0., 1.) * 127.).round() as i16
            );
        }
        let n = (c.mass - 1) as u16;
        put!(out, (n & 255) | (5u16 << 8) | ((n >> 8) << 11));
    }
    let mut heat = [[0.; 2]; TEMPERATURES];
    let mut vapor = [0; SWATCHES];
    for z in (0..H).step_by(TILE) {
        for x in (0..W).step_by(TILE) {
            let k = (z / 8) * (W / 8) + x / 8;
            let shade = &mut vapor[(z / TILE) * (W / TILE) + x / TILE];
            out.extend(pigment(&p.cell, z * W + x, &mut heat[k], shade));
        }
    }
    // A coarse thermal estimate is only for optics. The server retains
    // every temperature in full precision. Dry tiles use the neutral value.
    let packed = |[sum, n]: [f32; 2]| {
        let degrees = if n > 0. { sum / n } else { 15. };
        (degrees / 5. + 1.).round().clamp(0., 15.) as u8
    };
    for pair in heat.chunks_exact(2) {
        out.push(packed(pair[0]) | packed(pair[1]) << 4);
    }
    // Never displace liquid or a crest to make room for atmospheric detail.
    if out.len() + SWATCHES < 18_000 && vapor.iter().any(|v| *v != 0) {
        out[..4].copy_from_slice(WIRE_VAPOR);
        out.extend(vapor);
    }
    out
}

struct Source {
    origin: Pos,
    step: u64,
    mouth: Option<[f32; 3]>,
    gravity: f32,
    discharge: u8,
    impact: Option<[f32; 3]>,
}
fn read_source(r: &mut Read<'_>, jets: bool, old: bool) -> Option<Source> {
    let origin = r.position()?;
    let step = r.u64()?;
    let mut gravity = 1.;
    let mut discharge = 3;
    let mouth = if r.bit()? {
        let x = r.u8()?;
        let y = r.count8(176)?;
        let z = r.u8()?;
        let (x, z) = if jets {
            gravity = PULL[(x >> 5) as usize] as f32 * 0.01;
            discharge = z >> 6;
            (x & 31, z & 63)
        } else {
            (x, z)
        };
        if x as usize >= W || z as usize >= H {
            return None;
        }
        let (x, z) = (x as f32, z as f32);
        Some([x + 0.5, y, z + 0.5])
    } else {
        None
    };
    let impact = if !old && r.bit()? {
        mouth?;
        Some(read_vector(r)?)
    } else {
        None
    };
    Some(Source {
        origin,
        step,
        mouth,
        gravity,
        discharge,
        impact,
    })
}

// A single additional header for an open sea. The liquid message
// remains intact, including older records which have no atmosphere.
// A full message may omit these values but never sacrifices water.
pub(super) fn observation(s: &Shore) -> Vec<u8> {
    let mut bytes = snapshot(s);
    let p = &s.pool;
    if p.ocean && bytes.len() + 24 < 18_000 {
        let sea = crate::forcing::Sea::new(p, p.tuning.wind(p.step, p.rain));
        bytes.extend_from_slice(WIRE_SEA);
        put!(
            bytes,
            sea.level,
            sea.amplitude,
            sea.surge,
            sea.limit,
            sea.gravity
        );
        bytes.rotate_right(24);
    }
    airflow(p, &mut bytes);
    pendants(s, &mut bytes);
    encode_landings(p, &mut bytes);
    bytes
}

pub(super) fn picture(bytes: &[u8]) -> Option<Picture> {
    if let Some(data) = bytes.strip_prefix(ridge::WIRE) {
        return ridge::decode(data);
    }
    let (bytes, landings) = read_landings(bytes)?;
    let (bytes, hanging) = read_pendants(bytes)?;
    let (bytes, airflow) = read_airflow(bytes)?;
    let (bytes, sea) = if let Some(trailer) = bytes.strip_prefix(WIRE_SEA) {
        if bytes.len() >= 18_000 {
            return None;
        }
        let mut data = Read(trailer);
        let sea = crate::forcing::Sea {
            level: data.real(-1.501, 1.501)?,
            amplitude: data.real(0., 10.)?,
            surge: data.real(-0.92, 1.18)?,
            limit: data.real(0., 6.501)?,
            gravity: data.real(3.92, 14.72)?,
        };
        (data.0, Some(sea))
    } else {
        (bytes, None)
    };
    let old = bytes.starts_with(b"FCV\x02");
    let atmosphere = bytes.starts_with(WIRE_VAPOR);
    if atmosphere && bytes.len() >= 18_000 {
        return None;
    }
    let crests = atmosphere || bytes.starts_with(WIRE_CREST);
    let tracks = crests || bytes.starts_with(WIRE_TRACKS);
    let spills = tracks || bytes.starts_with(WIRE_SPILLS);
    let shelves = spills || bytes.starts_with(WIRE_LEDGES);
    let jets = shelves || bytes.starts_with(WIRE);
    let colored = jets || bytes.starts_with(b"FCV\x04");
    let prefix: &[u8] = if old {
        b"FCV\x02"
    } else if atmosphere {
        WIRE_VAPOR
    } else if crests {
        WIRE_CREST
    } else if tracks {
        WIRE_TRACKS
    } else if spills {
        WIRE_SPILLS
    } else if shelves {
        WIRE_LEDGES
    } else if jets {
        WIRE
    } else if colored {
        b"FCV\x04"
    } else {
        b"FCV\x03"
    };
    let mut r = Read(bytes.strip_prefix(prefix)?);
    let Source {
        origin,
        step,
        mouth,
        gravity,
        discharge,
        impact,
    } = read_source(&mut r, jets, old)?;
    if landings.is_some() && impact.is_none() {
        return None;
    }
    let mut cells = Vec::with_capacity(N);
    for _ in 0..N {
        let height = r.i16()? as f32 / 512.;
        let depth = r.u8()? as f32 / 16.;
        let foam = r.u8()? as f32 / 255.;
        let mix = r.u8()?;
        let a = r.u8()?;
        let b = r.u8()?;
        if !(-8.0..=63.0).contains(&height) {
            return None;
        }
        if depth == 0. {
            if tracks && mix & 128 != 0 {
                let substrate = mix & 7;
                let size = (mix >> 3) & 15;
                if substrate > crate::film::HOT || !(3..=12).contains(&size) || height.fract() != 0.
                {
                    return None;
                }
                cells.push(Sample {
                    height,
                    wet: foam,
                    substrate,
                    print: Some((u16::from_le_bytes([a, b]), size)),
                    ..Default::default()
                });
                continue;
            }
            if mix > crate::film::HOT {
                return None;
            }
            cells.push(Sample {
                height,
                wet: foam,
                substrate: mix,
                beads: [a & 15, a >> 4, b & 15, b >> 4],
                ..Default::default()
            });
            continue;
        }
        let velocity = [a as i8, b as i8].map(|n| n as f32 / 25.);
        cells.push(Sample {
            height,
            depth,
            foam,
            wet: 1.,
            fresh: (mix >> 4) as f32 / 15.,
            mud: (mix & 15) as f32 / 15.,
            velocity,
            ..Default::default()
        });
    }
    for pair in cells.chunks_exact_mut(2) {
        let b = r.u8()?;
        pair[0].frost = (b & 15) as f32 / 15.;
        pair[1].frost = (b >> 4) as f32 / 15.;
    }
    let n = r.count(MAX_AIR)?;
    let trailer = usize::from(colored) * COLOR_BYTES + usize::from(atmosphere) * SWATCHES;
    if r.0.len() != 8 * n + trailer {
        return None;
    }
    let mut air = Vec::with_capacity(n);
    let mut ledges = BTreeMap::new();
    let mut fronts = BTreeSet::new();
    for _ in 0..n {
        let pos = read_vector(&mut r)?;
        let v = r.u16()?;
        if crests && v < 0x0400 {
            let bead = read_crest(pos, v)?;
            if fronts.len() >= crate::breaker::MAX_STRIPS || !fronts.insert((bead.crest?, bead.age))
            {
                return None;
            }
            air.push(bead);
            continue;
        }
        if shelves && v & 0x8700 == 0x0500 {
            let at = pos.map(|p| p.floor() as i32);
            if !crate::ledge::valid(at)
                || ledges.len() >= crate::ledge::LIMIT
                || ledges.contains_key(&at)
            {
                return None;
            }
            let [fresh, foam, mud] = pos.map(|p| p.fract() * 128. / 127.);
            let depth = (((v >> 11) << 8) + (v & 255) + 1) as f32 / UNIT as f32;
            ledges.insert(
                at,
                Sample {
                    height: at[1] as f32 + depth,
                    depth,
                    fresh,
                    foam,
                    mud,
                    ..Default::default()
                },
            );
            continue;
        }
        if spills && v & 0x8600 == 0x0600 {
            air.push(Spill::decode(pos, v, 9.81 * gravity)?);
            continue;
        }
        let (age, lane, jet, speed) = if !old && v & 0x8000 != 0 {
            (
                0,
                FREE,
                ((v >> 13) & 3) as u8,
                [
                    (v & 15) as f32 - 8.,
                    ((v >> 8) & 31) as f32 * 2. - 48.,
                    ((v >> 4) & 15) as f32 - 8.,
                ],
            )
        } else {
            let lane = (v >> 8) as u8 & if jets { 7 } else { 255 };
            let width = if jets { (v >> 11) as u8 } else { 8 };
            if lane as usize >= LANES && !(old && lane == FREE) {
                return None;
            }
            (v & 255, lane, if lane == FREE { 0 } else { width }, [0.; 3])
        };
        air.push(Bead {
            linked: true,
            pos,
            age,
            lane,
            jet,
            speed,
            spill: None,
            crest: None,
        });
    }
    let mut color = [[0.; 4]; SWATCHES];
    let mut celsius = [15.; TEMPERATURES];
    if colored {
        for swatch in &mut color {
            let (a, b) = (r.u8()?, r.u8()?);
            *swatch = [a & 15, a >> 4, b & 15, b >> 4].map(|v| v as f32 / 15.);
        }
        for pair in celsius.chunks_exact_mut(2) {
            let t = r.u8()?;
            pair[0] = 5. * ((t & 15) as f32 - 1.);
            pair[1] = 5. * ((t >> 4) as f32 - 1.);
        }
    }
    let vapor = if atmosphere {
        r.0.try_into().ok()?
    } else {
        [0; SWATCHES]
    };
    Some(Picture {
        landings,
        airflow,
        hanging,
        sea,
        vapor,
        distant: false,
        origin,
        ledges,
        step,
        cells,
        color,
        celsius,
        air,
        mouth,
        gravity,
        discharge,
        impact,
    })
}
impl Read<'_> {
    fn count8(&mut self, max: usize) -> Option<f32> {
        let v = self.u8()? as usize;
        (v <= max).then_some(v as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_impacts_travel_separately_within_the_shore_budget() {
        use crate::surf::Landing;
        let mut s = Shore::new([-16, 63, -12], Pool::new(vec![Column::default(); N]));
        s.pool.feed = Some([16, 112, 1]);
        s.pool.flow.impacts = 2;
        s.pool.impact = [17.5, 0., 12.];
        s.pool.landings[0] = Some(Landing {
            pos: [15., 21.25, 7.],
            force: 28,
            rock: true,
        });
        s.pool.landings[4] = Some(Landing {
            pos: s.pool.impact,
            force: 71,
            rock: false,
        });
        // A complete observation also carries the 24-byte sea header.
        // Strip only the new section, then check both packet generations.
        s.pool.ocean = true;
        let base = snapshot(&s);
        let data = observation(&s);
        assert_eq!(data.len(), 19 + 24 + base.len());
        assert_eq!(&data[..4], WIRE_LANDINGS);
        assert_eq!(data[4], 0b10001);
        let old = &data[19..];
        assert!(old.starts_with(WIRE_SEA));
        assert_eq!(&old[24..], base);
        let legacy = picture(old).unwrap();
        let updated = picture(&data).unwrap();
        assert!(legacy.sea.is_some() && updated.sea.is_some());
        assert_eq!(updated.landings, Some(s.pool.landings));
        assert!(legacy.landings.is_none());
        s.pool.ocean = false;
        let inland = observation(&s);
        assert_eq!(inland.len(), 19 + base.len());
        assert_eq!(&inland[..19], &data[..19]);
        assert_eq!(&inland[19..], base);
        let view = picture(&inland).unwrap();
        assert!(view.sea.is_none());
        assert_eq!(view.landings, updated.landings);
        for i in 0..19 {
            assert!(picture(&data[..i]).is_none());
        }
        for (i, v) in [(4, 0x80), (11, 128), (18, 0), (6, 0xfe)] {
            let mut bad = data.clone();
            bad[i] = v;
            assert!(picture(&bad).is_none());
        }
        let mut busy = vec![0; 18_000 - 19];
        encode_landings(&s.pool, &mut busy);
        assert_eq!(busy.len(), 18_000 - 19);
        s.pool.landings = [None; LANES];
        assert_eq!(
            picture(&observation(&s)).unwrap().landings,
            Some([None; LANES])
        );
    }

    #[test]
    fn wind_tiles_represent_only_water_and_fit_around_older_messages() {
        let mut cells = vec![
            Column {
                mass: UNIT,
                fresh: UNIT,
                ..Column::default()
            };
            N
        ];
        for z in 0..H {
            cells[z * W + 6] = Column {
                bed: 2,
                ..Column::default()
            };
        }
        cells[0].film.roof = 3;
        cells[0].film.pendant = 4;
        let mut s = Shore::new([0, 63, 0], Pool::new(cells));
        s.pool.ocean = true;
        let calm = observation(&s);
        assert!(picture(&calm).unwrap().airflow.is_none());
        s.pool.tuning.windx = 80;
        let packet = observation(&s);
        assert_eq!(packet.len(), calm.len() + 6 + SWATCHES);
        let view = picture(&packet).unwrap();
        let w = view.airflow.unwrap();
        assert!(view.sea.is_some() && view.hanging.len() == 1);
        assert_eq!(w.at(8), [8., 0.]);
        assert!(w.at(10)[0] < 3. && w.at(15)[0] > w.at(10)[0]);
        let mut bad = packet.clone();
        bad[9 + 4] = 128;
        assert!(picture(&bad).is_none());
        assert!(picture(&packet[..39]).is_none());
        let mut full = vec![0; 18_000 - 6 - SWATCHES];
        airflow(&s.pool, &mut full);
        assert!(full.iter().all(|&c| c == 0));
        assert_eq!(s.pool.error(), 0);
    }
    #[test]
    fn roof_deposits_keep_strongest_and_preserve_the_sea_and_water_payload() {
        let mut cells = vec![Column::default(); N];
        for (i, c) in cells.iter_mut().take(70).enumerate() {
            c.film.roof = 3;
            c.film.cold = i != 68;
            c.film.pendant = (i + 1) as u16;
        }
        cells[69].film.pendant = 256;
        cells[70].film.roof = 255;
        cells[70].film.pendant = 256;
        let mut s = Shore::new([0, 63, 0], Pool::new(cells));
        s.effects |= crate::frost::FREEZE;
        s.pool.ocean = true;
        let raw = snapshot(&s);
        let packet = observation(&s);
        let p = picture(&packet).unwrap();
        assert!(p.sea.is_some());
        assert_eq!(p.hanging.len(), 64);
        assert_eq!(
            p.hanging[0],
            Pendant {
                i: 69,
                y: 3,
                units: 256,
                frozen: true
            }
        );
        assert!(!p.hanging[1].frozen);
        assert_eq!(p.hanging.last().unwrap().i, 6);
        assert_eq!(&packet[5 + 4 * 64 + 24..], raw);
        assert!(picture(&raw).unwrap().hanging.is_empty());
        let mut single = vec![0; 17_990];
        pendants(&s, &mut single);
        assert_eq!(single.len(), 17_999);
        assert_eq!(single[4], 1);
        pendants(&s, &mut single);
        assert_eq!(single.len(), 17_999);
        for (offset, bad) in [(4, 0), (4, 65), (6, 127), (7, 0), (7, 255), (9, 69)] {
            let mut corrupt = packet.clone();
            corrupt[offset] = bad;
            assert!(picture(&corrupt).is_none());
        }
        let mut nested = packet[..5 + 4 * 64].to_vec();
        nested.extend_from_slice(&packet);
        assert!(picture(&nested).is_none());
        assert!(picture(&packet[..21]).is_none());
        s.effects &= !crate::frost::FREEZE;
        assert!(
            picture(&observation(&s))
                .unwrap()
                .hanging
                .iter()
                .all(|p| !p.frozen)
        );
        assert_eq!(s.pool.error(), 0);
    }
    #[test]
    fn sea_header_is_bounded_and_cannot_alias_saved_water_or_a_ridge() {
        let mut shore = Shore::new([0, 63, 0], Pool::new(vec![Column::default(); N]));
        shore.pool.ocean = true;
        shore.pool.step = 4317;
        shore.pool.tuning.gravity = 40;
        shore.pool.tuning.tidecm = 150;
        let bare = snapshot(&shore);
        let mut packet = observation(&shore);
        assert_eq!(packet.len(), bare.len() + 24);
        assert_eq!(&packet[24..], bare);
        let sea = picture(&packet).unwrap().sea.unwrap();
        let p = &shore.pool;
        assert_eq!(
            sea,
            crate::forcing::Sea::new(p, p.tuning.wind(p.step, p.rain))
        );
        assert!(picture(&bare).unwrap().sea.is_none());
        assert!(picture(&packet[..packet.len() - 1]).is_none());
        let mut nested = packet[..24].to_vec();
        nested.extend_from_slice(&packet);
        assert!(picture(&nested).is_none());
        packet[20..24].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(picture(&packet).is_none());
        shore.pool.ocean = false;
        assert_eq!(observation(&shore), bare);
    }
    #[test]
    fn atmospheric_readings_are_optional_bounded_and_do_not_change_the_water() {
        let mut cells = vec![Column::default(); N];
        let i = W * 5 + 10;
        cells[i].mass = UNIT;
        let mut s = Shore::new([0, 63, 0], Pool::new(cells));
        let base = snapshot(&s);
        assert_eq!(picture(&base).unwrap().vapor, [0; SWATCHES]);
        let f = &mut s.pool.cell[i].film;
        f.roof = 5;
        f.cold = true;
        f.vapor = 251;
        f.kind = crate::film::HOT;
        s.pool.flow.start += 251;
        let mut painted = snapshot(&s);
        assert!(painted.starts_with(WIRE_VAPOR));
        assert_eq!(&painted[4..base.len()], &base[4..]);
        let picture_v = picture(&painted).unwrap();
        assert_eq!(picture_v.vapor[10], SHADE | COLD | HOT | 15);
        assert_eq!(picture_v.vapor.iter().filter(|v| **v > 0).count(), 1);
        assert_eq!(s.pool.error(), 0);
        painted.pop();
        assert!(picture(&painted).is_none());
        painted.resize(18_000, 0);
        assert!(picture(&painted).is_none());
    }

    #[test]
    fn a_fading_print_fits_in_a_dry_column_and_cannot_hide_floodwater() {
        use crate::waders::Contact;
        let mut cells = vec![Column::default(); N];
        cells[0].mass = UNIT;
        let mut s = Shore::new([0, 150, 0], Pool::new(cells));
        let len = snapshot(&s).len();
        let body = |x, depth| Contact {
            key: 123,
            pos: [x, 0., 0.45],
            velocity: [0.22, 0., 0.],
            height: 1.68,
            area: 0.42,
            depth,
            load: 0.,
            grounded: true,
        };
        s.pool.wade(body(0.69, 1.));
        s.pool.step += 1;
        s.pool.wade(body(1.32, 0.));
        let v = snapshot(&s);
        assert!(v.starts_with(WIRE_TRACKS));
        assert_eq!(v.len(), len + 8 * s.pool.air.len());
        let first = picture(&v).unwrap().cells[1];
        let (pose, size) = first.print.unwrap();
        assert_eq!(pose >> 10, 0);
        assert!((3..=12).contains(&size));
        assert_eq!(first.depth, 0.);
        assert_eq!(s.pool.error(), 0);
        let mut bad = v;
        bad[..4].copy_from_slice(WIRE_SPILLS);
        assert!(picture(&bad).is_none());
        s.pool.step += 100;
        let next = picture(&snapshot(&s)).unwrap().cells[1];
        assert!(next.wet > 0. && next.wet < first.wet);
        s.pool.cell[1].mass = UNIT;
        let flooded = picture(&snapshot(&s)).unwrap().cells[1];
        assert_eq!(flooded.depth, 1.);
        assert!(flooded.print.is_none());
        s.pool.trails.age_marks(s.pool.step, &s.pool.cell);
        s.pool.cell[1].mass = 1;
        let drained = picture(&snapshot(&s)).unwrap().cells[1];
        assert!(drained.print.is_none());
        assert_eq!(drained.depth, 0.);
        assert_eq!(drained.beads, [1, 0, 0, 0]);
    }

    #[test]
    fn wet_coats_join_saved_displacement_without_saving_actor_handles() {
        let mut s = Shore::new(
            [0, 64, 0],
            Pool::new(vec![
                Column {
                    mass: UNIT,
                    fresh: UNIT / 2,
                    ..Default::default()
                };
                N
            ]),
        );
        let i = W + 2;
        s.pool.cell[i].mix.mud = 0.42;
        let take = s.pool.cell[i].take(8);
        s.pool.held.push((i, 8, take, s.pool.cell[i].mix));
        for key in [127, 955] {
            s.pool.wade(crate::waders::Contact {
                key,
                pos: [2.2, 0., 1.4],
                velocity: [0.; 3],
                area: 0.4,
                height: 1.62,
                load: 0.5,
                depth: 0.98,
                grounded: true,
            });
        }
        let wet = s.pool.trails.stored();
        assert!(wet > 0);
        assert_eq!(s.pool.error(), 0);
        let data = save(&s);
        assert_eq!(data, save(&s));
        assert_eq!(s.pool.trails.stored(), wet);
        assert_eq!(s.pool.held.len(), 1);
        assert_eq!(s.pool.held[0].1, 8);
        let mut back = restore(&data).unwrap();
        let p = &mut back.pool;
        assert_eq!(p.trails.stored(), 0);
        assert_eq!(p.held.len(), 1);
        assert_eq!(i64::from(p.held[0].1), 8 + wet);
        assert!((p.held[0].3.mud - 0.42).abs() < 1e-6);
        assert_eq!(p.error(), 0);
        assert_eq!(p.cell[i].fresh + p.held[0].2, UNIT / 2);
        p.tick();
        assert!(p.held.is_empty());
        assert_eq!(p.error(), 0);
    }

    #[test]
    fn a_departed_driver_releases_the_last_projected_eighth_after_restart() {
        let mut s = running();
        let i = W + 1;
        let target = s.pool.cell[i].bed * 8 + s.pool.cell[i].mass / (UNIT / 8);
        s.last_water[i] = target - 1;
        let boat = s.pool.fleet.boats.entry(8).or_default();
        boat.cell = 0;
        boat.trim.riders = 1;
        let before = s.pool.stored();
        let mut loaded = restore(&save(&s)).unwrap();
        loaded.rails.begin();
        assert_eq!(loaded.pool.stored(), before);
        assert_eq!(loaded.pool.error(), 0);
        assert_eq!(
            loaded
                .rails
                .target(i, &loaded.pool.cell[i], loaded.last_water[i]),
            Some(target)
        );
    }

    #[test]
    fn flooded_boat_keeps_its_water_and_orientation_and_returns_it_once() {
        use crate::vessel::{CAPSIZE, FLOOD, Trim};
        let mut a = running();
        let key = 951u128;
        a.pool.fleet.options |= CAPSIZE | FLOOD;
        let before = a.pool.stored();
        let c = &mut a.pool.cell[0];
        c.fresh = c.mass;
        c.mix.mud = 0.58;
        let tank = Column {
            mass: 740,
            fresh: c.take(740),
            mix: c.mix,
            ..Default::default()
        };
        let b = crate::craft::Boat {
            trim: Trim {
                roll: 2.98,
                inverted: true,
                ..Default::default()
            },
            net: Some(3),
            tank,
            ..Default::default()
        };
        a.pool.fleet.boats.insert(key, b);
        let data = save(&a);
        assert!(data.starts_with(SAVE_BOATS));
        let mut loaded = restore(&data).unwrap().pool;
        assert_eq!(loaded.error(), 0);
        assert_eq!(loaded.stored(), before);
        let saved = &loaded.fleet.boats[&key];
        assert_eq!(saved.net, None);
        assert_eq!(saved.tank.fresh, 740);
        assert_eq!(saved.tank.mix.mud, 0.58);
        assert!(saved.trim.inverted && saved.trim.roll == 2.98);
        // A fully blocked berth cannot silently delete the water.
        for i in [0, 1, W] {
            loaded.set_bed(i, MAX_BED);
        }
        loaded.step += 5;
        loaded.leave_boats();
        assert_eq!(loaded.fleet.stored(), 740);
        assert_eq!(loaded.stored(), before);
        loaded.set_bed(0, -3);
        loaded.leave_boats();
        loaded.leave_boats();
        assert_eq!(loaded.fleet.stored(), 0);
        assert_eq!(loaded.cell[0].fresh, 740);
        assert_eq!(loaded.stored(), before);
        for cut in [1, 7, 90] {
            assert!(restore(&data[..data.len() - cut]).is_none());
        }
        let mut bad = data;
        *bad.last_mut().unwrap() = 1;
        assert!(restore(&bad).is_none(), "cannot recover and stay inverted");
    }

    #[test]
    fn a_plunging_sheet_saves_and_shares_the_same_eight_byte_budget() {
        let mut p = Pool::new(vec![
            Column {
                mass: UNIT,
                bed: -1,
                ..Default::default()
            };
            N
        ]);
        p.ocean = false;
        let src = W * 14 + 7;
        p.pump(None, Some(src), (UNIT / 2) as u32);
        p.cell[src].q[0] = 5.;
        let mut s = Shore::new([0, 64, 0], p);
        let before = snapshot(&s).len();
        s.pool.tick();
        let bytes = save(&s);
        let restored = restore(&bytes).unwrap();
        assert_eq!(save(&restored), bytes);
        assert!(bytes.starts_with(SAVE_CREST));
        assert!(restore(&bytes[4..]).is_none());
        let wire = snapshot(&s);
        assert_eq!(wire.len(), before + 8 * s.pool.air.len());
        assert!(wire.starts_with(WIRE_CREST));
        let pic = picture(&wire).unwrap();
        let d = pic.air.iter().find(|b| b.crest.is_some()).unwrap();
        assert_eq!(d.age, 1);
        assert_eq!(d.crest, Some(Front { cell: src, face: 2 }));
        let mut bad = wire.clone();
        let start = wire.len() - COLOR_BYTES - 8 * s.pool.air.len();
        // Zero age cannot carry an airborne trajectory.
        bad[start + 6] &= 0xf0;
        assert!(picture(&bad).is_none());
        let mut again = restored.pool;
        for _ in 0..30 {
            s.pool.tick();
            again.tick();
            assert_eq!((s.pool.error(), again.error()), (0, 0));
            assert_eq!(s.pool.air.len(), again.air.len());
            assert_eq!(s.pool.flow.landed, again.flow.landed);
        }
        s.pool = again;
        assert_eq!(s.pool.error(), 0);
    }

    fn running() -> Shore {
        let mut pool = Pool::new(vec![
            Column {
                bed: -3,
                mass: 3 * UNIT,
                ..Default::default()
            };
            N
        ]);
        pool.feed = Some([16, 112, 1]);
        for _ in 0..142 {
            pool.tick();
        }
        pool.set_bed(175, 2);
        let mut s = Shore::new([-16, 63, -12], pool);
        s.offset = 333;
        s.dirty.insert(1);
        s
    }
    #[test]
    fn old_water_gets_bounded_restartable_plant_measurements_without_volume_edits() {
        let mut s = running();
        s.relief.ticks = 1;
        let original = save(&s);
        let wire = snapshot(&s);
        s = restore(&original).unwrap();
        let stored = s.pool.stored();
        let mut reads = 0;
        s.observe_plants(|[x, y, _]| {
            reads += 1;
            if x == -14 && y == 61 {
                return None;
            }
            Some(y < 62)
        });
        assert_eq!(reads, 8);
        assert_eq!(s.growth, Some(2));
        assert_eq!(s.pool.cell[1].film.canopy, 2);
        assert_eq!(s.pool.cell[2].film.canopy, 0);
        let partial = save(&s);
        assert!(partial.starts_with(SAVE_PLANTS));
        assert_eq!(&partial[6 + N..], &original);
        s = restore(&partial).unwrap();
        s.observe_plants(|_| Some(false));
        assert_eq!(s.growth, Some(2 + W));
        while s.growth != Some(N) {
            s.observe_plants(|_| Some(false));
        }
        s.observe_plants(|_| panic!("repeated completed survey"));
        assert_eq!(s.pool.stored(), stored);
        assert_eq!(s.pool.error(), 0);
        assert_eq!(snapshot(&s), wire);
        assert_eq!(s.pool.cell[1].film.canopy, 2);
        let saved = save(&s);
        assert_eq!(save(&restore(&saved).unwrap()), saved);
        assert!(restore(&saved[..N + 5]).is_none());
        let mut broken = saved.clone();
        broken[4..6].copy_from_slice(&((N + 1) as u16).to_le_bytes());
        assert!(restore(&broken).is_none());
        let mut broken = saved;
        broken[6 + 175] = 9; // Bed 2, limit 10.
        assert!(restore(&broken).is_none());
    }
    #[test]
    fn an_absent_shore_keeps_the_observed_shelf_and_one_clock_across_restart() {
        let mut s = running();
        let before = s.pool.step;
        s.dirty.clear();
        s.away();
        assert_eq!(
            before, s.pool.step,
            "a missing map cannot be treated as air"
        );
        let mut words = vec![0; 4 * super::super::relief::ROWS];
        for z in 0..12 {
            let i = ((62 - MAX_BED) as usize * H + z) * 4;
            words[i..i + 4].copy_from_slice(&0x803ff800u32.to_le_bytes());
        }
        s.relief.restore(&words).unwrap();
        let mut near = s.clone();
        let mut data = Vec::new();
        for tick in 0..220 {
            near.pool
                .tick_with(|[x, y, z]| y == 62 && z < 12 && ((11..=21).contains(&x) || x == 31));
            crate::film::advance(&mut near.pool, near.effects);
            s.away();
            if tick == 184 {
                data = save(&s);
                assert!(data.starts_with(SAVE_MAP));
                s = restore(&data).unwrap();
                assert_eq!(data, save(&s));
                assert!(s.relief.solid([31, 62, 10]));
            }
        }
        assert_eq!(s.pool.error(), 0);
        assert!(s.pool.perched() > 0);
        assert_eq!(s.relief.ticks, 220);
        assert_eq!(s.pool.step, before + 220);
        near.relief.ticks = 220;
        assert_eq!(save(&s), save(&near));
        assert!(restore(&data[..words.len()]).is_none());
        data[12] = 2;
        assert!(restore(&data).is_none());
        data[12] = 1;
        data[4..12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(restore(&data).is_none());
        s.relief.invalidate(s.origin);
        let mut paused = restore(&save(&s)).unwrap();
        paused.away();
        assert!(!paused.relief.ready());
        assert_eq!(paused.pool.step, s.pool.step);
        assert_eq!(paused.relief.ticks, 220);
    }

    #[test]
    fn spill_tracks_the_wet_face_in_eight_bytes_without_linking_a_bounce() {
        let mut s = running();
        let cell = [16, 63, 7];
        s.pool.ledges.insert(
            cell,
            Column {
                mass: 512,
                fresh: 512,
                ..Default::default()
            },
        );
        s.pool.air.clear();
        let n = snapshot(&s).len();
        assert!(snapshot(&s).starts_with(WIRE_LEDGES));
        let gravity = s.pool.tuning.gravity();
        for face in 0..4 {
            let spill = Spill { cell, face };
            let [dx, dz] = Spill::DIR[face].map(|v| v as f32);
            let start = spill.lip();
            for (age, mass) in [(0, 10), (1, 64), (6, 230), (16, 90)] {
                let t = age as f32 * 0.05;
                let mut d = Drop {
                    pos: [
                        start[0] + dx * t * 2.,
                        start[1] - 0.17 * t - 0.5 * gravity * t * (t + 0.05),
                        start[2] + dz * t * 2.,
                    ],
                    v: [2. * dx, -0.17 - gravity * t, 2. * dz],
                    mass,
                    fresh: mass,
                    age,
                    lane: FREE,
                    mix: Default::default(),
                };
                s.pool.air.push(d);
                let code = Spill::motion(&s.pool, &d).unwrap();
                let b = Spill::decode(d.pos, code, gravity).unwrap();
                assert_eq!(b.spill, Some(spill));
                assert_eq!(b.age, age);
                d.v[1] = 2.;
                assert!(Spill::motion(&s.pool, &d).is_none());
            }
        }
        let packet = snapshot(&s);
        assert!(packet.starts_with(WIRE_SPILLS));
        assert_eq!(packet.len(), n + 16 * 8);
        let pic = picture(&packet).unwrap();
        for (i, b) in pic.air.iter().enumerate() {
            assert_eq!(b.spill, Some(Spill { cell, face: i / 4 }));
            assert_eq!(b.jet, [1, 2, 3, 2][i % 4]);
        }
        s.pool.ledges.clear();
        let dry = picture(&snapshot(&s)).unwrap();
        assert!(dry.air.iter().all(|b| b.spill.is_none()));
    }

    #[test]
    fn shelf_gauge_and_block_ownership_are_separate() {
        let mut s = running();
        let high = [0, 126, -5];
        s.pool.ledges.insert(
            [16, 63, 7],
            Column {
                mass: UNIT / 2,
                fresh: UNIT / 4,
                ..Column::default()
            },
        );
        let (c, base) = s.sample_column(high).unwrap();
        assert_eq!(
            (base as f32 + c.altitude(), c.fresh_fraction()),
            (126.5, 0.5)
        );
        assert_eq!(s.sample_column([0, 63, -5]).unwrap().1, 63);
        assert!(s.sample_column([0, 125, -5]).is_none());
        assert!(s.sample_column([i32::MAX, 126, i32::MIN]).is_none());
        assert!(!s.contains(high));
        s.enabled = false;
        assert!(s.sample_column(high).is_none());
    }
    #[test]
    fn a_secondary_pool_round_trips_and_keeps_the_same_packet_limit() {
        let mut s = running();
        let ledge = |[x, y, z]: Pos| (9..24).contains(&x) && y == 62 && (2..11).contains(&z);
        for _ in 0..91 {
            s.pool.tick_with(ledge);
        }
        let before = s.pool.perched();
        assert!(before > 0 && s.pool.ledges.len() > 1);
        let bytes = save(&s);
        assert!(bytes.starts_with(SAVE_LEDGES));
        let mut again = restore(&bytes).unwrap();
        assert_eq!(again.pool.perched(), before);
        assert_eq!(bytes, save(&again));
        let wire = snapshot(&again);
        assert!(wire.starts_with(WIRE_LEDGES) || wire.starts_with(WIRE_SPILLS));
        let pic = picture(&wire).unwrap();
        assert_eq!(pic.air.len(), again.pool.air.len());
        assert_eq!(pic.ledges.len(), again.pool.ledges.len());
        for (p, c) in &again.pool.ledges {
            let visible = &pic.ledges[p];
            assert_eq!(visible.depth * UNIT as f32, c.mass as f32);
            assert!((visible.fresh - c.fresh_fraction()).abs() < 0.005);
        }
        let mut damaged = bytes.clone();
        let tail = damaged.len() - 59;
        damaged[tail + 1] = 0;
        assert!(restore(&damaged).is_none());
        let mut mixed = wire.clone();
        mixed[3] = 5;
        assert!(picture(&mixed).is_none());
        s.pool.tick_with(ledge);
        again.pool.tick_with(ledge);
        assert_eq!(save(&s), save(&again));
        s.pool
            .air
            .resize(MAX_AIR - s.pool.ledges.len(), s.pool.air[0]);
        let full = snapshot(&s);
        assert!(full.len() < 18000);
        assert!(picture(&full).is_some());
        // No room for the extra tile readings. The parcel bytes and
        // packet version are identical even over a steaming pool.
        let wet = s.pool.cell.iter_mut().find(|c| c.mass > 0).unwrap();
        wet.film.vapor = 15;
        assert_eq!(snapshot(&s), full);
    }
    #[test]
    fn old_shores_refresh_materials_and_corrupt_phase_budgets_fail_closed() {
        let mut s = running();
        s.pool.cell[12].mix.mud = 0.32;
        s.pool.cell[12].mix.pollution = 0.5;
        let mut old = save(&s);
        old.truncate(old.len() - crate::forcing::WORDS * 2);
        old[3] = 3;
        let v3 = restore(&old).unwrap();
        assert_eq!(v3.pool.cell[12].mix.pollution, 0.5);
        assert_eq!(v3.pool.tuning, Default::default());
        let records = N + s.pool.air.len() + s.pool.held.len();
        old.truncate(old.len() - records * 9 * 4);
        old[3] = 2;
        let v2 = restore(&old).unwrap();
        assert_eq!(v2.pool.cell[12].mix.mud, 0.32);
        assert_eq!(v2.pool.cell[12].mix.pollution, 0.);
        assert_eq!(v2.pool.stored(), s.pool.stored());
        assert_eq!(v2.dirty, s.dirty);
        assert_eq!(save(&restore(&save(&v2)).unwrap()), save(&v2));
        old.truncate(old.len() - N * 22);
        old[3] = 1;
        let before = restore(&old).unwrap();
        assert_eq!(before.dirty.len(), N);
        assert_eq!(before.pool.stored(), s.pool.stored());
        s.pool.cell[0].film.vapor = 5;
        assert!(restore(&save(&s)).is_none());
        s.pool.flow.rain += 5;
        let next = restore(&save(&s)).unwrap();
        assert_eq!(next.pool.cell[0].film.vapor, 5);
        assert_eq!(next.pool.cell[12].mix.pollution, 0.5);
        let mut corrupted = save(&s);
        let end = corrupted.len() - crate::forcing::WORDS * 2;
        corrupted[end - 4..end].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(restore(&corrupted).is_none());
    }
    #[test]
    fn save_keeps_the_next_step_identical_mid_flight() {
        let mut a = running();
        a.pool.tuning.set("discharge", 741).unwrap();
        a.pool.tuning.start("vortex", W * 18, 7, 124, 50).unwrap();
        a.pool.flow.rain += 15;
        a.pool.cell[3].film.groundwater = 7;
        a.pool.cell[4].film.snow = 8;
        let data = save(&a);
        let mut b = restore(&data).unwrap();
        assert_eq!(data, save(&b));
        for _ in 0..20 {
            a.pool.tick();
            b.pool.tick();
        }
        assert_eq!(save(&a), save(&b));
        assert_eq!(a.pool.error(), 0);
        assert!(a.pool.flow.impacts > 0);
    }
    #[test]
    fn corner_beads_and_ice_share_the_packet_budget_with_a_full_storm() {
        let mut s = running();
        s.pool.cell[0] = Column::default();
        s.pool.cell[0].film.kind = crate::film::GLASS;
        s.pool.cell[0].film.corners = [1, 2, 5, 8];
        s.pool.cell[1].film.ice = 160;
        s.pool.air.resize(MAX_AIR, s.pool.air[0]);
        s.pool.air[0].lane = FREE;
        s.pool.air[0].mass = 235;
        s.pool.air[0].v = [-4.16, -31.8, 2.34];
        let snap = snapshot(&s);
        assert!(snap.len() < 18000);
        let pic = picture(&snap).unwrap();
        assert_eq!(pic.air[0].jet, 3);
        assert_eq!(pic.air[0].speed, [-4., -32., 2.]);
        assert_eq!(pic.air[0].lane, FREE);
        let hit = pic.impact.unwrap();
        for (x, y) in hit.into_iter().zip(s.pool.impact) {
            assert!((x - y).abs() <= 1. / 256.);
        }
        assert_eq!(pic.cells[0].beads, [1, 2, 5, 8]);
        assert_eq!(pic.cells[0].substrate, crate::film::GLASS);
        assert!((pic.cells[1].frost - 2. / 3.).abs() < 0.001);
    }
    #[test]
    fn thin_and_powerful_falls_use_the_same_packet_shape() {
        let mut s = running();
        s.pool.tuning.gravity = 130;
        s.pool.tuning.discharge = 12;
        let a = snapshot(&s);
        let thin = picture(&a).unwrap();
        assert_eq!(thin.discharge, 0);
        assert!((thin.gravity - 1.3).abs() < 1e-5);
        assert_eq!(thin.mouth, Some([16.5, 112., 1.5]));
        s.pool.tuning.discharge = 2801;
        let b = snapshot(&s);
        let thick = picture(&b).unwrap();
        assert_eq!(thick.discharge, 3);
        assert_eq!(a.len(), b.len());
        assert!(
            thick
                .air
                .iter()
                .filter(|d| d.lane != FREE)
                .all(|d| (1..=15).contains(&d.jet))
        );
    }
    #[test]
    fn glass_thin_films_cannot_hide_a_deep_pool_in_the_color_plane() {
        let mut state = running();
        for row in 0..TILE {
            for col in 0..TILE {
                let c = &mut state.pool.cell[row * W + col];
                c.mass = 1;
                c.mix.algae = 1.;
                c.mix.organic = 1.;
                c.mix.pollution = 1.;
            }
        }
        let deep = &mut state.pool.cell[3 * W + 3];
        deep.mass = 3 * UNIT;
        deep.mix = Blend::sea();
        let mut bytes = snapshot(&state);
        let image = picture(&bytes).unwrap();
        let colors = image.color;
        assert_eq!(colors[0], [0., 1. / 15., 0., 10. / 15.]);
        assert_eq!(image.celsius[0], 15.);
        // Historical packets have no diameter class or rate bands.
        bytes[25] &= 31;
        bytes[27] &= 63;
        let base = 35 + N * 7 + N / 2 + 2;
        for j in 0..state.pool.air.len() {
            let b = &mut bytes[base + j * 8 + 7];
            if *b & 128 == 0 {
                *b &= 7;
            }
        }
        bytes[3] = 4;
        assert_eq!(picture(&bytes).unwrap().color, colors);
        bytes.truncate(bytes.len() - COLOR_BYTES);
        bytes[3] = 3;
        let old = picture(&bytes).unwrap();
        assert_eq!(old.color[0], [0.; 4]);
        assert!(old.impact.is_some());
    }
    #[test]
    fn older_snapshots_keep_lanes_without_inventing_detached_velocity() {
        let mut state = running();
        state.pool.feed = None;
        state.pool.air.truncate(1);
        state.pool.air[0].lane = FREE;
        let mut msg = snapshot(&state);
        msg.truncate(msg.len() - COLOR_BYTES);
        msg[3] = 2;
        // v2 stopped the header immediately after the missing feed.
        msg.remove(4 + 12 + 8 + 1);
        let len = msg.len();
        msg[len - 2..].copy_from_slice(&[84, FREE]);
        let decoded = picture(&msg).unwrap();
        assert_eq!(decoded.air[0].speed, [0.; 3]);
        assert_eq!(decoded.air[0].age, 84);
        assert_eq!(decoded.air[0].lane, FREE);
        assert!(decoded.impact.is_none());
    }
    #[test]
    fn ridge_keeps_the_true_banks_flight_ends_and_a_break_in_the_feed() {
        let mut s = running();
        let before = save(&s);
        let full = picture(&snapshot(&s)).unwrap();
        let data = overview(&s);
        let p = picture(&data).unwrap();
        assert!(data.len() < 5600 && data.len() * 2 < snapshot(&s).len());
        assert!(p.distant && !full.distant && p.ledges.is_empty());
        assert_eq!(
            (p.step, p.origin, p.impact, p.mouth),
            (full.step, full.origin, full.impact, full.mouth)
        );
        for (c, q) in s.pool.cell.iter().zip(&p.cells) {
            assert_eq!(q.depth > 0., c.mass > 0);
            assert!((q.height - c.altitude()).abs() < 0.036);
        }
        for lane in 0..LANES as u8 {
            let latest = |view: &Picture| {
                view.air
                    .iter()
                    .filter(|d| d.lane == lane)
                    .map(|d| d.age)
                    .max()
                    .unwrap()
            };
            assert_eq!(latest(&full), latest(&p));
            assert!(p.air.iter().any(|d| d.lane == lane && d.age == 1));
        }
        assert_eq!(before, save(&s), "drawing changed authoritative water");
        s.pool.air.retain(|d| d.lane != 2 || d.age != 6);
        let cut = picture(&overview(&s)).unwrap();
        assert!(
            !cut.air
                .iter()
                .find(|d| d.lane == 2 && d.age == 8)
                .unwrap()
                .linked
        );
        s.pool.feed = None;
        for _ in 0..180 {
            s.pool.tick();
        }
        let quiet = picture(&overview(&s)).unwrap();
        assert!(quiet.mouth.is_none() && quiet.impact.is_none() && quiet.air.is_empty());
    }

    #[test]
    fn invalid_ridge_points_and_partial_columns_do_not_enter_a_frame() {
        let s = running();
        let packet = overview(&s);
        for n in [3, 11, packet.len() / 2, packet.len() - 1] {
            assert!(picture(&packet[..n]).is_none());
        }
        let end = packet.len() - 6;
        let mut duplicate = packet.clone();
        duplicate.extend_from_slice(&packet[end..]);
        assert!(picture(&duplicate).is_none());
        for (k, v) in [(0, 0), (1, 0x7f), (1, 0), (2, 255), (3, 255), (5, 127)] {
            let mut bad = packet.clone();
            bad[end + k] = v;
            assert!(picture(&bad).is_none());
        }
        let mut extra = packet.clone();
        extra.push(0);
        assert!(picture(&extra).is_none());
    }

    #[test]
    fn messages_are_bounded_and_reject_extra_truncated_or_inconsistent_data() {
        let a = running();
        let data = save(&a);
        let snap = snapshot(&a);
        assert!(snap.len() < 18000);
        let pic = picture(&snap).unwrap();
        assert_eq!(a.pool.air.len(), pic.air.len());
        for (c, p) in a.pool.cell.iter().zip(pic.cells) {
            assert!((p.height - c.altitude()).abs() <= 1. / 1024.);
        }
        for b in [&data, &snap] {
            for len in [0, 1, 4, 13, 20, b.len() / 2, b.len() - 1] {
                assert!(restore(&b[..len]).is_none());
                assert!(picture(&b[..len]).is_none());
            }
            let mut bad = b.to_vec();
            bad.push(0);
            assert!(restore(&bad).is_none());
            assert!(picture(&bad).is_none());
        }
        let mut bad = data;
        bad[28..32].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(restore(&bad).is_none());
    }
}
