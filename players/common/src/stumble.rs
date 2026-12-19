// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The player's character among the crowd, apart from the character's own code: it cannot pass
//! through a walker, and running into one knocks it down for a moment. The players call this after
//! the character's own step; it only moves where the character stands and tips the drawn body.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// Nearer than this (metres, centre to centre) the character is pushed back out of a walker (as far
/// as the character's own code keeps it from people, so a touch is a touch).
pub const GAP: f32 = 0.8;
/// Running into a walker faster than this (metres per second) knocks the character down.
pub const KNOCK: f32 = 3.2;
/// Seconds of a fall: going down, lying, getting up.
const DOWN: f32 = 0.35;
const LIE: f32 = 0.8;
const UP: f32 = 0.5;
/// How long a fall takes, from standing to standing again, seconds.
pub const LASTS: f32 = DOWN + LIE + UP;
/// Hit harder than this (metres per second, a car), a walker is thrown: it flies, tumbling, its
/// arms and legs flailing, lands, bounces, lies limp a while and gets up.
pub const THROW: f32 = 6.0;
const FALL: f32 = 9.8;
/// A thrown body: how high its middle is over its feet standing, and how long it lies.
const MIDDLE: f32 = 0.9;
const LIE_THROWN: f32 = 2.2;
const UP_THROWN: f32 = 0.7;
/// Lying, its middle is this high over the ground (half a body's thickness).
const THICK: f32 = 0.15;

/// Moves `pos` (x, z) out of every walker in `others` nearer than `GAP`, as long as the ground
/// there can be stood on. Returns the way to the walker it ran into (x, z, of length 1), if any.
pub fn keep_out(pos: &mut [f32; 2], others: &[[f32; 2]], ground: &NavGrid) -> Option<[f32; 2]> {
    let mut hit = None;
    for o in others {
        let (dx, dz) = (pos[0] - o[0], pos[1] - o[1]);
        let d = dx.hypot(dz);
        if d >= GAP {
            continue;
        }
        let (ux, uz) = if d > 1e-4 {
            (dx / d, dz / d)
        } else {
            (1.0, 0.0)
        };
        let to = [o[0] + ux * GAP, o[1] + uz * GAP];
        if ground.cell_of(to).is_some_and(|c| ground.walkable(c)) {
            *pos = to;
        }
        hit = Some([-ux, -uz]);
    }
    hit
}

/// A fall in progress (or none).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stumble {
    /// Seconds since it fell; `None` while it stands.
    since: Option<f32>,
    /// How fast it has been going lately (the fastest of the last moments, fading), metres per
    /// second: a touch slows it, so its speed at the touch itself says little.
    lately: f32,
    /// The way it falls (along the ground, length 1).
    way: Vec3,
    /// Thrown (a hard hit): how fast it went up (metres per second) and how far over it turns
    /// in the air (radians), or none for a plain fall.
    thrown: Option<(f32, f32)>,
}

/// How a thrown body goes at `hit` metres per second: how fast up, how far along the ground
/// (metres), how long it flies (and bounces) and how long it is down in all, seconds.
pub fn throw(hit: f32) -> (f32, f32, f32, f32) {
    let up = (hit * 0.3).clamp(2.0, 7.0);
    let flies = flight(up);
    let far = hit * 0.9 * flies;
    (up, far, flies, flies + LIE_THROWN + UP_THROWN)
}

/// Seconds in the air going up at `up`, and the bounce after (a third as high).
fn flight(up: f32) -> f32 {
    2.0 * up / FALL * (1.0 + 0.33)
}

impl Stumble {
    /// Knocked down, falling `way` (x, z).
    pub fn fall(&mut self, way: [f32; 2]) {
        if self.since.is_none() {
            self.since = Some(0.0);
            self.lately = 0.0;
            self.way = Vec3::new(way[0], 0.0, way[1]).normalize_or(Vec3::Z);
        }
    }

    /// Thrown by a hit of `hit` metres per second, the way `way` (x, z). See `throw`.
    pub fn thrown(&mut self, way: [f32; 2], hit: f32) {
        self.since = Some(0.0);
        self.lately = 0.0;
        self.way = Vec3::new(way[0], 0.0, way[1]).normalize_or(Vec3::Z);
        let (up, ..) = throw(hit);
        // Whole turns (more the harder it was hit), ending on its back.
        let turns = (up / 3.0).floor();
        self.thrown = Some((
            up,
            turns * std::f32::consts::TAU + std::f32::consts::FRAC_PI_2,
        ));
    }

    /// How limp its limbs are just now, 0 to 1: thrown, all the while it flies and lies, less and
    /// less as it gets up; a plain fall, not at all.
    pub fn limp(&self) -> f32 {
        match (self.since, self.thrown) {
            (Some(t), Some((up, _))) => {
                let up_at = flight(up) + LIE_THROWN;
                1.0 - ((t - up_at) / UP_THROWN).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Whether it is in the air just now.
    pub fn flying(&self) -> bool {
        match (self.since, self.thrown) {
            (Some(t), Some((up, _))) => t < flight(up),
            _ => false,
        }
    }

    /// Whether it is down (falling, lying or getting up): it does not take orders then.
    pub fn down(&self) -> bool {
        self.since.is_some()
    }

    /// How fast it goes now (metres per second), each frame.
    pub fn going(&mut self, speed: f32, dt: f32) {
        self.lately = (self.lately * (-dt * 4.0).exp()).max(speed);
    }

    /// Whether running into someone now knocks it down: it was going fast and is not down already.
    pub fn knocked(&self) -> bool {
        !self.down() && self.lately > KNOCK
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(t) = &mut self.since {
            *t += dt;
            let lasts = match self.thrown {
                Some((up, _)) => flight(up) + LIE_THROWN + UP_THROWN,
                None => DOWN + LIE + UP,
            };
            if *t > lasts {
                self.since = None;
                self.thrown = None;
            }
        }
    }

    /// How far over it is, 0 (standing) to about 1.4 radians (lying).
    pub fn angle(&self) -> f32 {
        const FLAT: f32 = 1.4;
        match self.since {
            None => 0.0,
            Some(t) if t < DOWN => {
                let k = t / DOWN;
                FLAT * k * k // faster and faster, as a fall does
            }
            Some(t) if t < DOWN + LIE => FLAT,
            Some(t) => {
                let k = ((t - DOWN - LIE) / UP).min(1.0);
                FLAT * (1.0 - k * k * (3.0 - 2.0 * k))
            }
        }
    }

    /// What to put in front of each of the character's node matrices: it tips over its feet
    /// (`feet`, where it stands) towards the way it falls.
    pub fn tilt(&self, feet: Vec3) -> Mat4 {
        if let (Some(t), Some((up, over))) = (self.since, self.thrown) {
            return self.thrown_tilt(feet, t, up, over);
        }
        let a = self.angle();
        if a == 0.0 {
            return Mat4::IDENTITY;
        }
        let axis = Vec3::Y.cross(self.way).normalize_or(Vec3::X);
        Mat4::from_translation(feet)
            * Mat4::from_quat(Quat::from_axis_angle(axis, a))
            * Mat4::from_translation(-feet)
    }

    /// A thrown body at `t` seconds: up and down as it flies and bounces, turning over about its
    /// middle, then lying on its back and getting up.
    fn thrown_tilt(&self, feet: Vec3, t: f32, up: f32, over: f32) -> Mat4 {
        let first = 2.0 * up / FALL;
        let bounce = up * 0.33;
        let flies = flight(up);
        let (height, angle) = if t < first {
            // Turning faster at first, as a hit sets it spinning.
            let k = t / first;
            (
                up * t - FALL * t * t / 2.0,
                over * (1.0 - (1.0 - k) * (1.0 - k)),
            )
        } else if t < flies {
            let s = t - first;
            (bounce * s - FALL * s * s / 2.0, over)
        } else if t < flies + LIE_THROWN {
            (0.0, over)
        } else {
            let k = ((t - flies - LIE_THROWN) / UP_THROWN).min(1.0);
            (0.0, over * (1.0 - k * k * (3.0 - 2.0 * k)))
        };
        let axis = Vec3::Y.cross(self.way).normalize_or(Vec3::X);
        // Its middle as high as keeps its ends (head, feet) and back out of the ground at this
        // angle: lying, a body's thickness; standing or upside down, half its height.
        let rest = MIDDLE * angle.cos().abs() + THICK * angle.sin().abs();
        let lift = height.max(0.0) + rest - MIDDLE;
        let mid = feet + Vec3::Y * MIDDLE;
        Mat4::from_translation(mid + Vec3::Y * lift)
            * Mat4::from_quat(Quat::from_axis_angle(axis, angle))
            * Mat4::from_translation(-mid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> NavGrid {
        NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 40,
            h: 40,
            max_step: 0.4,
            heights: vec![0.0; 1600],
        }
    }

    #[test]
    fn the_character_cannot_pass_through_a_walker() {
        let g = open();
        let walker = [[20.0, 20.0]];
        // Running at it, 5.3 m/s for 2 s at 60 frames a second, straight through its middle.
        let mut pos = [10.0, 20.0];
        let mut nearest = f32::MAX;
        let mut hits = 0;
        for _ in 0..120 {
            pos[0] += 5.3 / 60.0;
            if keep_out(&mut pos, &walker, &g).is_some() {
                hits += 1;
            }
            nearest = nearest.min((pos[0] - 20.0).hypot(pos[1] - 20.0));
        }
        assert!(nearest >= GAP - 1e-4, "came within {nearest} m");
        assert!(pos[0] < 20.0, "it got past: {pos:?}");
        assert!(hits > 0);
        // Brushing past to one side it slides round.
        let mut pos = [10.0, 20.4];
        for _ in 0..720 {
            pos[0] += 1.3 / 60.0;
            keep_out(&mut pos, &walker, &g);
        }
        assert!(pos[0] > 20.5, "it went round: {pos:?}");
    }

    #[test]
    fn a_fall_goes_down_lies_and_gets_up() {
        let mut s = Stumble::default();
        assert!(!s.down() && s.angle() == 0.0);
        // Walking it is not knocked down; running, even slowed by the touch itself, it is.
        s.going(1.3, 0.016);
        assert!(!s.knocked());
        s.going(5.3, 0.016);
        s.going(1.0, 0.016);
        assert!(s.knocked());
        s.fall([1.0, 0.0]);
        let feet = Vec3::new(5.0, 0.0, 5.0);
        let mut most = 0.0f32;
        let mut frames = 0;
        while s.down() {
            s.step(1.0 / 60.0);
            most = most.max(s.angle());
            frames += 1;
            // The feet stay where they are; the head goes the way it falls.
            let t = s.tilt(feet);
            assert!(t.transform_point3(feet).distance(feet) < 1e-4);
            let head = t.transform_point3(feet + Vec3::Y * 1.7);
            assert!(head.x >= 5.0 - 1e-4 && head.z.abs() - 5.0 < 1e-3);
        }
        assert!(most > 1.3);
        assert!((95..=100).contains(&frames), "{frames} frames");
        assert_eq!(s.tilt(feet), Mat4::IDENTITY);
    }

    #[test]
    fn a_hard_hit_throws_a_body_through_the_air() {
        let feet = Vec3::new(5.0, 0.0, 5.0);
        let (up, far, flies, lasts) = throw(20.0);
        assert!(up > 5.0 && far > 5.0 && flies > 1.0 && lasts > flies + 2.0);
        let mut s = Stumble::default();
        s.thrown([1.0, 0.0], 20.0);
        let (mut high, mut turned, mut frames) = (0.0f32, false, 0);
        let mut lying = None;
        while s.down() {
            s.step(1.0 / 60.0);
            frames += 1;
            let t = s.tilt(feet);
            let middle = t.transform_point3(feet + Vec3::Y * MIDDLE);
            let head = t.transform_point3(feet + Vec3::Y * 1.7);
            high = high.max(middle.y);
            // Upside down at some moment: it tumbles.
            turned |= head.y < middle.y - 0.5;
            // Nothing of it goes into the ground.
            let foot = t.transform_point3(feet);
            assert!(head.y > -0.2 && foot.y > -0.2, "{head} {foot}");
            if frames == ((flies + 1.0) * 60.0) as usize {
                assert!(!s.flying());
                lying = Some((head, middle));
            }
            if frames == 10 {
                assert!(s.flying());
            }
        }
        assert!(high > 2.0, "{high}");
        assert!(turned);
        // Lying: flat on the ground, head the way it was thrown.
        let (head, middle) = lying.unwrap();
        assert!(head.y < 0.4 && middle.y < 0.4, "{head} {middle}");
        assert!(head.x > middle.x + 0.5);
        assert!(((frames as f32 / 60.0) - lasts).abs() < 0.05);
        assert_eq!(s.tilt(feet), Mat4::IDENTITY);
        // A soft hit is only a fall.
        let mut s = Stumble::default();
        s.fall([1.0, 0.0]);
        assert!(!s.flying());
    }
}
