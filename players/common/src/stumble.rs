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
            if *t > DOWN + LIE + UP {
                self.since = None;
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
        let a = self.angle();
        if a == 0.0 {
            return Mat4::IDENTITY;
        }
        let axis = Vec3::Y.cross(self.way).normalize_or(Vec3::X);
        Mat4::from_translation(feet)
            * Mat4::from_quat(Quat::from_axis_angle(axis, a))
            * Mat4::from_translation(-feet)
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
}
