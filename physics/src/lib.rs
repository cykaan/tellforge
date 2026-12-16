//! Rustreal physics (Rapier). Only games whose recipe has a `[physics]` part get it, so games
//! without it stay small.
//!
//! [`Obstacles`] is for build time: the factory uses it to find the ground walkers can use, so the
//! game itself needs no physics for that.
//!
//! First piece: boxes dropped over the map. The map's own triangles are the ground and walls they
//! hit, so they land on roofs and streets and pile up. The interface uses plain arrays so the
//! players do not depend on Rapier's maths types.

use rapier3d::prelude::*;

/// Where and how many boxes fall.
#[derive(Debug, Clone, PartialEq)]
pub struct Drop {
    pub count: usize,
    /// Edge length of a box, metres.
    pub size: f32,
    /// Boxes start over this square, centred on the map's centre: half its side, metres.
    pub spread: f32,
    /// Starting heights above the map's highest point, metres (lowest, highest).
    pub height: (f32, f32),
}

impl Default for Drop {
    fn default() -> Self {
        Drop {
            count: 100,
            size: 1.5,
            spread: 60.0,
            height: (10.0, 60.0),
        }
    }
}

/// Position and rotation (x, y, z, w) of one body.
pub type Pose = ([f32; 3], [f32; 4]);

pub struct World {
    world: PhysicsWorld,
    boxes: Vec<RigidBodyHandle>,
    /// Time not yet simulated, seconds (the world moves in fixed 1/60 s steps).
    pending: f32,
}

/// The same small sequence of "random" numbers every time, so a game looks the same on every run.
struct Seq(u64);

impl Seq {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The map as something to bump into, for checking where things fit.
pub struct Obstacles {
    mesh: rapier3d::parry::shape::TriMesh,
}

impl Obstacles {
    pub fn new(map: &rr_format::MapMesh) -> Result<Obstacles, String> {
        let vertices = map
            .positions
            .iter()
            .map(|p| Vector::new(p[0], p[1], p[2]))
            .collect();
        let triangles = map.indices.as_chunks::<3>().0.to_vec();
        let mesh = rapier3d::parry::shape::TriMesh::new(vertices, triangles)
            .map_err(|e| format!("map collision mesh: {e}"))?;
        Ok(Obstacles { mesh })
    }

    /// True when nothing stands between two points.
    pub fn sees(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        use rapier3d::parry::query::{Ray, RayCast};
        let way: [f32; 3] = std::array::from_fn(|k| to[k] - from[k]);
        let ray = Ray::new(
            Vector::new(from[0], from[1], from[2]),
            Vector::new(way[0], way[1], way[2]),
        );
        !self.mesh.intersects_local_ray(&ray, 1.0)
    }

    /// Where someone can stand at (x, z), and whether nothing at all is above them there: the
    /// lowest surface (with the kerbs and roads laid on it) that has `room` metres free over it,
    /// so also under a tree. Inside buildings there is such a floor too.
    pub fn floor(&self, x: f32, z: f32, room: f32) -> Option<(f32, bool)> {
        use rapier3d::parry::query::{Ray, RayCast};
        let bottom = self.mesh.local_aabb().mins.y - 10.0;
        let next = |y: f32| {
            let up = Ray::new(Vector::new(x, y, z), Vector::new(0.0, 1.0, 0.0));
            self.mesh.cast_local_ray(&up, f32::MAX, true).map(|t| y + t)
        };
        let mut floor = next(bottom)?;
        // Surfaces laid close over each other count as one; a little above, to leave the last.
        for _ in 0..32 {
            match next(floor + 0.005) {
                Some(y) if y - floor < 0.6 => floor = y.max(floor + 0.005),
                Some(y) => return (y - floor >= room).then_some((floor, false)),
                None => return Some((floor, true)),
            }
        }
        None
    }

    /// Height of the first thing straight down from high above (x, z): the ground, or a roof,
    /// a tree top or anything else in the way. `None` off the map.
    pub fn first_below(&self, x: f32, z: f32) -> Option<f32> {
        use rapier3d::parry::query::{Ray, RayCast};
        let top = self.mesh.local_aabb().maxs.y + 10.0;
        let down = Ray::new(Vector::new(x, top, z), Vector::new(0.0, -1.0, 0.0));
        self.mesh
            .cast_local_ray(&down, f32::MAX, true)
            .map(|t| top - t)
    }
}

/// A box for drawing: edge 1, centred, wood-coloured; 36 vertices of position, normal and colour
/// (9 floats each), the layout both players use. Scale it by the box size when drawing.
pub fn box_vertices() -> Vec<f32> {
    let mut v = Vec::with_capacity(36 * 9);
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let n = std::array::from_fn::<f32, 3, _>(|k| if k == axis { sign } else { 0.0 });
            let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |a: f32, b: f32| {
                let mut p = [0.0f32; 3];
                p[axis] = 0.5 * sign;
                p[u] = 0.5 * a;
                p[w] = 0.5 * b * sign;
                p
            };
            for (a, b) in [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ] {
                v.extend(corner(a, b));
                v.extend(n);
                v.extend([0.42, 0.24, 0.1]);
            }
        }
    }
    v
}

impl World {
    pub fn new(map: &rr_format::MapMesh, drop: &Drop) -> Result<World, String> {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -9.81, 0.0);

        // The map, as one fixed triangle mesh.
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &map.positions {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        if !map.positions.is_empty() && map.indices.len() >= 3 {
            let vertices = map
                .positions
                .iter()
                .map(|p| Vector::new(p[0], p[1], p[2]))
                .collect();
            let triangles = map.indices.as_chunks::<3>().0.to_vec();
            let ground = ColliderBuilder::trimesh_with_flags(
                vertices,
                triangles,
                TriMeshFlags::FIX_INTERNAL_EDGES,
            )
            .map_err(|e| format!("map collision mesh: {e}"))?
            .friction(0.8);
            world.insert_collider(ground, None);
        } else {
            (lo, hi) = ([0.0; 3], [0.0; 3]);
        }

        // The boxes, spread over the square around the map's centre.
        let (cx, cz) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
        let half = drop.size / 2.0;
        let mut seq = Seq(0x5eed);
        let mut boxes = Vec::with_capacity(drop.count);
        for _ in 0..drop.count {
            let mut r = || seq.next();
            let at = Vector::new(
                cx + (r() * 2.0 - 1.0) * drop.spread,
                hi[1] + drop.height.0 + r() * (drop.height.1 - drop.height.0),
                cz + (r() * 2.0 - 1.0) * drop.spread,
            );
            let spin = Vector::new(r() * 3.0, r() * 3.0, r() * 3.0);
            let body = RigidBodyBuilder::dynamic()
                .translation(at)
                .rotation(spin)
                .ccd_enabled(true);
            let shape = ColliderBuilder::cuboid(half, half, half)
                .restitution(0.2)
                .friction(0.7);
            boxes.push(world.insert(body, shape).0);
        }
        Ok(World {
            world,
            boxes,
            pending: 0.0,
        })
    }

    /// Moves the world `dt` seconds on (at most a quarter second at a time, so a hidden tab
    /// coming back does not freeze the page catching up).
    pub fn advance(&mut self, dt: f32) {
        let step = self.world.integration_parameters.dt;
        self.pending = (self.pending + dt).min(0.25);
        while self.pending >= step {
            self.world.step();
            self.pending -= step;
        }
    }

    pub fn box_count(&self) -> usize {
        self.boxes.len()
    }

    /// Current poses of all boxes, in the order they were made.
    pub fn box_poses(&self, out: &mut Vec<Pose>) {
        out.clear();
        for h in &self.boxes {
            let b = &self.world.bodies[*h];
            let (t, r) = (b.translation(), b.rotation());
            out.push(([t.x, t.y, t.z], [r.x, r.y, r.z, r.w]));
        }
    }

    /// How many boxes are still moving.
    pub fn awake(&self) -> usize {
        self.boxes
            .iter()
            .filter(|h| !self.world.bodies[**h].is_sleeping())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 100 m square floor with one 10 m tall, 20 m wide block in the middle.
    fn town() -> rr_format::MapMesh {
        let mut m = rr_format::MapMesh::default();
        let mut quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| {
            let i = m.positions.len() as u32;
            m.positions.extend([a, b, c, d]);
            m.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        };
        quad(
            [-50.0, 0.0, -50.0],
            [-50.0, 0.0, 50.0],
            [50.0, 0.0, 50.0],
            [50.0, 0.0, -50.0],
        );
        quad(
            [-10.0, 10.0, -10.0],
            [-10.0, 10.0, 10.0],
            [10.0, 10.0, 10.0],
            [10.0, 10.0, -10.0],
        );
        for (a, b) in [
            ((-10.0, -10.0), (10.0, -10.0)),
            ((10.0, -10.0), (10.0, 10.0)),
            ((10.0, 10.0), (-10.0, 10.0)),
            ((-10.0, 10.0), (-10.0, -10.0)),
        ] {
            quad(
                [a.0, 0.0, a.1],
                [b.0, 0.0, b.1],
                [b.0, 10.0, b.1],
                [a.0, 10.0, a.1],
            );
        }
        m
    }

    #[test]
    fn boxes_fall_land_and_stop() {
        let drop = Drop {
            count: 60,
            size: 1.0,
            spread: 30.0,
            height: (5.0, 20.0),
        };
        let mut w = World::new(&town(), &drop).unwrap();
        let mut poses = Vec::new();
        w.box_poses(&mut poses);
        assert!(
            poses.iter().all(|p| p.0[1] > 14.0),
            "boxes start above the block"
        );
        for _ in 0..20 * 60 {
            w.advance(1.0 / 60.0);
        }
        w.box_poses(&mut poses);
        let on_roof = poses
            .iter()
            .filter(|p| p.0[1] > 10.0 && p.0[1] < 12.0)
            .count();
        let on_floor = poses
            .iter()
            .filter(|p| p.0[1] > 0.0 && p.0[1] < 3.0)
            .count();
        assert!(
            poses.iter().all(|p| p.0[1] > 0.0),
            "nothing falls through the floor"
        );
        assert!(
            on_roof > 0 && on_floor > 0,
            "some on the roof ({on_roof}), some on the floor ({on_floor})"
        );
        assert!(
            w.awake() < drop.count / 4,
            "most boxes have stopped ({} still moving)",
            w.awake()
        );
    }

    #[test]
    fn same_start_every_time() {
        let a = World::new(&town(), &Drop::default()).unwrap();
        let b = World::new(&town(), &Drop::default()).unwrap();
        let (mut pa, mut pb) = (Vec::new(), Vec::new());
        a.box_poses(&mut pa);
        b.box_poses(&mut pb);
        assert_eq!(pa, pb);
    }

    #[test]
    fn a_long_pause_does_not_freeze_the_page() {
        let mut w = World::new(&town(), &Drop::default()).unwrap();
        let t = std::time::Instant::now();
        w.advance(3600.0);
        assert!(t.elapsed().as_secs() < 5);
    }

    #[test]
    fn first_thing_below_is_the_floor_or_the_roof() {
        let o = Obstacles::new(&town()).unwrap();
        assert_eq!(o.first_below(30.0, 30.0), Some(0.0));
        assert_eq!(o.first_below(0.0, 0.0), Some(10.0));
        assert_eq!(o.first_below(80.0, 0.0), None);
        assert_eq!(o.floor(30.0, 30.0, 1.9), Some((0.0, true)));
        assert_eq!(o.floor(80.0, 0.0, 1.9), None);
        // The block stands on the floor: in it there is room, under its roof.
        assert!(matches!(o.floor(0.0, 0.0, 1.9), Some((y, false)) if y < 0.1));
        assert_eq!(o.floor(0.0, 0.0, 11.0), None);
    }

    #[test]
    fn box_mesh_is_a_closed_unit_cube() {
        let v = box_vertices();
        assert_eq!(v.len(), 36 * 9);
        for p in v.as_chunks::<9>().0 {
            assert!(p[..3].iter().all(|c| c.abs() == 0.5), "corner {p:?}");
        }
    }

    #[test]
    fn empty_map_still_works() {
        let mut w = World::new(
            &rr_format::MapMesh::default(),
            &Drop {
                count: 3,
                ..Drop::default()
            },
        )
        .unwrap();
        w.advance(1.0);
        assert_eq!(w.box_count(), 3);
    }
}
