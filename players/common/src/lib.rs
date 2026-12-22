// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! What both Tellforge players share: [`Walkers`], which puts
//! one drawn copy of the walker wherever each walker is.
//!
//! With a ground file (`.rrn`) walkers find their own way (`rr_nav::Crowd`): the animation still
//! moves the arms and legs, while where a walker is, how high it stands and which way it faces
//! come from its own walk. Without one, every walker plays the animation as it is at a fixed place.

use glam::{Mat4, Quat, Vec3};

pub mod barrels;
pub mod blaze;
pub mod built;
pub mod code;
pub mod debris;
pub mod debug;
pub mod describe;
pub mod edit;
pub mod effects;
pub mod feet;
pub mod flight;
pub mod form;
mod hero;
pub mod kilik;
pub mod lamps;
pub mod lang;
pub mod light;
pub mod limp;
pub mod markings;
pub mod neon;
pub mod pace;
pub mod pictures;
pub mod pieces;
pub mod prof;
pub mod props;
pub mod rules;
pub mod save;
pub mod script;
pub mod sound;
pub mod strike;
pub mod stumble;
pub mod traffic;
pub mod varlik;
pub use hero::{Hero, Input, ground_speed};

pub use rr_anim::Rig;

/// Whether the page has paused the game (`window.RR_PAUSE` set): time stands still, orders are not
/// taken.
#[cfg(target_arch = "wasm32")]
pub fn paused() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &"RR_PAUSE".into()).is_ok_and(|v| v.is_truthy())
}

/// Outside the browser there is no page to pause the game.
#[cfg(not(target_arch = "wasm32"))]
pub fn paused() -> bool {
    false
}

/// Whether the page asked to get into a car or out of it (`window.RR_CAR`, set by the E key or its
/// button); taken out so it counts once. Tells the page where things stand in `RR_DRIVE`: 0 no car
/// near, 1 a car near enough to get in, 2 driving.
#[cfg(target_arch = "wasm32")]
pub fn car_asked(state: u8) -> bool {
    let g = js_sys::global();
    let asked = js_sys::Reflect::get(&g, &"RR_CAR".into()).is_ok_and(|v| v.is_truthy());
    if asked {
        let _ = js_sys::Reflect::set(&g, &"RR_CAR".into(), &0.into());
    }
    let _ = js_sys::Reflect::set(&g, &"RR_DRIVE".into(), &state.into());
    asked
}

/// Outside the browser no one asks.
#[cfg(not(target_arch = "wasm32"))]
pub fn car_asked(_state: u8) -> bool {
    false
}

/// How the page asks to go up (1) or down (-1) while flying: `window.RR_INPUT[5]`.
#[cfg(target_arch = "wasm32")]
pub fn lift() -> f32 {
    use wasm_bindgen::JsCast;
    js_sys::Reflect::get(&js_sys::global(), &"RR_INPUT".into())
        .ok()
        .and_then(|a| a.dyn_ref::<js_sys::Array>().map(|a| a.get(5)))
        .and_then(|v| v.as_f64())
        .map_or(0.0, |v| v as f32)
}

/// Outside the browser no one flies.
#[cfg(not(target_arch = "wasm32"))]
pub fn lift() -> f32 {
    0.0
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

/// A camera that follows someone from behind and above, as near as it must be to keep trees and
/// walls out from between them: it comes in quickly when something is in the way and eases back
/// out when there is room again.
pub struct Follow {
    /// How far back it is, from 0.25 (close, low) to 1 (9 m behind, 5 m up).
    back: f32,
}

impl Default for Follow {
    fn default() -> Follow {
        Follow { back: 1.0 }
    }
}

impl Follow {
    /// The camera (eye, what it looks at) behind `follow` (a place and the way it faces), `dt`
    /// seconds after the last call. `sky`: one bit per cell of `ground`, open sky (no leaves or roof
    /// over it); without it the camera stays as far back as it likes.
    pub fn camera(
        &mut self,
        dt: f32,
        follow: (Vec3, f32),
        ground: Option<&rr_nav::NavGrid>,
        sky: &[u8],
    ) -> (Vec3, Vec3) {
        let (p, yaw) = follow;
        let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let room = match ground {
            Some(g) if !sky.is_empty() => {
                let open = |c: usize| sky.get(c / 8).is_some_and(|b| b >> (c % 8) & 1 == 1);
                let mut room = 1.5f32;
                while room < 9.0 {
                    let q = p - ahead * (room + 0.5);
                    // A wall (no ground) or leaves and roofs overhead stop it.
                    let Some(c) = g.cell_of([q.x, q.z]).filter(|c| g.walkable(*c)) else {
                        break;
                    };
                    if !open(c) {
                        break;
                    }
                    room += 0.5;
                }
                room / 9.0
            }
            _ => 1.0,
        };
        let quick = if room < self.back { 12.0 } else { 1.5 };
        self.back += (room - self.back) * (1.0 - (-quick * dt.clamp(0.0, 0.1)).exp());
        let k = self.back.clamp(0.15, 1.0);
        (
            p - ahead * 9.0 * k + Vec3::Y * (1.6 + 3.4 * k),
            p + ahead * 4.0 + Vec3::Y * 1.0,
        )
    }
}

/// A part drawn plainly, far away: the box round its corners (in its own node's terms), in its
/// average colour; vertices as the players take them (position, normal, colour; 36 corners).
pub fn plain(vertices: &[[f32; 9]]) -> Vec<f32> {
    if vertices.is_empty() {
        return Vec::new();
    }
    let (mut lo, mut hi, mut colour) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN), Vec3::ZERO);
    for v in vertices {
        let p = Vec3::new(v[0], v[1], v[2]);
        lo = lo.min(p);
        hi = hi.max(p);
        colour += Vec3::new(v[6], v[7], v[8]);
    }
    let colour = (colour / vertices.len() as f32).to_array();
    let (size, mid) = (hi - lo, (hi + lo) / 2.0);
    let mut out = effects::cube(colour);
    for c in out.as_chunks_mut::<9>().0 {
        let p = Vec3::new(c[0], c[1], c[2]) * size + mid;
        c[..3].copy_from_slice(&p.to_array());
    }
    out
}

/// A model as it stands at the start of its show, every part in place, as one list of triangles:
/// position, normal and colour per vertex (9 floats), for things drawn whole and unmoving.
pub fn baked(model: &rr_format::Model) -> Vec<f32> {
    let mut rig = Rig::new(model);
    let mut mats = Vec::new();
    rig.pose(0.0, &mut mats);
    let mut out = Vec::new();
    bake_posed(model, &mats, &mut out);
    out
}

/// A thing's model that moves (kımıltı's `döndür`, `git`, `yol` …): baked again for each moment,
/// the same corners in the same order as [`baked`] bakes it standing.
pub struct Moving {
    model: rr_format::Model,
    rig: Rig,
    mats: Vec<Mat4>,
}

impl Moving {
    pub fn new(model: rr_format::Model) -> Moving {
        let rig = Rig::new(&model);
        Moving {
            model,
            rig,
            mats: Vec::new(),
        }
    }

    /// Whether it goes round and round (a mill), or plays once and stays (a door).
    pub fn looped(&self) -> bool {
        if self.model.show.steps.is_empty() {
            self.model.clips.first().is_none_or(|c| c.looped)
        } else {
            self.model.show.again
        }
    }

    /// How long it plays, seconds.
    pub fn length(&self) -> f32 {
        if self.model.show.steps.is_empty() {
            self.model.clips.first().map_or(0.0, |c| c.seconds)
        } else {
            self.rig.seconds()
        }
    }

    /// The model `t` seconds in, baked into `out` (cleared first): its show, or else its first
    /// clip (round and round if it loops, else it stays at its end: a door opened stays open).
    pub fn at(&mut self, t: f32, out: &mut Vec<f32>) {
        if self.model.show.steps.is_empty() && !self.model.clips.is_empty() {
            let (len, looped) = self.rig.clip(0);
            let t = match (len > 0.0, looped) {
                (false, _) => 0.0,
                (true, true) => t.rem_euclid(len),
                (true, false) => t.min(len),
            };
            self.rig.play(0, t, 1.0, &mut self.mats);
        } else {
            self.rig.pose(t, &mut self.mats);
        }
        out.clear();
        bake_posed(&self.model, &self.mats, out);
    }
}

fn bake_posed(model: &rr_format::Model, mats: &[Mat4], out: &mut Vec<f32>) {
    for part in &model.parts {
        let m = mats
            .get(part.node as usize)
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        for v in &part.vertices {
            let p = m.transform_point3(Vec3::new(v[0], v[1], v[2]));
            let n = m
                .transform_vector3(Vec3::new(v[3], v[4], v[5]))
                .normalize_or(Vec3::Y);
            out.extend([p.x, p.y, p.z, n.x, n.y, n.z, v[6], v[7], v[8]]);
        }
    }
}

/// How far a baked model (`baked`) reaches out from its middle along the ground, metres.
pub fn reach_of(baked: &[f32]) -> f32 {
    baked
        .as_chunks::<9>()
        .0
        .iter()
        .map(|v| v[0].hypot(v[2]))
        .fold(0.0, f32::max)
}

/// Where a baked model (`baked`) is solid, along the ground: the x z extent (lowest x, lowest z,
/// highest x, highest z) of each of its triangles that stands from near the ground to above a
/// person's waist (walls, posts, a tower's side). A bridge's deck or a pier, up off the ground or
/// low, is walked over, not around.
pub fn solid_of(baked: &[f32]) -> Vec<[f32; 4]> {
    baked
        .as_chunks::<27>()
        .0
        .iter()
        .filter_map(|t| {
            let ys = [t[1], t[10], t[19]];
            let lo = ys.iter().copied().fold(f32::MAX, f32::min);
            let hi = ys.iter().copied().fold(f32::MIN, f32::max);
            (lo < 0.6 && hi > 1.2).then(|| {
                let xs = [t[0], t[9], t[18]];
                let zs = [t[2], t[11], t[20]];
                let min = |v: [f32; 3]| v.iter().copied().fold(f32::MAX, f32::min);
                let max = |v: [f32; 3]| v.iter().copied().fold(f32::MIN, f32::max);
                [min(xs), min(zs), max(xs), max(zs)]
            })
        })
        .collect()
}

/// Walkers keep off what is solid: the rectangles (lowest x, lowest z, highest x, highest z) are
/// ground no one stands on any more.
impl Walkers {
    pub fn block(&mut self, rects: &[[f32; 4]]) {
        if let Mode::OwnWay(o) = &mut self.mode {
            for r in rects {
                o.ground.block([r[0], r[1]], [r[2], r[3]]);
            }
            // Anyone standing where the ground went (a pond laid over them) steps out of it.
            for w in &mut o.crowd.walkers {
                let here = o.ground.cell_of(w.pos);
                if here.is_some_and(|c| o.ground.walkable(c)) {
                    continue;
                }
                if let Some(c) = o.ground.nearest_walkable(w.pos, 40) {
                    w.put(o.ground.centre(c), o.ground.heights[c]);
                }
            }
        }
    }
}

/// Where a model's body is, along the ground, in its root's own terms (y is 0): the middle of all
/// its triangles at the start of its show.
pub fn body_centre(model: &rr_format::Model, rig: &mut Rig) -> Vec3 {
    let mut mats = Vec::new();
    rig.pose(0.0, &mut mats);
    let Some(root) = mats.get(rig.root()).map(|m| m.inverse()) else {
        return Vec3::ZERO;
    };
    let (mut sum, mut n) = (Vec3::ZERO, 0.0f32);
    for part in &model.parts {
        let Some(m) = mats.get(part.node as usize) else {
            continue;
        };
        let to_root = root * *m;
        for v in &part.vertices {
            sum += to_root.transform_point3(Vec3::new(v[0], v[1], v[2]));
            n += 1.0;
        }
    }
    if n == 0.0 {
        return Vec3::ZERO;
    }
    let c = sum / n;
    Vec3::new(c.x, 0.0, c.z)
}

/// How a walk animation walks, from its feet: the way the model faces in its root's own terms and
/// how fast its legs carry it (metres per second). The foot on the ground moves back under the body
/// as fast as the body goes forward, so that is measured, in the body's own terms; corners in the
/// clip's path (where the root turns or sweeps round) do not count, as they would by watching where
/// the root goes. `None` if the model has no feet that touch the ground.
pub fn stride(model: &rr_format::Model) -> Option<(Vec3, f32)> {
    const N: usize = 360;
    let mut rig = Rig::new(model);
    let root = rig.root();
    let dur = rig.seconds();
    if dur <= 0.0 {
        return None;
    }
    let dt = dur / N as f32;
    let (mut now, mut then) = (Vec::new(), Vec::new());
    let mut low = Vec::new();
    for i in 0..N {
        let t = i as f32 * dt;
        rig.pose(t, &mut now);
        rig.pose(t + dt * 0.5, &mut then);
        let lowest = model
            .parts
            .iter()
            .flat_map(|p| {
                let m = p.node as usize;
                p.vertices
                    .iter()
                    .map(move |v| (m, Vec3::new(v[0], v[1], v[2])))
            })
            .map(|(m, v)| (now[m].transform_point3(v).y, m, v))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((y, m, v)) = lowest {
            // Where that point is in the body's own terms, now and a moment later.
            let a = now[root]
                .inverse()
                .transform_point3(now[m].transform_point3(v));
            let b = then[root]
                .inverse()
                .transform_point3(then[m].transform_point3(v));
            let back = (b - a) / (dt * 0.5);
            low.push((y, -back.x, -back.z));
        }
    }
    let floor = low.iter().map(|l| l.0).fold(f32::MAX, f32::min);
    low.retain(|l| l.0 < floor + 0.02);
    if low.len() < 4 {
        return None;
    }
    let mut middle = |k: fn(&(f32, f32, f32)) -> f32| {
        low.sort_by(|a, b| k(a).total_cmp(&k(b)));
        k(&low[low.len() / 2])
    };
    let way = Vec3::new(middle(|l| l.1), 0.0, middle(|l| l.2));
    (way.length() > 0.05).then(|| (way.normalize(), way.length()))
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
    feet: sound::Feet,
    /// What the camera saw last frame and where the ears were; `None` until the first `look`.
    view: Option<(View, Vec3)>,
    /// Where the camera was.
    eye: Vec3,
    /// Walkers to draw this frame (in the camera's view), those casting a shadow first.
    drawn: Vec<u32>,
    /// How many of `drawn` (from the front) cast a shadow: those near the ears.
    shaded: usize,
    /// Walkers moved this frame: the drawn ones and the ones near enough to hear.
    live: Vec<u32>,
    /// How far into the walk animation each walker is, seconds: it goes on as far as the walker
    /// has walked (its legs carry it `legs` metres a second), so the feet keep to the ground and a
    /// walker who stops stops stepping.
    clocks: Vec<f32>,
    legs: f32,
    /// Walkers knocked down by the character: each one's fall (by walker).
    falls: Vec<stumble::Stumble>,
    /// The model's limbs, and how each thrown walker's swing (by walker).
    joints: limp::Joints,
    limps: Vec<limp::Limp>,
    /// The model's legs, bent to put the feet on sloping ground.
    legs_fit: feet::Legs,
    /// How much each walker walks just now, 0 (standing) to 1, easing as it starts and stops.
    going: Vec<f32>,
    /// How chasers look, if not like the others: a turn of their clothes' colour and how light
    /// their dark clothes are (see `look`).
    chaser_look: Option<[f32; 2]>,
    /// Bodies of their own for some walkers (chasers as zombies, animals), drawn in place of the
    /// others' model.
    bodies: Vec<Body>,
}

/// Which walkers a body is for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    Chasers,
    /// The last this many (animals).
    Last(usize),
}

/// Another model some walkers are drawn with. The players draw its parts after the walker's
/// (and the bodies' before it), numbering its nodes from `first`.
struct Body {
    who: Who,
    rig: Rig,
    nodes: usize,
    first: usize,
    root: usize,
    facing: Vec3,
    centre: Vec3,
    /// Its limbs, and how each thrown walker's swing (by walker).
    joints: limp::Joints,
    limps: Vec<limp::Limp>,
    legs: feet::Legs,
    /// `nodes` matrices per walker (only its own walkers' are kept up to date).
    mats: Vec<Mat4>,
    scratch: Vec<Mat4>,
}

/// A camera's view space as six planes, to tell what it can see.
#[derive(Clone, Copy)]
pub struct View([glam::Vec4; 6]);

impl View {
    /// The planes of `view_proj` (any depth range: the near plane is left out, the far one kept).
    pub fn of(view_proj: Mat4) -> View {
        let m = view_proj.transpose();
        let (x, y, z, w) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
        let planes = [w + x, w - x, w + y, w - y, w - z, w + z].map(|p| p / p.truncate().length());
        // The near plane (last) differs between depth ranges; walkers right at the camera are
        // kept anyway, so it is replaced by the far plane again.
        View([
            planes[0], planes[1], planes[2], planes[3], planes[4], planes[4],
        ])
    }

    /// Whether a ball at `centre` with `radius` is at least partly in view.
    pub fn sees(&self, centre: Vec3, radius: f32) -> bool {
        self.0
            .iter()
            .all(|p| p.truncate().dot(centre) + p.w > -radius)
    }
}

/// How far around a walker's middle it may reach, with its shadow (the sun is high, so a 1.8 m
/// walker's shadow is under 1.5 m long).
const REACH: f32 = 3.0;
/// Walkers nearer than this to the ears keep moving even out of view, so their steps are heard.
const HEARD: f32 = 25.0;
/// Walkers farther than this from the camera cast no shadow and are drawn plainly (each part a box
/// of its colour): from there on a walker is a few pixels, and its head alone is most of its
/// triangles; drawing everyone in full, and into the sun's view, was most of the frame when the
/// whole town is in view.
const SHADED: f32 = 60.0;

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
    /// Where the body is, along the ground, in its root's own terms: a model may be drawn away
    /// from its root (kımıltı's walker stands 3 m from it), and the walker is placed so that the
    /// body, not the root, is where the crowd has it.
    centre: Vec3,
}

/// How walker `i` looks different from the others, the same every time: a turn of its clothes'
/// colour round the colour wheel (0 to 1; only strong colours change, not skin or grey), how
/// much lighter its dark clothes are (0: as made), and its size (about 0.93 to 1.07).
pub fn look(i: usize) -> [f32; 3] {
    const HUES: [f32; 8] = [0.0, 0.08, 0.3, 0.45, 0.55, 0.62, 0.75, 0.9];
    const DARK: [f32; 4] = [0.0, 1.5, 4.0, 7.0];
    let mut z = (i as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let hue = HUES[(z & 7) as usize];
    let dark = DARK[((z >> 3) & 3) as usize];
    let size = 0.93 + 0.14 * ((z >> 8) & 0xff) as f32 / 255.0;
    [hue, dark, size]
}

/// Which way a walking model faces in its root's own terms and how fast its legs go: from its
/// feet (see `stride`); without feet on the ground, the way its root walks at the start (and
/// `speed`).
fn facing(model: &rr_format::Model, rig: &mut Rig, speed: f32) -> (Vec3, f32) {
    let root = rig.root();
    stride(model).unwrap_or_else(|| {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        rig.pose(0.0, &mut a);
        rig.pose(rig.seconds() * 0.02, &mut b);
        let (_, r0, t0) = a[root].to_scale_rotation_translation();
        let t1 = b[root].w_axis.truncate();
        let walk = Vec3::new(t1.x - t0.x, 0.0, t1.z - t0.z);
        let facing = if walk.length() > 1e-5 {
            r0.inverse() * walk.normalize()
        } else {
            Vec3::Z
        };
        (facing, speed)
    })
}

/// The walkers' model with the parts of `second` after its own, their nodes numbered after the
/// walkers' (as `Walkers::chaser_body` has them): what the players draw.
pub fn join_parts(mut walker: rr_format::Model, second: &rr_format::Model) -> rr_format::Model {
    let first = walker.nodes.len() as u32;
    walker
        .parts
        .extend(second.parts.iter().map(|p| rr_format::Part {
            node: p.node + first,
            vertices: p.vertices.clone(),
        }));
    walker
}

/// The animals a game can have walking about (see `Walkers::animal_body`), by name.
pub const ANIMALS: [&str; 4] = ["köpek", "kedi", "at", "kurt"];

/// The figures that may chase and may also be played (each has a walking body and a character).
pub const FIGURES: [&str; 4] = ["iskelet", "şövalye", "korsan", "ninja"];

/// How chasers of a kind look (see `Walkers::dress_chasers`).
pub fn chaser_look(what: &str) -> Option<[f32; 2]> {
    Some(match what {
        "zombi" | "canavar" | "yaratık" => [0.3, 0.0],
        "polis" => [0.6, 1.5],
        "asker" => [0.22, 1.5],
        "hayalet" => [0.5, 7.0],
        "haydut" | "katil" | "düşman" => [0.95, 0.0],
        "iskelet" => [0.14, 6.0],
        "şövalye" => [0.6, 4.0],
        "korsan" => [0.98, 1.5],
        "ninja" => [0.7, 9.0],
        "kurt" => [0.6, 3.0],
        _ => return None,
    })
}

/// How far a walker's body may go down, or a leg bend up, to put its feet on sloping ground,
/// metres.
const FEET_MOST: f32 = 0.45;

/// How far noises carry to the chasers, metres: a shot, a crash (a car into a wall, a lamp,
/// a wall broken), a car's engine, running feet. Walking makes none they hear.
pub const SHOT_HEARD: f32 = 40.0;
pub const CRASH_HEARD: f32 = 35.0;
pub const ENGINE_HEARD: f32 = 14.0;
pub const STEPS_HEARD: f32 = 9.0;
pub const BLAST_HEARD: f32 = 60.0;
/// An explosion throws people within this many metres, harder the nearer.
pub const BLAST_REACH: f32 = 7.0;
/// Faster than this (metres per second) on foot is running, and heard.
pub const RUN_HEARD: f32 = 3.5;

/// The colour of the mark over a chaser's head; above 1, so it glows at night.
pub const MARK: [f32; 3] = [2.2, 0.12, 0.08];
/// The most boxes a chaser's mark is made of (see `Walkers::marks`).
pub const MARK_PARTS: usize = 4;
/// "!" and "?" as boxes: middle x, y and width, height (a box is 1 deep), in units of 0.13 m.
const EXCLAIM: [[f32; 4]; 2] = [[0.0, 2.5, 1.0, 4.0], [0.0, -1.0, 1.0, 1.0]];
const QUESTION: [[f32; 4]; 4] = [
    [0.0, 4.0, 3.0, 1.0],
    [1.0, 3.0, 1.0, 1.0],
    [0.0, 1.5, 1.0, 2.0],
    [0.0, -1.0, 1.0, 1.0],
];
/// How high over the ground a chaser's mark floats, metres.
pub const MARK_HEIGHT: f32 = 2.3;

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
            feet: sound::Feet::of(model),
            view: None,
            eye: Vec3::ZERO,
            drawn: Vec::new(),
            shaded: 0,
            live: Vec::new(),
            clocks: Vec::new(),
            legs: 0.0,
            falls: Vec::new(),
            joints: limp::Joints::default(),
            limps: Vec::new(),
            legs_fit: feet::Legs::default(),
            going: Vec::new(),
            chaser_look: None,
            bodies: Vec::new(),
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
        let mut rig = Rig::new(model);
        let nodes = model.nodes.len();
        let root = rig.root();
        // Which way the model faces, in its own terms, and how fast its legs go: from its feet
        // (see `stride`); without feet on the ground, the way its root walks at the start.
        let (facing, legs) = facing(model, &mut rig, speed);
        let centre = body_centre(model, &mut rig);
        let joints = limp::Joints::of(model, &mut rig);
        let legs_fit = feet::Legs::of(model, &mut rig);
        let crowd = rr_nav::Crowd::new(&ground, starts, speed, 0x51de);
        let dur = rig.seconds();
        let clocks = crowd.walkers.iter().map(|w| w.phase * dur).collect();
        Walkers {
            rig,
            mode: Mode::OwnWay(Box::new(OwnWay {
                ground,
                crowd,
                root,
                facing,
                centre,
            })),
            nodes,
            mats: Vec::new(),
            scratch: Vec::new(),
            feet: sound::Feet::of(model),
            view: None,
            eye: Vec3::ZERO,
            drawn: Vec::new(),
            shaded: 0,
            live: Vec::new(),
            clocks,
            legs: legs.max(0.1),
            falls: Vec::new(),
            joints,
            limps: Vec::new(),
            legs_fit,
            going: Vec::new(),
            chaser_look: None,
            bodies: Vec::new(),
        }
    }

    /// Each chaser, for a look inside (see `debug`): where it is, what it is about, and the way
    /// still ahead of it.
    pub fn chaser_views(&self) -> Vec<([f32; 2], rr_nav::ChaserView, Vec<[f32; 2]>)> {
        match &self.mode {
            Mode::Fixed(_) => Vec::new(),
            Mode::OwnWay(o) => (0..o.crowd.chasers.min(o.crowd.walkers.len()))
                .filter_map(|i| {
                    let w = &o.crowd.walkers[i];
                    Some((w.pos, o.crowd.chaser_view(i)?, w.way_ahead().to_vec()))
                })
                .collect(),
        }
    }

    /// How many of the walkers are chasers.
    pub fn chaser_count(&self) -> usize {
        match &self.mode {
            Mode::Fixed(_) => 0,
            Mode::OwnWay(o) => o.crowd.chasers,
        }
    }

    pub fn count(&self) -> usize {
        match &self.mode {
            Mode::Fixed(p) => p.len(),
            Mode::OwnWay(o) => o.crowd.walkers.len(),
        }
    }

    /// The ground walkers find their way over, when they do.
    pub fn ground(&self) -> Option<&rr_nav::NavGrid> {
        match &self.mode {
            Mode::OwnWay(o) => Some(&o.ground),
            Mode::Fixed(_) => None,
        }
    }

    /// The ground walkers find their way over, to change (hills lift it).
    pub fn ground_mut(&mut self) -> Option<&mut rr_nav::NavGrid> {
        match &mut self.mode {
            Mode::OwnWay(o) => Some(&mut o.ground),
            Mode::Fixed(_) => None,
        }
    }

    /// Others walkers make way for (the player's character, cars): where each is (x, z) and how
    /// it moves (x, z, metres per second).
    pub fn guests(&mut self, guests: impl IntoIterator<Item = ([f32; 2], [f32; 2])>) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.guests.clear();
            o.crowd.guests.extend(guests);
        }
    }

    /// Makes the first `count` walkers chasers: they run (at `speed` m/s) after the prey once it
    /// is near (`rr_nav::SIGHT`).
    /// They are the walkers that start farthest from `away` (where the character starts).
    pub fn chasers(&mut self, count: usize, speed: f32, away: Option<[f32; 2]>) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.chasers = count;
            o.crowd.chase_speed = speed;
            if let (Some(a), true) = (away, count > 0) {
                o.crowd.far_first(a);
            }
        }
    }

    /// Chasers that start at given places (x, z each, as the page's editor put them): the first
    /// walkers go there, and there are at least as many chasers as places.
    pub fn chasers_at(&mut self, places: &[[f32; 2]]) {
        if let Mode::OwnWay(o) = &mut self.mode {
            for (i, &at) in places.iter().enumerate() {
                o.crowd.put(&o.ground, i, at);
            }
            o.crowd.chasers = o.crowd.chasers.max(places.len().min(o.crowd.walkers.len()));
            o.crowd.chase_speed = rules::CHASE;
        }
    }

    /// `n` more chasers (fewer if `n` is below 0), at the speed chasers run.
    pub fn add_chasers(&mut self, n: i32) {
        if let Mode::OwnWay(o) = &mut self.mode {
            let now = o.crowd.chasers as i32;
            o.crowd.chasers = (now + n).clamp(0, o.crowd.walkers.len() as i32) as usize;
            o.crowd.chase_speed = rules::CHASE;
        }
    }

    /// How the chasers look, by what they are: "zombi" (green), "polis" (blue, dark trousers),
    /// "asker" (olive), "hayalet" (pale), "haydut" (red); anything else, like the others.
    pub fn dress_chasers(&mut self, what: &str) {
        self.chaser_look = chaser_look(what);
    }

    /// Draws the chasers with `model` (which walks like the walkers' model) instead of the
    /// walkers' own; its nodes are numbered after the walkers' (see `join_parts`).
    pub fn chaser_body(&mut self, model: &rr_format::Model) {
        self.add_body(model, Who::Chasers);
    }

    /// Makes the last `count` walkers animals drawn with `model` (a dog, a cat; it walks like
    /// the walkers' model); its nodes are numbered after the walkers' and any chasers' body
    /// (see `join_parts`). Animals catch no one (see `is_animal`).
    pub fn animal_body(&mut self, model: &rr_format::Model, count: usize) {
        if count > 0 {
            self.add_body(model, Who::Last(count));
        }
    }

    fn add_body(&mut self, model: &rr_format::Model, who: Who) {
        if model.nodes.is_empty() {
            return;
        }
        let mut rig = Rig::new(model);
        let root = rig.root();
        let (facing, _) = facing(model, &mut rig, 1.0);
        let centre = body_centre(model, &mut rig);
        let joints = limp::Joints::of(model, &mut rig);
        let legs = feet::Legs::of(model, &mut rig);
        let first = self.nodes + self.bodies.iter().map(|b| b.nodes).sum::<usize>();
        self.bodies.retain(|b| b.who != who);
        self.bodies.push(Body {
            who,
            rig,
            nodes: model.nodes.len(),
            first,
            root,
            facing,
            centre,
            joints,
            limps: Vec::new(),
            legs,
            mats: Vec::new(),
            scratch: Vec::new(),
        });
    }

    /// Which body (of `bodies`) walker `i` is drawn with, if not the walkers' own: chasers first.
    fn body_of(bodies: &[Body], i: usize, chasers: usize, count: usize) -> Option<usize> {
        bodies.iter().position(|b| match b.who {
            Who::Chasers => i < chasers,
            Who::Last(n) => i >= count.saturating_sub(n) && i >= chasers,
        })
    }

    /// Whether walker `i` is an animal (they catch no one).
    pub fn is_animal(&self, i: usize) -> bool {
        let Mode::OwnWay(o) = &self.mode else {
            return false;
        };
        let (c, n) = (o.crowd.chasers, o.crowd.walkers.len());
        Self::body_of(&self.bodies, i, c, n)
            .is_some_and(|k| matches!(self.bodies[k].who, Who::Last(_)))
    }

    /// Where the one the chasers come after is (x, z), or none. Set before each step.
    pub fn prey(&mut self, at: Option<[f32; 2]>) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.prey = at;
        }
    }

    /// Chasers near `at` stop for a moment (after catching the character there).
    pub fn calm(&mut self, at: [f32; 2]) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.calm(at, 3.0, rules::GRACE + 1.0);
        }
    }

    /// Over each chaser's head, a red mark at `t` seconds, as matrices (16 floats each, at most
    /// `MARK_PARTS` a chaser): a small turning cube while it walks about; a "?" when it comes to
    /// look (it heard something, or lost the character); a bobbing "!" when it sees the
    /// character. The signs face the camera.
    pub fn marks(&self, t: f32, out: &mut Vec<f32>) {
        let Mode::OwnWay(o) = &self.mode else {
            return;
        };
        let c = &o.crowd;
        for (i, w) in c.walkers.iter().enumerate().take(c.chasers) {
            // None over one lying on the ground.
            if c.is_down(i) {
                continue;
            }
            let alert = c.alert(i);
            let lift = match alert {
                2 => 0.12 * (t * 6.0 + i as f32).sin(),
                1 => 0.05 * (t * 2.0 + i as f32).sin(),
                _ => 0.0,
            };
            let at = Vec3::new(w.pos[0], w.y + MARK_HEIGHT + lift, w.pos[1]);
            if alert == 0 {
                let turn = Quat::from_rotation_y(t * 2.0 + i as f32)
                    * Quat::from_rotation_x(std::f32::consts::FRAC_PI_4)
                    * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
                out.extend(
                    Mat4::from_scale_rotation_translation(Vec3::splat(0.18), turn, at)
                        .to_cols_array(),
                );
                continue;
            }
            // Facing the camera: its boxes (middle x, y and width, height, in tenths of a metre
            // times 1.3) in the plane across the way to the camera.
            let face = Quat::from_rotation_y((self.eye.x - at.x).atan2(self.eye.z - at.z));
            let sign: &[[f32; 4]] = if alert == 2 { &EXCLAIM } else { &QUESTION };
            for b in sign {
                let m = Mat4::from_translation(at)
                    * Mat4::from_quat(face)
                    * Mat4::from_scale_rotation_translation(
                        Vec3::new(b[2], b[3], 1.0) * 0.13,
                        Quat::IDENTITY,
                        Vec3::new(b[0], b[1], 0.0) * 0.13,
                    );
                out.extend(m.to_cols_array());
            }
        }
    }

    /// Walker `i` (as in `places`) is knocked down: pushed `push` metres along `way` (x, z,
    /// length 1), it falls over that way, lies a moment and gets up.
    pub fn knock(&mut self, i: usize, way: [f32; 2], push: f32) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.knock(i, way, push, stumble::LASTS);
            if self.falls.len() < o.crowd.walkers.len() {
                self.falls
                    .resize(o.crowd.walkers.len(), stumble::Stumble::default());
            }
            self.falls[i] = stumble::Stumble::default();
            self.falls[i].fall(way);
        }
    }

    /// Walker `i` is hit `hit` metres per second hard the way `way` (x, z, length 1), by a car:
    /// below `stumble::THROW` it falls over as `knock` has it; harder, it is thrown through the
    /// air, tumbling and flailing, lands, bounces, lies limp a while and gets up.
    pub fn throw(&mut self, i: usize, way: [f32; 2], hit: f32) {
        if hit < stumble::THROW {
            self.knock(i, way, 2.0 + hit * 0.3);
            return;
        }
        if let Mode::OwnWay(o) = &mut self.mode {
            let (_, far, flies, lasts) = stumble::throw(hit);
            o.crowd.knock_over(i, way, far, flies, lasts);
            if self.falls.len() < o.crowd.walkers.len() {
                self.falls
                    .resize(o.crowd.walkers.len(), stumble::Stumble::default());
            }
            self.falls[i] = stumble::Stumble::default();
            self.falls[i].thrown(way, hit);
        }
    }

    /// Each chaser's alertness (see `rr_nav::Crowd::alert`: 2 sees the character, 1 comes to
    /// look, 0 neither) and where its head is.
    pub fn alerts(&self) -> Vec<(u8, [f32; 3])> {
        let Mode::OwnWay(o) = &self.mode else {
            return Vec::new();
        };
        let c = &o.crowd;
        c.walkers
            .iter()
            .enumerate()
            .take(c.chasers)
            .map(|(i, w)| (c.alert(i), [w.pos[0], w.y + 1.6, w.pos[1]]))
            .collect()
    }

    /// A noise at `at` (x, z) heard `reach` metres off: the chasers within reach come to look.
    pub fn noise(&mut self, at: [f32; 2], reach: f32) {
        if let Mode::OwnWay(o) = &mut self.mode {
            o.crowd.noise(at, reach);
        }
    }

    /// Whether walker `i` is down just now (it catches no one then).
    pub fn is_down(&self, i: usize) -> bool {
        match &self.mode {
            Mode::OwnWay(o) => o.crowd.is_down(i),
            Mode::Fixed(_) => false,
        }
    }

    /// How many walkers are after the prey just now.
    pub fn hunting(&self) -> usize {
        match &self.mode {
            Mode::OwnWay(o) => (0..o.crowd.chasers.min(o.crowd.walkers.len()))
                .filter(|&i| o.crowd.hunting(i))
                .count(),
            Mode::Fixed(_) => 0,
        }
    }

    /// How many walkers were posed (arms and legs worked out) this frame.
    pub fn posed(&self) -> usize {
        self.live.len()
    }

    /// How many walkers are drawn this frame.
    pub fn drawn(&self) -> usize {
        match &self.mode {
            Mode::Fixed(_) if self.view.is_none() => self.count(),
            _ => self.drawn.len(),
        }
    }

    /// How many walkers are near the camera this frame (drawn in full, casting a shadow): the first
    /// ones of those drawn; the rest are drawn plainly.
    pub fn shaded(&self) -> usize {
        match &self.mode {
            Mode::Fixed(_) if self.view.is_none() => self.count(),
            _ => self.shaded,
        }
    }

    /// What the camera sees (`view_proj`, from `eye`) and where the ears are, for the next
    /// `update`: walkers out of view are not drawn, and those also out of earshot are not posed
    /// either; those near the camera come first in the drawn list.
    pub fn look(&mut self, view_proj: Mat4, eye: Vec3, ear: Vec3) {
        self.view = Some((View::of(view_proj), ear));
        self.eye = eye;
    }

    /// Moves everything to `time` seconds (`dt` since the last call).
    pub fn update(&mut self, time: f32, dt: f32) {
        let dur = self.rig.seconds();
        let nodes = self.nodes;
        self.drawn.clear();
        self.live.clear();
        for f in &mut self.falls {
            f.step(dt);
        }
        match &mut self.mode {
            Mode::Fixed(places) => {
                self.rig.pose(time, &mut self.mats);
                // One pose for all: only which ones are drawn changes.
                let middle = self
                    .mats
                    .get(self.rig.root())
                    .map_or(Vec3::ZERO, |m| m.w_axis.truncate());
                for (i, p) in places.iter().enumerate() {
                    let shown = self.view.is_none_or(|(v, _)| v.sees(*p + middle, REACH));
                    if shown {
                        self.drawn.push(i as u32);
                    }
                    if shown || self.view.is_none_or(|(_, ear)| p.distance(ear) < HEARD) {
                        self.live.push(i as u32);
                    }
                }
            }
            Mode::OwnWay(o) => {
                let before: Vec<[f32; 2]> = o.crowd.walkers.iter().map(|w| w.pos).collect();
                o.crowd.step(&o.ground, dt);
                self.mats
                    .resize(o.crowd.walkers.len() * nodes, Mat4::IDENTITY);
                // Legs go on as far as each walker went (at most as far as walking takes it in
                // that time, so a push from a neighbour does not whirl them).
                let fastest = if o.crowd.chasers > 0 {
                    o.crowd.speed.max(o.crowd.chase_speed)
                } else {
                    o.crowd.speed
                };
                let most = fastest * dt.min(0.1) * 1.2;
                if self.going.len() < o.crowd.walkers.len() {
                    self.going.resize(o.crowd.walkers.len(), 1.0);
                }
                for (i, ((c, w), b)) in self
                    .clocks
                    .iter_mut()
                    .zip(&o.crowd.walkers)
                    .zip(&before)
                    .enumerate()
                {
                    // Legs do not walk while it lies (or slides) on the ground (thrown, its limbs
                    // hang limp: see below).
                    if o.crowd.is_down(i) {
                        continue;
                    }
                    let went = (w.pos[0] - b[0]).hypot(w.pos[1] - b[1]).min(most);
                    *c = (*c + went / self.legs) % dur.max(1e-3);
                    // Walking or standing, eased over about a quarter of a second.
                    let walks = if went > o.crowd.speed * dt.max(1e-4) * 0.25 {
                        1.0
                    } else {
                        0.0
                    };
                    let g = &mut self.going[i];
                    *g += (walks - *g) * (dt * 5.0).min(1.0);
                }
                for (i, w) in o.crowd.walkers.iter().enumerate() {
                    let at = Vec3::new(w.pos[0], w.y, w.pos[1]);
                    let shown = self.view.is_none_or(|(v, _)| v.sees(at + Vec3::Y, REACH));
                    let heard = self.view.is_none_or(|(_, ear)| at.distance(ear) < HEARD);
                    if !(shown || heard) {
                        continue;
                    }
                    if shown {
                        self.drawn.push(i as u32);
                    }
                    self.live.push(i as u32);
                    let still = 1.0 - self.going.get(i).copied().unwrap_or(1.0);
                    self.rig
                        .pose_still(self.clocks[i], still, &mut self.scratch);
                    let anim = self.scratch[o.root];
                    let (s, r, t) = anim.to_scale_rotation_translation();
                    // Keep the animation's lean and bob, swap its heading and place for the walk's.
                    let turn = Quat::from_rotation_y(w.yaw - yaw_of(r * o.facing));
                    let place = Mat4::from_scale_rotation_translation(
                        s * look(i)[2],
                        turn * r,
                        Vec3::new(w.pos[0], w.y + t.y * look(i)[2], w.pos[1]),
                    );
                    // The body, not the root, where the crowd has the walker.
                    let mut to_place = place * Mat4::from_translation(-o.centre) * anim.inverse();
                    // Knocked down: over its feet, the way it was hit.
                    if let Some(f) = self.falls.get(i).filter(|f| f.down()) {
                        to_place = f.tilt(Vec3::new(w.pos[0], w.y, w.pos[1])) * to_place;
                    }
                    for (m, a) in self.mats[i * nodes..(i + 1) * nodes]
                        .iter_mut()
                        .zip(&self.scratch)
                    {
                        *m = to_place * *a;
                    }
                    // Thrown: arms, legs and head swing limp on top of that.
                    let how = self.falls.get(i).map_or(0.0, stumble::Stumble::limp);
                    if self.limps.len() <= i {
                        self.limps.resize(i + 1, limp::Limp::default());
                    }
                    let ahead = Vec3::new(w.yaw.sin(), 0.0, w.yaw.cos());
                    if how > 0.0 {
                        let mats = &mut self.mats[i * nodes..(i + 1) * nodes];
                        self.limps[i].step(&self.joints, mats, dt, how, w.y);
                    } else {
                        self.limps[i].rest();
                        // Standing (or walking), its feet on the ground, sloping or not.
                        if !self.falls.get(i).is_some_and(stumble::Stumble::down) {
                            let mats = &mut self.mats[i * nodes..(i + 1) * nodes];
                            self.legs_fit.fit(mats, w.y, ahead, &o.ground, FEET_MOST);
                        }
                    }
                    // One with a body of its own: that body, as far into its walk.
                    let count = o.crowd.walkers.len();
                    if let Some(k) = Self::body_of(&self.bodies, i, o.crowd.chasers, count) {
                        let b = &mut self.bodies[k];
                        let bn = b.nodes;
                        if b.mats.len() < count * bn {
                            b.mats.resize(count * bn, Mat4::IDENTITY);
                        }
                        let at = self.clocks[i] / dur.max(1e-3) * b.rig.seconds();
                        b.rig.pose_still(at, still, &mut b.scratch);
                        let anim = b.scratch[b.root];
                        let (s, r, t) = anim.to_scale_rotation_translation();
                        let turn = Quat::from_rotation_y(w.yaw - yaw_of(r * b.facing));
                        let place = Mat4::from_scale_rotation_translation(
                            s * look(i)[2],
                            turn * r,
                            Vec3::new(w.pos[0], w.y + t.y * look(i)[2], w.pos[1]),
                        );
                        let mut to_place =
                            place * Mat4::from_translation(-b.centre) * anim.inverse();
                        if let Some(f) = self.falls.get(i).filter(|f| f.down()) {
                            to_place = f.tilt(Vec3::new(w.pos[0], w.y, w.pos[1])) * to_place;
                        }
                        for (m, a) in b.mats[i * bn..(i + 1) * bn].iter_mut().zip(&b.scratch) {
                            *m = to_place * *a;
                        }
                        let how = self.falls.get(i).map_or(0.0, stumble::Stumble::limp);
                        if b.limps.len() <= i {
                            b.limps.resize(i + 1, limp::Limp::default());
                        }
                        if how > 0.0 {
                            let mats = &mut b.mats[i * bn..(i + 1) * bn];
                            b.limps[i].step(&b.joints, mats, dt, how, w.y);
                        } else {
                            b.limps[i].rest();
                            if !self.falls.get(i).is_some_and(stumble::Stumble::down) {
                                let mats = &mut b.mats[i * bn..(i + 1) * bn];
                                b.legs.fit(mats, w.y, ahead, &o.ground, FEET_MOST);
                            }
                        }
                    }
                }
            }
        }
        // Those near the camera (drawn in full and casting a shadow) to the front, keeping their
        // order; the far ones are drawn plainly (see `plain`).
        let eye = self.view.map(|_| self.eye);
        let near = |i: &u32| {
            eye.is_none_or(|e| {
                let p = self.place(*i as usize);
                (p - e).length() < SHADED
            })
        };
        let (mut a, b): (Vec<u32>, Vec<u32>) = self.drawn.iter().partition(|i| near(i));
        self.shaded = a.len();
        a.extend(b);
        self.drawn = a;
    }

    /// Where walker `i` stands.
    fn place(&self, i: usize) -> Vec3 {
        match &self.mode {
            Mode::Fixed(p) => p[i],
            Mode::OwnWay(o) => {
                let w = &o.crowd.walkers[i];
                Vec3::new(w.pos[0], w.y, w.pos[1])
            }
        }
    }

    /// Sends walker `i` somewhere (x, z) by the shortest way (see `rr_nav::Crowd::send`); false
    /// when it cannot go there, or the walkers do not find their own way.
    pub fn send(&mut self, i: usize, to: [f32; 2]) -> bool {
        match &mut self.mode {
            Mode::OwnWay(o) => o.crowd.send(&o.ground, i, to),
            Mode::Fixed(_) => false,
        }
    }

    /// Where every walker stands, with the height of the ground there (x, y, z).
    pub fn places3(&self, out: &mut Vec<[f32; 3]>) {
        out.clear();
        match &self.mode {
            Mode::Fixed(p) => out.extend(p.iter().map(|p| p.to_array())),
            Mode::OwnWay(o) => {
                out.extend(o.crowd.walkers.iter().map(|w| [w.pos[0], w.y, w.pos[1]]))
            }
        }
    }

    /// Where every walker stands (x, z).
    pub fn places(&self, out: &mut Vec<[f32; 2]>) {
        out.clear();
        match &self.mode {
            Mode::Fixed(p) => out.extend(p.iter().map(|p| [p.x, p.z])),
            Mode::OwnWay(o) => out.extend(o.crowd.walkers.iter().map(|w| w.pos)),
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

    /// Where walkers' feet have touched the ground since the last frame (one point each).
    pub fn footsteps(&mut self, out: &mut Vec<Vec3>) {
        let n = self.nodes;
        match &self.mode {
            Mode::Fixed(places) => {
                for &i in &self.live {
                    let at = Mat4::from_translation(places[i as usize]);
                    self.feet.watch(i as usize, |k| at * self.mats[k], out);
                }
            }
            Mode::OwnWay(_) => {
                for &i in &self.live {
                    let w = &self.mats[i as usize * n..(i as usize + 1) * n];
                    self.feet.watch(i as usize, |k| w[k], out);
                }
            }
        }
    }

    /// The matrix (16 floats, column by column) of `node` for every walker drawn this frame (every
    /// walker before the first `look`), appended to `out`.
    pub fn instances(&self, node: usize, out: &mut Vec<f32>) {
        let n = self.nodes;
        match &self.mode {
            Mode::Fixed(places) if self.view.is_none() => {
                for p in places {
                    out.extend((Mat4::from_translation(*p) * self.mats[node]).to_cols_array());
                }
            }
            Mode::Fixed(places) => {
                for &i in &self.drawn {
                    let p = places[i as usize];
                    out.extend((Mat4::from_translation(p) * self.mats[node]).to_cols_array());
                }
            }
            Mode::OwnWay(o) => {
                // Nothing to see: every point at one place.
                const NONE: [f32; 16] = {
                    let mut z = [0.0; 16];
                    z[15] = 1.0;
                    z
                };
                let chasers = o.crowd.chasers;
                let count = o.crowd.walkers.len();
                if let Some(own) = self
                    .bodies
                    .iter()
                    .position(|b| (b.first..b.first + b.nodes).contains(&node))
                {
                    // A body of their own: drawn as made, for its walkers only.
                    let b = &self.bodies[own];
                    let k = node - b.first;
                    for &i in &self.drawn {
                        let i = i as usize;
                        match b.mats.get(i * b.nodes + k) {
                            Some(m)
                                if Self::body_of(&self.bodies, i, chasers, count) == Some(own) =>
                            {
                                let mut m = m.to_cols_array();
                                (m[3], m[7]) = (0.0, 0.0);
                                out.extend(m);
                            }
                            _ => out.extend(NONE),
                        }
                    }
                    return;
                }
                for &i in &self.drawn {
                    if Self::body_of(&self.bodies, i as usize, chasers, count).is_some() {
                        out.extend(NONE);
                        continue;
                    }
                    let mut m = self.mats[i as usize * n + node].to_cols_array();
                    // Each walker's own colours ride in the matrix's bottom row (always 0 0 0 1
                    // otherwise); the players' shaders take them out. Chasers may all look alike.
                    let [mut hue, mut dark, _] = look(i as usize);
                    if let Some([h, d]) = self.chaser_look
                        && (i as usize) < o.crowd.chasers
                    {
                        (hue, dark) = (h.max(0.001), d);
                    }
                    m[3] = hue;
                    m[7] = dark;
                    out.extend(m);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blade turning about y: round and round, or once and then still.
    fn blade(looped: bool) -> rr_format::Model {
        let h = std::f32::consts::FRAC_1_SQRT_2;
        rr_format::Model {
            nodes: vec![rr_format::Node {
                parent: None,
                translation: [0.0; 3],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
            }],
            parts: vec![rr_format::Part {
                node: 0,
                vertices: vec![
                    [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0],
                    [2.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0],
                    [2.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0],
                ],
            }],
            clips: vec![rr_format::Clip {
                name: "don".into(),
                looped,
                seconds: 2.0,
                channels: vec![rr_format::Channel {
                    node: 0,
                    path: rr_format::Path::Rotation,
                    times: vec![0.0, 1.0, 2.0],
                    values: vec![0.0, 0.0, 0.0, 1.0, 0.0, h, 0.0, h, 0.0, 1.0, 0.0, 0.0],
                }],
            }],
            show: rr_format::Show::default(),
        }
    }

    #[test]
    fn a_look_that_moves_is_baked_again_for_each_moment() {
        let still = baked(&blade(true));
        let mut m = Moving::new(blade(true));
        let mut out = Vec::new();
        m.at(0.0, &mut out);
        assert_eq!(
            out.len(),
            still.len(),
            "the same corners, in the same order"
        );
        assert!((out[3] - still[3]).abs() < 1e-5);
        // A quarter turn about y: the blade's tip from +x to -z.
        m.at(1.0, &mut out);
        assert!(
            out[9].abs() < 1e-4 && (out[11] + 2.0).abs() < 1e-4,
            "{:?}",
            &out[9..12]
        );
        // Round and round: 2 s on is the same.
        let mut again = Vec::new();
        m.at(3.0, &mut again);
        let mut one = Vec::new();
        m.at(1.0, &mut one);
        assert!(again.iter().zip(&one).all(|(a, b)| (a - b).abs() < 1e-4));
        // Not round and round: it stays at its end.
        let mut once = Moving::new(blade(false));
        let (mut end, mut later) = (Vec::new(), Vec::new());
        once.at(2.0, &mut end);
        once.at(9.0, &mut later);
        assert_eq!(end, later);
    }
    use rr_format::{Channel, Clip, Model, Node, Part, Path, Show, Step};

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
            clips: vec![Clip {
                name: String::new(),
                looped: true,
                seconds: 1.0,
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
            }],
            show: Show {
                steps: vec![Step {
                    clip: 0,
                    seconds: 1.0,
                }],
                again: true,
                blend: 0.0,
            },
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

    #[test]
    fn only_walkers_in_view_are_drawn_and_only_near_ones_heard() {
        // A row of walkers along x every 10 m, standing still at fixed places.
        let places: Vec<Vec3> = (0..40)
            .map(|i| Vec3::new(i as f32 * 10.0 - 200.0, 0.0, 0.0))
            .collect();
        let mut ws = Walkers::fixed(&walker(), places);
        ws.update(0.0, 0.0);
        assert_eq!(ws.drawn(), 40, "everyone before the camera has looked");
        // A camera at x = 0 looking towards +x, narrow enough to see only what is ahead.
        let eye = Vec3::new(0.0, 1.5, 0.0);
        #[allow(deprecated)]
        let vp = Mat4::perspective_rh_gl(0.8, 1.0, 1.0, 2000.0)
            * Mat4::look_at_rh(eye, eye + Vec3::X, Vec3::Y);
        for gl in [true, false] {
            #[allow(deprecated)]
            let vp = if gl {
                vp
            } else {
                Mat4::perspective_rh(0.8, 1.0, 1.0, 2000.0)
                    * Mat4::look_at_rh(eye, eye + Vec3::X, Vec3::Y)
            };
            ws.look(vp, eye, eye);
            ws.update(0.0, 0.0);
            let mut out = Vec::new();
            ws.instances(0, &mut out);
            let xs: Vec<f32> = out.chunks(16).map(|m| m[12]).collect();
            // Ahead (x >= 0, with the body 1 m ahead of its place) or close beside the camera.
            assert!(
                xs.iter().all(|x| *x > -3.0),
                "drawn behind the camera: {xs:?}"
            );
            assert_eq!(ws.drawn(), 20, "every walker ahead is drawn: {xs:?}");
            // Heard: within 25 m of the ears, ahead or behind (x = -20, -10 besides those ahead).
            assert_eq!(ws.live.len(), 22);
            // Shadows: walkers ahead within 60 m (x = 0 .. 50), first in the list.
            assert_eq!(ws.shaded(), 6);
            assert!(
                xs[..6].iter().all(|x| *x < 60.0) && xs[6..].iter().all(|x| *x >= 60.0),
                "{xs:?}"
            );
        }
    }

    #[test]
    fn the_body_is_drawn_where_the_crowd_has_it() {
        // A body drawn 3 m to the side of its root (as kımıltı's walker is).
        let mut m = walker();
        let tri = |x: f32, z: f32| [x, 1.0, z, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0];
        m.parts[0].vertices = vec![tri(-3.2, -0.2), tri(-2.8, -0.2), tri(-3.0, 0.2)];
        let mut ws = Walkers::own_way(&m, ground(0.0), &[[30.0, 30.0]], 1.5);
        for f in 0..90 {
            ws.update(f as f32 / 30.0, 1.0 / 30.0);
            let Mode::OwnWay(o) = &ws.mode else {
                unreachable!()
            };
            let p = o.crowd.walkers[0].pos;
            let mut inst = Vec::new();
            ws.instances(1, &mut inst);
            let mat = Mat4::from_cols_slice(&inst[..16]);
            let c = m.parts[0]
                .vertices
                .iter()
                .map(|v| mat.transform_point3(Vec3::new(v[0], v[1], v[2])))
                .sum::<Vec3>()
                / 3.0;
            assert!(
                (c.x - p[0]).hypot(c.z - p[1]) < 0.25,
                "frame {f}: body at {c:?}, walker at {p:?}"
            );
        }
    }

    #[test]
    fn a_knocked_walker_falls_over_and_gets_up() {
        let mut ws = Walkers::own_way(&walker(), ground(0.0), &[[30.0, 30.0]], 1.5);
        let up = |ws: &Walkers| {
            let mut inst = Vec::new();
            ws.instances(0, &mut inst);
            Mat4::from_cols_slice(&inst[..16])
                .transform_vector3(Vec3::Y)
                .normalize()
        };
        ws.update(0.0, 1.0 / 30.0);
        assert!(up(&ws).y > 0.99);
        ws.knock(0, [1.0, 0.0], 1.5);
        assert!(ws.is_down(0));
        for f in 0..20 {
            ws.update(f as f32 / 30.0, 1.0 / 30.0);
        }
        // Lying, over towards +x.
        let u = up(&ws);
        assert!(u.y < 0.3 && u.x > 0.9, "{u:?}");
        for f in 0..60 {
            ws.update(f as f32 / 30.0, 1.0 / 30.0);
        }
        assert!(!ws.is_down(0) && up(&ws).y > 0.99);
    }

    #[test]
    fn a_walker_hit_by_a_fast_car_is_thrown_and_gets_up() {
        let mut ws = Walkers::own_way(&walker(), ground(0.0), &[[30.0, 30.0]], 1.5);
        let at = |ws: &Walkers| {
            let mut inst = Vec::new();
            ws.instances(0, &mut inst);
            let m = Mat4::from_cols_slice(&inst[..16]);
            (
                m.w_axis.truncate(),
                m.transform_vector3(Vec3::Y).normalize(),
            )
        };
        ws.update(0.0, 1.0 / 30.0);
        let (start, _) = at(&ws);
        ws.throw(0, [1.0, 0.0], 20.0);
        assert!(ws.is_down(0));
        let (mut high, mut over, mut moved) = (0.0f32, false, 0.0f32);
        for f in 0..300 {
            ws.update(f as f32 / 30.0, 1.0 / 30.0);
            let (p, u) = at(&ws);
            high = high.max(p.y - start.y);
            over |= u.y < -0.5;
            moved = moved.max(p.x - start.x);
        }
        assert!(high > 1.0 && over && moved > 8.0, "{high} {over} {moved}");
        assert!(!ws.is_down(0));
        let (p, u) = at(&ws);
        assert!(u.y > 0.99 && (p.y - start.y).abs() < 0.05, "{p} {u}");
        // A slow car only knocks one over.
        ws.throw(0, [1.0, 0.0], 4.0);
        for f in 0..10 {
            ws.update(f as f32 / 30.0, 1.0 / 30.0);
        }
        assert!(at(&ws).0.y - start.y < 0.3);
    }

    #[test]
    fn walkers_look_different_and_the_same_every_time() {
        let looks: Vec<[f32; 3]> = (0..400).map(look).collect();
        assert_eq!(looks, (0..400).map(look).collect::<Vec<_>>());
        let hues: std::collections::BTreeSet<u32> =
            looks.iter().map(|l| (l[0] * 100.0) as u32).collect();
        assert_eq!(hues.len(), 8, "all eight shirt colours are used");
        assert!(looks.iter().all(|l| (0.93..=1.07).contains(&l[2])));
        // The colours ride in the bottom row of the drawn matrix.
        let mut ws = Walkers::own_way(&walker(), ground(0.0), &[[30.0, 30.0], [20.0, 20.0]], 1.5);
        ws.update(0.0, 1.0 / 30.0);
        let mut inst = Vec::new();
        ws.instances(0, &mut inst);
        assert_eq!(
            [inst[3], inst[7], inst[11], inst[15]],
            [look(0)[0], look(0)[1], 0.0, 1.0]
        );
    }

    #[test]
    fn chasers_with_a_body_of_their_own_are_drawn_with_it() {
        let w = walker();
        let mut ws = Walkers::own_way(&w, ground(0.0), &[[30.0, 30.0], [20.0, 20.0]], 1.5);
        ws.chasers(1, 2.8, None);
        ws.chaser_body(&w);
        let first = w.nodes.len();
        assert_eq!(join_parts(w.clone(), &w).parts.len(), 2 * w.parts.len());
        ws.update(0.0, 1.0 / 30.0);
        let (mut own, mut body) = (Vec::new(), Vec::new());
        ws.instances(0, &mut own);
        ws.instances(first, &mut body);
        assert_eq!(own.len(), 32);
        assert_eq!(body.len(), 32);
        // Walker 0 is the chaser: hidden in the walkers' model, there in its own (as made).
        let gone = |m: &[f32]| m[..15].iter().all(|v| *v == 0.0);
        assert!(gone(&own[..16]) && !gone(&own[16..]));
        assert!(!gone(&body[..16]) && gone(&body[16..]));
        assert_eq!([body[3], body[7]], [0.0, 0.0]);
        // Both bodies stand at the same place.
        let at = |m: &[f32]| Vec3::new(m[12], m[13], m[14]);
        let mut plain = Walkers::own_way(&w, ground(0.0), &[[30.0, 30.0], [20.0, 20.0]], 1.5);
        plain.chasers(1, 2.8, None);
        plain.update(0.0, 1.0 / 30.0);
        let mut was = Vec::new();
        plain.instances(0, &mut was);
        assert!(at(&body[..16]).distance(at(&was[..16])) < 1e-3);
    }

    #[test]
    fn animals_are_the_last_walkers_in_their_own_body() {
        let w = walker();
        let starts = [[30.0, 30.0], [20.0, 20.0], [25.0, 35.0]];
        let mut ws = Walkers::own_way(&w, ground(0.0), &starts, 1.5);
        ws.chasers(1, 2.8, None);
        ws.chaser_body(&w);
        ws.animal_body(&w, 1);
        let n = w.nodes.len();
        let both = join_parts(join_parts(w.clone(), &w), &w);
        assert_eq!(both.parts.len(), 3 * w.parts.len());
        ws.update(0.0, 1.0 / 30.0);
        let shown = |node: usize| {
            let mut out = Vec::new();
            ws.instances(node, &mut out);
            out.chunks(16)
                .map(|m| !m[..15].iter().all(|v| *v == 0.0))
                .collect::<Vec<_>>()
        };
        // Walker 0 the chaser, 1 one of the people, 2 the animal.
        assert_eq!(shown(0), [false, true, false]);
        assert_eq!(shown(n), [true, false, false]);
        assert_eq!(shown(2 * n), [false, false, true]);
        assert!(ws.is_animal(2) && !ws.is_animal(1) && !ws.is_animal(0));
    }

    #[test]
    fn walls_are_solid_and_a_deck_is_not() {
        // A wall from the ground to 3 m, and a deck 0.8 m up: one triangle each.
        let v = |x: f32, y: f32, z: f32| [x, y, z, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0];
        let tri = |a: [f32; 9], b: [f32; 9], c: [f32; 9]| [a, b, c].concat();
        let mesh = [
            tri(v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(2.0, 3.0, 0.1)),
            tri(v(0.0, 0.8, 0.0), v(5.0, 0.8, 0.0), v(5.0, 0.8, 2.0)),
        ]
        .concat();
        assert_eq!(solid_of(&mesh), [[0.0, 0.0, 2.0, 0.1]]);
    }

    #[test]
    fn walkers_out_of_view_still_walk() {
        let mut ws = Walkers::own_way(&walker(), ground(0.0), &[[30.0, 30.0]], 1.5);
        let eye = Vec3::new(30.0, 1.5, -500.0);
        #[allow(deprecated)]
        let vp = Mat4::perspective_rh_gl(0.8, 1.0, 1.0, 2000.0)
            * Mat4::look_at_rh(eye, eye - Vec3::Z, Vec3::Y);
        ws.look(vp, eye, eye);
        let before = ws.first().unwrap().0;
        for f in 0..120 {
            ws.update(f as f32 / 60.0, 1.0 / 60.0);
        }
        assert_eq!(ws.drawn(), 0);
        assert!(
            ws.first().unwrap().0.distance(before) > 1.0,
            "it kept going"
        );
    }

    #[test]
    fn the_follow_camera_comes_in_under_trees_and_out_again() {
        // Open ground with a row of trees (no open sky) from x = 20 to 25.
        let g = ground(0.0);
        let mut sky = vec![0u8; (g.w * g.h).div_ceil(8)];
        for c in 0..g.w * g.h {
            let x = c % g.w;
            if !(20..26).contains(&x) {
                sky[c / 8] |= 1 << (c % 8);
            }
        }
        let mut f = Follow::default();
        // Walking +x just past the trees: the way back to the camera goes under them.
        let me = (Vec3::new(27.0, 0.0, 30.0), std::f32::consts::FRAC_PI_2);
        for _ in 0..60 {
            f.camera(1.0 / 60.0, me, Some(&g), &sky);
        }
        let (eye, _) = f.camera(1.0 / 60.0, me, Some(&g), &sky);
        assert!(
            eye.x > 25.4,
            "the camera came in to {eye:?}, out of the trees"
        );
        assert!(eye.y < 3.0);
        // Out in the open again: it eases back out to 9 m.
        let open = (Vec3::new(45.0, 0.0, 30.0), std::f32::consts::FRAC_PI_2);
        for _ in 0..600 {
            f.camera(1.0 / 60.0, open, Some(&g), &sky);
        }
        let (eye, _) = f.camera(1.0 / 60.0, open, Some(&g), &sky);
        assert!(
            (eye.x - 36.0).abs() < 0.3 && (eye.y - 5.0).abs() < 0.2,
            "{eye:?}"
        );
        // Without a sky map it stays back.
        let (eye, _) = Follow::default().camera(0.016, me, Some(&g), &[]);
        assert!((eye.x - 18.0).abs() < 1e-3);
    }

    #[test]
    fn a_part_drawn_plainly_is_its_box_in_its_colour() {
        let tri = |p: [f32; 3]| [p[0], p[1], p[2], 0.0, 1.0, 0.0, 0.2, 0.4, 0.6];
        let part = [
            tri([0.0, 0.0, 0.0]),
            tri([2.0, 1.0, 0.0]),
            tri([0.0, 1.0, 4.0]),
        ];
        let b = plain(&part);
        assert_eq!(b.len(), 36 * 9);
        for c in b.as_chunks::<9>().0 {
            assert!(
                [0.0, 2.0].contains(&c[0])
                    && [0.0, 1.0].contains(&c[1])
                    && [0.0, 4.0].contains(&c[2])
            );
            assert!((c[6] - 0.2).abs() < 1e-6 && (c[8] - 0.6).abs() < 1e-6);
        }
        assert!(plain(&[]).is_empty());
    }
}
