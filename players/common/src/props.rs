//! Loose things that are knocked about: balls roll, crates slide and tumble. The character
//! shoves them by walking into them and sends them flying with a kick; cars and blasts throw
//! them; they bounce off walls and off each other, roll down slopes, and knock over the walkers
//! they hit fast enough. Light on purpose: a few spheres and boxes, no physics library (see the
//! `[physics]` player for that), so every game can have them.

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

#[derive(Clone, Debug, Default)]
pub struct Props {
    pub all: Vec<Prop>,
}

impl Props {
    /// The balls and crates built in the editor (the other pieces stay where they are built).
    pub fn from_built(pieces: &[Piece]) -> Props {
        Props {
            all: pieces
                .iter()
                .filter_map(|p| match p.kind {
                    Kind::Ball => Some(Prop::ball(p.a)),
                    Kind::Crate => Some(Prop::crate_at(p.a, p.facing())),
                    _ => None,
                })
                .take(MOST)
                .collect(),
        }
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

    /// Those of `kind` (`crate::debris::BALL` or `CRATE`) as matrices (16 floats each).
    pub fn instances(&self, kind: usize, out: &mut Vec<f32>) {
        let ball = kind == crate::debris::BALL;
        if !ball && kind != crate::debris::CRATE {
            return;
        }
        for p in self.all.iter().filter(|p| p.ball == ball) {
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(p.size * 2.0), p.turn, p.pos);
            out.extend(m.to_cols_array());
        }
    }

    pub fn count(&self, kind: usize) -> usize {
        let ball = kind == crate::debris::BALL;
        if !ball && kind != crate::debris::CRATE {
            return 0;
        }
        self.all.iter().filter(|p| p.ball == ball).count()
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
    fn its_ball_is_one_metre_across() {
        let m = ball_mesh([1.0; 3], [0.0; 3]);
        assert_eq!(m.len() % 9, 0);
        let most = m
            .chunks(9)
            .map(|v| v[0].abs().max(v[1].abs()).max(v[2].abs()))
            .fold(0.0, f32::max);
        assert!((most - 0.5).abs() < 1e-3);
    }
}
