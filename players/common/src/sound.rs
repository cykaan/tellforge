//! When things make a sound: a foot touching the ground. Both players turn these moments into
//! sounds (see the players' audio code); nothing here plays anything.

use glam::{Mat4, Vec3};

/// Where the ears are for a camera at `eye` looking at `at`: near what it looks at (at most 15 m
/// from it), so a camera high over the town still hears the street it looks at.
pub fn ear(eye: Vec3, at: Vec3) -> Vec3 {
    let back = eye - at;
    at + back.normalize_or_zero() * back.length().min(15.0)
}

/// Watches a model's feet: its lowest parts. A foot that was going down and starts to come up has
/// just touched the ground: that is a footstep, at that point.
pub struct Feet {
    /// The foot's node and its lowest point, in the node's own terms.
    feet: Vec<(usize, Vec3)>,
    /// Per body and foot: highest since it last landed, last height, whether it is coming down.
    seen: Vec<[f32; 3]>,
}

impl Feet {
    /// Finds the feet of `model` in its first pose (`rest`, its node matrices): the parts whose
    /// lowest point is within 15 cm of the lowest point of all, at most two.
    pub fn new(model: &rr_format::Model, rest: &[Mat4]) -> Feet {
        let mut lows: Vec<(f32, usize, Vec3)> = model
            .parts
            .iter()
            .filter_map(|p| {
                let m = rest.get(p.node as usize)?;
                p.vertices
                    .iter()
                    .map(|v| Vec3::new(v[0], v[1], v[2]))
                    .map(|v| (m.transform_point3(v).y, p.node as usize, v))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            })
            .collect();
        lows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let bottom = lows.first().map_or(0.0, |l| l.0);
        let feet = lows
            .into_iter()
            .filter(|l| l.0 < bottom + 0.15)
            .take(2)
            .map(|l| (l.1, l.2))
            .collect();
        Feet {
            feet,
            seen: Vec::new(),
        }
    }

    /// Looks at body `body` (its node matrices through `node`) and adds a point to `out` for every
    /// foot that has just touched the ground: it had risen at least a centimetre since it last
    /// landed, came down, and has stopped coming down.
    pub fn watch(&mut self, body: usize, node: impl Fn(usize) -> Mat4, out: &mut Vec<Vec3>) {
        let n = self.feet.len();
        if self.seen.len() < (body + 1) * n {
            self.seen.resize((body + 1) * n, [f32::NAN; 3]);
        }
        for (k, (foot, low)) in self.feet.iter().enumerate() {
            let p = node(*foot).transform_point3(*low);
            let [top, last, falling] = &mut self.seen[body * n + k];
            if last.is_nan() {
                (*top, *last, *falling) = (p.y, p.y, 0.0);
                continue;
            }
            if p.y < *last - 1e-4 {
                *falling = 1.0;
            } else if *falling > 0.5 {
                *falling = 0.0;
                if *top - *last > 0.01 {
                    out.push(Vec3::new(p.x, *last, p.z));
                }
                *top = *last;
            }
            *top = top.max(p.y);
            *last = p.y;
        }
    }

    /// The feet of `model`, found in the first frame of its first clip.
    pub fn of(model: &rr_format::Model) -> Feet {
        let mut rest = Vec::new();
        rr_anim::Rig::new(model).pose(0.0, &mut rest);
        Feet::new(model, &rest)
    }

    pub fn count(&self) -> usize {
        self.feet.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Model, Node, Part};

    fn biped() -> Model {
        let node = |parent: Option<u32>, t: [f32; 3]| Node {
            parent,
            translation: t,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let block = |y0: f32, y1: f32| {
            [[0.0, y0, 0.0], [0.1, y0, 0.0], [0.0, y1, 0.1]]
                .map(|p| [p[0], p[1], p[2], 0.0, 1.0, 0.0, 1.0, 1.0, 1.0])
                .to_vec()
        };
        Model {
            nodes: vec![
                node(None, [0.0, 1.0, 0.0]),
                node(Some(0), [0.2, -1.0, 0.0]),
                node(Some(0), [-0.2, -1.0, 0.0]),
            ],
            parts: vec![
                Part {
                    node: 0,
                    vertices: block(-0.2, 0.5),
                },
                Part {
                    node: 1,
                    vertices: block(0.0, 0.5),
                },
                Part {
                    node: 2,
                    vertices: block(0.0, 0.5),
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn finds_the_two_feet_and_hears_each_step() {
        let m = biped();
        let rest = [
            Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)),
            Mat4::from_translation(Vec3::new(0.2, 0.0, 0.0)),
            Mat4::from_translation(Vec3::new(-0.2, 0.0, 0.0)),
        ];
        let mut feet = Feet::new(&m, &rest);
        assert_eq!(feet.count(), 2);
        // Two seconds of walking: each foot lifts and lands once a second, half a second apart.
        let mut steps = Vec::new();
        for f in 0..120 {
            let t = f as f32 / 60.0;
            let lift = |phase: f32| (((t + phase) * std::f32::consts::TAU).sin() * 0.1).max(0.0);
            let mats = [
                rest[0],
                Mat4::from_translation(Vec3::new(0.2 + t, lift(0.0), 0.0)),
                Mat4::from_translation(Vec3::new(-0.2 + t, lift(0.5), 0.0)),
            ];
            feet.watch(0, |n| mats[n], &mut steps);
        }
        assert!(
            (3..=4).contains(&steps.len()),
            "{} steps in two seconds",
            steps.len()
        );
        assert!(
            steps.iter().all(|p| p.y.abs() < 0.01),
            "on the ground: {steps:?}"
        );
        // Standing still makes no sound.
        let mut quiet = Vec::new();
        for _ in 0..60 {
            feet.watch(1, |n| rest[n], &mut quiet);
        }
        assert!(quiet.is_empty());
    }
}
