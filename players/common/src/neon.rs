// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Neon signs on a town's buildings, for a game told with "neon": tall ones standing out from the
//! walls over the pavement and boards along them, each with made-up characters (no real writing)
//! in a bright colour. They glow at night, light the street near them and shine in its wet road.

use glam::Vec3;
use rr_format::{MapMesh, material};
use rr_nav::NavGrid;

/// How many signs light their surroundings at once.
pub const LIT: usize = 12;
/// At most this many signs in a town, and how far apart they hang at least, metres.
const MOST: usize = 420;
const APART: f32 = 4.0;
/// The colours, above 1 so they glow.
const COLOURS: [[f32; 3]; 7] = [
    [3.0, 0.22, 1.5],
    [0.2, 2.1, 3.0],
    [3.0, 0.85, 0.12],
    [3.0, 0.2, 0.18],
    [0.25, 2.7, 0.85],
    [1.5, 0.45, 3.0],
    [2.6, 2.4, 2.1],
];

/// The signs of a town.
#[derive(Default)]
pub struct Neon {
    /// All of them as one mesh (position, normal, colour).
    pub mesh: Vec<f32>,
    /// The middle of each and its colour.
    pub lights: Vec<([f32; 3], [f32; 3])>,
}

struct Rand(u32);
impl Rand {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// A box in the sign's own directions: `mid` from `o`, `size` along right, up and out.
fn slab(v: &mut Vec<f32>, o: Vec3, axes: [Vec3; 3], mid: Vec3, size: Vec3, colour: [f32; 3]) {
    let turn = |p: Vec3| axes[0] * p.x + axes[1] * p.y + axes[2] * p.z;
    for c in crate::effects::cube(colour).as_chunks::<9>().0 {
        v.extend((o + turn(Vec3::new(c[0], c[1], c[2]) * size + mid)).to_array());
        v.extend(turn(Vec3::new(c[3], c[4], c[5])).to_array());
        v.extend_from_slice(&c[6..9]);
    }
}

/// A made-up character `size` across: a few strokes, level and upright, on both faces of a sign
/// `thick` metres thick.
#[allow(clippy::too_many_arguments)]
fn glyph(
    v: &mut Vec<f32>,
    r: &mut Rand,
    o: Vec3,
    axes: [Vec3; 3],
    mid: Vec3,
    size: f32,
    thick: f32,
    colour: [f32; 3],
) {
    let w = size * 0.11;
    let mut stroke = |x: f32, y: f32, l: f32, h: f32| {
        slab(
            v,
            o,
            axes,
            mid + Vec3::new(x, y, 0.0) * size,
            Vec3::new(l, h, thick + 0.06),
            colour,
        );
    };
    let long = |r: &mut Rand| size * (0.45 + 0.4 * r.next());
    for y in [0.36, 0.05, -0.33] {
        if r.next() < 0.8 {
            stroke(0.0, y, long(r), w);
        }
    }
    let x = (r.next() - 0.5) * 0.5;
    stroke(x, 0.0, w, long(r));
    if r.next() < 0.6 {
        stroke(-x * 0.8 - 0.12, -0.14, w, size * 0.4);
    }
}

impl Neon {
    /// Signs for the walls of `map` that look out over ground people can walk on.
    pub fn of(map: &MapMesh, ground: &NavGrid) -> Neon {
        let mut out = Neon::default();
        let mut r = Rand(0x4e30);
        let mut hung: Vec<Vec3> = Vec::new();
        // The walls: each upright triangle's level edge, its length and how high it goes.
        let mut walls: Vec<(f32, Vec3, Vec3, f32)> = Vec::new();
        for g in &map.groups {
            if !matches!(g.material, material::WALL | material::STONE) {
                continue;
            }
            for t in map.indices.as_chunks::<3>().0 {
                if t[0] < g.first || t[0] >= g.first + g.count {
                    continue;
                }
                let p = t.map(|i| Vec3::from(map.positions[i as usize]));
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let low = p.iter().map(|q| q.y).fold(f32::MAX, f32::min);
                let high = p.iter().map(|q| q.y).fold(f32::MIN, f32::max);
                if n.y.abs() > 0.1 || high - low < 7.0 {
                    continue;
                }
                for k in 0..3 {
                    let (a, b) = (p[k], p[(k + 1) % 3]);
                    if (a.y - low).abs() < 0.05 && (b.y - low).abs() < 0.05 && a.distance(b) > 3.5 {
                        walls.push((r.next(), a, b, high - low));
                    }
                }
            }
        }
        walls.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, a, b, high) in walls {
            let along = (b - a).normalize_or_zero();
            let long = a.distance(b);
            for k in 0..((long / 6.5).ceil() as usize).min(6) {
                if hung.len() >= MOST {
                    return out;
                }
                let at = a + along * long * (k as f32 + 0.2 + 0.6 * r.next()) / (long / 6.5).ceil();
                // Outwards: the side people can walk on.
                let side = Vec3::new(-along.z, 0.0, along.x);
                let open = |s: Vec3| {
                    let q = at + s * 2.5;
                    ground
                        .cell_of([q.x, q.z])
                        .filter(|c| ground.walkable(*c))
                        .and_then(|_| ground.height_at([q.x, q.z]))
                };
                let (out_, floor) = match (open(side), open(-side)) {
                    (Some(y), None) => (side, y),
                    (None, Some(y)) => (-side, y),
                    _ => continue,
                };
                let o = Vec3::new(at.x, floor, at.z);
                if hung.iter().any(|h| h.distance(o) < APART) {
                    continue;
                }
                hung.push(o);
                out.sign(&mut r, o, along, out_, high, long);
            }
        }
        out
    }

    /// One sign on a wall `high` metres high and `long` long, over the ground at `o`.
    fn sign(&mut self, r: &mut Rand, o: Vec3, along: Vec3, face: Vec3, high: f32, long: f32) {
        const DARK: [f32; 3] = [0.03, 0.03, 0.04];
        let pick = |r: &mut Rand| COLOURS[(r.next() * COLOURS.len() as f32) as usize % 7];
        let (c, mut c2) = (pick(r), pick(r));
        if c2 == c {
            c2 = COLOURS[6];
        }
        let v = &mut self.mesh;
        let mid = if r.next() < 0.68 {
            // Standing out from the wall: characters one over another, seen from along the street.
            let n = (2.0 + r.next() * 3.9).min(((high - 3.6) / 1.25).max(2.0)) as usize;
            let size = 0.95 + 0.35 * r.next();
            let tall = n as f32 * size * 1.12 + 0.3;
            let axes = [face, Vec3::Y, along];
            let mid = Vec3::new(size * 0.5 + 0.45, 3.4 + tall / 2.0, 0.0);
            slab(v, o, axes, mid, Vec3::new(size + 0.3, tall, 0.22), DARK);
            // A bright edge all round.
            for s in [-1.0f32, 1.0] {
                let e = mid + Vec3::new(s * (size + 0.3) / 2.0, 0.0, 0.0);
                slab(v, o, axes, e, Vec3::new(0.07, tall, 0.27), c2);
                let e = mid + Vec3::new(0.0, s * tall / 2.0, 0.0);
                slab(v, o, axes, e, Vec3::new(size + 0.37, 0.07, 0.27), c2);
            }
            for k in 0..n {
                let y = mid.y + ((n as f32 - 1.0) / 2.0 - k as f32) * size * 1.12;
                glyph(v, r, o, axes, Vec3::new(mid.x, y, 0.0), size, 0.22, c);
            }
            mid
        } else {
            // Along the wall over a shop: characters side by side, or a lit panel with dark ones.
            let n = ((long * 0.7).min(6.0) / 1.0).max(2.0) as usize;
            let wide = n as f32 + 0.4;
            let axes = [along, Vec3::Y, face];
            let mid = Vec3::new(0.0, 3.6, 0.2);
            let lit = r.next() < 0.4;
            let (back, front) = if lit {
                (c.map(|x| x * 0.55), DARK)
            } else {
                (DARK, c)
            };
            slab(v, o, axes, mid, Vec3::new(wide, 1.15, 0.2), back);
            for k in 0..n {
                let x = k as f32 - (n as f32 - 1.0) / 2.0;
                glyph(v, r, o, axes, Vec3::new(x, mid.y, mid.z), 0.8, 0.2, front);
            }
            for s in [-1.0f32, 1.0] {
                let e = mid + Vec3::new(0.0, s * 0.62, 0.0);
                slab(v, o, axes, e, Vec3::new(wide, 0.06, 0.28), c2);
            }
            Vec3::new(0.0, mid.y, 0.9)
        };
        let axes = if mid.x > 0.0 {
            face * mid.x
        } else {
            face * mid.z
        };
        let at = o + axes + Vec3::Y * mid.y;
        self.lights.push((at.to_array(), c));
    }

    /// How much the signs light something in the air at `p`.
    pub fn light_at(&self, p: Vec3) -> [f32; 3] {
        let mut sum = [0.0; 3];
        for (at, c) in &self.lights {
            let d2 = Vec3::from(*at).distance_squared(p);
            if d2 < 400.0 {
                let k = (1.0 - d2 / 400.0) / (1.0 + d2 * 0.05) * 0.4;
                (0..3).for_each(|i| sum[i] += c[i] * k);
            }
        }
        sum
    }

    /// The `LIT` signs nearest to `focus`: where each is and how strong (0 to 1, the farthest
    /// fading out so none pops on), and its colour. Unused ones are zero.
    pub fn nearest(&self, focus: Vec3) -> ([[f32; 4]; LIT], [[f32; 3]; LIT]) {
        let mut by: Vec<(f32, usize)> = self
            .lights
            .iter()
            .enumerate()
            .map(|(i, l)| (Vec3::from(l.0).distance(focus), i))
            .collect();
        by.sort_by(|a, b| a.0.total_cmp(&b.0));
        let edge = by.get(LIT).map_or(f32::MAX, |b| b.0);
        let (mut at, mut colour) = ([[0.0; 4]; LIT], [[0.0; 3]; LIT]);
        for (k, (d, i)) in by.into_iter().take(LIT).enumerate() {
            let (p, c) = self.lights[i];
            let strong = ((edge - d) / (edge * 0.25).max(8.0)).clamp(0.0, 1.0);
            at[k] = [p[0], p[1], p[2], strong];
            colour[k] = c;
        }
        (at, colour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_hang_over_the_street_not_inside_the_building() {
        // One wall 30 m long and 15 m high along x at z = 20; people walk where z > 20.
        let map = MapMesh {
            positions: vec![
                [5.0, 0.0, 20.0],
                [35.0, 0.0, 20.0],
                [35.0, 15.0, 20.0],
                [5.0, 15.0, 20.0],
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            groups: vec![rr_format::Group {
                first: 0,
                count: 4,
                color: [0.5; 3],
                material: material::WALL,
            }],
        };
        let (w, h) = (40, 40);
        let mut g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights: vec![0.0; w * h],
        };
        g.heights[..21 * w].fill(f32::NAN);
        let n = Neon::of(&map, &g);
        assert!(n.lights.len() >= 2, "{}", n.lights.len());
        assert_eq!(n.mesh.len() % 9, 0);
        for (p, c) in &n.lights {
            assert!(
                p[2] > 20.0 && p[1] > 3.0 && p[0] > 5.0 && p[0] < 35.0,
                "{p:?}"
            );
            assert!(c.iter().any(|x| *x > 1.0), "it glows");
        }
        let (at, _) = n.nearest(Vec3::new(20.0, 0.0, 25.0));
        assert_eq!(
            at.iter().filter(|a| a[3] > 0.0).count(),
            n.lights.len().min(LIT)
        );
        // The same every time.
        assert_eq!(Neon::of(&map, &g).mesh, n.mesh);
    }
}
