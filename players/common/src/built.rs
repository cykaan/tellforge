//! Things built in the editor on top of the map: walls and houses, each a box. The page keeps them
//! as numbers, seven for each piece: kind, the first point (x, ground height, z), the second
//! point (x, z), and the height.
//!
//! A wall goes from the first point to the second, and so does a road (painted on the ground, not
//! in the way); a house fills the rectangle between them.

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
/// Every kind, in the order the players keep their meshes.
pub const KINDS: [(Kind, [f32; 3]); 3] =
    [(Kind::Wall, WALL), (Kind::House, HOUSE), (Kind::Road, ROAD)];
/// A house is at least this wide each way, metres.
const LEAST: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wall,
    House,
    Road,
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
            Kind::Road => Vec::new(),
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
        // A wall turned along z.
        let w = parse(&[0.0, 0.0, 0.0, 0.0, 0.0, 8.0, 3.0])[0];
        let end = w.matrix().transform_point3(Vec3::new(0.5, 0.0, 0.0));
        assert!(
            end.x.abs() < 1e-3 && (end.z - (8.0 + THICK / 2.0)).abs() < 1e-3,
            "{end}"
        );
    }
}
