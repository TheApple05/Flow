//! A packet fixes which columns meet, the ordering of each spill and
//! the previous position of each jet. Heights still change every draw.
use super::super::{Pos, codec::Spill};
use super::{Frame, LANES, Rim, TRACK, lerp};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
struct Level {
    start: [f32; 2],
    end: [f32; 2],
}

#[derive(Default)]
struct Corner {
    at: Pos,
    neighbours: [Level; 4],
    count: usize,
}

impl Corner {
    fn at(&self, alpha: f32) -> Rim {
        let [x, y, z] = self.at;
        let mut height = 0.;
        let mut air = 0.;
        for value in &self.neighbours[..self.count] {
            height += lerp(value.start[0], value.end[0], alpha).max(y as f32 + 0.006);
            air += lerp(value.start[1], value.end[1], alpha);
        }
        Rim {
            point: [x as f32, height / self.count as f32, z as f32],
            air: air / self.count as f32,
        }
    }
}

pub(super) struct Tile {
    cell: Pos,
    pub corners: [usize; 4],
    pub inside: [bool; 4],
}

#[derive(Default)]
pub(super) struct Layout {
    corners: Vec<Corner>,
    pub tiles: Vec<Tile>,
    pub trails: Vec<(Spill, u16, usize)>,
    pub previous: Vec<Option<[f32; 3]>>,
}

impl Frame {
    pub(super) fn layout(&self) -> &Layout {
        self.layout.get_or_init(|| {
            let mut plan = Layout::default();
            let mut indices = BTreeMap::new();
            let cells = &self.now.ledges;
            plan.tiles.reserve(cells.len());
            // BTreeMap key order adds neighbours in exactly the same x, z
            // order as a four-column lookup, even at a diagonal contact.
            for (&cell, sample) in cells {
                let [x, y, z] = cell;
                let old = self.prev.as_ref().and_then(|f| f.ledges.get(&cell));
                let level = Level {
                    start: old.map_or([y as f32, 0.], |c| [c.height, c.foam]),
                    end: [sample.height, sample.foam],
                };
                let corners = [[x, z], [x, z + 1], [x + 1, z + 1], [x + 1, z]].map(|[u, v]| {
                    let at = [u, y, v];
                    let index = *indices.entry(at).or_insert_with(|| {
                        plan.corners.push(Corner {
                            at,
                            ..Default::default()
                        });
                        plan.corners.len() - 1
                    });
                    let p = &mut plan.corners[index];
                    p.neighbours[p.count] = level;
                    p.count += 1;
                    index
                });
                plan.tiles.push(Tile {
                    cell,
                    corners,
                    inside: Spill::DIR.map(|[dx, dz]| cells.contains_key(&[x + dx, y, z + dz])),
                });
            }
            for (i, b) in self.now.air.iter().enumerate() {
                if let Some(key) = b.spill {
                    plan.trails.push((key, b.age, i));
                }
            }
            plan.trails.sort_unstable();
            if let Some(prev) = &self.prev {
                for b in &prev.air {
                    if usize::from(b.lane) < LANES && usize::from(b.age) < TRACK {
                        if plan.previous.is_empty() {
                            plan.previous.resize(TRACK * LANES, None);
                        }
                        plan.previous[usize::from(b.lane) * TRACK + usize::from(b.age)] =
                            Some(b.pos);
                    }
                }
            }
            plan
        })
    }

    pub(super) fn ledge_top(&self, cell: Pos, alpha: f32) -> Option<[Rim; 4]> {
        let plan = self.layout();
        let key = plan.tiles.binary_search_by_key(&cell, |t| t.cell).ok()?;
        Some(plan.tiles[key].corners.map(|i| plan.corners[i].at(alpha)))
    }
}

impl Layout {
    pub(super) fn sample(&self, alpha: f32, tops: &mut Vec<Rim>) {
        tops.clear();
        tops.extend(self.corners.iter().map(|p| p.at(alpha)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Sample, tests::water_scene};
    use super::*;

    #[test]
    fn sparse_shelves_share_only_their_own_height_and_keep_their_foam() {
        let (mut f, _) = water_scene();
        for x in 0..7 {
            for y in [7, 38] {
                for z in 0..6 {
                    if (x * 17 + z * 13 + y) % 4 == 0 {
                        continue;
                    }
                    let sample = Sample {
                        height: y as f32 + (x + z + 1) as f32 * 0.046,
                        foam: (5 * x + z) as f32 * 0.011,
                        ..Default::default()
                    };
                    let key = [x, y, z];
                    if (x + z) % 3 == 0 {
                        f.prev.as_mut().unwrap().ledges.insert(
                            key,
                            Sample {
                                height: y as f32 + 0.83,
                                foam: 0.67,
                                ..Default::default()
                            },
                        );
                    }
                    f.now.ledges.insert(key, sample);
                }
            }
        }
        let layout = f.layout();
        let mut tops = Vec::new();
        for n in 0..=16 {
            let t = n as f32 / 16.;
            layout.sample(t, &mut tops);
            for tile in &layout.tiles {
                let [x, y, z] = tile.cell;
                for (a, [u, v]) in [[x, z], [x, z + 1], [x + 1, z + 1], [x + 1, z]]
                    .into_iter()
                    .enumerate()
                {
                    let mut count = 0.;
                    let mut sum = [0.; 2];
                    for i in [u - 1, u] {
                        for j in [v - 1, v] {
                            let key = [i, y, j];
                            if let Some(c) = f.now.ledges.get(&key) {
                                let old = f.prev.as_ref().unwrap().ledges.get(&key);
                                sum[0] += lerp(old.map_or(y as f32, |b| b.height), c.height, t)
                                    .max(y as f32 + 0.006);
                                sum[1] += lerp(old.map_or(0., |b| b.foam), c.foam, t);
                                count += 1.;
                            }
                        }
                    }
                    let rim = tops[tile.corners[a]];
                    assert_eq!(rim.point, [u as f32, sum[0] / count, v as f32]);
                    assert_eq!(rim.air, sum[1] / count);
                    let eye = f.ledge_top(tile.cell, t).unwrap()[a];
                    assert_eq!(eye.point, rim.point);
                    assert_eq!(eye.air, rim.air);
                }
            }
        }
        assert!(f.ledge_top([0, 8, 0], 1.).is_none());
    }
}
