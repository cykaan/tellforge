// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! White lines on the roads, found from the road cells alone (the map has no road lines in it):
//! each road cell's distance to the road's edge is worked out, and the cells along the ridge of
//! that distance are the road's middle. Only roads wide enough for two lanes get lines: a dash of
//! `DASH` metres every `EVERY` metres down the middle, a solid line along each edge, and a zebra
//! crossing a little before each junction.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// How long a dash is and how far one is from the next (metres).
pub const DASH: f32 = 1.5;
pub const EVERY: f32 = 3.5;
/// A road gets a middle line when its middle is this far from both edges (metres).
pub const WIDE: f32 = 2.5;
/// How wide a line is (metres).
pub const LINE: f32 = 0.14;
/// The edge lines and the crossings' stripes stop this far in from the road's edge (metres).
pub const KERB: f32 = 0.35;
/// A crossing comes this far before a junction, the stripes `ZEBRA` long, `STRIPE` wide, one
/// every `STRIPES` (metres).
pub const AHEAD: f32 = 3.0;
pub const ZEBRA: f32 = 3.0;
pub const STRIPE: f32 = 0.5;
pub const STRIPES: f32 = 1.0;
/// The road ahead opens into a junction when it is this much wider than here (metres).
pub const JUNCTION: f32 = 4.0;
/// Two crossings are at least this far apart; no dash within `CLEAR` of a crossing (metres).
pub const APART: f32 = 6.0;
pub const CLEAR: f32 = 2.5;
/// At most this many lines in all.
pub const MOST: usize = 6000;

/// The lines on the road cells of `ground` that `road` (one bit per cell) says are road: the
/// dashes down the middle, the solid lines along the edges and the zebra crossings, each a flat
/// white box a few centimetres over the road. At most `MOST` in all.
pub fn lines(ground: &NavGrid, road: &[u8]) -> Vec<Mat4> {
    let r = Reach::of(ground, road);
    let middles = r.middles();
    let walks = r.crossings(&middles);
    let mut out = r.zebras(&walks);
    // No dashes over a crossing or in the junction past it.
    out.extend(r.dashes(&middles).into_iter().filter(|m| {
        walks
            .iter()
            .all(|w| w.at.distance(m.w_axis.truncate()) > CLEAR)
    }));
    out.extend(r.edges());
    out.truncate(MOST);
    out
}

/// The dashes down the middle of the wide roads only.
pub fn dashes(ground: &NavGrid, road: &[u8]) -> Vec<Mat4> {
    let r = Reach::of(ground, road);
    let mut out = r.dashes(&r.middles());
    out.truncate(MOST);
    out
}

/// How far each cell of the ground is from the edge of its road.
struct Reach<'a> {
    ground: &'a NavGrid,
    /// In cells; 0 off the road.
    d: Vec<f32>,
}

/// A cell down the middle of a wide road: where, which way the road runs and which way across.
struct Middle {
    x: i64,
    z: i64,
    along: (i64, i64),
    across: (i64, i64),
}

/// A zebra crossing: its middle, which way the road runs and how far it reaches to each side
/// (metres, across).
struct Walk {
    at: Vec3,
    way: Vec3,
    side: Vec3,
    reach: [f32; 2],
}

const DIRS: [(i64, i64); 4] = [(1, 0), (1, 1), (0, 1), (-1, 1)];

impl<'a> Reach<'a> {
    fn of(ground: &'a NavGrid, road: &[u8]) -> Reach<'a> {
        let (w, h) = (ground.w, ground.h);
        // A tree or a lamp standing on the road leaves it road (no lines round it).
        let is_road = |i: usize| road.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
        // Distance to the nearest cell that is not road, in cells (two passes, 1 and √2 steps).
        let far = 1e6f32;
        let mut d: Vec<f32> = (0..w * h)
            .map(|i| if is_road(i) { far } else { 0.0 })
            .collect();
        let at = |x: i64, z: i64| {
            (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
                .then(|| z as usize * w + x as usize)
        };
        let steps = [
            (-1, 0, 1.0),
            (0, -1, 1.0),
            (-1, -1, std::f32::consts::SQRT_2),
            (1, -1, std::f32::consts::SQRT_2),
        ];
        for z in 0..h as i64 {
            for x in 0..w as i64 {
                let i = at(x, z).unwrap();
                if d[i] == 0.0 {
                    continue;
                }
                for (dx, dz, c) in steps {
                    // Off the map counts as the edge.
                    let n = at(x + dx, z + dz).map_or(0.0, |j| d[j]);
                    d[i] = d[i].min(n + c);
                }
            }
        }
        for z in (0..h as i64).rev() {
            for x in (0..w as i64).rev() {
                let i = at(x, z).unwrap();
                if d[i] == 0.0 {
                    continue;
                }
                for (dx, dz, c) in steps {
                    let n = at(x - dx, z - dz).map_or(0.0, |j| d[j]);
                    d[i] = d[i].min(n + c);
                }
            }
        }
        Reach { ground, d }
    }

    fn at(&self, x: i64, z: i64) -> Option<usize> {
        let (w, h) = (self.ground.w, self.ground.h);
        (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
            .then(|| z as usize * w + x as usize)
    }

    fn get(&self, x: i64, z: i64) -> f32 {
        self.at(x, z).map_or(0.0, |j| self.d[j])
    }

    /// The point over the road at a cell's middle.
    fn point(&self, x: i64, z: i64) -> Vec3 {
        let p = self.ground.centre(self.at(x, z).unwrap());
        let y = self.ground.height_at(p).unwrap_or(0.0);
        Vec3::new(p[0], y + 0.04, p[1])
    }

    /// The cells down the middle of the wide roads.
    fn middles(&self) -> Vec<Middle> {
        let wide = WIDE / self.ground.cell;
        let mut out = Vec::new();
        for z in 0..self.ground.h as i64 {
            for x in 0..self.ground.w as i64 {
                let here = self.get(x, z);
                if here < wide {
                    continue;
                }
                // Along the road the distance stays; across it, it falls on both sides.
                let (along, _) = DIRS
                    .iter()
                    .map(|&(dx, dz)| {
                        (
                            (dx, dz),
                            self.get(x + dx, z + dz) + self.get(x - dx, z - dz),
                        )
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let across = (-along.1, along.0);
                if self.get(x + across.0, z + across.1) > here
                    || self.get(x - across.0, z - across.1) > here
                {
                    continue;
                }
                // Of two middle cells side by side (an even width), the one on the lower side.
                if self.get(x + across.0, z + across.1) == here && (across.0 + across.1 * 3) > 0 {
                    continue;
                }
                out.push(Middle {
                    x,
                    z,
                    along,
                    across,
                });
            }
        }
        out
    }

    fn dashes(&self, middles: &[Middle]) -> Vec<Mat4> {
        let mut out = Vec::new();
        for m in middles {
            let p = self.point(m.x, m.z);
            let way = Vec3::new(m.along.0 as f32, 0.0, m.along.1 as f32).normalize();
            // Dashed: where along the road this cell is, in steps of `EVERY`.
            let s = (p.x * way.x + p.z * way.z) / EVERY;
            let step = self.ground.cell * (m.along.0.abs() + m.along.1.abs()) as f32 / EVERY;
            // The first cell in each stretch (a hair under one cell, so one cell, not two).
            if s.rem_euclid(1.0) >= step * 0.999 {
                continue;
            }
            out.push(flat(p, way, DASH, LINE));
        }
        out
    }

    /// How many road cells there are from (x, z) going `dir`, not counting it.
    fn run(&self, x: i64, z: i64, dir: (i64, i64)) -> i64 {
        let mut n = 0;
        while n < 200 && self.get(x + dir.0 * (n + 1), z + dir.1 * (n + 1)) > 0.0 {
            n += 1;
        }
        n
    }

    /// The crossings: on each wide road, `AHEAD` metres before it opens into a junction (the
    /// road across gets much wider than the road here), at most one in `APART` metres.
    fn crossings(&self, middles: &[Middle]) -> Vec<Walk> {
        let mut out: Vec<Walk> = Vec::new();
        for m in middles {
            let step =
                self.ground.cell * ((m.along.0 * m.along.0 + m.along.1 * m.along.1) as f32).sqrt();
            let side = |x, z| self.run(x, z, m.across) + self.run(x, z, (-m.across.0, -m.across.1));
            let width = side(m.x, m.z);
            let opens = width + (JUNCTION / step).ceil() as i64;
            for sign in [1i64, -1] {
                let ahead = (1..=(2.0 * AHEAD / step).ceil() as i64).find(|&k| {
                    let (x, z) = (m.x + sign * k * m.along.0, m.z + sign * k * m.along.1);
                    self.get(x, z) > 0.0 && side(x, z) >= opens
                });
                let Some(k) = ahead else { continue };
                let gap = k as f32 * step;
                if !(AHEAD..AHEAD + step).contains(&gap) {
                    continue;
                }
                let at = self.point(m.x, m.z);
                if out.iter().any(|w| w.at.distance(at) < APART) {
                    continue;
                }
                let way = Vec3::new(m.along.0 as f32, 0.0, m.along.1 as f32).normalize();
                let side_way = Vec3::new(m.across.0 as f32, 0.0, m.across.1 as f32).normalize();
                let across_step = self.ground.cell
                    * ((m.across.0 * m.across.0 + m.across.1 * m.across.1) as f32).sqrt();
                let reach = [
                    (self.run(m.x, m.z, m.across) as f32 + 0.5) * across_step,
                    (self.run(m.x, m.z, (-m.across.0, -m.across.1)) as f32 + 0.5) * across_step,
                ];
                out.push(Walk {
                    at,
                    way,
                    side: side_way,
                    reach,
                });
            }
        }
        out
    }

    /// The stripes of the crossings: `STRIPE` wide, every `STRIPES` metres across the road,
    /// `ZEBRA` long, not quite to its edges.
    fn zebras(&self, walks: &[Walk]) -> Vec<Mat4> {
        let mut out = Vec::new();
        for w in walks {
            let mut t = -w.reach[1] + KERB + STRIPE * 0.5;
            while t <= w.reach[0] - KERB - STRIPE * 0.5 {
                let p = w.at + w.side * t;
                let y = self.ground.height_at([p.x, p.z]).map_or(p.y, |y| y + 0.04);
                out.push(flat(Vec3::new(p.x, y, p.z), w.way, ZEBRA, STRIPE));
                t += STRIPES;
            }
        }
        out
    }

    /// The way into the road from an edge cell, as a step to a neighbour (where the distance to
    /// the edge grows); none where it does not grow clearly one way.
    fn inward(&self, x: i64, z: i64) -> Option<(i64, i64)> {
        let g = Vec3::new(
            self.get(x + 1, z) - self.get(x - 1, z),
            0.0,
            self.get(x, z + 1) - self.get(x, z - 1),
        );
        if g.length() < 0.5 {
            return None;
        }
        let g = g.normalize();
        // Straight along an axis or across at 45°, nothing in between.
        let (ix, iz) = (g.x.round() as i64, g.z.round() as i64);
        let clean = Vec3::new(ix as f32, 0.0, iz as f32).normalize().dot(g) > 0.97;
        clean.then_some((ix, iz))
    }

    /// The solid lines along both edges of the wide roads, `KERB` metres in from the edge.
    fn edges(&self) -> Vec<Mat4> {
        let wide = WIDE / self.ground.cell;
        let mut out = Vec::new();
        for z in 0..self.ground.h as i64 {
            for x in 0..self.ground.w as i64 {
                let here = self.get(x, z);
                // The road's outermost cells.
                if here == 0.0 || here > 1.5 {
                    continue;
                }
                // Inwards: the way the distance grows; only where the edge runs straight (the
                // cells on either side along it are edge cells facing the same way), not round
                // corners.
                let Some(inward) = self.inward(x, z) else {
                    continue;
                };
                let along = (-inward.1, inward.0);
                if [1, -1].iter().any(|&s| {
                    let (ax, az) = (x + along.0 * s, z + along.1 * s);
                    let d = self.get(ax, az);
                    d == 0.0 || d > 1.5 || self.inward(ax, az) != Some(inward)
                }) {
                    continue;
                }
                let into = Vec3::new(inward.0 as f32, 0.0, inward.1 as f32).normalize();
                // Only on wide roads: the middle, a little way in, is far enough from the edge.
                let reach = (wide * 1.5).ceil() as i64 + 1;
                let deep = (1..=reach)
                    .map(|k| self.get(x + inward.0 * k, z + inward.1 * k))
                    .fold(0.0f32, f32::max);
                if deep < wide {
                    continue;
                }
                let way = Vec3::new(-into.z, 0.0, into.x);
                let step = self.ground.cell * (into.x.abs() + into.z.abs());
                // The cell's middle is half a cell in from the edge.
                let p = self.point(x, z) - into * (self.ground.cell * 0.5 - KERB);
                out.push(flat(p, way, step * 1.02, LINE));
            }
        }
        out
    }
}

/// A flat white box at `p`, `long` metres along `way` and `wide` across.
fn flat(p: Vec3, way: Vec3, long: f32, wide: f32) -> Mat4 {
    let yaw = way.z.atan2(way.x);
    Mat4::from_scale_rotation_translation(
        Vec3::new(long, 0.02, wide),
        Quat::from_rotation_y(-yaw),
        p,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground 60 × 40 m with a road 8 m wide along X (z 16..24) and a lane 3 m wide along Z
    /// (x 40..43).
    fn grid() -> (NavGrid, Vec<u8>) {
        let (w, h) = (60usize, 40usize);
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.3,
            heights: vec![0.0; w * h],
        };
        let mut bits = vec![0u8; (w * h).div_ceil(8)];
        for z in 0..h {
            for x in 0..w {
                if (16..24).contains(&z) || (40..43).contains(&x) {
                    let i = z * w + x;
                    bits[i / 8] |= 1 << (i % 8);
                }
            }
        }
        (g, bits)
    }

    #[test]
    fn a_wide_road_gets_a_dashed_middle_line() {
        let (g, bits) = grid();
        let d = dashes(&g, &bits);
        // On the wide road, away from its ends and the crossing: down its middle (z = 20), one
        // dash every 3 to 4 m, along X.
        let mut xs: Vec<f32> = d
            .iter()
            .filter(|m| (8.0..36.0).contains(&m.w_axis.x) && (m.w_axis.z - 20.0).abs() < 3.0)
            .map(|m| {
                assert!(
                    (m.w_axis.z - 20.0).abs() < 0.6 && m.x_axis.x.abs() > 1.0,
                    "{m:?}"
                );
                m.w_axis.x
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!((7..=9).contains(&xs.len()), "{xs:?}");
        for p in xs.windows(2) {
            assert!(p[1] - p[0] > 2.9 && p[1] - p[0] < 4.1, "{xs:?}");
        }
        // The narrow lane gets none (away from where it crosses the road).
        assert!(
            !d.iter().any(
                |m| (m.w_axis.x - 41.5).abs() < 2.0 && (m.w_axis.z < 12.0 || m.w_axis.z > 28.0)
            )
        );
    }

    #[test]
    fn wide_roads_get_edge_lines_and_crossings_before_junctions() {
        let (g, bits) = grid();
        let all = lines(&g, &bits);
        let flat_way = |m: &Mat4| m.x_axis.truncate().normalize();
        // Edge lines: solid along both edges of the wide road (cells z 16..24 are road, so its
        // edges are half a cell out, at 15.5 and 23.5), a little in from them, along X, broken
        // where the lane crosses.
        for edge in [15.5 + KERB, 23.5 - KERB] {
            let mut xs: Vec<f32> = all
                .iter()
                .filter(|m| (m.w_axis.z - edge).abs() < 0.05 && flat_way(m).x.abs() > 0.99)
                .map(|m| m.w_axis.x)
                .collect();
            xs.sort_by(f32::total_cmp);
            assert!(xs.len() > 40, "{edge} {xs:?}");
            assert!(!xs.iter().any(|x| (40.0..43.0).contains(x)), "{xs:?}");
            for p in xs.windows(2).filter(|p| p[1] < 39.0 || p[0] > 43.0) {
                assert!(p[1] - p[0] < 1.1, "{xs:?}");
            }
        }
        // None along the narrow lane, away from the road.
        assert!(!all.iter().any(
            |m| (36.0..47.0).contains(&m.w_axis.x) && (m.w_axis.z < 12.0 || m.w_axis.z > 28.0)
        ));
        // Crossings: on the road a few metres each side of the lane, stripes along the road,
        // across it from edge to edge (not quite), one every metre.
        for x in [40.0 - AHEAD, 42.0 + AHEAD] {
            let mut zs: Vec<f32> = all
                .iter()
                .filter(|m| (m.w_axis.x - x).abs() < 1.1 && m.z_axis.length() > STRIPE * 0.9)
                .map(|m| {
                    assert!((m.x_axis.length() - ZEBRA).abs() < 0.01, "{m:?}");
                    m.w_axis.z
                })
                .collect();
            zs.sort_by(f32::total_cmp);
            assert!((6..=8).contains(&zs.len()), "{x} {zs:?}");
            assert!(
                zs[0] > 15.5 + KERB && *zs.last().unwrap() < 23.5 - KERB,
                "{zs:?}"
            );
        }
        let walks = all
            .iter()
            .filter(|m| m.z_axis.length() > STRIPE * 0.9)
            .count();
        assert!((12..=16).contains(&walks), "{walks}");
        // No dash on a crossing.
        assert!(!all.iter().any(|m| m.z_axis.length() < 0.2
            && (m.x_axis.length() - DASH).abs() < 0.01
            && (m.w_axis.x - 36.5).abs() < 1.5));
    }
}
