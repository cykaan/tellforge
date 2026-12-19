// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Feet on the ground: a walk made on flat ground, played on a slope or a step, leaves one foot in
//! the air and the other in the ground. Each leg here is bent to fit: the body goes down as far as
//! the lower foot needs, and the other leg bends at the knee so its foot comes up onto the ground
//! there. The animation's own lift of a foot (in a step) is kept on top.
//!
//! Which nodes are legs comes from the model alone: the root's children whose shape reaches down
//! to the feet, each with a child of its own shape below (a shin). Where each turns comes from
//! its shape: the hip at the top of the thigh, the knee at the top of the shin, the foot at the
//! bottom of the shin.

use glam::{Mat4, Quat, Vec3};
use rr_anim::Rig;
use rr_format::Model;

/// One leg: its thigh and shin nodes, every node moving with each, and the hip, knee and foot,
/// each in the terms of the node it moves with.
#[derive(Clone, Debug)]
struct Leg {
    thigh: usize,
    shin: usize,
    with_thigh: Vec<usize>,
    with_shin: Vec<usize>,
    hip: Vec3,
    knee: Vec3,
    foot: Vec3,
}

/// A model's legs (none if it has no knees to bend).
#[derive(Clone, Debug, Default)]
pub struct Legs {
    legs: Vec<Leg>,
}

/// The ground under a point (x, z), if any.
pub trait Ground {
    fn under(&self, x: f32, z: f32) -> Option<f32>;
}

impl Ground for rr_nav::NavGrid {
    fn under(&self, x: f32, z: f32) -> Option<f32> {
        self.height_at([x, z])
    }
}

impl Legs {
    /// The legs of `model` (whose rig is `rig`).
    pub fn of(model: &Model, rig: &mut Rig) -> Legs {
        let parents = rig.parents().to_vec();
        let n = parents.len();
        let mut rest = Vec::new();
        rig.pose(0.0, &mut rest);
        if rest.len() < n {
            return Legs::default();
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
        let all: Vec<usize> = (0..n).collect();
        let Some((lo, hi)) = bounds(&all) else {
            return Legs::default();
        };
        let tall = (hi.y - lo.y).max(1e-3);
        let mut legs = Vec::new();
        for thigh in kids(root) {
            // Its own shape: the node's triangles and those of children with none below them.
            let shins: Vec<usize> = kids(thigh)
                .into_iter()
                .filter(|&c| model.parts.iter().any(|p| p.node as usize == c))
                .collect();
            let Some((tlo, thi)) = bounds(&[thigh]) else {
                continue;
            };
            // A leg reaches down to the feet, and has one shin below its own shape.
            let [shin] = shins[..] else { continue };
            let Some((slo, shi)) = bounds(&under(shin)) else {
                continue;
            };
            if slo.y > lo.y + tall * 0.08
                || shi.y > tlo.y + tall * 0.05
                || thi.y > lo.y + tall * 0.7
            {
                continue;
            }
            let mid = |a: Vec3, b: Vec3, y: f32| Vec3::new((a.x + b.x) / 2.0, y, (a.z + b.z) / 2.0);
            let hip = mid(tlo, thi, thi.y);
            let knee = mid(slo, shi, shi.y);
            let foot = mid(slo, shi, slo.y);
            legs.push(Leg {
                thigh,
                shin,
                with_thigh: under(thigh),
                with_shin: under(shin),
                hip: rest[thigh].inverse().transform_point3(hip),
                knee: rest[shin].inverse().transform_point3(knee),
                foot: rest[shin].inverse().transform_point3(foot),
            });
        }
        Legs { legs }
    }

    pub fn len(&self) -> usize {
        self.legs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.legs.is_empty()
    }

    /// Fits the feet of one body (its node matrices `mats`, in the world, standing at height
    /// `base`, facing `ahead`) to `ground`: lowers the whole body as far as the lowest foot needs (at most
    /// `most` metres) and bends each other leg so its foot comes up onto the ground. Returns how
    /// far the body went down.
    pub fn fit(
        &self,
        mats: &mut [Mat4],
        base: f32,
        ahead: Vec3,
        ground: &impl Ground,
        most: f32,
    ) -> f32 {
        if self.legs.is_empty() {
            return 0.0;
        }
        // How far above (or below) flat ground each foot's ground is.
        let mut need = Vec::with_capacity(self.legs.len());
        for l in &self.legs {
            let Some(m) = mats.get(l.shin) else {
                return 0.0;
            };
            let f = m.transform_point3(l.foot);
            need.push(ground.under(f.x, f.z).map_or(0.0, |g| g - base));
        }
        let drop = need.iter().copied().fold(0.0f32, f32::min).max(-most);
        if drop < 0.0 {
            let down = Mat4::from_translation(Vec3::Y * drop);
            for m in mats.iter_mut() {
                *m = down * *m;
            }
        }
        for (l, n) in self.legs.iter().zip(need) {
            let up = (n - drop).clamp(0.0, most);
            if up > 1e-3 {
                bend(l, mats, up, ahead);
            }
        }
        drop
    }
}

/// The player's character's node matrices to draw, into `out`: each of its `nodes` from
/// `node`, placed by `draw`; when `fit`, its feet put on `ground` as `Legs::fit` does (it stands
/// at height `base`, facing `ahead`).
#[allow(clippy::too_many_arguments)]
pub fn character(
    legs: &Legs,
    nodes: usize,
    node: impl Fn(usize) -> Mat4,
    draw: Mat4,
    fit: Option<(f32, Vec3, &rr_nav::NavGrid)>,
    most: f32,
    out: &mut Vec<Mat4>,
) {
    out.clear();
    out.extend((0..nodes).map(|n| draw * node(n)));
    if let Some((base, ahead, ground)) = fit {
        legs.fit(out, base, ahead, ground, most);
    }
}

/// Bends a leg so its foot comes `up` metres higher: the hip stays, the knee goes forward
/// (`ahead`, for a leg straight now).
fn bend(l: &Leg, mats: &mut [Mat4], up: f32, ahead: Vec3) {
    let (Some(t), Some(s)) = (mats.get(l.thigh).copied(), mats.get(l.shin).copied()) else {
        return;
    };
    let (hip, knee, foot) = (
        t.transform_point3(l.hip),
        s.transform_point3(l.knee),
        s.transform_point3(l.foot),
    );
    let target = foot + Vec3::Y * up;
    let (a, b) = (hip.distance(knee), knee.distance(foot));
    if a < 1e-4 || b < 1e-4 {
        return;
    }
    let to = target - hip;
    let d = to.length().clamp((a - b).abs() + 1e-3, a + b - 1e-3);
    let u = to.normalize_or_zero();
    if u == Vec3::ZERO {
        return;
    }
    // The angle at the hip between the way to the foot and the thigh.
    let cos = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
    let sin = (1.0 - cos * cos).sqrt();
    // The knee goes the way it points now (forward), or failing that, away from the foot's way.
    let now = knee - hip;
    let mut side = now - u * now.dot(u);
    if side.length_squared() < 1e-6 {
        side = ahead - u * ahead.dot(u);
    }
    let side = side.normalize_or_zero();
    let new_knee = hip + (u * cos + side * sin) * a;
    let turn = Quat::from_rotation_arc((knee - hip).normalize(), (new_knee - hip).normalize());
    let about = |at: Vec3, q: Quat| {
        Mat4::from_translation(at) * Mat4::from_quat(q) * Mat4::from_translation(-at)
    };
    let thigh = about(hip, turn);
    for &k in &l.with_thigh {
        if let Some(m) = mats.get_mut(k) {
            *m = thigh * *m;
        }
    }
    // Then the shin, about the knee, so the foot reaches the target.
    let Some(s) = mats.get(l.shin).copied() else {
        return;
    };
    let (knee, foot) = (s.transform_point3(l.knee), s.transform_point3(l.foot));
    let (from, to) = (
        (foot - knee).normalize_or_zero(),
        (target - knee).normalize_or_zero(),
    );
    if from == Vec3::ZERO || to == Vec3::ZERO {
        return;
    }
    let shin = about(knee, Quat::from_rotation_arc(from, to));
    for &k in &l.with_shin {
        if let Some(m) = mats.get_mut(k) {
            *m = shin * *m;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Node, Part, Show};

    /// A body standing on y = 0: trunk from 0.9 to 1.6 m, two legs (thigh 0.45 to 0.9, shin 0
    /// to 0.45), an arm hanging from 1.5 to 0.9 (no knee: not a leg). Every node at the origin,
    /// as models often have them; the shapes say where things are.
    fn body() -> Model {
        let node = |parent: Option<u32>| Node {
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let block = |node: u32, x: f32, lo: f32, hi: f32| Part {
            node,
            vertices: [
                [x - 0.08, lo, -0.08],
                [x + 0.08, lo, 0.08],
                [x - 0.08, hi, 0.08],
                [x + 0.08, hi, -0.08],
            ]
            .iter()
            .map(|v| [v[0], v[1], v[2], 0.0, 1.0, 0.0, 1.0, 1.0, 1.0])
            .collect(),
        };
        Model {
            nodes: vec![
                node(None),
                node(Some(0)), // left thigh
                node(Some(1)), // left shin
                node(Some(0)), // right thigh
                node(Some(3)), // right shin
                node(Some(0)), // arm
            ],
            parts: vec![
                block(0, 0.0, 0.9, 1.6),
                block(1, -0.12, 0.45, 0.9),
                block(2, -0.12, 0.0, 0.45),
                block(3, 0.12, 0.45, 0.9),
                block(4, 0.12, 0.0, 0.45),
                block(5, 0.3, 0.9, 1.5),
            ],
            clips: Vec::new(),
            show: Show::default(),
        }
    }

    /// Ground rising along x: 0 at x = 0, `slope` metres up per metre.
    struct Slope(f32);
    impl Ground for Slope {
        fn under(&self, x: f32, _: f32) -> Option<f32> {
            Some(x * self.0)
        }
    }

    #[test]
    fn feet_find_the_ground_on_a_slope() {
        let m = body();
        let mut rig = Rig::new(&m);
        let legs = Legs::of(&m, &mut rig);
        assert_eq!(legs.len(), 2, "the arm has no knee");
        let mut posed = Vec::new();
        rig.pose(0.0, &mut posed);
        let foot = |mats: &[Mat4], k: usize| {
            let l = &legs.legs[k];
            mats[l.shin].transform_point3(l.foot)
        };
        // Flat: nothing changes.
        let mut mats = posed.clone();
        assert_eq!(legs.fit(&mut mats, 0.0, Vec3::Z, &Slope(0.0), 0.5), 0.0);
        assert_eq!(mats, posed);
        // On a slope rising to the right: the body goes down to the left foot's ground and the
        // right knee bends to put its foot on the ground there.
        let ground = Slope(0.4);
        let mut mats = posed.clone();
        let drop = legs.fit(&mut mats, 0.0, Vec3::Z, &ground, 0.5);
        assert!((drop + 0.048).abs() < 1e-3, "{drop}");
        for k in 0..2 {
            let f = foot(&mats, k);
            assert!(
                (f.y - ground.under(f.x, f.z).unwrap()).abs() < 0.01,
                "foot {k}: {f}"
            );
        }
        // The hips stay as far apart, the thighs as long (a bend, not a stretch).
        let l = &legs.legs[1];
        let (hip, knee) = (
            mats[l.thigh].transform_point3(l.hip),
            mats[l.shin].transform_point3(l.knee),
        );
        assert!((hip.distance(knee) - 0.45).abs() < 0.01);
        assert!(knee.z > 0.05, "the knee went forward: {knee}");
        // At most `most` down, however steep.
        let mut mats = posed.clone();
        assert_eq!(legs.fit(&mut mats, 0.0, Vec3::Z, &Slope(-5.0), 0.3), -0.3);
    }
}
