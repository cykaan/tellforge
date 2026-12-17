//! Things built in the editor on top of the map: walls and houses, each a box. The page keeps them
//! as numbers, seven for each piece: kind, the first point (x, ground height, z), the second
//! point (x, z), and the height.
//!
//! A wall goes from the first point to the second, and so does a road (painted on the ground, not
//! in the way); a house fills the rectangle between them; a hill rises round the first point, as
//! far out as the second, and the ground is lifted under it so it can be walked up.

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
/// How many numbers one hill's mesh has (see `hill_mesh`).
pub const HILL_FLOATS: usize = 10 * 28 * 6 * 9;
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
}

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
            // A hill is its own mesh (see `hill_mesh`); the matrix is not used.
            Kind::Hill => Mat4::IDENTITY,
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

    /// The ground it stands on, as rectangles (x0, z0, x1, z1) no one can walk into.
    pub fn rects(&self) -> Vec<[f32; 4]> {
        let (ax, az) = (self.a.x, self.a.z);
        let (bx, bz) = (self.b[0], self.b[1]);
        match self.kind {
            Kind::Road | Kind::Hill => Vec::new(),
            Kind::Wall => {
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
    /// A hill's middle (x, z), radius and height (kept gentle enough to walk up).
    pub fn hill(&self) -> Option<([f32; 2], f32, f32)> {
        (self.kind == Kind::Hill).then(|| {
            let r = (self.b[0] - self.a.x).hypot(self.b[1] - self.a.z).max(2.0);
            ([self.a.x, self.a.z], r, self.height.min(r * STEEPEST))
        })
    }
}

/// How high a hill is `d` metres from its middle: smooth, flat at the top and at its foot.
fn rise(d: f32, r: f32, h: f32) -> f32 {
    if d >= r {
        0.0
    } else {
        h * 0.5 * (1.0 + (std::f32::consts::PI * d / r).cos())
    }
}

/// The hills among `pieces` as one mesh, in the map's own terms: position, normal, colour for each
/// corner (nine numbers), three corners a triangle.
pub fn hill_mesh(pieces: &[Piece]) -> Vec<f32> {
    const RINGS: usize = 10;
    const SIDES: usize = 28;
    let mut v = Vec::new();
    for p in pieces {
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
                [c[0] + d * dx, p.a.y + rise(d, r, h) + 0.01, c[1] + d * dz],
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
                for i in [0, 2, 1, 0, 3, 2] {
                    v.extend(q[i].0);
                    v.extend(q[i].1);
                    v.extend(HILL);
                }
            }
        }
    }
    v
}

/// Ground lifted by hills on one walking grid, kept so it can be put back when the hills change
/// (in the editor). Cells no one can walk on stay as they are.
#[derive(Default, Debug)]
pub struct Lifts {
    was: Vec<(usize, f32)>,
}

impl Lifts {
    /// Puts back what was lifted, then lifts the ground under `pieces`' hills. Gives how many
    /// cells are lifted now.
    pub fn apply(&mut self, g: &mut rr_nav::NavGrid, pieces: &[Piece]) -> usize {
        for &(i, h) in self.was.iter().rev() {
            if !g.heights[i].is_nan() {
                g.heights[i] = h;
            }
        }
        self.was.clear();
        let mut add: std::collections::HashMap<usize, f32> = Default::default();
        for (c, r, h) in pieces.iter().filter_map(Piece::hill) {
            let (x0, z0, x1, z1) = {
                let cell = |v: f32, o: f32| ((v - o) / g.cell).round() as i64;
                (
                    cell(c[0] - r, g.origin[0]).max(0),
                    cell(c[1] - r, g.origin[1]).max(0),
                    cell(c[0] + r, g.origin[0]).min(g.w as i64 - 1),
                    cell(c[1] + r, g.origin[1]).min(g.h as i64 - 1),
                )
            };
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let i = z as usize * g.w + x as usize;
                    let p = g.centre(i);
                    let up = rise((p[0] - c[0]).hypot(p[1] - c[1]), r, h);
                    if up > 0.0 && !g.heights[i].is_nan() {
                        let e = add.entry(i).or_insert(0.0);
                        *e = e.max(up);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_and_houses_from_numbers() {
        let p = parse(&[
            0.0, 0.0, 1.0, 0.0, 10.0, 0.0, 3.0, // a wall along x
            1.0, 20.0, 0.0, 20.0, 30.0, 28.0, 6.0, // a house
            7.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, // unknown: left out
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
        let mesh = hill_mesh(&hills);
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
        assert!(lifts.apply(&mut g, &hills) > 500);
        assert!((g.heights[10 * 40 + 10] - 5.0).abs() < 1e-4);
        assert!(g.heights[0].is_nan(), "a blocked cell stays blocked");
        // Gentle: no step between cells is too high to walk.
        for z in 0..40 {
            for x in 0..39 {
                let (a, b) = (g.heights[z * 40 + x], g.heights[z * 40 + x + 1]);
                assert!(a.is_nan() || b.is_nan() || (a - b).abs() <= 0.4, "{a} {b}");
            }
        }
        lifts.apply(&mut g, &[]);
        assert!(
            g.heights.iter().all(|h| h.is_nan() || *h == 0.0),
            "put back"
        );
        // A wall turned along z.
        let w = parse(&[0.0, 0.0, 0.0, 0.0, 0.0, 8.0, 3.0])[0];
        let end = w.matrix().transform_point3(Vec3::new(0.5, 0.0, 0.0));
        assert!(
            end.x.abs() < 1e-3 && (end.z - (8.0 + THICK / 2.0)).abs() < 1e-3,
            "{end}"
        );
    }
}
