// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The character the player moves: stands, walks and runs where it is told over the same ground the
//! crowd uses, does its actions, and has a camera behind it.
//!
//! The factory gives its model the clips in a fixed order: standing, walking, running, then the
//! actions. How fast it goes comes from the clips themselves ([`ground_speed`]), and the steps keep
//! time with how fast it really goes, so feet do not slide.

use glam::{Mat4, Quat, Vec3};
use rr_anim::Rig;
use rr_nav::NavGrid;

/// What the player asks for right now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Input {
    /// To the right and ahead as the camera sees it, together at most 1 long.
    pub right: f32,
    pub ahead: f32,
    pub run: bool,
    /// An action to start, counted from 1; 0 for none.
    pub act: usize,
    /// How far to turn the camera, radians.
    pub turn: f32,
}

#[cfg(target_arch = "wasm32")]
impl Input {
    /// Reads what the page has put in `window.RR_INPUT = [right, ahead, run, act, turn]`, and
    /// takes the action and the turn out so they count once.
    pub fn read() -> Input {
        use wasm_bindgen::JsCast;
        let Ok(a) = js_sys::Reflect::get(&js_sys::global(), &"RR_INPUT".into()) else {
            return Input::default();
        };
        let Some(a) = a.dyn_ref::<js_sys::Array>() else {
            return Input::default();
        };
        let n = |i| a.get(i).as_f64().unwrap_or(0.0) as f32;
        let input = Input {
            right: n(0),
            ahead: n(1),
            run: n(2) > 0.0,
            act: n(3) as usize,
            turn: n(4),
        };
        a.set(3, 0.into());
        a.set(4, 0.into());
        input
    }
}

const STAND: usize = 0;
const WALK: usize = 1;
const RUN: usize = 2;
const ACTS: usize = 3;
/// Seconds to ease into another clip.
const EASE: f32 = 0.18;
/// How quickly it gets up to speed and stops, metres per second each second.
const PUSH: f32 = 14.0;

pub struct Hero {
    rig: Rig,
    walk: f32,
    run: f32,
    /// How far each action carries it, metres.
    carry: Vec<f32>,
    /// The middle of the model, and which way it faces, in its own terms.
    centre: Vec3,
    facing: f32,
    pub pos: [f32; 2],
    pub y: f32,
    pub yaw: f32,
    speed: f32,
    clip: usize,
    /// How far into the clip, and since it began, seconds.
    time: f32,
    since: f32,
    /// Where the camera is: the way it looks, and how far behind it can stay.
    look: f32,
    back: f32,
    /// How much bigger than a person it is (1 for a person or anything smaller): the camera
    /// stands as much higher and further back.
    big: f32,
    /// One bit per cell of the ground: open sky, so a camera fits there.
    sky: Vec<u8>,
    /// Where an action that has just begun should face.
    aim: f32,
    /// How far through a stride it is (0 to 1; walking and running keep in step), and how far
    /// into standing still, seconds.
    stride: f32,
    idle: f32,
    /// How far it leans into a turn (radians).
    lean: f32,
    nodes: Vec<Mat4>,
    /// The last move is held at its end (it fell: the game is lost).
    stay: bool,
}

/// Below this share of its walking speed it eases into standing.
const STANDS: f32 = 0.6;
/// How far it leans into a turn: radians for each radian a second it turns, at each metre a
/// second it goes; and the most.
const LEAN: f32 = 0.035;
const LEAN_MOST: f32 = 0.3;

/// The shorter way round from one angle to another.
fn turn_to(from: f32, to: f32) -> f32 {
    let d = (to - from).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else {
        d
    }
}

impl Hero {
    /// `speeds`: how fast its walking and running clips go over the ground (x, z in the model's
    /// own terms, metres per second); `carry`: how far each action takes it ahead.
    pub fn new(
        model: &rr_format::Model,
        speeds: [[f32; 2]; 2],
        carry: &[f32],
        start: [f32; 2],
        ground: &NavGrid,
        sky: Vec<u8>,
    ) -> Result<Hero, String> {
        if model.clips.len() < ACTS + carry.len() {
            return Err("the player's model lacks its clips".into());
        }
        let mut rig = Rig::new(model);
        let mut nodes = Vec::new();
        rig.play(STAND, 0.0, 1.0, &mut nodes);
        let root = nodes.get(rig.root()).copied().unwrap_or_default();
        // How tall it stands.
        let top = model
            .parts
            .iter()
            .flat_map(|p| {
                let m = nodes.get(p.node as usize).copied().unwrap_or_default();
                p.vertices
                    .iter()
                    .map(move |v| m.transform_point3(Vec3::new(v[0], v[1], v[2])).y)
            })
            .fold(0.0f32, f32::max);
        let [walk, run] = speeds.map(|s| s[0].hypot(s[1]).max(0.1));
        Ok(Hero {
            walk,
            run: run.max(walk),
            carry: carry.to_vec(),
            centre: Vec3::new(root.w_axis.x, 0.0, root.w_axis.z),
            facing: speeds[0][0].atan2(speeds[0][1]),
            pos: start,
            y: ground.height_at(start).unwrap_or(0.0),
            yaw: 0.0,
            speed: 0.0,
            clip: STAND,
            time: 0.0,
            since: EASE,
            look: 0.0,
            back: 6.0,
            big: (top / PERSON).clamp(1.0, 3.0),
            sky,
            aim: 0.0,
            stride: 0.0,
            idle: 0.0,
            lean: 0.0,
            nodes,
            rig,
            stay: false,
        })
    }

    /// Moves it `dt` seconds on. `others` are people it cannot walk through.
    pub fn update(&mut self, dt: f32, input: &Input, ground: &NavGrid, others: &[[f32; 2]]) {
        let dt = dt.clamp(0.0, 0.1);
        let yaw_before = self.yaw;
        self.look += input.turn;
        let far = input.right.hypot(input.ahead);
        let wants = far > 0.1;
        // Right and ahead as the camera sees them, as an angle on the ground.
        let way = self.look + (-input.right).atan2(input.ahead);

        let (length, _) = self.rig.clip(self.clip);
        let mut acting = self.clip >= ACTS && (self.time < length || self.stay);
        if !acting && input.act > 0 && input.act <= self.carry.len() {
            self.start(ACTS + input.act - 1);
            self.aim = if wants { way } else { self.yaw };
            acting = true;
        }

        let target = match (acting, wants) {
            (true, _) | (_, false) => 0.0,
            _ if input.run => self.run,
            _ => self.walk * far.clamp(0.4, 1.0),
        };
        self.speed += (target - self.speed).clamp(-PUSH * dt, PUSH * dt);
        if acting && self.since < 0.2 {
            let most = 14.0 * dt;
            self.yaw += turn_to(self.yaw, self.aim).clamp(-most, most);
        } else if wants && !acting {
            let most = 10.0 * dt;
            self.yaw += turn_to(self.yaw, way).clamp(-most, most);
        }

        // Steps in time with the ground; everything else at its own pace. Standing, walking
        // and running are mixed by speed: half-way between walking and running it is half of
        // each, in step.
        let mut pace = 1.0;
        let mut go = self.speed;
        if acting {
            let length = self.rig.clip(self.clip).0.max(0.1);
            // Held at its end, it goes nowhere.
            if !(self.stay && self.time >= length) {
                go += self.carry[self.clip - ACTS] / length;
            }
        } else {
            if self.clip >= ACTS {
                // An action just ended: ease from it into going about.
                self.start(STAND);
            }
            let (stand, run) = self.mix();
            self.clip = if stand > 0.5 {
                STAND
            } else if run > 0.5 {
                RUN
            } else {
                WALK
            };
            let len = |s: &Hero, c| s.rig.clip(c).0.max(0.01);
            // One stride, metres: walking's and running's, mixed.
            let stride =
                self.walk * len(self, WALK) * (1.0 - run) + self.run * len(self, RUN) * run;
            self.stride = (self.stride + dt * self.speed / stride.max(0.01)).fract();
            self.idle += dt;
            pace = 0.0;
        }
        self.time += dt * pace;
        if self.stay {
            self.time = self.time.min(length);
        }
        self.since += dt;
        let ahead = [self.yaw.sin() * go * dt, self.yaw.cos() * go * dt];
        let before = self.pos;
        self.step(ground, ahead);
        if !acting && dt > 0.0 {
            // Held up by a wall it slows down, and at a full stop it stands.
            let gone = (self.pos[0] - before[0]).hypot(self.pos[1] - before[1]) / dt;
            self.speed = self.speed.min(gone);
        }
        for o in others {
            const GAP: f32 = 0.8;
            let (dx, dz) = (self.pos[0] - o[0], self.pos[1] - o[1]);
            let d = dx.hypot(dz);
            if d < GAP && d > 1e-3 {
                let out = (GAP - d).min(4.0 * dt) / d;
                self.step(ground, [dx * out, dz * out]);
            }
        }
        if let Some(y) = ground.height_at(self.pos) {
            // Kerbs and rough ground without a jolt.
            self.y += (y - self.y) * (1.0 - (-18.0 * dt).exp());
        }
        self.follow(dt, ground);

        let ease = self.since / EASE;
        if acting {
            self.rig.play(self.clip, self.time, ease, &mut self.nodes);
        } else {
            let (stand, run) = self.mix();
            let len = |s: &Hero, c| s.rig.clip(c).0;
            let layers = [
                (STAND, self.idle, stand),
                (
                    WALK,
                    self.stride * len(self, WALK),
                    (1.0 - stand) * (1.0 - run),
                ),
                (RUN, self.stride * len(self, RUN), (1.0 - stand) * run),
            ];
            self.rig.blend(&layers, ease, &mut self.nodes);
        }
        // Into a turn it leans, the faster the more.
        let turning = if dt > 0.0 && !acting {
            turn_to(yaw_before, self.yaw) / dt
        } else {
            0.0
        };
        let want = (-turning * self.speed * LEAN).clamp(-LEAN_MOST, LEAN_MOST);
        self.lean += (want - self.lean) * (1.0 - (-8.0 * dt).exp());
        let feet = Vec3::new(self.pos[0], self.y, self.pos[1]);
        let forward = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let place = Mat4::from_translation(feet)
            * Mat4::from_axis_angle(forward, self.lean)
            * Mat4::from_translation(-feet)
            * Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw - self.facing), feet)
            * Mat4::from_translation(-self.centre);
        for m in &mut self.nodes {
            *m = place * *m;
        }
    }

    /// How much it stands still (0 to 1) and, of its going, how much it runs (0 walking, 1
    /// running): from its speed.
    fn mix(&self) -> (f32, f32) {
        let stand = (1.0 - self.speed / (self.walk * STANDS)).clamp(0.0, 1.0);
        let run = ((self.speed - self.walk) / (self.run - self.walk).max(0.01)).clamp(0.0, 1.0);
        (stand, run)
    }

    /// Which of its moves it is doing now (counted from 0, as the actions are), if any.
    pub fn acting(&self) -> Option<usize> {
        let (length, _) = self.rig.clip(self.clip);
        (self.clip >= ACTS && (self.time < length || self.stay)).then(|| self.clip - ACTS)
    }

    /// Makes move `k` at once, whatever it was doing (shaken when caught); with `stay`, it is
    /// held at its end from then on (it fell).
    pub fn react(&mut self, k: usize, stay: bool) {
        if k < self.carry.len() {
            self.start(ACTS + k);
            self.aim = self.yaw;
            self.stay = stay;
        }
    }

    fn start(&mut self, clip: usize) {
        self.rig.hold();
        (self.clip, self.time, self.since) = (clip, 0.0, 0.0);
    }

    /// Takes a step where the ground allows it, else along whatever is in the way.
    fn step(&mut self, g: &NavGrid, by: [f32; 2]) {
        let here = g.cell_of(self.pos).filter(|c| g.walkable(*c));
        for [dx, dz] in [by, [by[0], 0.0], [0.0, by[1]]] {
            let to = [self.pos[0] + dx, self.pos[1] + dz];
            let fine = match (here, g.cell_of(to).filter(|c| g.walkable(*c))) {
                (Some(a), Some(b)) => (g.heights[a] - g.heights[b]).abs() <= g.max_step,
                // Off the ground somehow: anywhere back on it is right.
                (None, Some(_)) => true,
                _ => false,
            };
            if fine {
                self.pos = to;
                return;
            }
        }
    }

    /// The camera swings round behind it while it goes, and comes closer where a wall or a tree
    /// would stand between them.
    fn follow(&mut self, dt: f32, g: &NavGrid) {
        if self.speed > 0.5 {
            let off = turn_to(self.look, self.yaw);
            // Not when it runs towards the camera: that would spin it round and round.
            if off.abs() < 2.4 {
                self.look += off * (1.0 - (-1.2 * dt).exp());
            }
        }
        let (s, c) = self.look.sin_cos();
        let mut room = 1.5;
        while room < 6.0 {
            let p = [
                self.pos[0] - s * (room + 0.5),
                self.pos[1] - c * (room + 0.5),
            ];
            let Some(c) = g.cell_of(p).filter(|c| g.walkable(*c)) else {
                break;
            };
            // Under leaves there is still room close behind it, below them.
            let open = self.sky.get(c / 8).is_some_and(|b| b >> (c % 8) & 1 == 1);
            if !open && room >= 3.0 {
                break;
            }
            room += 0.5;
        }
        let quick = if room < self.back { 12.0 } else { 2.0 };
        self.back += (room - self.back) * (1.0 - (-quick * dt).exp());
    }

    /// Goes `percent` faster (or slower, below 0), walking and running; never under a tenth of
    /// its own speed or over five times it.
    pub fn faster(&mut self, percent: f32) {
        let k = 1.0 + percent / 100.0;
        let (w, r) = (self.walk * k, self.run * k);
        if (0.05..20.0).contains(&w) && (0.1..60.0).contains(&r) {
            self.walk = w;
            self.run = r;
        }
    }

    /// Where the camera is and what it looks at.
    pub fn camera(&self) -> (Vec3, Vec3) {
        let k = self.big;
        let at = Vec3::new(self.pos[0], self.y + 1.4 * k, self.pos[1]);
        let (s, c) = self.look.sin_cos();
        let back = self.back * k;
        (
            at + Vec3::new(-s * back, 0.7 * k + back * 0.25, -c * back),
            at,
        )
    }

    /// The matrix of one of its nodes.
    pub fn node(&self, node: usize) -> Mat4 {
        self.nodes[node]
    }
}

/// How tall a person stands, metres, with a hat on (the camera is set for one).
const PERSON: f32 = 2.3;

/// How fast a clip that walks on the spot goes over the ground (x, z, metres per second): the
/// other way from the foot that stands on it.
pub fn ground_speed(model: &rr_format::Model, clip: usize) -> [f32; 2] {
    const N: usize = 240;
    let mut rig = Rig::new(model);
    let (seconds, _) = rig.clip(clip);
    let dt = seconds / N as f32;
    // The lowest point of the model at each moment, and how it moves.
    let mut low = Vec::new();
    let (mut now, mut then) = (Vec::new(), Vec::new());
    for i in 0..N {
        rig.play(clip, i as f32 * dt, 1.0, &mut now);
        rig.play(clip, (i as f32 + 0.5) * dt, 1.0, &mut then);
        let points = model.parts.iter().flat_map(|p| {
            let m = p.node as usize;
            let at = |v: &[f32; 9]| Vec3::new(v[0], v[1], v[2]);
            p.vertices.iter().map(move |v| (m, at(v)))
        });
        let lowest = points
            .map(|(m, v)| (now[m].transform_point3(v).y, m, v))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((y, m, v)) = lowest {
            let by = then[m].transform_point3(v) - now[m].transform_point3(v);
            low.push((y, -by.x / (0.5 * dt), -by.z / (0.5 * dt)));
        }
    }
    // Only while something stands on the ground; the middle one of those.
    let floor = low.iter().map(|l| l.0).fold(f32::MAX, f32::min);
    low.retain(|l| l.0 < floor + 0.02);
    let mut middle = |k: fn(&(f32, f32, f32)) -> f32| {
        low.sort_by(|a, b| k(a).total_cmp(&k(b)));
        low.get(low.len() / 2).map_or(0.0, k)
    };
    [middle(|l| l.1), middle(|l| l.2)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Channel, Clip, Model, Node, Part, Path};

    /// Open ground 60 x 60 m with a wall (no ground) at x = 40 to 43.
    fn ground() -> NavGrid {
        NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.4,
            heights: (0..3600)
                .map(|i| {
                    if (40..43).contains(&(i % 60)) {
                        f32::NAN
                    } else {
                        (i / 60) as f32 * 0.1
                    }
                })
                .collect(),
        }
    }

    /// A body facing +x whose one foot slides back along x while it stands.
    fn model() -> Model {
        let node = |parent| Node {
            parent,
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let clip = |looped, seconds, back: f32| Clip {
            name: String::new(),
            looped,
            seconds,
            channels: vec![Channel {
                node: 1,
                path: Path::Translation,
                times: vec![0.0, seconds * 0.6, seconds * 0.8, seconds],
                values: vec![
                    0.3 * back,
                    0.0,
                    0.0,
                    -0.3 * back,
                    0.0,
                    0.0,
                    0.0,
                    0.3 * back,
                    0.0,
                    0.3 * back,
                    0.0,
                    0.0,
                ],
            }],
        };
        Model {
            nodes: vec![node(None), node(Some(0))],
            parts: vec![Part {
                node: 1,
                vertices: vec![[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0]; 3],
            }],
            clips: vec![
                clip(true, 3.0, 0.0),
                clip(true, 1.0, 1.0),
                clip(true, 0.5, 2.0),
                clip(false, 0.6, 0.0),
            ],
            ..Default::default()
        }
    }

    fn hero(start: [f32; 2]) -> Hero {
        let m = model();
        let speeds = [ground_speed(&m, WALK), ground_speed(&m, RUN)];
        Hero::new(&m, speeds, &[1.2], start, &ground(), vec![255; 450]).unwrap()
    }

    const AHEAD: Input = Input {
        right: 0.0,
        ahead: 1.0,
        run: false,
        act: 0,
        turn: 0.0,
    };

    #[test]
    fn clips_tell_how_fast_they_go() {
        let m = model();
        for (clip, want) in [(WALK, 1.0), (RUN, 4.0)] {
            let v = ground_speed(&m, clip);
            assert!((v[0] - want).abs() < 0.02 && v[1].abs() < 1e-3, "{v:?}");
        }
    }

    #[test]
    fn goes_ahead_turns_right_and_stops() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        for _ in 0..120 {
            h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        }
        assert!((h.pos[1] - 22.0).abs() < 0.2 && (h.pos[0] - 20.0).abs() < 0.01);
        assert!((h.y - 2.2).abs() < 0.1, "on the slope: {}", h.y);
        // The camera is behind it: it looks the way it goes.
        let (eye, at) = h.camera();
        assert!(eye.z < at.z - 3.0 && eye.y > at.y);
        // To the right of someone looking along +z is -x.
        let right = Input {
            right: 1.0,
            ahead: 0.0,
            ..AHEAD
        };
        let before = h.pos;
        for _ in 0..30 {
            h.update(1.0 / 60.0, &right, &g, &[]);
        }
        assert!(h.pos[0] < before[0] - 0.2, "{before:?} {:?}", h.pos);
        for _ in 0..30 {
            h.update(1.0 / 60.0, &Input::default(), &g, &[]);
        }
        assert_eq!((h.speed, h.clip), (0.0, STAND));
    }

    #[test]
    fn its_foot_stays_put_while_it_stands() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        let run = Input { run: true, ..AHEAD };
        for input in [AHEAD, run] {
            for _ in 0..90 {
                h.update(1.0 / 60.0, &input, &g, &[]);
            }
            let mut slid = 0.0f32;
            let mut stood = 0;
            let mut last: Option<Vec3> = None;
            for _ in 0..120 {
                h.update(1.0 / 60.0, &input, &g, &[]);
                let foot = h.node(1).w_axis.truncate();
                let low = foot.y - h.y < 0.005;
                if let Some(l) = last.filter(|_| low) {
                    slid = slid.max(Vec3::new(foot.x - l.x, 0.0, foot.z - l.z).length());
                    stood += 1;
                }
                last = low.then_some(foot);
            }
            assert!(stood > 30 && slid < 0.012, "{stood} {slid}");
        }
    }

    #[test]
    fn walls_stop_it_and_it_slides_along_them() {
        let (g, mut h) = (ground(), hero([30.0, 20.0]));
        // Towards +x (the wall) and a little ahead.
        let input = Input {
            right: -0.9,
            ahead: 0.4,
            run: true,
            ..AHEAD
        };
        for _ in 0..300 {
            // Keep the camera looking along +z.
            h.look = 0.0;
            h.update(1.0 / 60.0, &input, &g, &[]);
            assert!(g.walkable(g.cell_of(h.pos).unwrap()));
        }
        assert!(h.pos[0] > 38.0 && h.pos[0] < 39.6, "{:?}", h.pos);
        assert!(h.pos[1] > 24.0, "slid along: {:?}", h.pos);
        // Straight into it: it stands rather than running on the spot, and can still leave.
        let into = Input {
            right: -1.0,
            ahead: 0.0,
            run: true,
            ..AHEAD
        };
        for _ in 0..60 {
            h.look = 0.0;
            h.update(1.0 / 60.0, &into, &g, &[]);
        }
        assert_eq!(h.clip, STAND);
        let x = h.pos[0];
        for _ in 0..60 {
            h.look = 0.0;
            h.update(1.0 / 60.0, &Input { right: 1.0, ..into }, &g, &[]);
        }
        assert!(h.pos[0] < x - 1.0);
    }

    #[test]
    fn an_action_plays_once_and_carries_it() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        h.update(
            1.0 / 60.0,
            &Input {
                act: 1,
                ..Default::default()
            },
            &g,
            &[],
        );
        assert_eq!(h.clip, ACTS);
        for _ in 0..20 {
            // Walking has to wait until it is done.
            h.update(1.0 / 60.0, &AHEAD, &g, &[]);
            assert_eq!(h.clip, ACTS);
        }
        for _ in 0..40 {
            h.update(1.0 / 60.0, &Input::default(), &g, &[]);
        }
        assert_eq!(h.clip, STAND);
        assert!((h.pos[1] - 21.2).abs() < 0.1, "{:?}", h.pos);
        // One it does not have.
        h.update(
            1.0 / 60.0,
            &Input {
                act: 7,
                ..Default::default()
            },
            &g,
            &[],
        );
        assert_eq!(h.clip, STAND);
    }

    #[test]
    fn a_move_made_by_itself_and_one_it_stays_in() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        // Shaken: at once, even while going; then about again.
        h.react(0, false);
        h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        assert_eq!(h.acting(), Some(0));
        for _ in 0..120 {
            h.update(1.0 / 60.0, &Input::default(), &g, &[]);
        }
        assert_eq!(h.acting(), None);
        // Fallen: it stays at the end, and keys do nothing.
        h.react(0, true);
        for _ in 0..120 {
            h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        }
        assert_eq!(h.acting(), Some(0));
        let at = h.pos;
        h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        assert_eq!(h.pos, at);
        // One it does not have: nothing.
        let mut other = hero([20.0, 20.0]);
        other.react(5, false);
        assert_eq!(other.acting(), None);
    }

    #[test]
    fn it_never_jumps_whatever_is_pressed() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        h.update(1.0 / 60.0, &Input::default(), &g, &[]);
        let mut last = h.node(1).w_axis.truncate();
        for i in 0..900usize {
            let input = Input {
                right: [0.0, 1.0, -0.6][i / 37 % 3],
                ahead: [1.0, 0.0, 0.5, -1.0][i / 23 % 4],
                run: i / 50 % 2 == 0,
                act: usize::from(i % 71 == 0),
                turn: 0.01,
            };
            h.update(1.0 / 60.0, &input, &g, &[[21.0, 22.0]]);
            let foot = h.node(1).w_axis.truncate();
            assert!((foot - last).length() < 0.35, "{i}: {last} {foot}");
            last = foot;
        }
    }

    #[test]
    fn walking_eases_into_running_and_it_leans_into_turns() {
        let (g, mut h) = (ground(), hero([20.0, 10.0]));
        for _ in 0..60 {
            h.update(1.0 / 60.0, &AHEAD, &g, &[]);
        }
        assert_eq!(h.clip, WALK);
        // Speeding up to a run: half-way it is half of each, and the foot moves smoothly.
        let run = Input { run: true, ..AHEAD };
        // (Measured against how much the foot moves in a frame once it runs: no more than that.)
        let mut last = h.node(1).w_axis.truncate();
        let mut halfway = false;
        let mut changing = 0.0f32;
        for _ in 0..60 {
            h.update(1.0 / 60.0, &run, &g, &[]);
            let (_, r) = h.mix();
            halfway |= (0.3..0.7).contains(&r);
            let foot = h.node(1).w_axis.truncate();
            changing = changing.max((foot - last).length());
            last = foot;
        }
        assert!(halfway && h.clip == RUN);
        let mut running = 0.0f32;
        for _ in 0..60 {
            h.update(1.0 / 60.0, &run, &g, &[]);
            let foot = h.node(1).w_axis.truncate();
            running = running.max((foot - last).length());
            last = foot;
        }
        assert!(changing <= running * 1.05, "{changing} {running}");
        // Going straight it stands up straight; turning, it leans in (towards the inside).
        let up = |h: &Hero| (h.node(0).transform_vector3(Vec3::Y)).normalize();
        assert!(up(&h).y > 0.999);
        let round = Input {
            right: 0.7,
            ahead: 0.7,
            run: true,
            ..AHEAD
        };
        let mut most = 0.0f32;
        for _ in 0..40 {
            h.look = h.yaw;
            h.update(1.0 / 60.0, &round, &g, &[]);
            most = most.max(h.lean.abs());
        }
        assert!(most > 0.05 && most <= LEAN_MOST, "{most}");
        // Turning right (towards -x when facing +z): the top leans right too.
        let u = up(&h);
        let right = Vec3::new(-h.yaw.cos(), 0.0, h.yaw.sin());
        assert!(u.dot(right) > 0.03, "{u} {right}");
        // Stopping, it stands straight again.
        for _ in 0..90 {
            h.update(1.0 / 60.0, &Input::default(), &g, &[]);
        }
        assert!(up(&h).y > 0.999 && h.clip == STAND);
    }

    #[test]
    fn people_are_in_the_way() {
        let (g, mut h) = (ground(), hero([20.0, 20.0]));
        for _ in 0..240 {
            h.update(1.0 / 60.0, &AHEAD, &g, &[[20.01, 22.0]]);
            let d = (h.pos[0] - 20.01).hypot(h.pos[1] - 22.0);
            assert!(d > 0.6, "{d}");
        }
    }
}
