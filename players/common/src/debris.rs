// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Bits of things that break: a lamp's glass and post, a car's paint and lights when it crashes.
//! Each bit is a small box thrown out from where it broke; it flies, spins, bounces on the ground,
//! slides to rest, lies a while and sinks away. The players draw the bits of each kind (colour)
//! as copies of one box.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// At most this many bits at once (the oldest go first).
pub const MOST: usize = 240;
/// Seconds a bit lies still before it sinks away, and how long that takes.
const LIES: f32 = 10.0;
const SINKS: f32 = 2.0;
const FALL: f32 = 9.8;

/// What bits are made of: their colour (above 1 glows).
pub const KINDS: [[f32; 3]; 23] = [
    [0.12, 0.12, 0.13], // dark metal (a lamp's post)
    [0.75, 0.88, 0.95], // glass
    [2.0, 1.7, 1.2],    // a lamp's glowing head
    // A car's paint, as `traffic::COLOURS`.
    [0.55, 0.06, 0.05],
    [0.08, 0.18, 0.45],
    [0.75, 0.75, 0.72],
    [0.06, 0.06, 0.07],
    [1.0, 0.17, 0.015],
    crate::built::WALL, // a wall built in the editor
    // Fire and smoke (puffs, not bits): flame, embers, thick smoke, thin smoke.
    [3.2, 1.5, 0.35],
    [2.4, 0.55, 0.1],
    [0.2, 0.2, 0.21],
    [0.5, 0.5, 0.51],
    // The debug view's marks (see `debug`), glowing so they show: blocked ground, a chaser's way,
    // its sight of the prey, where it last knew the prey to be, one lying in wait.
    [1.4, 0.12, 0.1],
    [1.7, 1.45, 0.1],
    [0.15, 1.6, 1.7],
    [1.5, 0.2, 1.5],
    [0.25, 0.45, 1.8],
    // The roads' white middle lines (see `markings`).
    [0.86, 0.86, 0.82],
    // Loose things knocked about (see `props`): a ball (red and white), a wooden crate.
    [0.85, 0.12, 0.1],
    [0.55, 0.36, 0.18],
    // A door on hinges (see `props`): dark wood.
    [0.36, 0.2, 0.1],
    // Tyre smoke: white.
    [0.82, 0.83, 0.86],
];
pub const METAL: usize = 0;
pub const GLASS: usize = 1;
pub const LAMP: usize = 2;
/// The first of the car paints: paint `p` is `PAINT + p`.
pub const PAINT: usize = 3;
pub const WALL: usize = PAINT + crate::traffic::PAINTS;
pub const FLAME: usize = WALL + 1;
pub const EMBER: usize = WALL + 2;
pub const SMOKE: usize = WALL + 3;
pub const HAZE: usize = WALL + 4;
/// At most this many puffs of fire and smoke at once (new ones wait for room).
pub const PUFFS: usize = 420;
/// The first of the debug view's kinds (see `debug`).
pub const MARK: usize = HAZE + 1;
/// The kind of the roads' middle lines.
pub const LINE: usize = MARK + 5;
/// The kinds of the loose things (see `props`).
pub const BALL: usize = LINE + 1;
pub const CRATE: usize = LINE + 2;
pub const DOOR: usize = LINE + 3;
/// White smoke off sliding tyres (puffs).
pub const TYRE: usize = LINE + 4;
/// At most this many debug marks of each kind.
pub const MARKS: usize = 1200;
/// How many of one kind the players make room for: bits, puffs and marks together.
/// At most this many road lines (`markings::MOST`).
pub const LINES: usize = crate::markings::MOST;
pub const ROOM: usize = MOST + PUFFS + MARKS + LINES;

/// At most this many chimneys drawn.
pub const CHIMNEYS: usize = 400;

/// A chimney whose top is at `top`: a stack half a metre square and 1.2 m high.
fn chimney(top: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::new(0.5, 1.2, 0.5),
        glam::Quat::IDENTITY,
        top - Vec3::Y * 0.6,
    )
}

/// A puff of fire or smoke: it rises (fire faster), slows, grows and fades (it is drawn smaller
/// as it goes), and is gone when its time is up.
#[derive(Clone, Copy, Debug)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    grow: f32,
    life: f32,
    age: f32,
    turn: Quat,
    kind: usize,
}

#[derive(Clone, Copy, Debug)]
struct Bit {
    pos: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    size: Vec3,
    kind: usize,
    /// Seconds at rest (0 while it moves).
    still: f32,
    /// Where the ground is under it, if the map has none there (a roof, the edge).
    floor: f32,
}

/// All the bits lying or flying about.
#[derive(Default)]
pub struct Debris {
    bits: Vec<Bit>,
    puffs: Vec<Puff>,
    next: usize,
    seed: u32,
    /// The debug view's marks for this frame (see `debug`): where, and of which kind.
    pub marks: Vec<(Mat4, usize)>,
    /// The roads' middle lines (see `markings`): they stay where they are.
    pub lines: Vec<Mat4>,
    /// Loose things knocked about (see `props`), drawn with the bits.
    pub props: crate::props::Props,
    /// The houses' chimneys (their tops; see `blaze`), drawn as brick stacks of the built walls'
    /// colour.
    pub chimneys: Vec<Vec3>,
}

impl Debris {
    /// `n` bits of `kind` about `size` metres, thrown out from `at`: along `vel` (the speed of what
    /// broke them) and scattered every way at up to `spread` metres per second.
    pub fn burst(&mut self, at: Vec3, vel: Vec3, n: usize, kind: usize, size: f32, spread: f32) {
        for _ in 0..n {
            let r = Vec3::new(
                self.rand() * 2.0 - 1.0,
                self.rand(),
                self.rand() * 2.0 - 1.0,
            );
            let bit = Bit {
                pos: at + Vec3::new(r.x, r.y - 0.5, r.z) * size * 2.0,
                vel: vel + r * spread + Vec3::Y * spread * 0.4,
                turn: Quat::from_rotation_y(self.rand() * 6.3),
                spin: Vec3::new(self.rand() - 0.5, self.rand() - 0.5, self.rand() - 0.5) * 24.0,
                size: Vec3::new(
                    size * (0.5 + self.rand()),
                    size * (0.3 + self.rand() * 0.5),
                    size * (0.5 + self.rand()),
                ),
                kind: kind.min(KINDS.len() - 1),
                still: 0.0,
                floor: at.y - 0.5,
            };
            if self.bits.len() < MOST {
                self.bits.push(bit);
            } else {
                self.bits[self.next] = bit;
                self.next = (self.next + 1) % MOST;
            }
        }
    }

    /// One puff of `kind` at `at`, rising at `up`, of `size` growing by `grow` a second, for
    /// `life` seconds.
    fn puff(&mut self, at: Vec3, up: f32, size: f32, grow: f32, life: f32, kind: usize) {
        if self.puffs.len() >= PUFFS {
            return;
        }
        let r = Vec3::new(self.rand() - 0.5, self.rand() * 0.5, self.rand() - 0.5);
        let turn = Quat::from_euler(
            glam::EulerRot::YXZ,
            self.rand() * 6.3,
            self.rand(),
            self.rand(),
        );
        let (a, b) = (self.rand(), self.rand());
        self.puffs.push(Puff {
            pos: at + Vec3::new(r.x, 0.0, r.z) * size,
            vel: Vec3::new(r.x * 0.8, up * (0.7 + r.y), r.z * 0.8),
            size: size * (0.7 + a * 0.6),
            grow,
            life: life * (0.7 + b * 0.6),
            age: 0.0,
            turn,
            kind,
        });
    }

    /// Fire at `at` for `dt` seconds, `strength` 0 to 1 (a car's engine to a car ablaze): flames
    /// and embers licking up, thick smoke over them.
    pub fn fire(&mut self, at: Vec3, strength: f32, dt: f32) {
        let k = strength.clamp(0.0, 1.0);
        // As many puffs as are due this frame, the fraction by chance (each fire its own: several
        // burning at once each get theirs).
        let mut owed = dt * 40.0 * k + self.rand();
        while owed >= 1.0 {
            owed -= 1.0;
            let roll = self.rand();
            if roll < 0.65 {
                self.puff(at, 2.4, 0.35 + 0.4 * k, -0.2, 0.55, FLAME);
            } else if roll < 0.8 {
                self.puff(at + Vec3::Y * 0.2, 3.5, 0.12, -0.05, 0.9, EMBER);
            } else {
                self.puff(
                    at + Vec3::Y * (0.8 + k),
                    1.8,
                    0.3 + 0.2 * k,
                    0.45,
                    2.0,
                    SMOKE,
                );
            }
        }
    }

    /// Smoke at `at` for `dt` seconds, `strength` 0 to 1: thin grey from a hurt engine (low)
    /// to black from something burnt out (high).
    pub fn smoke(&mut self, at: Vec3, strength: f32, dt: f32) {
        let k = strength.clamp(0.0, 1.0);
        let mut owed = dt * (4.0 + 10.0 * k) + self.rand();
        while owed >= 1.0 {
            owed -= 1.0;
            let kind = if self.rand() < k { SMOKE } else { HAZE };
            self.puff(at, 1.2, 0.2 + 0.2 * k, 0.45, 2.0, kind);
        }
    }

    /// Smoke off a car's back tyres for `dt` seconds while it slides on the ground: the more the
    /// harder it slides, left hanging where the wheels were.
    pub fn tyres(&mut self, car: &crate::traffic::Car, dt: f32) {
        let r = &car.ride;
        if r.air || r.wrecked || r.rolling() || r.slide < 1.5 {
            return;
        }
        let k = (r.slide / 7.0).clamp(0.2, 1.0);
        let (s, co) = car.yaw.sin_cos();
        for side in [-0.75f32, 0.75] {
            let mut owed = dt * 55.0 * k + self.rand();
            while owed >= 1.0 {
                owed -= 1.0;
                // Spread along where the wheel went this frame, not in lumps.
                let back = self.rand() * dt;
                let at = Vec3::new(
                    car.pos[0] - s * 1.3 + co * side - r.vel[0] * back,
                    car.y + 0.25,
                    car.pos[1] - co * 1.3 - s * side - r.vel[1] * back,
                );
                let before = self.puffs.len();
                self.puff(at, 0.5, 0.26 + 0.2 * k, 0.95, 1.7, TYRE);
                if let Some(p) = self.puffs.get_mut(before) {
                    p.vel += Vec3::new(r.vel[0], 0.0, r.vel[1]) * 0.25;
                }
            }
        }
    }

    /// An explosion at `at`, `size` metres across: a flash of flame balls thrown out every way,
    /// embers, a cloud of black smoke rising after, and bits of metal.
    pub fn explode(&mut self, at: Vec3, size: f32) {
        for _ in 0..34 {
            let d = Vec3::new(self.rand() - 0.5, self.rand() * 0.8, self.rand() - 0.5)
                .normalize_or(Vec3::Y);
            let speed = size * (2.0 + 3.0 * self.rand());
            if self.puffs.len() >= PUFFS {
                break;
            }
            let turn = Quat::from_rotation_y(self.rand() * 6.3);
            let (a, b) = (self.rand(), self.rand());
            self.puffs.push(Puff {
                pos: at + d * size * 0.2,
                vel: d * speed,
                size: size * (0.25 + 0.2 * a),
                grow: size * 0.4,
                life: 0.5 + 0.4 * b,
                age: 0.0,
                turn,
                kind: FLAME,
            });
        }
        for _ in 0..12 {
            let up = 4.0 + 4.0 * self.rand();
            self.puff(at + Vec3::Y * 0.5, up, 0.15, 0.0, 1.4, EMBER);
        }
        for _ in 0..16 {
            let up = 1.5 + 2.0 * self.rand();
            self.puff(
                at + Vec3::Y * size * 0.3,
                up,
                size * 0.22,
                size * 0.22,
                3.5,
                SMOKE,
            );
        }
        self.burst(at + Vec3::Y * 0.5, Vec3::ZERO, 14, METAL, 0.18, size * 2.5);
    }

    /// A number from 0 to 1, the same every run.
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Moves every bit `dt` seconds on, over `ground` (bits off it fall to where they started).
    pub fn step(&mut self, dt: f32, ground: Option<&NavGrid>) {
        let dt = dt.clamp(0.0, 0.1);
        for b in &mut self.bits {
            let floor = ground
                .and_then(|g| g.height_at([b.pos.x, b.pos.z]))
                .unwrap_or(b.floor);
            let low = floor + b.size.y / 2.0;
            if b.still > 0.0 {
                b.still += dt;
                if b.still > LIES {
                    b.pos.y = low - b.size.y * ((b.still - LIES) / SINKS).min(1.0) * 1.5;
                }
                continue;
            }
            b.vel.y -= FALL * dt;
            b.pos += b.vel * dt;
            b.turn = (Quat::from_scaled_axis(b.spin * dt) * b.turn).normalize();
            if b.pos.y < low {
                b.pos.y = low;
                // Bounce, losing most of it; slide, rubbing; spin less.
                b.vel.y = -b.vel.y * 0.3;
                b.vel.x *= 0.6;
                b.vel.z *= 0.6;
                b.spin *= 0.5;
                if b.vel.length() < 0.6 {
                    // Lying flat on its widest side.
                    let (yaw, _, _) = b.turn.to_euler(glam::EulerRot::YXZ);
                    b.turn = Quat::from_rotation_y(yaw);
                    b.still = dt;
                }
            }
        }
        self.bits.retain(|b| b.still < LIES + SINKS);
        for p in &mut self.puffs {
            p.age += dt;
            // Fire rises fast and dies quickly; smoke drifts up and spreads; all slow down.
            let lift = if matches!(p.kind, SMOKE | HAZE | TYRE) {
                0.6
            } else {
                2.0
            };
            p.vel.y += lift * dt;
            p.vel *= (-dt * 1.6).exp();
            p.pos += p.vel * dt;
            p.size = (p.size + p.grow * dt).max(0.02);
        }
        self.puffs.retain(|p| p.age < p.life);
        self.next %= self.bits.len().max(1);
    }

    /// Smoke as soft round puffs, for a player that can draw them so: the kinds drawn that way.
    pub fn is_soft(kind: usize) -> bool {
        matches!(kind, SMOKE | HAZE | TYRE)
    }

    /// The soft puffs, the farthest from `eye` first: where and how big (a radius), then a colour
    /// times `light` at that place, and how thick (0 to 1). Eight floats each.
    pub fn soft(&self, eye: Vec3, light: impl Fn(Vec3) -> [f32; 3], out: &mut Vec<f32>) {
        let mut by: Vec<(f32, &Puff)> = self
            .puffs
            .iter()
            .filter(|p| Self::is_soft(p.kind))
            .map(|p| (p.pos.distance_squared(eye), p))
            .collect();
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, p) in by {
            let k = p.age / p.life;
            // In at once, then thinner and thinner; not a wall right before the camera.
            let near = ((p.pos.distance(eye) - 1.5) / 3.0).clamp(0.0, 1.0);
            let thick = (k * 12.0).min(1.0) * (1.0 - k) * near;
            let (c, l) = (KINDS[p.kind], light(p.pos));
            out.extend([p.pos.x, p.pos.y, p.pos.z, p.size * 0.95]);
            out.extend([c[0] * l[0], c[1] * l[1], c[2] * l[2], thick * 0.6]);
        }
    }

    /// The bits of `kind` as matrices (16 floats each), appended to `out`.
    pub fn instances(&self, kind: usize, out: &mut Vec<f32>) {
        for p in self.puffs.iter().filter(|p| p.kind == kind) {
            // Smaller and smaller towards its end: so it fades.
            let k = p.age / p.life;
            let s = p.size * (1.0 - k * k).max(0.0);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(s), p.turn, p.pos);
            out.extend(m.to_cols_array());
        }
        for b in self.bits.iter().filter(|b| b.kind == kind) {
            let m = Mat4::from_scale_rotation_translation(b.size, b.turn, b.pos);
            out.extend(m.to_cols_array());
        }
        for (m, _) in self.marks.iter().filter(|(_, k)| *k == kind).take(MARKS) {
            out.extend(m.to_cols_array());
        }
        if kind == LINE {
            for m in self.lines.iter().take(LINES) {
                out.extend(m.to_cols_array());
            }
        }
        if kind == WALL {
            for c in self.chimneys.iter().take(CHIMNEYS) {
                out.extend(chimney(*c).to_cols_array());
            }
        }
        self.props.instances(kind, out);
    }

    pub fn count(&self, kind: usize) -> usize {
        usize::from(kind == WALL) * self.chimneys.len().min(CHIMNEYS)
            + self.bits.iter().filter(|b| b.kind == kind).count()
            + self.puffs.iter().filter(|p| p.kind == kind).count()
            + self
                .marks
                .iter()
                .filter(|(_, k)| *k == kind)
                .take(MARKS)
                .count()
            + if kind == LINE {
                self.lines.len().min(LINES)
            } else {
                0
            }
            + self.props.count(kind)
    }

    /// No bits yet, with the roads' middle lines.
    pub fn with_lines(lines: Vec<Mat4>) -> Debris {
        Debris {
            lines,
            ..Default::default()
        }
    }

    /// How many bits and puffs there are.
    pub fn sizes(&self) -> (usize, usize) {
        (self.bits.len(), self.puffs.len())
    }

    /// How many bits there are in all, and how many are still moving.
    pub fn moving(&self) -> (usize, usize) {
        (
            self.bits.len(),
            self.bits.iter().filter(|b| b.still == 0.0).count(),
        )
    }
}

/// What the driven car `car` broke this step, `hit` being how hard it ran into something (metres
/// per second) and `rolls` whether it just began to roll over: the lamps it ran into fall, their
/// glass and heads shatter and the car loses some speed; a hard crash or a roll sheds bits of its
/// paint and lights. Returns how many lamps it knocked over and whether it crashed.
pub fn car_breaks(
    car: &mut crate::traffic::Car,
    lamps: Option<&mut crate::lamps::Lamps>,
    debris: &mut Debris,
    hit: f32,
    rolls: bool,
) -> (usize, bool) {
    use crate::traffic::{LENGTH, WIDTH};
    let vel = Vec3::new(car.ride.vel[0], 0.0, car.ride.vel[1]);
    let mut knocked = 0;
    if let Some(l) = lamps {
        let half = [LENGTH / 2.0, WIDTH / 2.0];
        for i in l.run_into(car.pos, car.yaw, half, car.ride.vel) {
            let p = l.places[i];
            let head = p + Vec3::Y * crate::lamps::HEAD;
            debris.burst(head, vel * 0.5, 12, GLASS, 0.06, 3.0);
            debris.burst(head, vel * 0.5, 4, LAMP, 0.1, 2.0);
            debris.burst(p + Vec3::Y * 0.8, vel * 0.3, 3, METAL, 0.12, 1.5);
            car.ride.vel = [car.ride.vel[0] * 0.7, car.ride.vel[1] * 0.7];
            knocked += 1;
        }
    }
    let crashed = hit > 7.0 || rolls;
    if crashed {
        let (s, c) = car.yaw.sin_cos();
        let front = Vec3::new(
            car.pos[0] + s * LENGTH / 2.0,
            car.y + 0.7,
            car.pos[1] + c * LENGTH / 2.0,
        );
        let at = if rolls {
            Vec3::new(car.pos[0], car.y + 0.8, car.pos[1])
        } else {
            front
        };
        let n = if rolls {
            10
        } else {
            (hit * 0.8).clamp(4.0, 14.0) as usize
        };
        let paint = PAINT + car.paint.min(crate::traffic::PAINTS - 1);
        debris.burst(at, vel * 0.3, n, paint, 0.14, 3.0);
        debris.burst(at, vel * 0.3, n / 2 + 2, GLASS, 0.05, 3.5);
    }
    (knocked, crashed)
}

/// Hurt cars smoke, burn and blow up, `dt` seconds on: one hurt enough smokes thin grey from its
/// engine; one hurt more (or on its roof) smokes black, after `CATCHES` s catches fire and after
/// `BLOWS` s blows up (not while `driven` is it: it waits for the character to get out). Burnt out
/// it is black and smoulders. Returns where cars blew up.
pub fn burning(
    t: &mut crate::traffic::Traffic,
    debris: &mut Debris,
    driven: Option<usize>,
    dt: f32,
) -> Vec<Vec3> {
    use crate::traffic::{BLOWS, BURNS, CATCHES, SMOKES};
    let mut blew = Vec::new();
    for (k, c) in t.cars.iter_mut().enumerate() {
        let r = &mut c.ride;
        if r.damage < SMOKES {
            continue;
        }
        let (s, co) = c.yaw.sin_cos();
        let engine = Vec3::new(c.pos[0] + s * 1.4, c.y + 0.9, c.pos[1] + co * 1.4);
        let middle = Vec3::new(c.pos[0], c.y + 0.8, c.pos[1]);
        if r.blown {
            debris.smoke(middle, 0.8, dt);
            continue;
        }
        if r.damage < BURNS {
            debris.smoke(engine, 0.1, dt);
            continue;
        }
        r.burnt += dt;
        if r.burnt < CATCHES {
            debris.smoke(engine, 0.6, dt);
        } else if r.burnt < BLOWS || driven == Some(k) {
            let grown = ((r.burnt - CATCHES) / 3.0).min(1.0);
            debris.fire(engine, 0.3 + 0.7 * grown, dt);
            if grown >= 1.0 {
                debris.fire(middle, 0.6, dt);
            }
            // With the character in it, it burns on but waits to blow up till it is out.
            if driven == Some(k) {
                r.burnt = r.burnt.min(BLOWS - 0.01);
            }
        } else {
            r.blown = true;
            // Burnt black, and thrown up a little.
            c.paint = 3;
            r.air = true;
            r.vy = 3.5;
            debris.explode(middle, 3.0);
            blew.push(middle);
        }
    }
    blew
}

/// A box of 1 m each way, centred, for each kind (vertices as the players take them: position,
/// normal, colour).
pub fn meshes() -> Vec<Vec<f32>> {
    KINDS
        .iter()
        .enumerate()
        .map(|(k, c)| match k {
            BALL => crate::props::ball_mesh(*c, [0.95, 0.95, 0.92]),
            _ => crate::effects::cube(*c),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_fly_bounce_come_to_rest_and_sink_away() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.4,
            heights: vec![0.0; 3600],
        };
        let mut d = Debris::default();
        d.burst(
            Vec3::new(30.0, 4.0, 30.0),
            Vec3::new(5.0, 0.0, 0.0),
            20,
            GLASS,
            0.1,
            3.0,
        );
        assert_eq!(d.count(GLASS), 20);
        assert_eq!(d.moving(), (20, 20));
        let mut out = Vec::new();
        d.instances(GLASS, &mut out);
        assert_eq!(out.len(), 20 * 16);
        // A few seconds on: all lie on the ground, mostly along the way they were thrown.
        for _ in 0..300 {
            d.step(1.0 / 60.0, Some(&g));
        }
        assert_eq!(d.moving().1, 0, "all at rest");
        let mut sum = Vec3::ZERO;
        for b in &d.bits {
            assert!(b.pos.y > -0.01 && b.pos.y < 0.2, "{}", b.pos);
            sum += b.pos;
        }
        assert!(sum.x / 20.0 > 32.0, "thrown on: {}", sum / 20.0);
        // Then they sink and go.
        for _ in 0..(13 * 60) {
            d.step(1.0 / 60.0, Some(&g));
        }
        assert_eq!(d.moving().0, 0);
        // Never more than MOST: the oldest give way.
        for _ in 0..30 {
            d.burst(Vec3::Y, Vec3::ZERO, 10, METAL, 0.1, 1.0);
        }
        assert_eq!(d.moving().0, MOST);
        assert_eq!(meshes().len(), KINDS.len());
        assert_eq!(KINDS[WALL], crate::built::WALL);
        for (p, c) in crate::traffic::COLOURS.iter().enumerate() {
            assert_eq!(KINDS[PAINT + p], *c);
        }
    }

    #[test]
    fn fire_and_smoke_rise_and_fade_and_an_explosion_bursts() {
        let mut d = Debris::default();
        let at = Vec3::new(10.0, 0.0, 10.0);
        for _ in 0..60 {
            d.fire(at, 1.0, 1.0 / 60.0);
            d.step(1.0 / 60.0, None);
        }
        assert!(
            d.count(FLAME) > 5 && d.count(SMOKE) > 3,
            "{} {}",
            d.count(FLAME),
            d.count(SMOKE)
        );
        let mut out = Vec::new();
        d.instances(SMOKE, &mut out);
        // Smoke rises above the fire.
        let high = out.chunks(16).map(|m| m[13]).fold(0.0f32, f32::max);
        assert!(high > 1.5, "{high}");
        // Left alone it all fades away.
        for _ in 0..300 {
            d.step(1.0 / 60.0, None);
        }
        assert_eq!(d.count(FLAME) + d.count(SMOKE) + d.count(EMBER), 0);
        // An explosion: flame balls out every way, smoke, metal; never more puffs than PUFFS.
        d.explode(at, 3.0);
        assert!(d.count(FLAME) > 20 && d.count(METAL) == 14);
        for _ in 0..20 {
            d.explode(at, 3.0);
        }
        assert!(d.puffs.len() <= PUFFS);
    }

    #[test]
    fn a_wrecked_car_smokes_burns_and_blows_up_once_the_driver_is_out() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 40,
            h: 40,
            max_step: 0.4,
            heights: vec![0.0; 1600],
        };
        let mut t = crate::traffic::Traffic::new(&g, &[0u8; 200], 0, 3);
        let mut car = crate::traffic::Car::parked([20.0, 20.0], 0.0, 0);
        car.ride.damage = 30.0;
        t.cars.push(car);
        let mut d = Debris::default();
        // Hurt a little: it only smokes thin.
        for _ in 0..120 {
            assert!(burning(&mut t, &mut d, None, 1.0 / 60.0).is_empty());
            d.step(1.0 / 60.0, None);
        }
        assert!(d.count(HAZE) > 0 && d.count(FLAME) == 0);
        // Done for: smoke, then fire; with the character in it, it does not blow up.
        t.cars[0].ride.damage = 100.0;
        let mut fire = false;
        for _ in 0..(20 * 30) {
            assert!(burning(&mut t, &mut d, Some(0), 1.0 / 30.0).is_empty());
            d.step(1.0 / 30.0, None);
            fire |= d.count(FLAME) > 0;
        }
        assert!(fire && !t.cars[0].ride.blown);
        // Out of it: it blows up, once, and is black.
        let blew = burning(&mut t, &mut d, None, 1.0 / 30.0);
        assert_eq!(blew.len(), 1);
        assert!(t.cars[0].ride.blown && t.cars[0].paint == 3);
        for _ in 0..60 {
            assert!(burning(&mut t, &mut d, None, 1.0 / 30.0).is_empty());
        }
    }

    #[test]
    fn a_driven_car_breaks_lamps_and_sheds_bits_in_a_crash() {
        let mut car = crate::traffic::Car::parked([10.0, 0.0], 0.0, 1);
        car.ride.vel = [0.0, 12.0];
        let mut lamps = crate::lamps::Lamps::from_flat(&[10.3, 0.0, 2.0]);
        let mut d = Debris::default();
        let (k, crashed) = car_breaks(&mut car, Some(&mut lamps), &mut d, 0.0, false);
        assert_eq!((k, crashed), (1, false));
        assert!(lamps.is_down(0));
        assert!((car.ride.vel[1] - 8.4).abs() < 1e-4, "it slowed");
        assert_eq!((d.count(GLASS), d.count(LAMP), d.count(METAL)), (12, 4, 3));
        // A hard crash sheds its paint (blue) and glass.
        let (k, crashed) = car_breaks(&mut car, Some(&mut lamps), &mut d, 12.0, false);
        assert_eq!((k, crashed), (0, true));
        assert_eq!(d.count(PAINT + 1), 9);
        // A soft bump sheds nothing.
        let before = d.moving().0;
        car_breaks(&mut car, None, &mut d, 3.0, false);
        assert_eq!(d.moving().0, before);
    }
}
