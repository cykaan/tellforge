//! Limbs that hang limp: a thrown body's arms, legs and head each swing on their own from where
//! they join the body, as pendulums. Gravity pulls each down, the body's jolts (the hit, the
//! landing) swing them, a joint bends only so far, and a limb that reaches the ground stays on it.
//! The body itself goes as `stumble` has it; this only turns the limbs on top of that pose.
//!
//! Which nodes are limbs comes from the model alone: the root's children that carry triangles
//! (arms, legs, the head), and their children with triangles of their own (forearms, shins).

use glam::{Mat4, Quat, Vec3};
use rr_anim::Rig;
use rr_format::Model;

const FALL: f32 = 9.8;
/// How quickly a swing dies away (per second).
const DAMP: f32 = 2.5;
/// How far a limb bends from its pose (radians): from the body, then at the elbow or knee; a
/// head (whose weight is above where it joins) only a little.
const LIMIT_LIMB: f32 = 1.5;
const LIMIT_LOWER: f32 = 1.7;
const LIMIT_HEAD: f32 = 0.5;
/// A limb's middle is kept this high over the ground, metres.
const ABOVE: f32 = 0.1;

/// One limb: its node, every node that moves with it, where it turns (its top, or a head's
/// bottom) and the middle of its weight, both in its node's own terms, and how far it bends.
#[derive(Clone, Debug)]
struct Joint {
    node: usize,
    below: Vec<usize>,
    pivot: Vec3,
    weight: Vec3,
    limit: f32,
}

/// A model's limbs, parents before their children.
#[derive(Clone, Debug, Default)]
pub struct Joints {
    joints: Vec<Joint>,
}

impl Joints {
    /// The limbs of `model` (whose rig is `rig`). Where a limb turns comes from its shape, not its
    /// node (models often put every node at the same place): an arm or leg turns at its top, a
    /// part above the body (a head) at its bottom.
    pub fn of(model: &Model, rig: &mut Rig) -> Joints {
        let parents = rig.parents().to_vec();
        let n = parents.len();
        let mut rest = Vec::new();
        rig.pose(0.0, &mut rest);
        if rest.len() < n {
            return Joints::default();
        }
        let root = rig.root();
        let kids = |k: usize| -> Vec<usize> { (0..n).filter(|&c| parents[c] == Some(k)).collect() };
        let under = |top: usize| -> Vec<usize> {
            (0..n)
                .filter(|&k| {
                    let mut at = Some(k);
                    while let Some(a) = at {
                        if a == top {
                            return true;
                        }
                        at = parents[a];
                    }
                    false
                })
                .collect()
        };
        let has_shape = |k: usize| model.parts.iter().any(|p| p.node as usize == k);
        // The box round the triangles of some nodes, in the world of the rest pose.
        let bounds = |nodes: &[usize]| -> Option<(Vec3, Vec3)> {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for p in model
                .parts
                .iter()
                .filter(|p| nodes.contains(&(p.node as usize)))
            {
                let m = rest[p.node as usize];
                for v in &p.vertices {
                    let w = m.transform_point3(Vec3::new(v[0], v[1], v[2]));
                    lo = lo.min(w);
                    hi = hi.max(w);
                }
            }
            (lo.x <= hi.x).then_some((lo, hi))
        };
        // A child that is only its parent's shape (the parent has none of its own, the child sits
        // where it does and has no children) is part of the parent, not a limb of its own.
        let shape_of = |k: usize, c: usize| {
            !has_shape(k)
                && kids(c).is_empty()
                && rest[c]
                    .w_axis
                    .truncate()
                    .distance(rest[k].w_axis.truncate())
                    < 1e-3
        };
        let body_top = bounds(&[root]).map_or(f32::MAX, |(_, hi)| hi.y);
        let mut joints = Vec::new();
        let add = |k: usize, lower: bool, joints: &mut Vec<Joint>| -> bool {
            let mut own = vec![k];
            own.extend(kids(k).into_iter().filter(|&c| shape_of(k, c)));
            let Some((lo, hi)) = bounds(&own) else {
                return false;
            };
            let mid = (lo + hi) / 2.0;
            let head = !lower && lo.y >= body_top - 0.05 * (hi.y - lo.y);
            let pivot = Vec3::new(mid.x, if head { lo.y } else { hi.y }, mid.z);
            let to_own = rest[k].inverse();
            joints.push(Joint {
                node: k,
                below: under(k),
                pivot: to_own.transform_point3(pivot),
                weight: to_own.transform_point3(mid),
                limit: if lower {
                    LIMIT_LOWER
                } else if head {
                    LIMIT_HEAD
                } else {
                    LIMIT_LIMB
                },
            });
            true
        };
        for top in kids(root) {
            if !add(top, false, &mut joints) {
                continue;
            }
            // Its own children with a shape of their own: forearm, shin.
            for c in kids(top).into_iter().filter(|&c| !shape_of(top, c)) {
                add(c, true, &mut joints);
            }
        }
        Joints { joints }
    }

    /// How many limbs.
    pub fn len(&self) -> usize {
        self.joints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.joints.is_empty()
    }
}

/// How one body's limbs swing just now.
#[derive(Clone, Debug, Default)]
pub struct Limp {
    /// Each limb's turn from its pose (radians about an axis, in the world) and how fast.
    turn: Vec<Vec3>,
    spin: Vec<Vec3>,
    /// Where each limb joined the body last time, and how fast that moved.
    was: Vec<Option<(Vec3, Vec3)>>,
}

impl Limp {
    /// Swings the limbs `dt` seconds on and turns them so in `mats` (the body's node matrices,
    /// in the world, as posed): `how` from 0 (as posed) to 1 (all limp), `floor` the ground's
    /// height there.
    pub fn step(&mut self, joints: &Joints, mats: &mut [Mat4], dt: f32, how: f32, floor: f32) {
        let n = joints.joints.len();
        if self.turn.len() != n {
            self.turn = vec![Vec3::ZERO; n];
            self.spin = vec![Vec3::ZERO; n];
            self.was = vec![None; n];
        }
        let dt = dt.clamp(1e-4, 0.05);
        for (k, j) in joints.joints.iter().enumerate() {
            let Some(m) = mats.get(j.node).copied() else {
                continue;
            };
            let pivot = m.transform_point3(j.pivot);
            let r0 = m.transform_point3(j.weight) - pivot;
            if r0.length_squared() < 1e-6 {
                continue;
            }
            // How the joint itself is being moved: its swing feels that as a push the other way.
            let (vel, acc) = match self.was[k] {
                Some((p, v)) => {
                    let vel = (pivot - p) / dt;
                    (vel, ((vel - v) / dt).clamp_length_max(80.0))
                }
                None => (Vec3::ZERO, Vec3::ZERO),
            };
            self.was[k] = Some((pivot, vel));
            let q = Quat::from_scaled_axis(self.turn[k]);
            let r = q * r0;
            let pull = Vec3::new(0.0, -FALL, 0.0) - acc;
            let mut push = r.cross(pull) / r.length_squared();
            // On the ground it stays: pushed back up, and rubbing.
            let low = pivot.y + r.y - (floor + ABOVE);
            if low < 0.0 {
                push += r.cross(Vec3::Y) * (-low) * 400.0 / r.length_squared();
                self.spin[k] *= (-dt * 12.0).exp();
            }
            self.spin[k] = (self.spin[k] + push * dt) * (-dt * DAMP).exp();
            self.turn[k] += self.spin[k] * dt;
            // Only so far: past it, it stops there.
            let t = self.turn[k];
            if t.length() > j.limit {
                let dir = t.normalize();
                self.turn[k] = dir * j.limit;
                let out = self.spin[k].dot(dir);
                if out > 0.0 {
                    self.spin[k] -= dir * out * 1.3;
                }
            }
            if how <= 0.0 {
                continue;
            }
            let turn = Quat::from_scaled_axis(self.turn[k] * how.min(1.0));
            let about = Mat4::from_translation(pivot)
                * Mat4::from_quat(turn)
                * Mat4::from_translation(-pivot);
            for &b in &j.below {
                if let Some(mb) = mats.get_mut(b) {
                    *mb = about * *mb;
                }
            }
        }
    }

    /// Back as posed: no swing left (for a body that stands up again).
    pub fn rest(&mut self) {
        self.turn.clear();
        self.spin.clear();
        self.was.clear();
    }

    /// How far the limbs are turned from their pose, the most of any (radians).
    pub fn most(&self) -> f32 {
        self.turn.iter().map(|t| t.length()).fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Node, Part, Show};

    /// A body (root, 1 m up, its trunk from 0.6 to 1.5 m) with a head on top, an arm hanging
    /// at its side (with a forearm) and a leg; each shape a thin triangle from its top down.
    fn body() -> Model {
        let node = |parent: Option<u32>, t: [f32; 3]| Node {
            parent,
            translation: t,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        // A triangle from `top` down to `bottom` (y, in the node's own terms).
        let tri = |node: u32, top: f32, bottom: f32| Part {
            node,
            vertices: [[-0.05, top], [0.05, top], [0.0, bottom]]
                .iter()
                .map(|v| [v[0], v[1], 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0])
                .collect(),
        };
        Model {
            nodes: vec![
                node(None, [0.0, 1.0, 0.0]),
                node(Some(0), [0.0, 0.5, 0.0]),  // head
                node(Some(0), [0.3, 0.4, 0.0]),  // arm, from the shoulder
                node(Some(2), [0.0, -0.3, 0.0]), // forearm, from the elbow
                node(Some(0), [0.1, -0.4, 0.0]), // leg, from the hip
            ],
            parts: vec![
                tri(0, 0.5, -0.4),
                tri(1, 0.35, 0.05),
                tri(2, 0.0, -0.3),
                tri(3, 0.0, -0.3),
                tri(4, 0.0, -0.5),
            ],
            clips: Vec::new(),
            show: Show::default(),
        }
    }

    #[test]
    fn limbs_hang_swing_and_stop_at_their_joints() {
        let m = body();
        let mut rig = Rig::new(&m);
        let joints = Joints::of(&m, &mut rig);
        // Head, arm, forearm, leg; each turns at its top, the head at its bottom.
        let limits: Vec<f32> = joints.joints.iter().map(|j| j.limit).collect();
        assert_eq!(
            limits,
            vec![LIMIT_HEAD, LIMIT_LIMB, LIMIT_LOWER, LIMIT_LIMB]
        );
        assert!((joints.joints[0].pivot.y - 0.05).abs() < 1e-5);
        assert!(joints.joints[1].pivot.y.abs() < 1e-5);
        let mut posed = Vec::new();
        rig.pose(0.0, &mut posed);
        let run = |posed: &[Mat4], frames: usize, floor: f32| {
            let mut limp = Limp::default();
            let mut mats = posed.to_vec();
            for _ in 0..frames {
                mats.copy_from_slice(posed);
                limp.step(&joints, &mut mats, 1.0 / 60.0, 1.0, floor);
            }
            (limp, mats)
        };
        // Standing still, arms and legs already hang: nothing moves much.
        let (limp, _) = run(&posed, 120, -10.0);
        assert!(limp.most() < 0.1, "{}", limp.most());
        // Lying on its back (turned over about +z at its middle): the arm, now sticking up and
        // out, falls; never past its joint.
        let lie = Mat4::from_translation(Vec3::Y)
            * Mat4::from_rotation_z(-1.4)
            * Mat4::from_translation(-Vec3::Y);
        let lying: Vec<Mat4> = posed.iter().map(|m| lie * *m).collect();
        let hand_of = |mats: &[Mat4]| mats[3].transform_point3(Vec3::new(0.0, -0.3, 0.0));
        let (limp, mats) = run(&lying, 300, -10.0);
        assert!(
            hand_of(&mats).y < hand_of(&lying).y - 0.2,
            "{} {}",
            hand_of(&mats),
            hand_of(&lying)
        );
        assert!(limp.most() <= LIMIT_LOWER + 1e-4);
        // With the ground just under it, the hand stays on top of it.
        let floor = hand_of(&lying).y - 0.25;
        let (_, mats) = run(&lying, 300, floor);
        assert!(
            hand_of(&mats).y > floor - 0.05,
            "{} {floor}",
            hand_of(&mats)
        );
        // A jolt (the body knocked sideways) swings the leg the other way.
        let foot_of = |mats: &[Mat4]| mats[4].transform_point3(Vec3::new(0.0, -0.5, 0.0));
        let mut limp = Limp::default();
        let mut mats = posed.clone();
        let mut trail = 0.0f32;
        for f in 0..20 {
            let at = if f < 10 { 0.0 } else { 0.08 * (f - 9) as f32 };
            for (m, p) in mats.iter_mut().zip(&posed) {
                *m = Mat4::from_translation(Vec3::X * at) * *p;
            }
            limp.step(&joints, &mut mats, 1.0 / 60.0, 1.0, -10.0);
            trail = trail.min(foot_of(&mats).x - (0.1 + at));
        }
        assert!(trail < -0.05, "the leg trails: {trail}");
        // Not limp at all: as posed.
        let mut limp = Limp::default();
        mats.clone_from(&posed);
        limp.step(&joints, &mut mats, 1.0 / 60.0, 0.0, -10.0);
        assert_eq!(mats, posed);
    }
}
