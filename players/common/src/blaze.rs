// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Fire that spreads, and chimneys that smoke.
//!
//! A blast sets the grass round it on fire. The fire creeps from patch to patch of grass,
//! burns each for a while and leaves it burnt (it does not burn there again). Wooden things
//! built in the editor (benches, stalls, fences) catch fire from it, burn and are gone; a built
//! house catches too and burns for a while. Rain slows it, and a downpour puts it out.
//!
//! Where the grass is, and where the houses' chimneys are, comes from the map alone: grass is
//! ground (`material::GROUND`) coloured as grass, green or dried; a chimney stands at the top of a pitched roof
//! (`material::ROOF`), one for each house-sized patch of roof.

use crate::built::{Cover, Kind, Piece};
use glam::Vec3;
use rr_format::MapMesh;
use rr_format::material;
use std::collections::HashMap;

/// The size of a patch of grass, metres.
pub const CELL: f32 = 1.5;
/// How long a patch burns, seconds (each a little more or less).
pub const BURNS: f32 = 7.0;
/// How likely a burning patch is to set a neighbour on fire, per second.
pub const SPREADS: f32 = 0.45;
/// At most this many patches burn at once, and this many burn in all (a fire does not eat the
/// whole map).
pub const MOST: usize = 150;
pub const MOST_EVER: usize = 900;
/// How far a blast sets the grass on fire, metres.
pub const BLAST_FIRE: f32 = 3.0;
/// A wooden thing catches fire from a patch this near (metres from its middle), burns this
/// long and is gone; a house burns this long and stays (black smoke from it a while after).
pub const CATCHES: f32 = 1.8;
pub const WOOD_BURNS: f32 = 10.0;
pub const HOUSE_BURNS: f32 = 30.0;
/// Chimneys: one for each patch of roof this wide (metres), standing this high over the roof.
pub const CHIMNEY_EVERY: f32 = 14.0;
pub const CHIMNEY_HIGH: f32 = 0.9;

/// Whether ground of colour `c` is grass, green or dried (greener than it is blue, as grass
/// and dry grass are, and not as snow, stone or paving are).
fn grassy(c: [f32; 3]) -> bool {
    c[1] > c[2] + 0.04 && c[1] > 0.12
}

/// Where the grass is, in patches of `CELL` metres.
#[derive(Clone, Debug, Default)]
pub struct Land {
    origin: [f32; 2],
    w: usize,
    h: usize,
    /// What each patch is underfoot (`Floor`).
    floor: Vec<Floor>,
    /// The same as the map alone has it, before ground laid in the editor (see `paint`).
    base: Vec<Floor>,
}

/// What a patch of the map is underfoot (for the footsteps' sound, and what burns).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Floor {
    /// Not known (no map ground there, or only plain parts).
    #[default]
    None,
    /// Grass, green or dried: it burns.
    Grass,
    /// Bare ground: earth, gravel.
    Earth,
    /// A road: asphalt.
    Road,
    /// Stone, paving.
    Stone,
    /// Wooden boards (a deck laid in the editor).
    Wood,
}

impl Land {
    /// The grass of `map`: its green ground.
    pub fn of(map: &MapMesh) -> Land {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &map.positions {
            lo = [lo[0].min(p[0]), lo[1].min(p[2])];
            hi = [hi[0].max(p[0]), hi[1].max(p[2])];
        }
        if lo[0] > hi[0] {
            return Land::default();
        }
        let w = ((hi[0] - lo[0]) / CELL).ceil() as usize + 1;
        let h = ((hi[1] - lo[1]) / CELL).ceil() as usize + 1;
        if w * h > 4_000_000 {
            return Land::default();
        }
        let mut land = Land {
            origin: lo,
            w,
            h,
            floor: vec![Floor::None; w * h],
            base: Vec::new(),
        };
        // What each corner is made of, and its colour.
        let mut stuff = vec![(material::PLAIN, [0.0f32; 3]); map.positions.len()];
        for g in &map.groups {
            for s in stuff
                .iter_mut()
                .skip(g.first as usize)
                .take(g.count as usize)
            {
                *s = (g.material, g.color);
            }
        }
        for t in map.indices.as_chunks::<3>().0 {
            let (m, c) = stuff[t[0] as usize];
            let q: Vec<Vec3> = t
                .iter()
                .map(|&i| Vec3::from(map.positions[i as usize]))
                .collect();
            // Only what faces up is underfoot (not the walls, nor the roofs' slopes).
            let up = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero().y.abs() > 0.7;
            let floor = match m {
                material::GROUND if grassy(c) => Floor::Grass,
                material::GROUND => Floor::Earth,
                material::ROAD if up => Floor::Road,
                material::STONE | material::PLAIN if up && q.iter().all(|p| p.y < 3.0) => {
                    Floor::Stone
                }
                _ => continue,
            };
            let p: Vec<[f32; 2]> = q.iter().map(|q| [q.x, q.z]).collect();
            land.fill(&p, floor);
        }
        land.base = land.floor.clone();
        land
    }

    /// Lays the ground covers built in the editor (`Kind::Patch`) over the map's own ground,
    /// in the order they were laid (the last one on top); called again whenever what is built
    /// changes.
    pub fn paint(&mut self, built: &[Piece]) {
        self.floor.clone_from(&self.base);
        for p in built {
            let Some(cover) = p.cover() else { continue };
            let floor = match cover {
                Cover::Grass => Floor::Grass,
                Cover::Earth | Cover::Sand => Floor::Earth,
                Cover::Paving => Floor::Stone,
                Cover::Deck => Floor::Wood,
            };
            let (lo, hi) = p.span();
            // The patches whose middles are inside it.
            let (Some(a), Some(b)) = (
                self.cell_of([lo[0].max(self.origin[0]), lo[1].max(self.origin[1])]),
                self.cell_of(hi).or(Some((self.w - 1, self.h - 1))),
            ) else {
                continue;
            };
            for j in a.1..=b.1 {
                for i in a.0..=b.0 {
                    let m = self.middle((i, j));
                    if (lo[0]..=hi[0]).contains(&m[0]) && (lo[1]..=hi[1]).contains(&m[1]) {
                        self.floor[j * self.w + i] = floor;
                    }
                }
            }
        }
    }

    /// Marks the patches whose middles are in the triangle `t` (x, z) as `floor` (a road or stone
    /// over ground wins: it is laid on top).
    fn fill(&mut self, t: &[[f32; 2]], floor: Floor) {
        let lo = [
            t.iter().map(|p| p[0]).fold(f32::MAX, f32::min),
            t.iter().map(|p| p[1]).fold(f32::MAX, f32::min),
        ];
        let hi = [
            t.iter().map(|p| p[0]).fold(f32::MIN, f32::max),
            t.iter().map(|p| p[1]).fold(f32::MIN, f32::max),
        ];
        let (Some(a), Some(b)) = (self.cell_of(lo), self.cell_of(hi)) else {
            return;
        };
        let side = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        for j in a.1..=b.1 {
            for i in a.0..=b.0 {
                let m = self.middle((i, j));
                let s = [
                    side(t[0], t[1], m),
                    side(t[1], t[2], m),
                    side(t[2], t[0], m),
                ];
                if s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0) {
                    let f = &mut self.floor[j * self.w + i];
                    *f = (*f).max(floor);
                }
            }
        }
    }

    fn cell_of(&self, p: [f32; 2]) -> Option<(usize, usize)> {
        let i = ((p[0] - self.origin[0]) / CELL).floor();
        let j = ((p[1] - self.origin[1]) / CELL).floor();
        (i >= 0.0 && j >= 0.0 && (i as usize) < self.w && (j as usize) < self.h)
            .then_some((i as usize, j as usize))
    }

    fn middle(&self, (i, j): (usize, usize)) -> [f32; 2] {
        [
            self.origin[0] + (i as f32 + 0.5) * CELL,
            self.origin[1] + (j as f32 + 0.5) * CELL,
        ]
    }

    /// Whether there is grass at `p` (x, z).
    pub fn grass(&self, p: [f32; 2]) -> bool {
        self.floor_at(p) == Floor::Grass
    }

    /// What is underfoot at `p` (x, z).
    pub fn floor_at(&self, p: [f32; 2]) -> Floor {
        self.cell_of(p)
            .map_or(Floor::None, |(i, j)| self.floor[j * self.w + i])
    }

    /// How many patches are grass.
    pub fn grass_count(&self) -> usize {
        self.floor.iter().filter(|g| **g == Floor::Grass).count()
    }
}

/// Where the chimneys stand on `map`: at the top of each house-sized patch of pitched roof.
pub fn chimneys(map: &MapMesh) -> Vec<Vec3> {
    let mut roof = vec![false; map.positions.len()];
    for g in map.groups.iter().filter(|g| g.material == material::ROOF) {
        for r in roof
            .iter_mut()
            .skip(g.first as usize)
            .take(g.count as usize)
        {
            *r = true;
        }
    }
    // The highest roof corner in each patch, on a roof that slopes.
    let mut top: HashMap<(i32, i32), Vec3> = HashMap::new();
    for t in map.indices.as_chunks::<3>().0 {
        if !roof[t[0] as usize] {
            continue;
        }
        let p: Vec<Vec3> = t
            .iter()
            .map(|&i| Vec3::from(map.positions[i as usize]))
            .collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        if n.y.abs() > 0.97 || n.y.abs() < 0.2 {
            continue;
        }
        for q in p {
            let k = (
                (q.x / CHIMNEY_EVERY).floor() as i32,
                (q.z / CHIMNEY_EVERY).floor() as i32,
            );
            let e = top.entry(k).or_insert(q);
            if q.y > e.y {
                *e = q;
            }
        }
    }
    let mut out: Vec<Vec3> = top
        .into_values()
        .map(|q| q + Vec3::Y * CHIMNEY_HIGH)
        .collect();
    out.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.z.total_cmp(&b.z)));
    out
}

/// Where a built house's chimney stands: near one end of its roof.
pub fn house_chimney(p: &Piece) -> Option<Vec3> {
    (p.kind == Kind::House).then(|| {
        let (ax, az, bx, bz) = (p.a.x, p.a.z, p.b[0], p.b[1]);
        Vec3::new(
            ax + (bx - ax) * 0.25,
            p.a.y + p.height + CHIMNEY_HIGH,
            az + (bz - az) * 0.5,
        )
    })
}

/// Whether a built piece burns: wood (benches, stalls, fences) burns away, a house burns.
pub fn burns(p: &Piece) -> bool {
    matches!(
        p.kind,
        Kind::Bench | Kind::Stall | Kind::Fence | Kind::House
    )
}

/// The wooden piece of `built` burnt away whose middle was at `m` (x, z), if it is still there.
pub fn burnt_piece(built: &[Piece], m: [f32; 2]) -> Option<usize> {
    built.iter().position(|p| {
        burns(p) && p.kind != Kind::House && {
            let q = middle(p);
            (q[0] - m[0]).hypot(q[1] - m[1]) < 0.05
        }
    })
}

/// The middle of a built piece, on the ground (x, z).
pub fn middle(p: &Piece) -> [f32; 2] {
    [(p.a.x + p.b[0]) / 2.0, (p.a.z + p.b[1]) / 2.0]
}

/// A fire going: the patches burning (and for how long yet), those burnt, built pieces burning.
#[derive(Clone, Debug, Default)]
pub struct Blaze {
    burning: HashMap<(usize, usize), f32>,
    burnt: std::collections::HashSet<(usize, usize)>,
    /// Built pieces on fire: where (their middle) and for how long yet; a house's goes on
    /// smoking after (negative: smoking).
    pub pieces: Vec<([f32; 2], f32, bool)>,
    seed: u32,
}

impl Blaze {
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Sets the grass within `reach` metres of `at` on fire. How many patches caught.
    pub fn ignite(&mut self, land: &Land, at: [f32; 2], reach: f32) -> usize {
        let mut caught = 0;
        let n = (reach / CELL).ceil() as i32;
        for dj in -n..=n {
            for di in -n..=n {
                let p = [at[0] + di as f32 * CELL, at[1] + dj as f32 * CELL];
                if (p[0] - at[0]).hypot(p[1] - at[1]) > reach {
                    continue;
                }
                if let Some(c) = land.cell_of(p) {
                    caught += self.catch(land, c) as usize;
                }
            }
        }
        caught
    }

    fn catch(&mut self, land: &Land, c: (usize, usize)) -> bool {
        if land.floor[c.1 * land.w + c.0] != Floor::Grass
            || self.burning.contains_key(&c)
            || self.burnt.contains(&c)
            || self.burning.len() >= MOST
            || self.burning.len() + self.burnt.len() >= MOST_EVER
        {
            return false;
        }
        let t = BURNS * (0.75 + 0.5 * self.rand());
        self.burning.insert(c, t);
        true
    }

    /// Burns on `dt` seconds in `rain` (0 to 1): patches spread to their neighbours and burn
    /// out, and set the built pieces near them on fire (those in `built` that `burns`). Gives
    /// the wooden pieces burnt away just now (their middles): the player takes them off the map.
    pub fn step(&mut self, land: &Land, built: &[Piece], dt: f32, rain: f32) -> Vec<[f32; 2]> {
        let rain = rain.clamp(0.0, 1.0);
        // Rain shortens the burning and slows the spread; a downpour (over 0.8) puts it out.
        let shorten = 1.0 + rain * 3.0;
        let spread = SPREADS * (1.0 - rain).max(0.0) * if rain > 0.8 { 0.0 } else { 1.0 };
        let mut catch = Vec::new();
        let mut out = Vec::new();
        // In a fixed order (a map's own is not), so the same fire spreads the same way.
        let mut now: Vec<((usize, usize), f32)> =
            self.burning.iter().map(|(k, v)| (*k, *v)).collect();
        now.sort_unstable_by_key(|x| x.0);
        for (c, left) in now {
            let left = left - dt * shorten;
            if left <= 0.0 {
                self.burning.remove(&c);
                self.burnt.insert(c);
                continue;
            }
            self.burning.insert(c, left);
            if self.rand() < spread * dt {
                let (di, dj) = [(1, 0), (-1, 0), (0, 1), (0, -1)][(self.rand() * 4.0) as usize % 4];
                let (i, j) = (c.0 as i64 + di, c.1 as i64 + dj);
                if i >= 0 && j >= 0 && (i as usize) < land.w && (j as usize) < land.h {
                    catch.push((i as usize, j as usize));
                }
            }
        }
        for c in catch {
            self.catch(land, c);
        }
        // Built pieces next to a burning patch catch.
        for p in built.iter().filter(|p| burns(p)) {
            let m = middle(p);
            if self.pieces.iter().any(|q| q.0 == m) {
                continue;
            }
            let reach = if p.kind == Kind::House {
                // A house catches along its walls.
                let half = (p.b[0] - p.a.x).abs().max((p.b[1] - p.a.z).abs()) / 2.0;
                half + CATCHES
            } else {
                CATCHES
            };
            let near = self.burning.keys().any(|&c| {
                let q = land.middle(c);
                (q[0] - m[0]).hypot(q[1] - m[1]) < reach
            });
            if near {
                let house = p.kind == Kind::House;
                self.pieces
                    .push((m, if house { HOUSE_BURNS } else { WOOD_BURNS }, house));
            }
        }
        // A downpour puts out what burns on them too.
        if rain > 0.8 {
            self.pieces.retain(|q| q.1 <= 0.0);
        }
        for q in &mut self.pieces {
            q.1 -= dt * shorten;
            if q.1 <= 0.0 && !q.2 && q.1 > -1000.0 {
                out.push(q.0);
                q.1 = -1000.0;
            }
        }
        // A house burnt out smokes on for a minute.
        self.pieces.retain(|q| !(q.2 && q.1 < -60.0));
        out
    }

    /// The patches burning now (their middles, on the ground) and how hot (0 to 1: hottest in
    /// the middle of their burning).
    pub fn flames<'a>(&'a self, land: &'a Land) -> impl Iterator<Item = ([f32; 2], f32)> + 'a {
        self.burning.iter().map(|(&c, &left)| {
            let k = (left / BURNS).clamp(0.0, 1.0);
            (land.middle(c), (4.0 * k * (1.0 - k)).clamp(0.3, 1.0))
        })
    }

    /// How many patches burn now, and have burnt.
    pub fn count(&self) -> (usize, usize) {
        (self.burning.len(), self.burnt.len())
    }

    /// Whether `p` (x, z) is in a burning patch.
    pub fn on_fire(&self, land: &Land, p: [f32; 2]) -> bool {
        land.cell_of(p)
            .is_some_and(|c| self.burning.contains_key(&c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::Group;

    /// A flat field 60 m square, green ground, with a road (grey) 6 m wide across it at z = 30,
    /// and a house with a pitched roof (its top at 8 m) near the far corner.
    fn field() -> MapMesh {
        let mut positions = vec![
            [0.0, 0.0, 0.0],
            [60.0, 0.0, 0.0],
            [60.0, 0.0, 27.0],
            [0.0, 0.0, 27.0],
            [0.0, 0.0, 33.0],
            [60.0, 0.0, 33.0],
            [60.0, 0.0, 60.0],
            [0.0, 0.0, 60.0],
            // the road
            [0.0, 0.0, 27.0],
            [60.0, 0.0, 27.0],
            [60.0, 0.0, 33.0],
            [0.0, 0.0, 33.0],
        ];
        // the roof: two slopes meeting at x = 55, 8 m up
        positions.extend([
            [50.0, 6.0, 44.0],
            [55.0, 8.0, 44.0],
            [55.0, 8.0, 52.0],
            [50.0, 6.0, 52.0],
        ]);
        let indices = vec![
            0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15,
        ];
        let groups = vec![
            Group {
                first: 0,
                count: 8,
                color: [0.3, 0.55, 0.25],
                material: material::GROUND,
            },
            Group {
                first: 8,
                count: 4,
                color: [0.2, 0.2, 0.22],
                material: material::ROAD,
            },
            Group {
                first: 12,
                count: 4,
                color: [0.6, 0.25, 0.2],
                material: material::ROOF,
            },
        ];
        MapMesh {
            positions,
            indices,
            groups,
        }
    }

    #[test]
    fn grass_burns_spreads_and_stops_at_the_road() {
        let map = field();
        let land = Land::of(&map);
        assert!(land.grass([10.0, 10.0]) && land.grass([10.0, 50.0]));
        assert!(!land.grass([10.0, 30.0]), "the road is not grass");
        assert_eq!(land.floor_at([10.0, 30.0]), Floor::Road);
        assert_eq!(land.floor_at([10.0, 10.0]), Floor::Grass);
        assert_eq!(land.floor_at([-50.0, 10.0]), Floor::None);
        let mut b = Blaze {
            seed: 7,
            ..Blaze::default()
        };
        assert!(b.ignite(&land, [20.0, 15.0], BLAST_FIRE) > 5);
        // It spreads, burns out where it began, and never crosses the road.
        let mut most = 0;
        for _ in 0..(60 * 60) {
            b.step(&land, &[], 1.0 / 60.0, 0.0);
            most = most.max(b.count().0);
            assert!(b.flames(&land).all(|(p, _)| p[1] < 27.0), "over the road");
        }
        let (burning, burnt) = b.count();
        assert!(burnt > 40, "it spread: {burnt}");
        assert!(most <= MOST && burning + burnt <= MOST_EVER);
        assert!(!b.on_fire(&land, [20.0, 15.0]), "burnt out where it began");
        // A second fire where it burnt: nothing left to burn.
        assert_eq!(b.ignite(&land, [20.0, 15.0], 1.0), 0);
    }

    #[test]
    fn rain_slows_it_and_a_downpour_puts_it_out() {
        let land = Land::of(&field());
        let run = |rain: f32| {
            let mut b = Blaze {
                seed: 3,
                ..Blaze::default()
            };
            b.ignite(&land, [20.0, 15.0], BLAST_FIRE);
            for _ in 0..(30 * 60) {
                b.step(&land, &[], 1.0 / 60.0, rain);
            }
            b.count().1
        };
        let (dry, wet, pour) = (run(0.0), run(0.5), run(1.0));
        assert!(wet < dry && pour <= wet, "{dry} {wet} {pour}");
        assert!(pour < 20, "{pour}");
        // Nothing built burns away in a downpour.
        let built = crate::built::parse(&[10.0, 20.0, 0.0, 15.0, 21.0, 15.0, 1.0]);
        let mut b = Blaze::default();
        b.ignite(&land, [20.0, 15.0], BLAST_FIRE);
        let mut gone = Vec::new();
        for _ in 0..(20 * 60) {
            gone.extend(b.step(&land, &built, 1.0 / 60.0, 1.0));
        }
        assert!(gone.is_empty() && b.pieces.is_empty());
    }

    #[test]
    fn wooden_things_burn_away_and_houses_burn() {
        let land = Land::of(&field());
        let flat = [
            10.0, 20.0, 0.0, 15.0, 21.0, 15.0, 1.0, // a bench near the fire
            10.0, 40.0, 0.0, 40.0, 41.0, 40.0, 1.0, // one over the road, far off
            1.0, 18.0, 0.0, 10.0, 24.0, 14.0, 1.0, // a house of one floor next to it
        ];
        let built = crate::built::parse(&flat);
        let mut b = Blaze {
            seed: 11,
            ..Blaze::default()
        };
        b.ignite(&land, [20.0, 15.0], BLAST_FIRE);
        let mut gone = Vec::new();
        for _ in 0..(40 * 60) {
            gone.extend(b.step(&land, &built, 1.0 / 60.0, 0.0));
        }
        assert_eq!(gone, vec![middle(&built[0])], "the near bench burnt away");
        assert!(b.pieces.iter().any(|q| q.2), "the house caught");
        // Chimneys: the map's house has one at its roof top; a built house has one.
        let c = chimneys(&field());
        assert_eq!(c.len(), 1);
        assert!((c[0] - Vec3::new(55.0, 8.0 + CHIMNEY_HIGH, 48.0)).length() < 4.5);
        assert!(house_chimney(&built[2]).is_some_and(|t| t.y > built[2].height));
        assert!(house_chimney(&built[0]).is_none());
    }

    #[test]
    fn footsteps_sound_of_what_is_underfoot_and_the_weather() {
        use crate::sound::{Underfoot, underfoot};
        let land = Land::of(&field());
        let pond = crate::built::parse(&[6.0, 5.0, 0.0, 5.0, 9.0, 9.0, 1.0]);
        let at = |p: [f32; 2], rain: f32, snow: f32| underfoot(&land, &pond, p, rain, snow);
        assert_eq!(at([20.0, 15.0], 0.0, 0.0), Underfoot::Grass);
        assert_eq!(at([20.0, 30.0], 0.0, 0.0), Underfoot::Hard);
        assert_eq!(at([7.0, 7.0], 0.0, 0.0), Underfoot::Water);
        assert_eq!(at([-40.0, 7.0], 0.0, 0.0), Underfoot::Hard, "off the map");
        // Rain wets the road, not the grass; snow lies on the grass, and on the road only when
        // it is deep.
        assert_eq!(at([20.0, 30.0], 0.6, 0.0), Underfoot::Wet);
        assert_eq!(at([20.0, 15.0], 0.6, 0.0), Underfoot::Grass);
        assert_eq!(at([20.0, 15.0], 0.0, 0.3), Underfoot::Snow);
        assert_eq!(at([20.0, 30.0], 0.0, 0.3), Underfoot::Hard);
        assert_eq!(at([20.0, 30.0], 0.0, 0.8), Underfoot::Snow);
        // Wading beats snow.
        assert_eq!(at([7.0, 7.0], 0.0, 0.8), Underfoot::Water);
    }

    #[test]
    fn ground_laid_in_the_editor_changes_what_is_underfoot_and_what_burns() {
        use crate::sound::{Underfoot, underfoot};
        let mut land = Land::of(&field());
        // A wooden deck on the grass (10..16, 10..14), paving on the road (18..24, 28..32), and
        // grass laid over the road at (30..34, 28..32), each a piece of seven numbers.
        let built = crate::built::parse(&[
            18.0, 10.0, 0.0, 10.0, 16.0, 14.0, 5.0, //
            18.0, 18.0, 0.0, 28.0, 24.0, 32.0, 4.0, //
            18.0, 30.0, 0.0, 28.0, 34.0, 32.0, 1.0,
        ]);
        let grass = land.grass_count();
        land.paint(&built);
        let at = |land: &Land, p: [f32; 2], rain: f32| underfoot(land, &built, p, rain, 0.0);
        assert_eq!(at(&land, [13.0, 12.0], 0.0), Underfoot::Wood);
        assert_eq!(at(&land, [21.0, 30.0], 0.0), Underfoot::Stone);
        assert_eq!(at(&land, [32.0, 30.0], 0.0), Underfoot::Grass);
        // Next to them, as before.
        assert_eq!(at(&land, [20.0, 15.0], 0.0), Underfoot::Grass);
        assert_eq!(at(&land, [27.0, 30.0], 0.0), Underfoot::Hard);
        // Boards and paving get wet in the rain; the deck does not burn, the laid grass does.
        assert_eq!(at(&land, [13.0, 12.0], 0.6), Underfoot::Wet);
        assert!(!land.grass([13.0, 12.0]) && land.grass([32.0, 30.0]));
        assert!(land.grass_count() != grass);
        // Taken away again: the map's own ground comes back.
        land.paint(&[]);
        assert_eq!(land.grass_count(), grass);
        assert_eq!(at(&land, [13.0, 12.0], 0.0), Underfoot::Grass);
    }
}
