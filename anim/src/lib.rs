// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge animation, the same for every player: plays a model's clips in the order its show
//! gives, easing from each into the next. The pose depends only on the time, so a game that skips
//! frames ends up in the same place.
//!
//! A character moved by someone has no show: [`Rig::play`] gives the pose of any clip at any time,
//! eased from whatever pose it was in when [`Rig::hold`] was called.

use glam::{Mat4, Quat, Vec3};
use rr_format::{Model, Path};

type Trs = (Vec3, Quat, Vec3);

/// Keyframes for one property of one node.
enum Track {
    T(Vec<Vec3>),
    R(Vec<Quat>),
    S(Vec<Vec3>),
}

struct Channel {
    node: usize,
    times: Vec<f32>,
    track: Track,
}

struct Clip {
    channels: Vec<Channel>,
    looped: bool,
    seconds: f32,
}

struct Step {
    clip: usize,
    start: f32,
    seconds: f32,
}

pub struct Rig {
    parents: Vec<Option<usize>>,
    /// Parents before their children.
    order: Vec<usize>,
    rest: Vec<Trs>,
    clips: Vec<Clip>,
    steps: Vec<Step>,
    /// Length of the whole show.
    seconds: f32,
    again: bool,
    blend: f32,
    now: Vec<Trs>,
    before: Vec<Trs>,
}

impl Rig {
    pub fn new(m: &Model) -> Rig {
        let parents: Vec<_> = m
            .nodes
            .iter()
            .map(|n| n.parent.map(|p| p as usize))
            .collect();
        // Level by level, without a sort (which alone would add 5 KB to the player). Nodes of a
        // broken file that go round in a circle are never reached and stay where they are.
        let mut order: Vec<usize> = Vec::new();
        let mut reached = vec![false; parents.len()];
        loop {
            let before = order.len();
            for (i, p) in parents.iter().enumerate() {
                if !reached[i] && p.is_none_or(|p| reached[p]) {
                    reached[i] = true;
                    order.push(i);
                }
            }
            if order.len() == before {
                break;
            }
        }
        let clips: Vec<Clip> = m.clips.iter().map(clip).collect();
        let mut seconds = 0.0;
        let mut steps = Vec::new();
        for s in &m.show.steps {
            steps.push(Step {
                clip: s.clip as usize,
                start: seconds,
                seconds: s.seconds,
            });
            seconds += s.seconds;
        }
        Rig {
            parents,
            order,
            rest: m
                .nodes
                .iter()
                .map(|n| {
                    (
                        Vec3::from(n.translation),
                        Quat::from_array(n.rotation),
                        Vec3::from(n.scale),
                    )
                })
                .collect(),
            clips,
            steps,
            seconds,
            again: m.show.again,
            blend: m.show.blend,
            now: Vec::new(),
            before: Vec::new(),
        }
    }

    /// Length of the whole show.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    /// Each node's parent (none for the root).
    pub fn parents(&self) -> &[Option<usize>] {
        &self.parents
    }

    /// The node everything else hangs from.
    pub fn root(&self) -> usize {
        self.order.first().copied().unwrap_or(0)
    }

    /// World matrices of every node, `t` seconds after the start.
    pub fn pose(&mut self, t: f32, out: &mut Vec<Mat4>) {
        self.pose_still(t, 0.0, out);
    }

    /// As [`Rig::pose`], taken `still` (0 to 1) of the way back to the rest pose: one who walks
    /// easing into standing when it stops.
    pub fn pose_still(&mut self, t: f32, still: f32, out: &mut Vec<Mat4>) {
        self.now.clone_from(&self.rest);
        if !self.steps.is_empty() && self.seconds > 0.0 {
            let (round, t) = if self.again {
                ((t / self.seconds).floor(), t.rem_euclid(self.seconds))
            } else {
                (0.0, t)
            };
            let i = self
                .steps
                .partition_point(|s| s.start <= t)
                .saturating_sub(1);
            let (step, into) = (&self.steps[i], t - self.steps[i].start);
            self.clips[step.clip].at(into, &mut self.now);
            // The one before goes on for a moment while this one takes over.
            let n = self.steps.len();
            let blend = self.blend.min(step.seconds);
            let has_before = (i > 0 || round > 0.0) && n > 1;
            if has_before && into < blend {
                let last = &self.steps[(i + n - 1) % n];
                self.before.clone_from(&self.rest);
                self.clips[last.clip].at(last.seconds + into, &mut self.before);
                self.ease(into / blend);
            }
        }
        if still > 0.0 {
            let x = still.min(1.0);
            for (a, r) in self.now.iter_mut().zip(&self.rest) {
                *a = (a.0.lerp(r.0, x), a.1.slerp(r.1, x), a.2.lerp(r.2, x));
            }
        }
        self.world(out);
    }

    /// Length of a clip, and whether it goes round and round.
    pub fn clip(&self, clip: usize) -> (f32, bool) {
        (self.clips[clip].seconds, self.clips[clip].looped)
    }

    /// Remembers the pose it is in now, for [`Rig::play`] to ease from.
    pub fn hold(&mut self) {
        self.before.clone_from(&self.now);
    }

    /// World matrices `t` seconds into a clip. `ease` goes from 0 (still in the held pose) to 1.
    pub fn play(&mut self, clip: usize, t: f32, ease: f32, out: &mut Vec<Mat4>) {
        self.now.clone_from(&self.rest);
        self.clips[clip].at(t, &mut self.now);
        if ease < 1.0 {
            self.ease(ease);
        }
        self.world(out);
    }

    /// World matrices of several clips mixed: each `(clip, t, weight)` at its own time, by its
    /// share of the weights (walking and running at once, by speed). `ease` as in [`Rig::play`].
    pub fn blend(&mut self, layers: &[(usize, f32, f32)], ease: f32, out: &mut Vec<Mat4>) {
        self.now.clone_from(&self.rest);
        let mut so_far = 0.0f32;
        let mut layer = Vec::new();
        for &(clip, t, w) in layers {
            if w <= 0.0 || clip >= self.clips.len() {
                continue;
            }
            so_far += w;
            if so_far == w {
                self.clips[clip].at(t, &mut self.now);
                continue;
            }
            layer.clone_from(&self.rest);
            self.clips[clip].at(t, &mut layer);
            // Each new one takes its share of what is mixed so far.
            let x = w / so_far;
            for (a, b) in self.now.iter_mut().zip(&layer) {
                *a = (a.0.lerp(b.0, x), a.1.slerp(b.1, x), a.2.lerp(b.2, x));
            }
        }
        if ease < 1.0 {
            self.ease(ease);
        }
        self.world(out);
    }

    /// Takes the pose part of the way from the one before.
    fn ease(&mut self, x: f32) {
        let x = x.clamp(0.0, 1.0);
        let x = x * x * (3.0 - 2.0 * x);
        for (a, b) in self.now.iter_mut().zip(&self.before) {
            *a = (b.0.lerp(a.0, x), b.1.slerp(a.1, x), b.2.lerp(a.2, x));
        }
    }

    fn world(&self, out: &mut Vec<Mat4>) {
        out.clear();
        out.resize(self.now.len(), Mat4::IDENTITY);
        for &i in &self.order {
            let (t, r, s) = self.now[i];
            let local = Mat4::from_scale_rotation_translation(s, r, t);
            out[i] = match self.parents[i] {
                Some(p) => out[p] * local,
                None => local,
            };
        }
    }
}

impl Clip {
    /// Puts the nodes this clip moves where they are `t` seconds into it. One that loops goes
    /// round; any other stops at its end and stays there.
    fn at(&self, t: f32, trs: &mut [Trs]) {
        let t = if self.looped && self.seconds > 0.0 {
            t % self.seconds
        } else {
            t
        };
        for ch in &self.channels {
            let (a, b, f) = key(&ch.times, t);
            let e = &mut trs[ch.node];
            match &ch.track {
                Track::T(v) => e.0 = v[a].lerp(v[b], f),
                Track::R(v) => e.1 = v[a].slerp(v[b], f),
                Track::S(v) => e.2 = v[a].lerp(v[b], f),
            }
        }
    }
}

fn clip(c: &rr_format::Clip) -> Clip {
    let channels = c.channels.iter().filter(|c| !c.times.is_empty());
    let channels = channels.map(|c| {
        let v3 = || c.values.as_chunks::<3>().0.iter().map(|v| Vec3::from(*v));
        let v4 = || c.values.as_chunks::<4>().0.iter();
        Channel {
            node: c.node as usize,
            times: c.times.clone(),
            track: match c.path {
                Path::Translation => Track::T(v3().collect()),
                Path::Rotation => Track::R(v4().map(|v| Quat::from_array(*v)).collect()),
                Path::Scale => Track::S(v3().collect()),
            },
        }
    });
    Clip {
        channels: channels.collect(),
        looped: c.looped,
        seconds: c.seconds,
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

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Node, Show};

    /// One node that goes up in clip 0 (which loops) and along x in clip 1 (which does not); a
    /// child above it, listed first.
    fn rig(steps: &[(u32, f32)], again: bool, blend: f32) -> Rig {
        let node = |parent, y| Node {
            parent,
            translation: [0.0, y, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let clip = |to: [f32; 3], looped| rr_format::Clip {
            name: String::new(),
            looped,
            seconds: 1.0,
            channels: vec![rr_format::Channel {
                node: 1,
                path: Path::Translation,
                times: vec![0.0, 1.0],
                values: [[0.0; 3], to].concat(),
            }],
        };
        Rig::new(&Model {
            nodes: vec![node(Some(1), 5.0), node(None, 0.0)],
            parts: vec![],
            clips: vec![clip([0.0, 1.0, 0.0], true), clip([1.0, 0.0, 0.0], false)],
            show: Show {
                steps: steps
                    .iter()
                    .map(|&(clip, seconds)| rr_format::Step { clip, seconds })
                    .collect(),
                again,
                blend,
            },
        })
    }

    fn at(r: &mut Rig, t: f32) -> Vec3 {
        let mut out = Vec::new();
        r.pose(t, &mut out);
        let (child, node) = (out[0].w_axis.truncate(), out[1].w_axis.truncate());
        assert!((child - node - Vec3::new(0.0, 5.0, 0.0)).length() < 1e-5);
        node
    }

    fn near(a: Vec3, x: f32, y: f32) {
        assert!((a - Vec3::new(x, y, 0.0)).length() < 1e-4, "{a} {x} {y}");
    }

    #[test]
    fn plays_one_after_another_and_again() {
        let mut r = rig(&[(0, 2.5), (1, 1.5)], true, 0.0);
        near(at(&mut r, 0.25), 0.0, 0.25);
        near(at(&mut r, 1.25), 0.0, 0.25); // round and round
        near(at(&mut r, 3.0), 0.5, 0.0);
        near(at(&mut r, 3.9), 1.0, 0.0); // done: stays at its end
        near(at(&mut r, 4.25), 0.0, 0.25); // from the top
    }

    #[test]
    fn easing_into_standing_goes_back_to_rest() {
        let mut r = rig(&[(0, 2.5)], true, 0.0);
        let mut out = Vec::new();
        for (still, y) in [(0.0, 0.5), (0.5, 0.25), (1.0, 0.0)] {
            r.pose_still(0.5, still, &mut out);
            near(out[1].w_axis.truncate(), 0.0, y);
        }
    }

    #[test]
    fn clips_mix_by_their_weights() {
        let mut r = rig(&[(0, 1.0)], true, 0.0);
        let mut out = Vec::new();
        // Clip 0 at 0.5 s is 0.5 up; clip 1 at 0.5 s is 0.5 along x.
        r.blend(&[(0, 0.5, 1.0), (1, 0.5, 0.0)], 1.0, &mut out);
        near(out[1].w_axis.truncate(), 0.0, 0.5);
        r.blend(&[(0, 0.5, 1.0), (1, 0.5, 1.0)], 1.0, &mut out);
        near(out[1].w_axis.truncate(), 0.25, 0.25);
        r.blend(&[(0, 0.5, 1.0), (1, 0.5, 3.0)], 1.0, &mut out);
        near(out[1].w_axis.truncate(), 0.375, 0.125);
    }

    #[test]
    fn once_stays_at_the_end() {
        let mut r = rig(&[(0, 1.0), (1, 1.0)], false, 0.2);
        for t in [2.0, 2.1, 50.0] {
            near(at(&mut r, t), 1.0, 0.0);
        }
    }

    #[test]
    fn eases_from_one_into_the_next() {
        let mut r = rig(&[(0, 1.5), (1, 2.0)], true, 0.4);
        // Never jumps, at the first change or when it starts over (the looping clip itself does,
        // at 1.0 s, so that moment is left out).
        let mut last = at(&mut r, 1.01);
        for i in 102..440 {
            let p = at(&mut r, i as f32 / 100.0);
            assert!((p - last).length() < 0.05, "{i}: {last} {p}");
            last = p;
        }
        near(at(&mut r, 2.0), 0.5, 0.0);
        // The very first clip has nothing to ease from.
        near(at(&mut r, 0.0), 0.0, 0.0);
        near(at(&mut r, 0.1), 0.0, 0.1);
    }

    #[test]
    fn any_clip_eased_from_the_held_pose() {
        let mut r = rig(&[], true, 0.0);
        let mut out = Vec::new();
        let mut at = |r: &mut Rig, clip, t, ease| {
            r.play(clip, t, ease, &mut out);
            out[1].w_axis.truncate()
        };
        near(at(&mut r, 1, 0.5, 1.0), 0.5, 0.0);
        r.hold();
        near(at(&mut r, 0, 0.4, 0.0), 0.5, 0.0);
        near(at(&mut r, 0, 0.4, 0.5), 0.25, 0.2);
        near(at(&mut r, 0, 0.4, 1.0), 0.0, 0.4);
        assert_eq!(r.clip(1), (1.0, false));
    }

    #[test]
    fn a_model_without_clips_stands_still() {
        near(at(&mut rig(&[], true, 0.2), 3.0), 0.0, 0.0);
    }
}
