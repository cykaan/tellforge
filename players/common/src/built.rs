// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Things built in the editor on top of the map: walls and houses, each a box. The page keeps them
//! as numbers, seven for each piece: kind, the first point (x, ground height, z), the second
//! point (x, z), and the height.
//!
//! A wall goes from the first point to the second, and so does a road (painted on the ground, not
//! in the way); a house fills the rectangle between them; a hill rises round the first point, as
//! far out as the second, and the ground is lifted under it so it can be walked up. A tree or a
//! rock stands at the first point (one tap), the height its size. A pond is water round the first
//! point as far out as the second; a river runs from the first point to the second. No one walks
//! into water, except over a road laid across it (a bridge). A pit sinks round the first point as
//! far out as the second: the ground is lowered under it, and the players hide the map's ground
//! over it (see `pit_lids`).

use glam::{Mat4, Quat, Vec3};

/// How thick a wall is, metres.
pub const THICK: f32 = 0.6;
/// The colours: a wall of grey stone, a house of warm plaster.
pub const WALL: [f32; 3] = [0.56, 0.54, 0.5];
pub const HOUSE: [f32; 3] = [0.82, 0.66, 0.48];
/// A road: dark asphalt, this wide (metres) and this thick (it lies just over the ground).
pub const ROAD: [f32; 3] = [0.2, 0.2, 0.22];
pub const ROAD_WIDTH: f32 = 6.0;
const ROAD_THICK: f32 = 0.06;
/// How many numbers one hill's mesh has (see `shape_mesh`).
pub const HILL_FLOATS: usize = 10 * 28 * 6 * 9;
/// The most numbers the players keep for the meshes of hills, trees and rocks together (a whole
/// number of triangles).
pub const SHAPE_FLOATS: usize = 27 * 40_000;
/// A tree's bark and leaves, a rock's stone.
pub const BARK: [f32; 3] = [0.42, 0.29, 0.18];
pub const LEAVES: [f32; 3] = [0.1, 0.3, 0.1];
pub const STONE: [f32; 3] = [0.5, 0.49, 0.46];
/// A barrel's red, its bands and lid, and how wide it is (half, metres).
pub const BARREL: [f32; 3] = [0.62, 0.09, 0.06];
const BARREL_BAND: [f32; 3] = [0.2, 0.05, 0.04];
const BARREL_LID: [f32; 3] = [0.75, 0.6, 0.1];
pub const BARREL_R: f32 = 0.4;
/// Street furniture's colours: iron, wood, an awning's red, fruit, a fence's white, a bin's
/// green.
const IRON: [f32; 3] = [0.16, 0.17, 0.18];
const BENCH: [f32; 3] = [0.55, 0.36, 0.18];
const AWNING: [f32; 3] = [0.78, 0.12, 0.1];
const FRUIT: [[f32; 3]; 4] = [
    [0.9, 0.45, 0.05],
    [0.75, 0.1, 0.1],
    [0.95, 0.85, 0.2],
    [0.3, 0.65, 0.15],
];
const FENCE: [f32; 3] = [0.9, 0.88, 0.82];
const BIN: [f32; 3] = [0.15, 0.4, 0.22];
/// Water, and how wide a river is (metres).
pub const WATER: [f32; 3] = [0.16, 0.36, 0.55];
pub const RIVER_WIDTH: f32 = 8.0;
/// A hill's grass.
pub const HILL: [f32; 3] = [0.33, 0.52, 0.26];
/// A hill is at most this steep: its height to its radius (gentle enough to walk up).
pub const STEEPEST: f32 = 0.25;
/// Every kind drawn as a cube, in the order the players keep their meshes.
pub const KINDS: [(Kind, [f32; 3]); 3] =
    [(Kind::Wall, WALL), (Kind::House, HOUSE), (Kind::Road, ROAD)];
/// A house is at least this wide each way, metres.
const LEAST: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wall,
    House,
    Road,
    Hill,
    Tree,
    Rock,
    Pond,
    River,
    Pit,
    /// A barrel that blows up: shot, run into or near another blast.
    Barrel,
    /// Street furniture, one tap each, facing the way from `a` to `b`: a bench, a market stall,
    /// a litter bin.
    Bench,
    Stall,
    /// A low fence, two taps like a wall (a car breaks through it).
    Fence,
    Bin,
    /// Loose things the character and others knock about (see `props`): a ball, a crate.
    Ball,
    Crate,
    /// A door on hinges (`a` the hinge, `b` the other edge) and a chain hanging from a frame:
    /// they swing (see `props`).
    Door,
    Chain,
    /// Ground laid over the map in a rectangle between the two points (`Cover`, in the height):
    /// grass, earth, sand, paving or a wooden deck. It changes how the ground looks, what a step
    /// on it sounds of, and whether fire creeps over it; it is in no one's way.
    Patch,
}

/// What a `Kind::Patch` lays on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Grass,
    Earth,
    Sand,
    Paving,
    Deck,
}

/// The colours of the covers (the players know paving and decks by them, to draw slabs and
/// planks).
pub const COVERS: [[f32; 3]; 5] = [
    [0.34, 0.53, 0.22],
    [0.42, 0.32, 0.21],
    [0.8, 0.72, 0.5],
    [0.6, 0.58, 0.55],
    [0.5, 0.33, 0.19],
];
/// How high a cover lies over the ground it was laid on (a deck stands up on its frame), metres.
pub const COVER_THICK: f32 = 0.05;
pub const DECK_THICK: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    /// The first point, on the ground.
    pub a: Vec3,
    /// The second point (x, z): at the same ground height as the first.
    pub b: [f32; 2],
    pub height: f32,
}

/// The pieces in `flat` (seven numbers each; a piece of an unknown kind, or not finite, is left
/// out).
pub fn parse(flat: &[f32]) -> Vec<Piece> {
    flat.as_chunks::<7>()
        .0
        .iter()
        .filter(|c| c.iter().all(|v| v.is_finite()))
        .filter_map(|c| {
            let kind = match c[0] as i32 {
                0 => Kind::Wall,
                1 => Kind::House,
                2 => Kind::Road,
                3 => Kind::Hill,
                4 => Kind::Tree,
                5 => Kind::Rock,
                6 => Kind::Pond,
                7 => Kind::River,
                8 => Kind::Pit,
                9 => Kind::Barrel,
                10 => Kind::Bench,
                11 => Kind::Stall,
                12 => Kind::Fence,
                13 => Kind::Bin,
                14 => Kind::Ball,
                15 => Kind::Crate,
                16 => Kind::Door,
                17 => Kind::Chain,
                18 => Kind::Patch,
                _ => return None,
            };
            Some(Piece {
                kind,
                a: Vec3::new(c[1], c[2], c[3]),
                b: [c[4], c[5]],
                height: c[6].clamp(0.5, 60.0),
            })
        })
        .collect()
}

impl Piece {
    /// How the unit cube (centred on the origin) is turned and stretched into this piece.
    pub fn matrix(&self) -> Mat4 {
        let (ax, az) = (self.a.x, self.a.z);
        let (bx, bz) = (self.b[0], self.b[1]);
        let mid = Vec3::new(
            (ax + bx) / 2.0,
            self.a.y + self.height / 2.0,
            (az + bz) / 2.0,
        );
        match self.kind {
            Kind::Wall => {
                let len = (bx - ax).hypot(bz - az).max(THICK);
                // Along +x, turned to point from a to b; a little longer so corners meet.
                let yaw = -(bz - az).atan2(bx - ax);
                Mat4::from_scale_rotation_translation(
                    Vec3::new(len + THICK, self.height, THICK),
                    Quat::from_rotation_y(yaw),
                    mid,
                )
            }
            Kind::Road => {
                let len = (bx - ax).hypot(bz - az).max(0.1);
                let yaw = -(bz - az).atan2(bx - ax);
                Mat4::from_scale_rotation_translation(
                    Vec3::new(len + ROAD_WIDTH, ROAD_THICK, ROAD_WIDTH),
                    Quat::from_rotation_y(yaw),
                    Vec3::new(mid.x, self.a.y + 0.02, mid.z),
                )
            }
            // Hills, trees and rocks are meshes of their own (see `shape_mesh`); no matrix.
            Kind::Hill
            | Kind::Tree
            | Kind::Rock
            | Kind::Pond
            | Kind::River
            | Kind::Pit
            | Kind::Barrel
            | Kind::Bench
            | Kind::Stall
            | Kind::Fence
            | Kind::Bin
            | Kind::Ball
            | Kind::Crate
            | Kind::Door
            | Kind::Chain
            | Kind::Patch => Mat4::IDENTITY,
            Kind::House => Mat4::from_scale_rotation_translation(
                Vec3::new(
                    (bx - ax).abs().max(LEAST),
                    self.height,
                    (bz - az).abs().max(LEAST),
                ),
                Quat::IDENTITY,
                mid,
            ),
        }
    }

    /// How near `p` (x, z) is to this wall's face, metres (0 inside it); none for other kinds.
    pub fn wall_gap(&self, p: [f32; 2]) -> Option<f32> {
        matches!(self.kind, Kind::Wall | Kind::Fence).then(|| {
            let (a, b) = ([self.a.x, self.a.z], self.b);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let len2 = (dx * dx + dz * dz).max(1e-6);
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / len2).clamp(0.0, 1.0);
            let near = [a[0] + dx * t, a[1] + dz * t];
            ((p[0] - near[0]).hypot(p[1] - near[1]) - THICK / 2.0).max(0.0)
        })
    }

    /// The wall (or fence) of `built` nearest `at` (x, z), if one is within a metre of it.
    pub fn wall_at(built: &[Piece], at: [f32; 2]) -> Option<usize> {
        built
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.wall_gap(at).map(|g| (i, g)))
            .filter(|w| w.1 < 1.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|w| w.0)
    }

    /// This wall with a hole `gap` metres wide broken through it where it is nearest `at`: what
    /// is left of it (none, one or two walls), and the middle of the hole.
    pub fn broken(&self, at: [f32; 2], gap: f32) -> (Vec<Piece>, [f32; 2]) {
        let (a, b) = ([self.a.x, self.a.z], self.b);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dz).max(1e-3);
        let (ux, uz) = (dx / len, dz / len);
        let t = ((at[0] - a[0]) * ux + (at[1] - a[1]) * uz).clamp(0.0, len);
        let mid = [a[0] + ux * t, a[1] + uz * t];
        let mut left = Vec::new();
        // Each side keeps what is left past the hole (and past its own end's overhang).
        let cut = gap / 2.0 + THICK / 2.0;
        if t - cut > 0.3 {
            let e = t - cut;
            left.push(Piece {
                b: [a[0] + ux * e, a[1] + uz * e],
                ..*self
            });
        }
        if len - t - cut > 0.3 {
            let s = t + cut;
            left.push(Piece {
                a: Vec3::new(a[0] + ux * s, self.a.y, a[1] + uz * s),
                ..*self
            });
        }
        (left, mid)
    }

    /// What a patch lays on the ground (none for other pieces).
    pub fn cover(&self) -> Option<Cover> {
        (self.kind == Kind::Patch).then(|| match self.height.round() as i32 {
            1 => Cover::Grass,
            2 => Cover::Earth,
            3 => Cover::Sand,
            4 => Cover::Paving,
            _ => Cover::Deck,
        })
    }

    /// The rectangle between its two points, (x0, z0) to (x1, z1), at least a metre each way.
    pub fn span(&self) -> ([f32; 2], [f32; 2]) {
        let (ax, az, bx, bz) = (self.a.x, self.a.z, self.b[0], self.b[1]);
        let (cx, cz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
        let (hx, hz) = (
            ((bx - ax).abs() / 2.0).max(0.5),
            ((bz - az).abs() / 2.0).max(0.5),
        );
        ([cx - hx, cz - hz], [cx + hx, cz + hz])
    }

    /// The ground it stands on, as rectangles (x0, z0, x1, z1) no one can walk into, with the
    /// other pieces of the map in view: water is crossed where a road lies over it.
    pub fn rects_among(&self, all: &[Piece]) -> Vec<[f32; 4]> {
        let water = |x: f32, z: f32| -> bool {
            !all.iter()
                .any(|r| r.kind == Kind::Road && r.near_road(x, z))
        };
        let (ax, az) = (self.a.x, self.a.z);
        let (bx, bz) = (self.b[0], self.b[1]);
        let mut out = Vec::new();
        match self.kind {
            Kind::Pond => {
                let r = (bx - ax).hypot(bz - az).max(2.0);
                let steps = (2.0 * r).ceil() as i32;
                for i in 0..=steps {
                    for j in 0..=steps {
                        let (x, z) = (ax - r + i as f32, az - r + j as f32);
                        if (x - ax).hypot(z - az) <= r && water(x, z) {
                            out.push([x - 0.5, z - 0.5, x + 0.5, z + 0.5]);
                        }
                    }
                }
            }
            Kind::River => {
                let len = (bx - ax).hypot(bz - az).max(0.1);
                let (dx, dz) = ((bx - ax) / len, (bz - az) / len);
                let half = RIVER_WIDTH / 2.0;
                let mut t = 0.0;
                while t <= len {
                    let mut w = -half;
                    while w <= half {
                        let (x, z) = (ax + dx * t - dz * w, az + dz * t + dx * w);
                        if water(x, z) {
                            out.push([x - 0.5, z - 0.5, x + 0.5, z + 0.5]);
                        }
                        w += 0.8;
                    }
                    t += 0.8;
                }
            }
            _ => out = self.rects(),
        }
        out
    }

    /// Whether a point is on this road (with a metre to spare at its sides).
    fn near_road(&self, x: f32, z: f32) -> bool {
        let (ax, az) = (self.a.x, self.a.z);
        let (bx, bz) = (self.b[0], self.b[1]);
        let (vx, vz) = (bx - ax, bz - az);
        let len2 = (vx * vx + vz * vz).max(1e-6);
        let t = (((x - ax) * vx + (z - az) * vz) / len2).clamp(0.0, 1.0);
        (x - ax - vx * t).hypot(z - az - vz * t) <= ROAD_WIDTH / 2.0 + 1.0
    }

    /// The ground it stands on, as rectangles (x0, z0, x1, z1) no one can walk into.
    pub fn rects(&self) -> Vec<[f32; 4]> {
        let (ax, az) = (self.a.x, self.a.z);
        let (bx, bz) = (self.b[0], self.b[1]);
        match self.kind {
            // Balls and crates move about (see `props`): the ground is not held for them.
            Kind::Road
            | Kind::Hill
            | Kind::Pit
            | Kind::Ball
            | Kind::Crate
            | Kind::Door
            | Kind::Chain
            | Kind::Patch => Vec::new(),
            Kind::Pond | Kind::River => self.rects_among(&[]),
            Kind::Barrel => vec![[ax - BARREL_R, az - BARREL_R, ax + BARREL_R, az + BARREL_R]],
            Kind::Bin => vec![[ax - 0.35, az - 0.35, ax + 0.35, az + 0.35]],
            // What it covers, turned its way.
            Kind::Bench | Kind::Stall => {
                let (w, d) = if self.kind == Kind::Bench {
                    (0.9, 0.3)
                } else {
                    (1.3, 0.6)
                };
                let (s, c) = self.facing().sin_cos();
                let (hx, hz) = (w * c.abs() + d * s.abs(), w * s.abs() + d * c.abs());
                vec![[ax - hx, az - hz, ax + hx, az + hz]]
            }
            Kind::Tree | Kind::Rock => {
                let r = if self.kind == Kind::Tree {
                    0.4
                } else {
                    self.height.clamp(0.5, 4.0) * 0.5
                };
                vec![[ax - r, az - r, ax + r, az + r]]
            }
            Kind::Wall | Kind::Fence => {
                let len = (bx - ax).hypot(bz - az);
                let steps = (len / 0.5).ceil().max(1.0) as usize;
                let r = THICK / 2.0 + 0.1;
                (0..=steps)
                    .map(|i| {
                        let t = i as f32 / steps as f32;
                        let (x, z) = (ax + (bx - ax) * t, az + (bz - az) * t);
                        [x - r, z - r, x + r, z + r]
                    })
                    .collect()
            }
            Kind::House => {
                let (cx, cz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
                let hx = (bx - ax).abs().max(LEAST) / 2.0;
                let hz = (bz - az).abs().max(LEAST) / 2.0;
                vec![[cx - hx, cz - hz, cx + hx, cz + hz]]
            }
        }
    }
}

impl Piece {
    /// Which way a bench or a stall faces (its yaw about Y): from `a` towards `b`, else along X.
    pub fn facing(&self) -> f32 {
        let (dx, dz) = (self.b[0] - self.a.x, self.b[1] - self.a.z);
        if dx.hypot(dz) < 1e-3 {
            0.0
        } else {
            dz.atan2(dx)
        }
    }

    /// A hill's middle (x, z), radius and height (kept gentle enough to walk up).
    /// A pit is a hill going down: its height is below 0.
    pub fn hill(&self) -> Option<([f32; 2], f32, f32)> {
        matches!(self.kind, Kind::Hill | Kind::Pit).then(|| {
            let r = (self.b[0] - self.a.x).hypot(self.b[1] - self.a.z).max(2.0);
            let h = self.height.min(r * STEEPEST);
            (
                [self.a.x, self.a.z],
                r,
                if self.kind == Kind::Pit { -h } else { h },
            )
        })
    }
}

/// The tops of the pits: a disk over each, just over the ground, as corners (position, normal,
/// colour: nine numbers each). The players draw these right after the map, marking the depth there
/// as far away, so the map's ground over a pit is drawn over by the pit itself.
pub fn pit_lids(pieces: &[Piece]) -> Vec<f32> {
    let mut v = Vec::new();
    for p in pieces.iter().filter(|p| p.kind == Kind::Pit) {
        let Some((c, r, _)) = p.hill() else { continue };
        let mid = Vec3::new(c[0], p.a.y + 0.05, c[1]);
        let n = 40;
        for i in 0..n {
            let at = |k: usize| {
                let a = std::f32::consts::TAU * k as f32 / n as f32;
                mid + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
            };
            tri(&mut v, mid, at(i + 1), at(i), [0.0; 3]);
        }
    }
    v
}

/// A patch of ground cover. Grass, earth, sand and paving lie on the ground in tiles of a metre
/// or so, each corner just over the ground (`ground`, or the height of its first point where
/// that is not known). A deck is level, standing just over the highest ground under it, with its
/// sides down into the ground.
fn patch(v: &mut Vec<f32>, p: &Piece, ground: &dyn Fn([f32; 2]) -> Option<f32>) {
    let Some(cover) = p.cover() else { return };
    let ([x0, z0], [x1, z1]) = p.span();
    let c = COVERS[cover as usize];
    let at = |x, y, z| Vec3::new(x, y, z);
    let under = |x: f32, z: f32| ground([x, z]).unwrap_or(p.a.y);
    // Tiles: about a metre, fewer on a very large patch.
    let size = ((x1 - x0).max(z1 - z0) / 40.0).max(1.0);
    let (nx, nz) = (
        ((x1 - x0) / size).ceil().max(1.0) as usize,
        ((z1 - z0) / size).ceil().max(1.0) as usize,
    );
    let corner = |i: usize, j: usize| {
        (
            x0 + (x1 - x0) * i as f32 / nx as f32,
            z0 + (z1 - z0) * j as f32 / nz as f32,
        )
    };
    if cover == Cover::Deck {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for j in 0..=nz {
            for i in 0..=nx {
                let (x, z) = corner(i, j);
                let y = under(x, z);
                (lo, hi) = (lo.min(y), hi.max(y));
            }
        }
        let (y0, y1) = (lo - 0.3, hi + DECK_THICK);
        tri(v, at(x0, y1, z0), at(x1, y1, z1), at(x1, y1, z0), c);
        tri(v, at(x0, y1, z0), at(x0, y1, z1), at(x1, y1, z1), c);
        let side = [c[0] * 0.7, c[1] * 0.7, c[2] * 0.7];
        for (a, b) in [
            ((x0, z0), (x1, z0)),
            ((x1, z0), (x1, z1)),
            ((x1, z1), (x0, z1)),
            ((x0, z1), (x0, z0)),
        ] {
            // Facing out.
            tri(
                v,
                at(a.0, y0, a.1),
                at(a.0, y1, a.1),
                at(b.0, y1, b.1),
                side,
            );
            tri(
                v,
                at(a.0, y0, a.1),
                at(b.0, y1, b.1),
                at(b.0, y0, b.1),
                side,
            );
        }
        return;
    }
    let top = |i, j| {
        let (x, z) = corner(i, j);
        at(x, under(x, z) + COVER_THICK, z)
    };
    for j in 0..nz {
        for i in 0..nx {
            let (a, b, c2, d) = (top(i, j), top(i + 1, j), top(i + 1, j + 1), top(i, j + 1));
            tri(v, a, c2, b, c);
            tri(v, a, d, c2, c);
        }
    }
}

/// A pit's earth.
pub const EARTH: [f32; 3] = [0.36, 0.3, 0.2];

/// How high a hill is `d` metres from its middle: smooth, flat at the top and at its foot.
fn rise(d: f32, r: f32, h: f32) -> f32 {
    if d >= r {
        0.0
    } else {
        h * 0.5 * (1.0 + (std::f32::consts::PI * d / r).cos())
    }
}

/// A number from 0 to 1 that stays the same for one place (so a tree keeps its look).
fn hash(x: f32, z: f32, k: u32) -> f32 {
    let mut h = (x.to_bits() ^ z.to_bits().rotate_left(13) ^ k.wrapping_mul(0x9e37_79b9))
        .wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// One flat-shaded triangle.
fn tri(v: &mut Vec<f32>, a: Vec3, b: Vec3, c: Vec3, colour: [f32; 3]) {
    let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
    for p in [a, b, c] {
        v.extend(p.to_array());
        v.extend(n.to_array());
        v.extend(colour);
    }
}

/// A cone (or a cut cone) of `sides` round `foot`, from radius `r0` there to `r1` at `top`.
fn cone(v: &mut Vec<f32>, foot: Vec3, r0: f32, top: Vec3, r1: f32, sides: usize, colour: [f32; 3]) {
    let at = |c: Vec3, r: f32, i: usize| {
        let a = std::f32::consts::TAU * i as f32 / sides as f32;
        c + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    };
    for i in 0..sides {
        let (a0, a1) = (at(foot, r0, i), at(foot, r0, i + 1));
        if r1 > 0.0 {
            let (b0, b1) = (at(top, r1, i), at(top, r1, i + 1));
            tri(v, a0, b1, a1, colour);
            tri(v, a0, b0, b1, colour);
            tri(v, top, b1, b0, colour);
        } else {
            tri(v, a0, top, a1, colour);
        }
        // Its underside, seen from below a slope.
        tri(v, foot, a0, a1, colour);
    }
}

/// A tree, `h` metres high: a fir in three tiers or a leafy one with a round crown, its shades,
/// lean and shape its own.
fn tree(v: &mut Vec<f32>, at: Vec3, h: f32) {
    let h = h.clamp(2.0, 20.0);
    let (x, z) = (at.x, at.z);
    let own = |k: u32| hash(x, z, k);
    let shade = 0.8 + 0.4 * own(1);
    let leaves = LEAVES.map(|c| (c * shade).min(1.0));
    let trunk = 0.028 * h + 0.06;
    let lean = Vec3::new(own(5) - 0.5, 0.0, own(6) - 0.5) * 0.06 * h;
    let up = |t: f32| at + lean * t + Vec3::Y * h * t;
    if own(7) < 0.5 {
        cone(v, at, trunk * 1.3, up(0.3), trunk, 6, BARK);
        let wide = h * (0.24 + 0.07 * own(2));
        for (k, (low, high, r)) in [(0.16, 0.56, 1.0), (0.38, 0.78, 0.76), (0.6, 1.0, 0.5)]
            .into_iter()
            .enumerate()
        {
            let c = leaves.map(|c| c * (0.86 + 0.14 * k as f32));
            cone(v, up(low), wide * r, up(high), 0.0, 9, c);
        }
        return;
    }
    cone(v, at, trunk * 1.5, up(0.5), trunk * 0.8, 6, BARK);
    let leaves = [leaves[0] * 1.35, leaves[1] * 1.15, leaves[2] * 0.8];
    let r = h * (0.24 + 0.05 * own(2));
    let turn = std::f32::consts::TAU * own(8);
    crown(v, up(0.7), r * 1.1, leaves);
    for (k, a) in [turn, turn + 2.2, turn + 4.1].into_iter().enumerate() {
        let side = Vec3::new(a.cos(), 0.0, a.sin()) * r * 0.75;
        let c = leaves.map(|c| c * (0.84 + 0.1 * k as f32));
        crown(v, up(0.53 + 0.07 * k as f32) + side, r * 0.72, c);
    }
}

/// A lump of leaves: a ball of twenty faces, its corners pushed about.
fn crown(v: &mut Vec<f32>, mid: Vec3, r: f32, colour: [f32; 3]) {
    let corner = |k: usize| -> Vec3 {
        let (y, a, out) = match k {
            0 => (-0.8, 0.0, 0.0),
            1..=5 => (-0.35, k as f32 * 1.2566, 0.9),
            6..=10 => (0.4, k as f32 * 1.2566 + 0.6283, 0.92),
            _ => (0.95, 0.0, 0.0),
        };
        let j = 0.86 + 0.28 * hash(mid.x + k as f32, mid.z, 9);
        mid + Vec3::new(a.cos() * out, y, a.sin() * out) * r * j
    };
    for i in 0..5 {
        let n = (i + 1) % 5;
        let (a, b, c, d) = (corner(1 + i), corner(1 + n), corner(6 + i), corner(6 + n));
        for t in [[corner(0), a, b], [a, c, b], [b, c, d], [c, corner(11), d]] {
            // The underside is in its own shade.
            let low = if t[0] == corner(0) { 0.7 } else { 1.0 };
            tri(v, t[0], t[1], t[2], colour.map(|x| x * low));
        }
    }
}

/// A box round `mid`, `half` its half-size along its own x, y, z, turned `yaw` about Y.
fn cuboid(v: &mut Vec<f32>, mid: Vec3, half: Vec3, yaw: f32, colour: [f32; 3]) {
    let turn = Quat::from_rotation_y(-yaw);
    let at = |x: f32, y: f32, z: f32| mid + turn * (half * Vec3::new(x, y, z));
    let faces: [(Vec3, [[f32; 3]; 4]); 6] = [
        (
            Vec3::X,
            [[1., -1., -1.], [1., 1., -1.], [1., 1., 1.], [1., -1., 1.]],
        ),
        (
            Vec3::NEG_X,
            [
                [-1., -1., -1.],
                [-1., -1., 1.],
                [-1., 1., 1.],
                [-1., 1., -1.],
            ],
        ),
        (
            Vec3::Y,
            [[-1., 1., -1.], [-1., 1., 1.], [1., 1., 1.], [1., 1., -1.]],
        ),
        (
            Vec3::NEG_Y,
            [
                [-1., -1., -1.],
                [1., -1., -1.],
                [1., -1., 1.],
                [-1., -1., 1.],
            ],
        ),
        (
            Vec3::Z,
            [[-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]],
        ),
        (
            Vec3::NEG_Z,
            [
                [-1., -1., -1.],
                [-1., 1., -1.],
                [1., 1., -1.],
                [1., -1., -1.],
            ],
        ),
    ];
    for (n, q) in faces {
        let [a, b, c, d] = q.map(|p| at(p[0], p[1], p[2]));
        // Wound so the face looks out.
        let out = turn * n;
        if (b - a).cross(c - a).dot(out) >= 0.0 {
            tri(v, a, b, c, colour);
            tri(v, a, c, d, colour);
        } else {
            tri(v, a, c, b, colour);
            tri(v, a, d, c, colour);
        }
    }
}

/// A bench: wooden slats on iron legs, with a back, facing `yaw` (its seat along its own x).
fn bench(v: &mut Vec<f32>, at: Vec3, yaw: f32) {
    let turn = Quat::from_rotation_y(-yaw);
    let p = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
    for x in [-0.7, 0.7] {
        cuboid(v, p(x, 0.22, 0.0), Vec3::new(0.04, 0.22, 0.22), yaw, IRON);
        cuboid(v, p(x, 0.62, -0.2), Vec3::new(0.04, 0.2, 0.03), yaw, IRON);
    }
    for z in [-0.12, 0.0, 0.12] {
        cuboid(v, p(0.0, 0.46, z), Vec3::new(0.85, 0.025, 0.05), yaw, BENCH);
    }
    for y in [0.62, 0.76] {
        cuboid(v, p(0.0, y, -0.22), Vec3::new(0.85, 0.05, 0.02), yaw, BENCH);
    }
}

/// A market stall: a counter with fruit, four poles and a striped awning.
fn stall(v: &mut Vec<f32>, at: Vec3, yaw: f32) {
    let turn = Quat::from_rotation_y(-yaw);
    let p = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
    cuboid(v, p(0.0, 0.45, 0.0), Vec3::new(1.2, 0.45, 0.5), yaw, BENCH);
    for (x, z) in [(-1.15, -0.5), (1.15, -0.5), (-1.15, 0.5), (1.15, 0.5)] {
        cuboid(v, p(x, 1.1, z), Vec3::new(0.04, 1.1, 0.04), yaw, IRON);
    }
    for i in 0..6 {
        let x = -1.05 + 0.42 * i as f32;
        let c = if i % 2 == 0 {
            AWNING
        } else {
            [0.95, 0.94, 0.9]
        };
        cuboid(v, p(x, 2.25, 0.0), Vec3::new(0.21, 0.04, 0.7), yaw, c);
    }
    for (i, c) in FRUIT.iter().enumerate() {
        let x = -0.85 + 0.57 * i as f32;
        cuboid(v, p(x, 0.97, 0.1), Vec3::new(0.24, 0.07, 0.24), yaw, *c);
    }
}

/// A fence from `a` to `b`: posts every 1.2 m and two rails.
fn fence(v: &mut Vec<f32>, f: &Piece) {
    let (a, b) = (f.a, Vec3::new(f.b[0], f.a.y, f.b[1]));
    let len = (b - a).length().max(0.1);
    let yaw = (b.z - a.z).atan2(b.x - a.x);
    let posts = (len / 1.2).ceil().max(1.0) as usize;
    for i in 0..=posts {
        let at = a.lerp(b, i as f32 / posts as f32);
        cuboid(
            v,
            at + Vec3::Y * 0.5,
            Vec3::new(0.06, 0.5, 0.06),
            yaw,
            FENCE,
        );
    }
    let mid = a.lerp(b, 0.5);
    for y in [0.4, 0.8] {
        cuboid(
            v,
            mid + Vec3::Y * y,
            Vec3::new(len / 2.0, 0.05, 0.025),
            yaw,
            FENCE,
        );
    }
}

/// A green litter bin with a dark lid.
fn bin(v: &mut Vec<f32>, at: Vec3) {
    cone(v, at, 0.28, at + Vec3::Y * 0.85, 0.3, 12, BIN);
    cone(
        v,
        at + Vec3::Y * 0.85,
        0.32,
        at + Vec3::Y * 0.95,
        0.2,
        12,
        IRON,
    );
}

/// A red barrel, a metre high, with dark bands and a lid.
fn barrel(v: &mut Vec<f32>, at: Vec3) {
    let r = BARREL_R - 0.05;
    let y = |h: f32| at + Vec3::Y * h;
    cone(v, at, r, y(0.12), r, 12, BARREL_BAND);
    cone(v, y(0.12), r, y(0.45), r, 12, BARREL);
    cone(v, y(0.45), r + 0.01, y(0.55), r + 0.01, 12, BARREL_BAND);
    cone(v, y(0.55), r, y(0.88), r, 12, BARREL);
    cone(v, y(0.88), r, y(1.0), r, 12, BARREL_BAND);
    cone(v, y(1.0), r, y(1.01), 0.0, 12, BARREL_LID);
}

/// A rock: a lumpy, flattened ball `size` metres across.
fn rock(v: &mut Vec<f32>, at: Vec3, size: f32) {
    let s = size.clamp(0.5, 4.0) * 0.5;
    let (x, z) = (at.x, at.z);
    // An octahedron cut once more: 18 corners, each pushed in or out a little.
    let rings: [(f32, usize); 4] = [(-0.2, 5), (0.35, 6), (0.8, 5), (1.0, 1)];
    let mut pts: Vec<Vec<Vec3>> = Vec::new();
    for (k, &(y, n)) in rings.iter().enumerate() {
        let r = (1.0 - y * y).max(0.0).sqrt();
        pts.push(
            (0..n)
                .map(|i| {
                    let a = std::f32::consts::TAU * (i as f32 + 0.5 * k as f32) / n as f32;
                    let j = 0.75 + 0.5 * hash(x + i as f32, z + k as f32, 3);
                    at + Vec3::new(
                        a.cos() * r * s * j,
                        (y + 0.2) * s * 0.7,
                        a.sin() * r * s * j,
                    )
                })
                .collect(),
        );
    }
    let shade = 0.85 + 0.3 * hash(x, z, 4);
    let stone = STONE.map(|c| c * shade);
    for k in 0..pts.len() - 1 {
        let (lo, hi) = (&pts[k], &pts[k + 1]);
        let steps = lo.len().max(hi.len());
        for i in 0..steps {
            let a0 = lo[i * lo.len() / steps % lo.len()];
            let a1 = lo[((i + 1) * lo.len() / steps) % lo.len()];
            let b0 = hi[i * hi.len() / steps % hi.len()];
            let b1 = hi[((i + 1) * hi.len() / steps) % hi.len()];
            tri(v, a0, b0, a1, stone);
            if b0 != b1 {
                tri(v, a1, b0, b1, stone);
            }
        }
    }
}

/// A pond (a round sheet of water) or a river (a long one), just over the ground and under roads.
fn water(v: &mut Vec<f32>, p: &Piece) {
    let y = p.a.y + 0.03;
    let (ax, az) = (p.a.x, p.a.z);
    let (bx, bz) = (p.b[0], p.b[1]);
    if p.kind == Kind::Pond {
        let r = (bx - ax).hypot(bz - az).max(2.0);
        let c = Vec3::new(ax, y, az);
        let n = 40;
        for i in 0..n {
            let at = |k: usize| {
                let a = std::f32::consts::TAU * k as f32 / n as f32;
                c + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
            };
            tri(v, c, at(i + 1), at(i), WATER);
        }
    } else {
        let len = (bx - ax).hypot(bz - az).max(0.1);
        let side = Vec3::new(-(bz - az) / len, 0.0, (bx - ax) / len) * (RIVER_WIDTH / 2.0);
        let (a, b) = (Vec3::new(ax, y, az), Vec3::new(bx, y, bz));
        tri(v, a - side, b + side, b - side, WATER);
        tri(v, a - side, a + side, b + side, WATER);
    }
}

/// The hills, trees and rocks among `pieces` as one mesh, in the map's own terms: position,
/// normal, colour for each corner (nine numbers), three corners a triangle; at most `most`
/// numbers (whole triangles).
pub fn shape_mesh(pieces: &[Piece], most: usize) -> Vec<f32> {
    shape_mesh_on(pieces, most, &|_| None)
}

/// The same, with the ground's height where it is known (`ground`, at x, z): ground covers laid
/// in the editor follow it.
pub fn shape_mesh_on(
    pieces: &[Piece],
    most: usize,
    ground: &dyn Fn([f32; 2]) -> Option<f32>,
) -> Vec<f32> {
    const RINGS: usize = 10;
    const SIDES: usize = 28;
    let mut v = Vec::new();
    for p in pieces {
        match p.kind {
            Kind::Tree => tree(&mut v, p.a, p.height),
            Kind::Rock => rock(&mut v, p.a, p.height),
            Kind::Barrel => barrel(&mut v, p.a),
            Kind::Bench => bench(&mut v, p.a, p.facing()),
            Kind::Stall => stall(&mut v, p.a, p.facing()),
            Kind::Fence => fence(&mut v, p),
            Kind::Bin => bin(&mut v, p.a),
            Kind::Pond | Kind::River => water(&mut v, p),
            Kind::Patch => patch(&mut v, p, ground),
            _ => {}
        }
        let Some((c, r, h)) = p.hill() else {
            continue;
        };
        let at = |ring: usize, side: usize| -> ([f32; 3], [f32; 3]) {
            let d = r * ring as f32 / RINGS as f32;
            let a = std::f32::consts::TAU * side as f32 / SIDES as f32;
            let (dx, dz) = (a.cos(), a.sin());
            // Slope along the radius, for the normal.
            let k = std::f32::consts::PI / r;
            let slope = -h * 0.5 * k * (k * d).sin();
            let n = Vec3::new(-slope * dx, 1.0, -slope * dz).normalize();
            (
                [
                    c[0] + d * dx,
                    p.a.y + rise(d, r, h) + 0.01 * h.signum(),
                    c[1] + d * dz,
                ],
                n.to_array(),
            )
        };
        for ring in 0..RINGS {
            for side in 0..SIDES {
                let q = [
                    at(ring, side),
                    at(ring + 1, side),
                    at(ring + 1, side + 1),
                    at(ring, side + 1),
                ];
                let colour = if h < 0.0 { EARTH } else { HILL };
                for i in [0, 2, 1, 0, 3, 2] {
                    v.extend(q[i].0);
                    v.extend(q[i].1);
                    v.extend(colour);
                }
            }
        }
    }
    v.truncate(most.min(v.len()) / 27 * 27);
    v
}

/// Ground lifted by hills on one walking grid, kept so it can be put back when the hills change
/// (in the editor). Cells no one can walk on stay as they are.
#[derive(Default, Debug)]
pub struct Lifts {
    was: Vec<(usize, f32)>,
}

/// How deep the character wades into water (metres): down to its chest, so it swims.
pub const SWIM_DEPTH: f32 = 1.0;

impl Piece {
    /// The square of ground it changes the height of (x0, z0, x1, z1), if it changes any:
    /// hills and pits; water too when someone `swims` in it.
    fn reach(&self, swims: bool) -> Option<[f32; 4]> {
        let (ax, az, bx, bz) = (self.a.x, self.a.z, self.b[0], self.b[1]);
        match self.kind {
            Kind::Hill | Kind::Pit | Kind::Pond => {
                if self.kind == Kind::Pond && !swims {
                    return None;
                }
                let r = (bx - ax).hypot(bz - az).max(2.0);
                Some([ax - r, az - r, ax + r, az + r])
            }
            Kind::River if swims => {
                let w = RIVER_WIDTH / 2.0;
                Some([
                    ax.min(bx) - w,
                    az.min(bz) - w,
                    ax.max(bx) + w,
                    az.max(bz) + w,
                ])
            }
            _ => None,
        }
    }

    /// How much it raises (or, below 0, lowers) the ground at (x, z), with the other pieces in
    /// view (water stays shallow-free under a road across it: a bridge).
    fn change_at(&self, x: f32, z: f32, all: &[Piece]) -> f32 {
        let (ax, az, bx, bz) = (self.a.x, self.a.z, self.b[0], self.b[1]);
        let bridged = || {
            all.iter()
                .any(|r| r.kind == Kind::Road && r.near_road(x, z))
        };
        match self.kind {
            Kind::Hill | Kind::Pit => {
                let Some((c, r, h)) = self.hill() else {
                    return 0.0;
                };
                rise((x - c[0]).hypot(z - c[1]), r, h)
            }
            Kind::Pond if !bridged() => {
                let r = (bx - ax).hypot(bz - az).max(2.0);
                rise((x - ax).hypot(z - az), r, -SWIM_DEPTH)
            }
            Kind::River if !bridged() => {
                let (vx, vz) = (bx - ax, bz - az);
                let len2 = (vx * vx + vz * vz).max(1e-6);
                let t = ((x - ax) * vx + (z - az) * vz) / len2;
                if !(0.0..=1.0).contains(&t) {
                    return 0.0;
                }
                let across = (x - ax - vx * t).hypot(z - az - vz * t);
                rise(across, RIVER_WIDTH / 2.0, -SWIM_DEPTH)
            }
            _ => 0.0,
        }
    }
}

impl Lifts {
    /// Puts back what was changed, then lifts the ground under `pieces`' hills and lowers it
    /// under their pits; under water too, for someone who `swims` (the character wades in down
    /// to its chest; walkers keep out of water). Gives how many cells are changed now.
    pub fn apply(&mut self, g: &mut rr_nav::NavGrid, pieces: &[Piece], swims: bool) -> usize {
        for &(i, h) in self.was.iter().rev() {
            if !g.heights[i].is_nan() {
                g.heights[i] = h;
            }
        }
        self.was.clear();
        let mut add: std::collections::HashMap<usize, f32> = Default::default();
        for p in pieces {
            let Some([lx, lz, hx, hz]) = p.reach(swims) else {
                continue;
            };
            let cell = |v: f32, o: f32| ((v - o) / g.cell).round() as i64;
            let (x0, z0) = (cell(lx, g.origin[0]).max(0), cell(lz, g.origin[1]).max(0));
            let (x1, z1) = (
                cell(hx, g.origin[0]).min(g.w as i64 - 1),
                cell(hz, g.origin[1]).min(g.h as i64 - 1),
            );
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let i = z as usize * g.w + x as usize;
                    let c = g.centre(i);
                    let up = p.change_at(c[0], c[1], pieces);
                    if up != 0.0 && !g.heights[i].is_nan() {
                        // The biggest change wins where pieces overlap.
                        let e = add.entry(i).or_insert(0.0);
                        if up.abs() > e.abs() {
                            *e = up;
                        }
                    }
                }
            }
        }
        for (i, up) in add {
            self.was.push((i, g.heights[i]));
            g.heights[i] += up;
        }
        self.was.len()
    }
}

/// How deep the water is at (x, z) for a swimmer: 0 on dry ground, up to `SWIM_DEPTH`.
pub fn water_depth(pieces: &[Piece], x: f32, z: f32) -> f32 {
    pieces
        .iter()
        .filter(|p| is_water(p))
        .map(|p| -p.change_at(x, z, pieces))
        .fold(0.0, f32::max)
}

/// How the body of someone at `feet`, facing `yaw` (from +z towards +x), is turned to swim in
/// water `depth` deep: tipped forward round the waist, flat in deep water, upright where it is
/// shallow (wading).
pub fn swim_tilt(feet: Vec3, yaw: f32, depth: f32) -> Mat4 {
    let k = ((depth - 0.4) / 0.5).clamp(0.0, 1.0);
    if k <= 0.0 {
        return Mat4::IDENTITY;
    }
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let waist = feet + Vec3::Y * 0.95;
    Mat4::from_translation(waist)
        * Mat4::from_axis_angle(right, k * 1.25)
        * Mat4::from_translation(-waist)
}

/// Whether a piece is water (the character swims in it; walkers keep out).
pub fn is_water(p: &Piece) -> bool {
    matches!(p.kind, Kind::Pond | Kind::River)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_and_houses_from_numbers() {
        let p = parse(&[
            0.0, 0.0, 1.0, 0.0, 10.0, 0.0, 3.0, // a wall along x
            1.0, 20.0, 0.0, 20.0, 30.0, 28.0, 6.0, // a house
            99.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, // unknown: left out
            0.0, 0.0, // not a whole piece
        ]);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].kind, p[1].kind), (Kind::Wall, Kind::House));
        // The wall: 10 m long (and a wall's thickness), standing on the ground at height 1.
        let m = p[0].matrix();
        let top = m.transform_point3(Vec3::new(0.5, 0.5, 0.0));
        assert!((top.y - 4.0).abs() < 1e-4, "{top}");
        assert!((top.x - (10.0 + THICK / 2.0)).abs() < 1e-3, "{top}");
        // Its ground is blocked along it, not beside it.
        let r = p[0].rects();
        assert!(
            r.iter()
                .any(|r| r[0] <= 5.0 && 5.0 <= r[2] && r[1] <= 0.0 && 0.0 <= r[3])
        );
        assert!(!r.iter().any(|r| r[1] <= 2.0 && 2.0 <= r[3]));
        // The house fills its rectangle.
        assert_eq!(p[1].rects(), vec![[20.0, 20.0, 30.0, 28.0]]);
        // A road lies on the ground and is in no one's way.
        let r = parse(&[2.0, 0.0, 0.0, 0.0, 20.0, 0.0, 3.0])[0];
        assert_eq!(r.kind, Kind::Road);
        assert!(r.rects().is_empty());
        let top = r.matrix().transform_point3(Vec3::new(0.0, 0.5, 0.0));
        assert!(top.y < 0.1, "{top}");
        // A hill: as steep as allowed at most, its mesh round it, the ground lifted and put back.
        let hills = parse(&[3.0, 10.0, 0.0, 10.0, 30.0, 10.0, 50.0]);
        let (c, r, h) = hills[0].hill().unwrap();
        assert_eq!(c, [10.0, 10.0]);
        assert!((r - 20.0).abs() < 1e-4 && (h - 5.0).abs() < 1e-4, "{r} {h}");
        let mesh = shape_mesh(&hills, SHAPE_FLOATS);
        assert_eq!(mesh.len(), 10 * 28 * 6 * 9);
        let top = mesh.chunks(9).map(|c| c[1]).fold(0.0f32, f32::max);
        assert!((top - 5.01).abs() < 0.05, "{top}");
        let mut g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 40,
            h: 40,
            max_step: 0.4,
            heights: vec![0.0; 1600],
        };
        g.heights[0] = f32::NAN;
        let mut lifts = Lifts::default();
        assert!(lifts.apply(&mut g, &hills, false) > 500);
        assert!((g.heights[10 * 40 + 10] - 5.0).abs() < 1e-4);
        assert!(g.heights[0].is_nan(), "a blocked cell stays blocked");
        // Gentle: no step between cells is too high to walk.
        for z in 0..40 {
            for x in 0..39 {
                let (a, b) = (g.heights[z * 40 + x], g.heights[z * 40 + x + 1]);
                assert!(a.is_nan() || b.is_nan() || (a - b).abs() <= 0.4, "{a} {b}");
            }
        }
        lifts.apply(&mut g, &[], false);
        assert!(
            g.heights.iter().all(|h| h.is_nan() || *h == 0.0),
            "put back"
        );
        // Trees and rocks: one tap each, in the way of no one but at their foot.
        let more = parse(&[
            4.0, 1.0, 0.0, 1.0, 1.0, 1.0, 8.0, 5.0, 9.0, 0.0, 9.0, 9.0, 9.0, 2.0,
        ]);
        assert_eq!((more[0].kind, more[1].kind), (Kind::Tree, Kind::Rock));
        assert_eq!(more[0].rects(), vec![[0.6, 0.6, 1.4, 1.4]]);
        assert_eq!(more[1].rects(), vec![[8.0, 8.0, 10.0, 10.0]]);
        let m = shape_mesh(&more, SHAPE_FLOATS);
        assert!(!m.is_empty() && m.len().is_multiple_of(27));
        let tops = m.chunks(9).map(|c| c[1]).fold(0.0f32, f32::max);
        assert!((tops - 8.0).abs() < 1e-3, "the tree is 8 m: {tops}");
        assert!(
            m.chunks(9).all(|c| c[1] >= -0.5),
            "nothing deep under the ground"
        );
        assert!(shape_mesh(&more, 30).len() == 27, "cut to whole triangles");
        // Water: a pond blocks round it, a river along it, but not where a road crosses (a
        // bridge); both are drawn facing up.
        let w = parse(&[
            6.0, 0.0, 0.0, 0.0, 5.0, 0.0, 1.0, // a pond 5 m round
            7.0, 20.0, 0.0, 0.0, 60.0, 0.0, 1.0, // a river along x
            2.0, 40.0, 0.0, -10.0, 40.0, 10.0, 0.1, // a road across it
        ]);
        let pond = w[0].rects_among(&w);
        assert!(pond.iter().any(|r| r[0] <= 0.0 && 0.0 <= r[2]));
        assert!(!pond.iter().any(|r| r[0] > 5.6), "only round the pond");
        let river = w[1].rects_among(&w);
        assert!(
            river
                .iter()
                .any(|r| r[0] <= 30.0 && 30.0 <= r[2] && r[1] <= 0.0 && 0.0 <= r[3])
        );
        assert!(
            !river.iter().any(|r| r[0] <= 40.0 && 40.0 <= r[2]),
            "the bridge stays open"
        );
        let m = shape_mesh(&w, SHAPE_FLOATS);
        assert!(m.chunks(9).all(|c| c[4] > 0.99), "water faces up");
        // Someone who swims wades in, down to the chest in the middle, but not under the bridge;
        // no step on the way in is too high.
        let mut g3 = rr_nav::NavGrid {
            origin: [0.0, -10.0],
            cell: 1.0,
            w: 70,
            h: 21,
            max_step: 0.4,
            heights: vec![0.0; 70 * 21],
        };
        Lifts::default().apply(&mut g3, &w, true);
        let at = |x: usize, z: i32| g3.heights[(z + 10) as usize * 70 + x];
        assert!((at(30, 0) + SWIM_DEPTH).abs() < 1e-4, "{}", at(30, 0));
        assert_eq!(at(40, 0), 0.0, "the bridge");
        assert!((at(0, 0) + SWIM_DEPTH).abs() < 1e-4, "the pond");
        for x in 20..60 {
            for z in -9..9 {
                assert!((at(x, z) - at(x, z + 1)).abs() <= 0.4);
            }
        }
        assert!((water_depth(&w, 30.0, 0.0) - SWIM_DEPTH).abs() < 1e-4);
        assert_eq!(water_depth(&w, 40.0, 0.0), 0.0, "on the bridge");
        assert_eq!(
            swim_tilt(Vec3::ZERO, 0.0, 0.2),
            Mat4::IDENTITY,
            "wading upright"
        );
        // Deep: facing +z, the head goes forward, towards +z, and down.
        let head = swim_tilt(Vec3::ZERO, 0.0, 1.0).transform_point3(Vec3::Y * 1.7);
        assert!(head.z > 0.6 && head.y < 1.3, "{head}");
        let mut g4 = g3.clone();
        g4.heights.iter_mut().for_each(|h| *h = 0.0);
        Lifts::default().apply(&mut g4, &w, false);
        assert_eq!(at(30, 0) + SWIM_DEPTH, 0.0);
        assert!(
            g4.heights.iter().all(|h| *h == 0.0),
            "walkers' ground: no wading"
        );
        // A pit: the ground lowered, its earth below the ground, a lid over it.
        let pit = parse(&[8.0, 10.0, 0.0, 10.0, 22.0, 10.0, 3.0]);
        let (_, r, h) = pit[0].hill().unwrap();
        assert!((r - 12.0).abs() < 1e-4 && (h + 3.0).abs() < 1e-4, "{r} {h}");
        let mut g2 = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 30,
            h: 30,
            max_step: 0.4,
            heights: vec![0.0; 900],
        };
        Lifts::default().apply(&mut g2, &pit, false);
        assert!((g2.heights[10 * 30 + 10] + 3.0).abs() < 1e-4);
        let m = shape_mesh(&pit, SHAPE_FLOATS);
        let low = m.chunks(9).map(|c| c[1]).fold(0.0f32, f32::min);
        assert!((low + 3.01).abs() < 0.05, "{low}");
        let lid = pit_lids(&pit);
        assert_eq!(lid.len(), 40 * 27);
        assert!(lid.chunks(9).all(|c| (c[1] - 0.05).abs() < 1e-4));
        // A wall turned along z.
        let w = parse(&[0.0, 0.0, 0.0, 0.0, 0.0, 8.0, 3.0])[0];
        let end = w.matrix().transform_point3(Vec3::new(0.5, 0.0, 0.0));
        assert!(
            end.x.abs() < 1e-3 && (end.z - (8.0 + THICK / 2.0)).abs() < 1e-3,
            "{end}"
        );
    }

    #[test]
    fn a_wall_broken_through_leaves_two_walls_and_a_hole() {
        let wall = Piece {
            kind: Kind::Wall,
            a: Vec3::new(0.0, 0.0, 10.0),
            b: [20.0, 10.0],
            height: 3.0,
        };
        assert_eq!(wall.wall_gap([5.0, 10.2]), Some(0.0));
        assert!((wall.wall_gap([5.0, 12.0]).unwrap() - (2.0 - THICK / 2.0)).abs() < 1e-5);
        assert_eq!(
            Piece {
                kind: Kind::House,
                ..wall
            }
            .wall_gap([5.0, 10.0]),
            None
        );
        let (left, mid) = wall.broken([8.0, 9.0], 3.0);
        assert_eq!(mid, [8.0, 10.0]);
        assert_eq!(left.len(), 2);
        // The hole: 3 m clear between the two walls' faces (their ends stick out THICK / 2).
        let end = left[0].b[0] + THICK / 2.0;
        let start = left[1].a.x - THICK / 2.0;
        assert!(
            (end - 6.5).abs() < 1e-4 && (start - 9.5).abs() < 1e-4,
            "{end} {start}"
        );
        assert_eq!(left[1].b, [20.0, 10.0]);
        assert!(left.iter().all(|p| p.kind == Kind::Wall && p.height == 3.0));
        // Broken at its very end, only one wall is left; a short wall goes altogether.
        assert_eq!(wall.broken([0.0, 10.0], 3.0).0.len(), 1);
        let short = Piece {
            b: [2.0, 10.0],
            ..wall
        };
        assert!(short.broken([1.0, 10.0], 3.0).0.is_empty());
    }

    #[test]
    fn street_furniture_stands_in_the_way_and_a_car_breaks_a_fence() {
        let flat = [
            10.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, // a bench along x
            10.0, 5.0, 0.0, 0.0, 5.0, 1.0, 1.0, // a bench turned along z
            11.0, 0.0, 0.0, 9.0, 0.0, 9.0, 1.0, // a stall
            12.0, 0.0, 0.0, 20.0, 12.0, 20.0, 1.0, // a fence 12 m long
            13.0, -4.0, 0.0, -4.0, -4.0, -4.0, 1.0, // a bin
        ];
        let p = parse(&flat);
        let kinds: Vec<Kind> = p.iter().map(|p| p.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Bench,
                Kind::Bench,
                Kind::Stall,
                Kind::Fence,
                Kind::Bin
            ]
        );
        // The bench is long the way it faces.
        let r = p[0].rects()[0];
        assert!(r[2] - r[0] > 1.5 && r[3] - r[1] < 1.0, "{r:?}");
        let r = p[1].rects()[0];
        assert!(r[3] - r[1] > 1.5 && r[2] - r[0] < 1.0, "{r:?}");
        assert!(!p[3].rects().is_empty() && !p[4].rects().is_empty());
        // Each is drawn.
        for piece in &p {
            assert!(!shape_mesh(std::slice::from_ref(piece), SHAPE_FLOATS).is_empty());
        }
        // A fence breaks as a wall does: two pieces left, still fences.
        assert!(p[3].wall_gap([6.0, 20.2]).is_some_and(|g| g < 0.3));
        let (left, mid) = p[3].broken([6.0, 20.0], 3.4);
        assert_eq!(left.len(), 2);
        assert!(left.iter().all(|f| f.kind == Kind::Fence));
        assert!((mid[0] - 6.0).abs() < 0.01);
        assert!(p[0].wall_gap([0.0, 0.0]).is_none());
    }

    #[test]
    fn the_wall_a_break_was_kept_for_is_found_again() {
        let flat = [
            0.0, 0.0, 0.0, 10.0, 10.0, 10.0, 2.0, // a wall along z = 10
            0.0, 20.0, 0.0, 0.0, 20.0, 8.0, 2.0, // one along x = 20
            9.0, 5.0, 0.0, 5.0, 5.0, 5.0, 1.0, // a barrel
        ];
        let p = parse(&flat);
        assert_eq!(Piece::wall_at(&p, [4.0, 10.3]), Some(0));
        assert_eq!(Piece::wall_at(&p, [19.6, 3.0]), Some(1));
        // Nowhere near a wall (the barrel is not one).
        assert_eq!(Piece::wall_at(&p, [5.0, 5.0]), None);
        // Broken there again, it leaves the same as the first time.
        let (a, _) = p[0].broken([4.0, 10.3], 3.4);
        let (b, _) = p[Piece::wall_at(&p, [4.0, 10.3]).unwrap()].broken([4.0, 10.3], 3.4);
        assert_eq!(a, b);
    }

    #[test]
    fn ground_covers_lie_flat_over_their_rectangle_and_decks_stand_up() {
        let all = parse(&[
            18.0, 4.0, 1.0, 2.0, 0.0, 6.0, 4.0, //
            18.0, 0.0, 1.0, 0.0, 2.0, 1.0, 5.0, //
            18.0, 0.0, 0.0, 0.0, 1.0, 1.0, 9.0,
        ]);
        assert_eq!(
            all.iter().map(|p| p.cover()).collect::<Vec<_>>(),
            [Some(Cover::Paving), Some(Cover::Deck), Some(Cover::Deck)]
        );
        // The corners given either way round; at least a metre each way.
        assert_eq!(all[0].span(), ([0.0, 2.0], [4.0, 6.0]));
        assert_eq!(all[1].span(), ([0.0, 0.0], [2.0, 1.0]));
        assert!(all[0].rects().is_empty(), "in no one's way");
        // Paving: tiles of a metre (two triangles each) facing up, just over the ground, in its
        // colour.
        let v = shape_mesh(&all[..1], SHAPE_FLOATS);
        assert_eq!(v.len(), 16 * 2 * 3 * 9);
        for c in v.as_chunks::<9>().0 {
            assert!(
                (c[1] - 1.0 - COVER_THICK).abs() < 1e-5 && c[4] > 0.99,
                "{c:?}"
            );
            assert_eq!([c[6], c[7], c[8]], COVERS[Cover::Paving as usize]);
        }
        // A deck: its top higher, and four sides facing out.
        let v = shape_mesh(&all[1..2], SHAPE_FLOATS);
        assert_eq!(v.len(), 10 * 3 * 9);
        for c in v.as_chunks::<9>().0.iter().skip(6) {
            let (p, n) = (Vec3::new(c[0], 0.0, c[2]), Vec3::new(c[3], c[4], c[5]));
            assert!(
                n.y.abs() < 1e-5 && n.dot(p - Vec3::new(1.0, 0.0, 0.5)) > 0.0,
                "{c:?}"
            );
        }
        assert!((v[1] - 1.0 - DECK_THICK).abs() < 1e-5);
        // On sloping ground: paving follows it, a deck stands level over its highest point.
        let slope = |p: [f32; 2]| Some(p[0] * 0.5);
        let v = shape_mesh_on(&all[..1], SHAPE_FLOATS, &slope);
        for c in v.as_chunks::<9>().0 {
            assert!((c[1] - c[0] * 0.5 - COVER_THICK).abs() < 1e-5, "{c:?}");
        }
        let v = shape_mesh_on(&all[1..2], SHAPE_FLOATS, &slope);
        assert!(
            (v[1] - 1.0 - DECK_THICK).abs() < 1e-5,
            "level at x = 2: {}",
            v[1]
        );
    }
}
