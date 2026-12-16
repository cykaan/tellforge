//! What both Rustreal players share: the walker's rig and animation, and [`Walkers`], which puts
//! one drawn copy of the walker wherever each walker is.
//!
//! With a ground file (`.rrn`) walkers find their own way (`rr_nav::Crowd`): the animation still
//! moves the arms and legs, while where a walker is, how high it stands and which way it faces
//! come from its own walk. Without one, every walker plays the animation as it is at a fixed place.

use glam::{Mat4, Quat, Vec3};

/// TRS keyframes for one node property.
enum Track {
    T(Vec<f32>, Vec<Vec3>),
    R(Vec<f32>, Vec<Quat>),
    S(Vec<f32>, Vec<Vec3>),
}

struct Channel {
    node: usize,
    track: Track,
}

pub struct Rig {
    parents: Vec<Option<usize>>,
    rest: Vec<(Vec3, Quat, Vec3)>,
    channels: Vec<Channel>,
    pub duration: f32,
}

impl Rig {
    pub fn new(m: &rr_format::Model) -> Rig {
        use rr_format::Path;
        let parents = m
            .nodes
            .iter()
            .map(|n| n.parent.map(|p| p as usize))
            .collect();
        let rest = m
            .nodes
            .iter()
            .map(|n| {
                (
                    Vec3::from(n.translation),
                    Quat::from_array(n.rotation),
                    Vec3::from(n.scale),
                )
            })
            .collect();
        let mut duration = 0.0f32;
        let channels = m
            .channels
            .iter()
            .map(|c| {
                duration = duration.max(c.times.last().copied().unwrap_or(0.0));
                let t = c.times.clone();
                let v3 = || {
                    c.values
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|v| Vec3::from(*v))
                        .collect()
                };
                let track = match c.path {
                    Path::Translation => Track::T(t, v3()),
                    Path::Rotation => Track::R(
                        t,
                        c.values
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .map(|v| Quat::from_array(*v))
                            .collect(),
                    ),
                    Path::Scale => Track::S(t, v3()),
                };
                Channel {
                    node: c.node as usize,
                    track,
                }
            })
            .collect();
        Rig {
            parents,
            rest,
            channels,
            duration: duration.max(0.001),
        }
    }

    /// World matrices of every node at time `t`.
    pub fn pose(&self, t: f32, out: &mut Vec<Mat4>) {
        let mut trs = self.rest.clone();
        for ch in &self.channels {
            let e = &mut trs[ch.node];
            match &ch.track {
                Track::T(ts, v) => {
                    let (a, b, f) = key(ts, t);
                    e.0 = v[a].lerp(v[b], f);
                }
                Track::R(ts, v) => {
                    let (a, b, f) = key(ts, t);
                    e.1 = v[a].slerp(v[b], f);
                }
                Track::S(ts, v) => {
                    let (a, b, f) = key(ts, t);
                    e.2 = v[a].lerp(v[b], f);
                }
            }
        }
        out.clear();
        out.resize(trs.len(), Mat4::IDENTITY);
        // Parents come before children in kımıltı/Sculta files, but resolve in any order.
        let mut done = vec![false; trs.len()];
        fn world(
            i: usize,
            rig: &Rig,
            trs: &[(Vec3, Quat, Vec3)],
            out: &mut [Mat4],
            done: &mut [bool],
        ) -> Mat4 {
            if done[i] {
                return out[i];
            }
            let (t, r, s) = trs[i];
            let local = Mat4::from_scale_rotation_translation(s, r, t);
            let m = match rig.parents[i] {
                Some(p) => world(p, rig, trs, out, done) * local,
                None => local,
            };
            out[i] = m;
            done[i] = true;
            m
        }
        for i in 0..trs.len() {
            world(i, self, &trs, out, &mut done);
        }
    }

    fn root(&self) -> usize {
        self.parents.iter().position(Option::is_none).unwrap_or(0)
    }
}

/// Index and blend factor of time `t` in sorted keyframe times.
fn key(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() < 2 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let i = times.partition_point(|&x| x <= t).min(times.len() - 1);
    let (a, b) = (times[i - 1], times[i]);
    (i - 1, i, ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
}

/// A camera's view (for `Mat4::look_at_rh`): from far, the whole map seen from the south and above;
/// from near, behind and above `follow` (a place and the way it faces), looking where it goes.
pub fn camera(map_lo: Vec3, map_hi: Vec3, follow: Option<(Vec3, f32)>, near: bool) -> (Vec3, Vec3) {
    match (near, follow) {
        (true, Some((p, yaw))) => {
            let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            (
                p - ahead * 9.0 + Vec3::Y * 5.0,
                p + ahead * 4.0 + Vec3::Y * 1.0,
            )
        }
        _ => {
            let centre = (map_lo + map_hi) / 2.0;
            let size = (map_hi.x - map_lo.x).max(map_hi.z - map_lo.z).max(1.0);
            let ground = Vec3::new(centre.x, map_lo.y, centre.z);
            (
                ground + Vec3::new(0.0, 0.3 * size + (map_hi.y - map_lo.y), 0.46 * size),
                ground,
            )
        }
    }
}

/// Angle of a direction from +z towards +x (what `Quat::from_rotation_y` turns +z to).
fn yaw_of(v: Vec3) -> f32 {
    v.x.atan2(v.z)
}

/// Every walker's node matrices for the current frame.
pub struct Walkers {
    rig: Rig,
    mode: Mode,
    nodes: usize,
    /// `nodes` matrices per walker (or one set for all, at fixed places).
    mats: Vec<Mat4>,
    scratch: Vec<Mat4>,
}

enum Mode {
    /// The animation as it is, at fixed places, all in step.
    Fixed(Vec<Vec3>),
    /// Each walker on its own way over the ground.
    OwnWay(Box<OwnWay>),
}

struct OwnWay {
    ground: rr_nav::NavGrid,
    crowd: rr_nav::Crowd,
    root: usize,
    /// Which way the model faces in its root's own terms.
    facing: Vec3,
}

impl Walkers {
    /// Walkers playing the animation as it is, at these places.
    pub fn fixed(model: &rr_format::Model, places: Vec<Vec3>) -> Walkers {
        let rig = Rig::new(model);
        let nodes = model.nodes.len();
        Walkers {
            rig,
            mode: Mode::Fixed(places),
            nodes,
            mats: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// Walkers starting at `starts` that keep finding their own way over `ground`, at `speed`
    /// metres per second (the factory works it out from the walk animation).
    pub fn own_way(
        model: &rr_format::Model,
        ground: rr_nav::NavGrid,
        starts: &[[f32; 2]],
        speed: f32,
    ) -> Walkers {
        let rig = Rig::new(model);
        let nodes = model.nodes.len();
        let root = rig.root();
        // Which way the model faces, in its own terms: the way its root walks at the start of the
        // animation, seen from the root's own turn then.
        let (mut a, mut b) = (Vec::new(), Vec::new());
        rig.pose(0.0, &mut a);
        rig.pose(rig.duration * 0.02, &mut b);
        let (_, r0, t0) = a[root].to_scale_rotation_translation();
        let t1 = b[root].w_axis.truncate();
        let walk = Vec3::new(t1.x - t0.x, 0.0, t1.z - t0.z);
        let facing = if walk.length() > 1e-5 {
            r0.inverse() * walk.normalize()
        } else {
            Vec3::Z
        };
        let crowd = rr_nav::Crowd::new(&ground, starts, speed, 0x51de);
        Walkers {
            rig,
            mode: Mode::OwnWay(Box::new(OwnWay {
                ground,
                crowd,
                root,
                facing,
            })),
            nodes,
            mats: Vec::new(),
            scratch: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        match &self.mode {
            Mode::Fixed(p) => p.len(),
            Mode::OwnWay(o) => o.crowd.walkers.len(),
        }
    }

    /// Moves everything to `time` seconds (`dt` since the last call).
    pub fn update(&mut self, time: f32, dt: f32) {
        let dur = self.rig.duration;
        match &mut self.mode {
            Mode::Fixed(_) => self.rig.pose(time % dur, &mut self.mats),
            Mode::OwnWay(o) => {
                o.crowd.step(&o.ground, dt);
                self.mats.clear();
                for w in &o.crowd.walkers {
                    self.rig
                        .pose((time + w.phase * dur) % dur, &mut self.scratch);
                    let anim = self.scratch[o.root];
                    let (s, r, t) = anim.to_scale_rotation_translation();
                    // Keep the animation's lean and bob, swap its heading and place for the walk's.
                    let turn = Quat::from_rotation_y(w.yaw - yaw_of(r * o.facing));
                    let place = Mat4::from_scale_rotation_translation(
                        s,
                        turn * r,
                        Vec3::new(w.pos[0], w.y + t.y, w.pos[1]),
                    );
                    let to_place = place * anim.inverse();
                    self.mats.extend(self.scratch.iter().map(|m| to_place * *m));
                }
            }
        }
    }

    /// Where the first walker stands and which way it faces (for a camera that follows it).
    pub fn first(&self) -> Option<(Vec3, f32)> {
        match &self.mode {
            Mode::Fixed(places) => {
                let place = *places.first()?;
                let (_, r, t) = self
                    .mats
                    .get(self.rig.root())?
                    .to_scale_rotation_translation();
                Some((
                    Vec3::new(place.x + t.x, place.y, place.z + t.z),
                    yaw_of(r * Vec3::Z),
                ))
            }
            Mode::OwnWay(o) => o
                .crowd
                .walkers
                .first()
                .map(|w| (Vec3::new(w.pos[0], w.y, w.pos[1]), w.yaw)),
        }
    }

    /// The matrix (16 floats, column by column) of `node` for every walker, appended to `out`.
    pub fn instances(&self, node: usize, out: &mut Vec<f32>) {
        match &self.mode {
            Mode::Fixed(places) => {
                for p in places {
                    out.extend((Mat4::from_translation(*p) * self.mats[node]).to_cols_array());
                }
            }
            Mode::OwnWay(_) => {
                for w in self.mats.chunks(self.nodes) {
                    out.extend(w[node].to_cols_array());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Channel, Model, Node, Part, Path};

    /// A body walking +x for 2 m over 1 s (facing +x), with a leg below it.
    fn walker() -> Model {
        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2).to_array(); // +z turned to +x
        Model {
            nodes: vec![
                Node {
                    parent: None,
                    translation: [0.0, 1.0, 0.0],
                    rotation: quarter,
                    scale: [1.0; 3],
                },
                Node {
                    parent: Some(0),
                    translation: [0.0, -1.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                },
            ],
            parts: vec![Part {
                node: 1,
                vertices: vec![],
            }],
            channels: vec![
                Channel {
                    node: 0,
                    path: Path::Translation,
                    times: vec![0.0, 1.0],
                    values: vec![0.0, 1.0, 0.0, 2.0, 1.0, 0.0],
                },
                Channel {
                    node: 0,
                    path: Path::Rotation,
                    times: vec![0.0],
                    values: quarter.to_vec(),
                },
            ],
        }
    }

    fn ground(slope: f32) -> rr_nav::NavGrid {
        let (w, h) = (60, 60);
        let heights = (0..w * h).map(|i| (i % w) as f32 * slope).collect();
        rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights,
        }
    }

    #[test]
    fn walkers_face_where_they_go_and_stand_on_the_slope() {
        let mut ws = Walkers::own_way(&walker(), ground(0.2), &[[30.0, 30.0]], 1.5);
        let mut prev: Option<Vec3> = None;
        let mut checked = 0;
        for f in 0..600 {
            ws.update(f as f32 / 60.0, 1.0 / 60.0);
            let mut out = Vec::new();
            ws.instances(0, &mut out);
            let body = Mat4::from_cols_slice(&out);
            let (_, r, t) = body.to_scale_rotation_translation();
            // Feet (1 m below the body) on the ground: 0.2 m up per metre east.
            assert!((t.y - 1.0 - t.x * 0.2).abs() < 0.15, "body at {t:?}");
            if let Some(p) = prev {
                let moved = Vec3::new(t.x - p.x, 0.0, t.z - p.z);
                let facing = r * Vec3::Z; // its own +z: the rest turn takes +z to the way it walks
                if moved.length() > 0.02 && f > 120 {
                    let a = (yaw_of(moved) - yaw_of(facing)).rem_euclid(std::f32::consts::TAU);
                    assert!(
                        a.min(std::f32::consts::TAU - a) < 0.6,
                        "faces {facing:?} while going {moved:?}"
                    );
                    checked += 1;
                }
            }
            prev = Some(t);
        }
        assert!(checked > 100, "it walked ({checked} frames checked)");
    }

    #[test]
    fn fixed_walkers_play_the_animation_where_they_stand() {
        let mut ws = Walkers::fixed(&walker(), vec![Vec3::new(10.0, 0.0, 5.0)]);
        ws.update(0.5, 0.0);
        let mut out = Vec::new();
        ws.instances(0, &mut out);
        let t = Mat4::from_cols_slice(&out).w_axis;
        assert!((t.x - 11.0).abs() < 1e-4 && (t.z - 5.0).abs() < 1e-4);
    }
}
