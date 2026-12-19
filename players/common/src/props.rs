// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Loose things that are knocked about: balls roll, crates slide and tumble. The character
//! shoves them by walking into them and sends them flying with a kick; cars and blasts throw
//! them; they bounce off walls and off each other, roll down slopes, and knock over the walkers
//! they hit fast enough. Light on purpose: a few spheres and boxes, no physics library (see the
//! `[physics]` player for that), so every game can have them.
//!
//! Joints too: a door on its hinges swings open when walked into and slowly comes to rest, and a
//! chain hanging from a frame, with a weight at its end, swings when it is hit.

use crate::built::{Kind, Piece};
use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// A ball's radius and half a crate's edge, metres.
pub const BALL_R: f32 = 0.35;
pub const CRATE_H: f32 = 0.4;
/// At most this many in a game.
pub const MOST: usize = 64;
const FALL: f32 = 9.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub pos: Vec3,
    pub vel: Vec3,
    pub turn: Quat,
    /// How it spins, radians a second about each axis.
    pub spin: Vec3,
    pub ball: bool,
    /// Its radius (a ball) or half its edge (a crate).
    pub size: f32,
}

impl Prop {
    pub fn ball(at: Vec3) -> Prop {
        Prop {
            pos: at + Vec3::Y * BALL_R,
            vel: Vec3::ZERO,
            turn: Quat::IDENTITY,
            spin: Vec3::ZERO,
            ball: true,
            size: BALL_R,
        }
    }

    pub fn crate_at(at: Vec3, yaw: f32) -> Prop {
        Prop {
            pos: at + Vec3::Y * CRATE_H,
            vel: Vec3::ZERO,
            turn: Quat::from_rotation_y(yaw),
            spin: Vec3::ZERO,
            ball: false,
            size: CRATE_H,
        }
    }

    /// How far from its middle others bump into it.
    fn reach(&self) -> f32 {
        if self.ball {
            self.size
        } else {
            self.size * 1.15
        }
    }
}

/// Something that shoves the props: where, how fast it goes, and how wide it is.
#[derive(Clone, Copy, Debug)]
pub struct Pusher {
    pub at: Vec3,
    pub vel: Vec3,
    pub radius: f32,
}

/// A door on its hinges: it turns about its hinge when pushed, as far as it may.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    /// The hinge, on the ground.
    pub hinge: Vec3,
    pub width: f32,
    /// Which way it lies shut (x, z angle, as `built::Piece::facing`).
    pub shut: f32,
    /// How far it is open (radians, either way), and how fast it turns.
    pub open: f32,
    pub turning: f32,
}

/// The most a door opens, either way (radians).
pub const DOOR_MOST: f32 = 1.75;
pub const DOOR_HIGH: f32 = 2.1;

impl Door {
    /// Which way it lies now (x, z).
    pub fn along(&self) -> [f32; 2] {
        let a = self.shut + self.open;
        [a.cos(), a.sin()]
    }
}

/// A chain hanging from a frame, its links moved as points kept apart (a weight at its end).
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    /// Where it hangs from.
    pub top: Vec3,
    pub links: Vec<Vec3>,
    /// Where each link was the step before (its speed, kept as where it was).
    was: Vec<Vec3>,
}

/// A chain's links and how far apart, metres; its frame's height.
pub const LINKS: usize = 10;
pub const LINK: f32 = 0.22;
pub const FRAME_HIGH: f32 = 3.2;

impl Chain {
    pub fn hung(at: Vec3) -> Chain {
        let top = at + Vec3::Y * FRAME_HIGH;
        let links: Vec<Vec3> = (1..=LINKS)
            .map(|k| top - Vec3::Y * LINK * k as f32)
            .collect();
        Chain {
            top,
            was: links.clone(),
            links,
        }
    }

    /// Its weight, at the end.
    pub fn end(&self) -> Vec3 {
        *self.links.last().expect("links")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Props {
    pub all: Vec<Prop>,
    pub doors: Vec<Door>,
    pub chains: Vec<Chain>,
}

impl Props {
    /// The balls and crates built in the editor (the other pieces stay where they are built).
    pub fn from_built(pieces: &[Piece]) -> Props {
        let mut p = Props::default();
        for k in pieces {
            p.add(k);
        }
        p
    }

    /// Adds one, as a piece built there would be: a ball or crate at `a`, a door hinged at `a`
    /// closing towards `b`, a chain hanging over `a`. Other pieces, and more than `MOST` of a
    /// kind, are left out. Whether it was added.
    pub fn add(&mut self, p: &Piece) -> bool {
        match p.kind {
            Kind::Door if self.doors.len() < MOST => self.doors.push(Door {
                hinge: p.a,
                width: (p.b[0] - p.a.x).hypot(p.b[1] - p.a.z).clamp(0.6, 3.0),
                shut: p.facing(),
                open: 0.0,
                turning: 0.0,
            }),
            Kind::Chain if self.chains.len() < MOST => self.chains.push(Chain::hung(p.a)),
            Kind::Ball if self.all.len() < MOST => self.all.push(Prop::ball(p.a)),
            Kind::Crate if self.all.len() < MOST => self.all.push(Prop::crate_at(p.a, p.facing())),
            _ => return false,
        }
        true
    }

    /// Where they all are, as lines of a saved game: each ball and crate where it lies (and how
    /// it is turned), each door where it is hinged and how far open, each chain where it hangs.
    pub fn save_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.all {
            let t = p.turn.normalize();
            out.push(format!(
                "prop {} {} {} {} {} {} {} {}",
                if p.ball { "ball" } else { "crate" },
                p.pos.x,
                p.pos.y,
                p.pos.z,
                t.x,
                t.y,
                t.z,
                t.w
            ));
        }
        for d in &self.doors {
            out.push(format!(
                "prop door {} {} {} {} {} {}",
                d.hinge.x, d.hinge.y, d.hinge.z, d.width, d.shut, d.open
            ));
        }
        for c in &self.chains {
            out.push(format!(
                "prop chain {} {} {}",
                c.top.x,
                c.top.y - FRAME_HIGH,
                c.top.z
            ));
        }
        out
    }

    /// Takes up saved lines (those `save_lines` wrote): all of them become what there is, at
    /// rest. A spoilt line says why, and nothing is changed.
    pub fn load_lines(&mut self, lines: &[&str]) -> Result<(), String> {
        let mut next = Props::default();
        for line in lines {
            let w: Vec<&str> = line.split_whitespace().collect();
            let n: Vec<f32> = w.iter().skip(2).filter_map(|v| v.parse().ok()).collect();
            if n.len() + 2 != w.len() || n.iter().any(|v| !v.is_finite()) {
                return Err(format!("prop: {line:?}"));
            }
            match (w.get(1).copied(), &n[..]) {
                (Some(k @ ("ball" | "crate")), [x, y, z, qx, qy, qz, qw])
                    if next.all.len() < MOST =>
                {
                    let mut p = if k == "ball" {
                        Prop::ball(Vec3::ZERO)
                    } else {
                        Prop::crate_at(Vec3::ZERO, 0.0)
                    };
                    p.pos = Vec3::new(*x, *y, *z);
                    let q = Quat::from_xyzw(*qx, *qy, *qz, *qw);
                    p.turn = if q.length() > 0.5 {
                        q.normalize()
                    } else {
                        Quat::IDENTITY
                    };
                    next.all.push(p);
                }
                (Some("door"), [x, y, z, width, shut, open]) if next.doors.len() < MOST => {
                    next.doors.push(Door {
                        hinge: Vec3::new(*x, *y, *z),
                        width: width.clamp(0.6, 3.0),
                        shut: *shut,
                        open: open.clamp(-DOOR_MOST, DOOR_MOST),
                        turning: 0.0,
                    })
                }
                (Some("chain"), [x, y, z]) if next.chains.len() < MOST => {
                    next.chains.push(Chain::hung(Vec3::new(*x, *y, *z)))
                }
                _ => return Err(format!("prop: {line:?}")),
            }
        }
        *self = next;
        Ok(())
    }

    /// Moves them `dt` seconds on over `ground` (its heights; a cell it cannot stand on is a
    /// wall). `pushers` shove them; `walkers` (x, z) hit by one going fast are put in `hits`
    /// with the way they are knocked and how hard.
    pub fn step(
        &mut self,
        dt: f32,
        ground: Option<&NavGrid>,
        pushers: &[Pusher],
        walkers: &[[f32; 2]],
        hits: &mut Vec<(usize, [f32; 2], f32)>,
    ) {
        let dt = dt.clamp(0.0, 0.05);
        if dt == 0.0 {
            return;
        }
        // The walkers push doors and chains too (they are not in the way of balls: those hit
        // them).
        let walkers_as: Vec<Pusher> = walkers
            .iter()
            .filter(|w| w[0] < f32::MAX)
            .map(|w| Pusher {
                at: Vec3::new(
                    w[0],
                    ground.and_then(|g| g.height_at(*w)).unwrap_or(0.0),
                    w[1],
                ),
                vel: Vec3::ZERO,
                radius: 0.3,
            })
            .collect();
        let height = |x: f32, z: f32| ground.and_then(|g| g.height_at([x, z]));
        let wall = |x: f32, z: f32| {
            ground.is_some_and(|g| g.cell_of([x, z]).is_none_or(|c| !g.walkable(c)))
        };
        for p in &mut self.all {
            // Shoved: out of the way, at the speed of what shoves it (a little more for a ball).
            for s in pushers {
                let d = Vec3::new(p.pos.x - s.at.x, 0.0, p.pos.z - s.at.z);
                let gap = s.radius + p.reach();
                let far = d.length();
                if far < gap && far > 1e-4 && (p.pos.y - s.at.y).abs() < 1.6 {
                    let n = d / far;
                    p.pos += n * (gap - far);
                    let along = s.vel.dot(n);
                    let have = p.vel.dot(n);
                    let give = if p.ball { 1.25 } else { 0.9 };
                    if along * give > have {
                        p.vel += n * (along * give - have);
                    }
                }
            }
            // Falling, and moving, kept out of walls one way at a time.
            p.vel.y -= FALL * dt;
            let step = p.vel * dt;
            if wall(p.pos.x + step.x, p.pos.z) {
                p.vel.x = -p.vel.x * 0.45;
            } else {
                p.pos.x += step.x;
            }
            if wall(p.pos.x, p.pos.z + step.z) {
                p.vel.z = -p.vel.z * 0.45;
            } else {
                p.pos.z += step.z;
            }
            p.pos.y += step.y;
            let floor = height(p.pos.x, p.pos.z).unwrap_or(0.0) + p.size;
            let on_ground = p.pos.y <= floor + 0.02;
            if p.pos.y < floor {
                p.pos.y = floor;
                p.vel.y = if p.vel.y < -1.5 { -p.vel.y * 0.35 } else { 0.0 };
            }
            if on_ground {
                // Down the slope (a ball rolls; a crate only slides on a steep one).
                let e = 0.5;
                let (x, z) = (p.pos.x, p.pos.z);
                let slope = match (
                    height(x + e, z),
                    height(x - e, z),
                    height(x, z + e),
                    height(x, z - e),
                ) {
                    (Some(a), Some(b), Some(c), Some(d)) => {
                        [(a - b) / (2.0 * e), (c - d) / (2.0 * e)]
                    }
                    _ => [0.0, 0.0],
                };
                let steep = slope[0].hypot(slope[1]);
                if p.ball || steep > 0.6 {
                    let k = if p.ball { FALL * 5.0 / 7.0 } else { FALL * 0.5 };
                    p.vel.x -= slope[0] * k * dt;
                    p.vel.z -= slope[1] * k * dt;
                }
                // Rubbing on the ground: a ball rolls far, a crate stops soon.
                let flat = Vec3::new(p.vel.x, 0.0, p.vel.z);
                let speed = flat.length();
                let rub = if p.ball { 0.6 } else { 5.0 } * dt;
                let slower = if speed > rub {
                    (speed - rub) / speed
                } else {
                    0.0
                };
                p.vel.x *= slower;
                p.vel.z *= slower;
                if p.ball {
                    // Rolling: it turns as far as it goes.
                    p.spin = Vec3::new(p.vel.z, 0.0, -p.vel.x) / p.size;
                } else {
                    // A crate settles flat on the ground, keeping which way it faces.
                    p.spin *= (-dt * 8.0).exp();
                    let (yaw, _, _) = p.turn.to_euler(glam::EulerRot::YXZ);
                    p.turn = p
                        .turn
                        .slerp(Quat::from_rotation_y(yaw), (dt * 10.0).min(1.0));
                }
            }
            p.turn = (Quat::from_scaled_axis(p.spin * dt) * p.turn).normalize();
        }
        // Into each other: apart, and their speeds along the line between them traded.
        let n = self.all.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (self.all[i], self.all[j]);
                let d = b.pos - a.pos;
                let gap = a.reach() + b.reach();
                let far = d.length();
                if far >= gap || far < 1e-4 {
                    continue;
                }
                let u = d / far;
                let push = (gap - far) / 2.0;
                self.all[i].pos -= u * push;
                self.all[j].pos += u * push;
                let closing = (a.vel - b.vel).dot(u);
                if closing > 0.0 {
                    let swap = u * closing * 0.85;
                    self.all[i].vel -= swap;
                    self.all[j].vel += swap;
                }
            }
        }
        // Doors: whoever walks into one turns it away from them, about its hinge.
        for d in &mut self.doors {
            let [cx, cz] = d.along();
            for s in pushers.iter().chain(walkers_as.iter()) {
                let rel = [s.at.x - d.hinge.x, s.at.z - d.hinge.z];
                let t = rel[0] * cx + rel[1] * cz;
                let side = -rel[0] * cz + rel[1] * cx;
                let gap = s.radius + 0.06;
                if t < 0.05 || t > d.width + s.radius || side.abs() > gap {
                    continue;
                }
                let lever = t.clamp(0.3, d.width);
                // Away from them: as far as keeps it clear, and turning at their speed.
                let away = -side.signum();
                d.open += away * (gap - side.abs()) / lever;
                let normal = Vec3::new(-cz, 0.0, cx);
                let speed = (s.vel.dot(normal) * -side.signum()).max(0.6);
                let want = away * speed / lever;
                if want.abs() > d.turning.abs() || want.signum() != d.turning.signum() {
                    d.turning = want;
                }
            }
            d.open += d.turning * dt;
            d.turning *= (-dt * 1.2).exp();
            if d.open.abs() > DOOR_MOST {
                d.open = DOOR_MOST * d.open.signum();
                d.turning = -d.turning * 0.3;
            }
        }
        // Chains: each link falls, is kept LINK from the next, and is pushed by whoever is in it.
        for c in &mut self.chains {
            for (p, w) in c.links.iter_mut().zip(c.was.iter_mut()) {
                let v = (*p - *w) * 0.995;
                *w = *p;
                *p += v + Vec3::NEG_Y * FALL * dt * dt;
            }
            for _ in 0..8 {
                let mut up = c.top;
                for p in &mut c.links {
                    let d = *p - up;
                    let far = d.length().max(1e-4);
                    *p = up + d / far * LINK;
                    up = *p;
                }
            }
            for s in pushers.iter().chain(walkers_as.iter()) {
                for p in &mut c.links {
                    let d = Vec3::new(p.x - s.at.x, 0.0, p.z - s.at.z);
                    let far = d.length();
                    let high = p.y - s.at.y;
                    if far < s.radius + 0.12 && far > 1e-4 && (0.0..1.9).contains(&high) {
                        *p += d / far * (s.radius + 0.12 - far)
                            + Vec3::new(s.vel.x, 0.0, s.vel.z) * dt * 0.8;
                    }
                }
            }
            // The balls and crates hit by it, and it by them.
            for q in &mut self.all {
                let end = *c.links.last().expect("links");
                let d = q.pos - end;
                let gap = q.reach() + 0.25;
                if d.length() < gap && d.length() > 1e-4 {
                    let u = d / d.length();
                    let was = c.was.last().copied().unwrap_or(end);
                    let swing = (end - was) / dt;
                    q.pos = end + u * gap;
                    q.vel += u * swing.dot(u).max(0.0) * 1.2;
                }
            }
        }
        // Walkers hit hard enough go down.
        for p in &mut self.all {
            let speed = Vec3::new(p.vel.x, 0.0, p.vel.z).length();
            if speed < 3.0 {
                continue;
            }
            for (k, w) in walkers.iter().enumerate() {
                let d = [w[0] - p.pos.x, w[1] - p.pos.z];
                if d[0].hypot(d[1]) < 0.35 + p.reach() {
                    hits.push((k, [p.vel.x / speed, p.vel.z / speed], speed));
                    p.vel *= 0.4;
                    break;
                }
            }
        }
    }

    /// A kick or a shove from `at`, facing `ahead` (x, z): those within `reach` in front fly off
    /// at `speed`, a little upwards.
    pub fn kick(&mut self, at: Vec3, ahead: [f32; 2], reach: f32, speed: f32) -> usize {
        let mut n = 0;
        for p in &mut self.all {
            let d = [p.pos.x - at.x, p.pos.z - at.z];
            let far = d[0].hypot(d[1]);
            let front = d[0] * ahead[0] + d[1] * ahead[1];
            if far < reach + p.reach() && front > -0.2 {
                let way = if far > 1e-3 {
                    [d[0] / far, d[1] / far]
                } else {
                    ahead
                };
                let s = if p.ball { speed * 1.4 } else { speed };
                p.vel = Vec3::new(way[0] * s, s * 0.35, way[1] * s);
                p.spin += Vec3::new(way[1], 0.6, -way[0]) * s;
                n += 1;
            }
        }
        n
    }

    /// An explosion at `at`: those within `reach` are thrown away from it, harder the nearer.
    pub fn blast(&mut self, at: Vec3, reach: f32) {
        for p in &mut self.all {
            let d = p.pos - at;
            let far = d.length().max(0.3);
            if far < reach {
                let s = 14.0 * (1.0 - far / reach);
                p.vel += (d / far + Vec3::Y * 0.8).normalize() * s;
                p.spin += Vec3::new(d.z, 1.0, -d.x).normalize_or_zero() * s;
            }
        }
    }

    /// How many are moving.
    pub fn moving(&self) -> usize {
        self.all.iter().filter(|p| p.vel.length() > 0.05).count()
    }

    /// Those of `kind` as matrices (16 floats each): balls (and the chains' weights), crates,
    /// doors, and the doors' posts, the chains' frames and links (dark metal).
    pub fn instances(&self, kind: usize, out: &mut Vec<f32>) {
        self.each(kind, &mut |m| out.extend(m.to_cols_array()));
    }

    pub fn count(&self, kind: usize) -> usize {
        let mut n = 0;
        self.each(kind, &mut |_| n += 1);
        n
    }

    fn each(&self, kind: usize, put: &mut dyn FnMut(Mat4)) {
        use crate::debris::{BALL, CRATE, DOOR, METAL};
        let srt = Mat4::from_scale_rotation_translation;
        if kind == BALL || kind == CRATE {
            for p in self.all.iter().filter(|p| p.ball == (kind == BALL)) {
                put(srt(Vec3::splat(p.size * 2.0), p.turn, p.pos));
            }
        }
        if kind == BALL {
            for c in &self.chains {
                put(srt(Vec3::splat(0.5), Quat::IDENTITY, c.end()));
            }
        }
        if kind == DOOR {
            for d in &self.doors {
                let [cx, cz] = d.along();
                let mid = d.hinge
                    + Vec3::new(cx, 0.0, cz) * (d.width / 2.0)
                    + Vec3::Y * (DOOR_HIGH / 2.0);
                let turn = Quat::from_rotation_y(-(d.shut + d.open));
                put(srt(Vec3::new(d.width, DOOR_HIGH, 0.08), turn, mid));
            }
        }
        if kind == METAL {
            for d in &self.doors {
                put(srt(
                    Vec3::new(0.14, DOOR_HIGH + 0.2, 0.14),
                    Quat::IDENTITY,
                    d.hinge + Vec3::Y * ((DOOR_HIGH + 0.2) / 2.0),
                ));
            }
            for c in &self.chains {
                // The frame: two posts and a bar across, the chain hanging from its middle.
                let foot = c.top - Vec3::Y * FRAME_HIGH;
                for x in [-0.9, 0.9] {
                    put(srt(
                        Vec3::new(0.12, FRAME_HIGH, 0.12),
                        Quat::IDENTITY,
                        foot + Vec3::new(x, FRAME_HIGH / 2.0, 0.0),
                    ));
                }
                put(srt(Vec3::new(1.95, 0.12, 0.12), Quat::IDENTITY, c.top));
                let mut up = c.top;
                for p in &c.links {
                    let d = *p - up;
                    let turn = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::NEG_Y));
                    put(srt(Vec3::new(0.06, LINK, 0.06), turn, up + d / 2.0));
                    up = *p;
                }
            }
        }
    }
}

/// A ball of 1 m across, centred, in two colours in stripes so it is seen to roll (vertices as
/// the players take them: position, normal, colour).
pub fn ball_mesh(a: [f32; 3], b: [f32; 3]) -> Vec<f32> {
    let (rings, segs) = (10, 16);
    let at = |i: usize, j: usize| {
        let t = std::f32::consts::PI * i as f32 / rings as f32;
        let f = std::f32::consts::TAU * j as f32 / segs as f32;
        Vec3::new(t.sin() * f.cos(), t.cos(), t.sin() * f.sin())
    };
    let mut v = Vec::new();
    for i in 0..rings {
        for j in 0..segs {
            let c = if (j / 2 + i / 5) % 2 == 0 { a } else { b };
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            for k in [0, 1, 2, 0, 2, 3] {
                let p = q[k];
                v.extend([p.x * 0.5, p.y * 0.5, p.z * 0.5, p.x, p.y, p.z]);
                v.extend(c);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 m square, flat at 0, with a wall (unwalkable) at x = 40 and a slope down towards +z
    /// beyond z = 40.
    fn ground() -> NavGrid {
        let (w, h) = (60, 60);
        let mut heights = vec![0.0; w * h];
        for z in 0..h {
            for x in 0..w {
                if x == 40 {
                    heights[z * w + x] = f32::NAN;
                } else if z > 40 {
                    heights[z * w + x] = -0.3 * (z - 40) as f32;
                }
            }
        }
        NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights,
        }
    }

    fn run(
        p: &mut Props,
        g: &NavGrid,
        seconds: f32,
        pushers: &[Pusher],
    ) -> Vec<(usize, [f32; 2], f32)> {
        let mut hits = Vec::new();
        for _ in 0..(seconds * 60.0) as usize {
            p.step(1.0 / 60.0, Some(g), pushers, &[], &mut hits);
        }
        hits
    }

    #[test]
    fn a_kicked_ball_rolls_bounces_off_a_wall_and_stops() {
        let g = ground();
        let mut p = Props {
            all: vec![Prop::ball(Vec3::new(30.0, 0.0, 20.0))],
            ..Props::default()
        };
        assert_eq!(p.kick(Vec3::new(29.3, 0.0, 20.0), [1.0, 0.0], 0.8, 8.0), 1);
        let turn = p.all[0].turn;
        run(&mut p, &g, 1.0, &[]);
        assert!(p.all[0].turn.angle_between(turn) > 0.5, "it rolled");
        run(&mut p, &g, 20.0, &[]);
        let b = p.all[0];
        assert!(b.pos.x < 40.0, "not through the wall: {}", b.pos);
        assert!(b.vel.length() < 0.05, "it stopped: {}", b.vel);
        assert!((b.pos.y - BALL_R).abs() < 0.05, "on the ground: {}", b.pos);
    }

    #[test]
    fn walking_into_a_crate_shoves_it_and_it_stops_when_left() {
        let g = ground();
        let mut p = Props {
            all: vec![Prop::crate_at(Vec3::new(20.0, 0.0, 20.0), 0.0)],
            ..Props::default()
        };
        let mut me = Vec3::new(18.5, 0.0, 20.0);
        for _ in 0..120 {
            me.x += 1.4 / 60.0;
            let push = [Pusher {
                at: me,
                vel: Vec3::new(1.4, 0.0, 0.0),
                radius: 0.35,
            }];
            p.step(1.0 / 60.0, Some(&g), &push, &[], &mut Vec::new());
        }
        let c = p.all[0];
        assert!(
            c.pos.x > me.x + 0.5,
            "ahead of the walker: {} {}",
            c.pos,
            me
        );
        run(&mut p, &g, 2.0, &[]);
        assert!(p.all[0].vel.length() < 0.05);
        assert!((p.all[0].pos.y - CRATE_H).abs() < 0.05);
    }

    #[test]
    fn a_ball_rolls_down_a_slope_but_a_crate_stays() {
        let g = ground();
        let mut p = Props {
            all: vec![
                Prop::ball(Vec3::new(10.0, -1.5, 45.0)),
                Prop::crate_at(Vec3::new(20.0, -1.5, 45.0), 0.0),
            ],
            ..Props::default()
        };
        run(&mut p, &g, 3.0, &[]);
        assert!(p.all[0].pos.z > 48.0, "rolled down: {}", p.all[0].pos);
        assert!(
            (p.all[1].pos.z - 45.0).abs() < 0.2,
            "stayed: {}",
            p.all[1].pos
        );
    }

    #[test]
    fn balls_knock_each_other_and_walkers_and_blasts_throw_them() {
        let g = ground();
        let mut p = Props {
            all: vec![
                Prop::ball(Vec3::new(10.0, 0.0, 10.0)),
                Prop::ball(Vec3::new(12.0, 0.0, 10.0)),
            ],
            ..Props::default()
        };
        p.all[0].vel = Vec3::new(6.0, 0.0, 0.0);
        run(&mut p, &g, 0.6, &[]);
        assert!(
            p.all[1].vel.x > 2.0,
            "the other one was knocked on: {}",
            p.all[1].vel
        );
        assert!(p.all[0].vel.x < 2.0);
        let mut hits = Vec::new();
        for _ in 0..60 {
            p.step(1.0 / 60.0, Some(&g), &[], &[[16.0, 10.0]], &mut hits);
        }
        assert_eq!(hits.first().map(|h| h.0), Some(0), "the walker was hit");
        p.blast(Vec3::new(20.0, 0.0, 10.0), 8.0);
        assert!(p.all.iter().any(|b| b.vel.y > 1.0));
        assert_eq!(Props::from_built(&[]).all.len(), 0);
    }

    #[test]
    fn a_door_swings_open_away_from_who_walks_in_and_comes_to_rest() {
        let g = ground();
        let mut p = Props {
            doors: vec![Door {
                hinge: Vec3::new(20.0, 0.0, 20.0),
                width: 1.2,
                shut: 0.0,
                open: 0.0,
                turning: 0.0,
            }],
            ..Props::default()
        };
        // Walking along +z through the middle of the doorway (it lies along x).
        let mut me = Vec3::new(20.6, 0.0, 18.0);
        for _ in 0..180 {
            me.z += 1.4 / 60.0;
            let push = [Pusher {
                at: me,
                vel: Vec3::new(0.0, 0.0, 1.4),
                radius: 0.35,
            }];
            p.step(1.0 / 60.0, Some(&g), &push, &[], &mut Vec::new());
        }
        let d = p.doors[0];
        assert!(d.open > 0.8, "pushed open, the way of going: {}", d.open);
        assert!(d.open <= DOOR_MOST);
        // Left, it slows to a stop.
        run(&mut p, &g, 6.0, &[]);
        assert!(p.doors[0].turning.abs() < 0.05);
        let mut out = Vec::new();
        p.instances(crate::debris::DOOR, &mut out);
        assert_eq!(out.len(), 16);
    }

    #[test]
    fn a_chain_hangs_still_and_swings_when_hit() {
        let g = ground();
        let mut p = Props {
            chains: vec![Chain::hung(Vec3::new(30.0, 0.0, 30.0))],
            ..Props::default()
        };
        run(&mut p, &g, 3.0, &[]);
        let end = p.chains[0].end();
        assert!(
            (end.x - 30.0).abs() < 0.01 && (end.z - 30.0).abs() < 0.01,
            "hangs straight: {end}"
        );
        assert!(
            (end.y - (FRAME_HIGH - LINK * LINKS as f32)).abs() < 0.05,
            "{end}"
        );
        // Run through by someone: it swings out of the way, then back.
        let push = [Pusher {
            at: Vec3::new(29.7, 0.0, 30.0),
            vel: Vec3::new(4.0, 0.0, 0.0),
            radius: 0.35,
        }];
        p.step(1.0 / 60.0, Some(&g), &push, &[], &mut Vec::new());
        let mut most: f32 = 0.0;
        for _ in 0..120 {
            p.step(1.0 / 60.0, Some(&g), &[], &[], &mut Vec::new());
            most = most.max((p.chains[0].end().x - 30.0).abs());
        }
        assert!(most > 0.15, "it swung: {most}");
        // Every link still LINK from the next.
        let c = &p.chains[0];
        let mut up = c.top;
        for l in &c.links {
            assert!(((*l - up).length() - LINK).abs() < 0.01);
            up = *l;
        }
        let mut out = Vec::new();
        p.instances(crate::debris::METAL, &mut out);
        assert_eq!(out.len() / 16, 3 + LINKS);
    }

    #[test]
    fn its_ball_is_one_metre_across() {
        let m = ball_mesh([1.0; 3], [0.0; 3]);
        assert_eq!(m.len() % 9, 0);
        let most = m
            .chunks(9)
            .map(|v| v[0].abs().max(v[1].abs()).max(v[2].abs()))
            .fold(0.0, f32::max);
        assert!((most - 0.5).abs() < 1e-3);
    }

    #[test]
    fn props_are_added_saved_and_loaded() {
        use crate::built::{Kind, Piece};
        let piece = |kind, a: Vec3, b: [f32; 2]| Piece {
            kind,
            a,
            b,
            height: 1.0,
        };
        let mut p = Props::default();
        assert!(p.add(&piece(Kind::Ball, Vec3::new(1.0, 0.0, 2.0), [1.0, 2.0])));
        assert!(p.add(&piece(Kind::Crate, Vec3::new(3.0, 0.5, 2.0), [4.0, 3.0])));
        assert!(p.add(&piece(Kind::Door, Vec3::new(0.0, 0.0, 5.0), [1.5, 5.0])));
        assert!(p.add(&piece(Kind::Chain, Vec3::new(6.0, 0.0, 6.0), [6.0, 6.0])));
        assert!(!p.add(&piece(Kind::Wall, Vec3::ZERO, [1.0, 0.0])));
        // Moved about a little, then kept and read back: as it was, at rest.
        p.all[0].pos.x += 2.0;
        p.all[1].turn = Quat::from_rotation_z(0.4) * p.all[1].turn;
        p.doors[0].open = 1.2;
        p.all[0].vel = Vec3::X;
        let lines = p.save_lines();
        assert_eq!(lines.len(), 4);
        let mut q = Props::default();
        q.load_lines(&lines.iter().map(String::as_str).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(q.all.len(), 2);
        assert!((q.all[0].pos - p.all[0].pos).length() < 1e-5 && q.all[0].vel == Vec3::ZERO);
        assert!(q.all[1].turn.angle_between(p.all[1].turn) < 1e-4);
        assert!((q.doors[0].open - 1.2).abs() < 1e-5 && (q.doors[0].width - 1.5).abs() < 1e-5);
        assert!((q.chains[0].top - p.chains[0].top).length() < 1e-5);
        // A spoilt line: refused, nothing changed.
        assert!(q.load_lines(&["prop ball 1 2"]).is_err());
        assert!(q.load_lines(&["prop car 1 2 3"]).is_err());
        assert_eq!(q.all.len(), 2);
        // At most MOST of a kind.
        let mut many = Props::default();
        for k in 0..MOST + 5 {
            many.add(&piece(Kind::Ball, Vec3::X * k as f32, [0.0, 0.0]));
        }
        assert_eq!(many.all.len(), MOST);
    }
}
