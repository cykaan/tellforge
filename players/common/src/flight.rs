// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! A helicopter the player's character can fly: it stands parked near where the character starts;
//! in it, the character takes off, flies over the town (above its roofs, or along the streets
//! lower down) and lands again wherever there is open ground. Kept apart from the character's own
//! code, like driving: the players move the character along with it.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// How fast it flies (metres per second: about 65 km/h, 115 with run), backwards, and how fast it
/// gets there; how fast it climbs and sinks, and turns (radians a second).
const TOP: f32 = 18.0;
const FAST: f32 = 32.0;
const BACK: f32 = 6.0;
const PUSH: f32 = 6.0;
const CLIMB: f32 = 6.0;
const TURN: f32 = 1.4;
/// Seconds for the rotor to reach full speed (it lifts only then).
const SPIN_UP: f32 = 2.0;
/// How near the character must stand to get in, metres from its middle.
pub const REACH: f32 = 4.5;
/// How high it may fly over the highest roof, metres.
const CEILING: f32 = 60.0;
/// Where the rotor turns, in the helicopter's own terms.
const MAST: Vec3 = Vec3::new(0.0, 2.25, 0.3);

/// The helicopter.
#[derive(Clone, Debug)]
pub struct Heli {
    pub pos: [f32; 2],
    pub y: f32,
    pub yaw: f32,
    pub speed: f32,
    climb: f32,
    /// How fast the rotor turns (0 still, 1 full), and where it is (radians).
    spin: f32,
    rotor: f32,
    /// Someone is in it.
    pub manned: bool,
    /// Above every roof of the map, metres: lower, it keeps to open ground.
    roof: f32,
}

impl Heli {
    /// Parked on open ground near `start` (x, z): the nearest place with room all round (4 m),
    /// at least 6 m away. `top` is the height of the map's highest point.
    pub fn parked(start: [f32; 2], ground: &NavGrid, top: f32) -> Option<Heli> {
        let room = |p: [f32; 2]| {
            (0..12).all(|k| {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                [2.0, 4.0].iter().all(|r| {
                    ground
                        .height_at([p[0] + a.sin() * r, p[1] + a.cos() * r])
                        .is_some()
                })
            }) && ground.height_at(p).is_some()
        };
        for ring in 0..40 {
            let r = 6.0 + ring as f32 * 1.5;
            let steps = (r * 1.5) as usize;
            for k in 0..steps {
                let a = k as f32 * std::f32::consts::TAU / steps as f32;
                let p = [start[0] + a.sin() * r, start[1] + a.cos() * r];
                if room(p) {
                    return Some(Heli {
                        pos: p,
                        y: ground.height_at(p).unwrap_or(0.0),
                        yaw: a,
                        speed: 0.0,
                        climb: 0.0,
                        spin: 0.0,
                        rotor: 0.0,
                        manned: false,
                        roof: top + 3.0,
                    });
                }
            }
        }
        None
    }

    /// The lowest it can be at `p`: the ground, or over buildings and off the map, the roofs.
    fn floor(&self, p: [f32; 2], ground: &NavGrid) -> f32 {
        ground.height_at(p).unwrap_or(self.roof)
    }

    /// Whether `p` is over the map at all.
    fn on_map(p: [f32; 2], g: &NavGrid) -> bool {
        let x = (p[0] - g.origin[0]) / g.cell;
        let z = (p[1] - g.origin[1]) / g.cell;
        x >= 1.0 && z >= 1.0 && x < g.w as f32 - 1.0 && z < g.h as f32 - 1.0
    }

    /// Height over what is below it, metres.
    pub fn up(&self, ground: &NavGrid) -> f32 {
        self.y - self.floor(self.pos, ground)
    }

    /// On the ground, ready to get in or out.
    pub fn landed(&self, ground: &NavGrid) -> bool {
        self.up(ground) < 0.2
    }

    /// `dt` seconds on: `gas` ahead (below 0, back), `turn` to the right, `lift` up (below 0,
    /// down), `fast` for top speed. It moves only in the air, never into a building lower than
    /// its roof, nor off the map. Returns how fast it was going when it was stopped, or 0.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f32,
        gas: f32,
        turn: f32,
        lift: f32,
        fast: bool,
        ground: &NavGrid,
    ) -> f32 {
        let dt = dt.clamp(0.0, 0.1);
        let toward = |v: f32, to: f32, by: f32| v + (to - v).clamp(-by, by);
        let want_spin = if self.manned { 1.0 } else { 0.0 };
        self.spin = toward(self.spin, want_spin, dt / SPIN_UP);
        self.rotor = (self.rotor + self.spin * 28.0 * dt) % std::f32::consts::TAU;
        let ready = self.manned && self.spin > 0.95;
        let lift = if ready { lift.clamp(-1.0, 1.0) } else { -1.0 };
        self.climb = toward(self.climb, lift * CLIMB, 10.0 * dt);
        let flying = self.up(ground) > 0.5;
        if flying && ready {
            self.yaw -= turn.clamp(-1.0, 1.0) * TURN * dt;
        }
        let top = if fast { FAST } else { TOP };
        let want = match (flying && ready, gas) {
            (false, _) => 0.0,
            (true, g) if g > 0.1 => top * g.min(1.0),
            (true, g) if g < -0.1 => BACK * g.max(-1.0),
            _ => 0.0,
        };
        self.speed = toward(self.speed, want, PUSH * dt);
        let step = self.speed * dt;
        let next = [
            self.pos[0] + self.yaw.sin() * step,
            self.pos[1] + self.yaw.cos() * step,
        ];
        let mut bumped = 0.0;
        if step.abs() > 0.0 {
            if Self::on_map(next, ground) && self.y >= self.floor(next, ground) - 0.05 {
                self.pos = next;
            } else {
                bumped = self.speed.abs();
                self.speed = 0.0;
            }
        }
        let floor = self.floor(self.pos, ground);
        self.y = (self.y + self.climb * dt).clamp(floor, self.roof + CEILING);
        if self.y <= floor && self.climb < 0.0 {
            self.climb = 0.0;
        }
        bumped
    }

    /// Where the character gets out: beside it on open ground, only once it has landed.
    pub fn get_out(&self, ground: &NavGrid) -> Option<[f32; 2]> {
        if !self.landed(ground) {
            return None;
        }
        let (s, c) = self.yaw.sin_cos();
        [3.0f32, -3.0]
            .iter()
            .map(|side| [self.pos[0] + c * side, self.pos[1] - s * side])
            .chain([[self.pos[0] - s * 4.5, self.pos[1] - c * 4.5]])
            .find(|p| ground.height_at(*p).is_some())
    }

    /// Whether the character at `p` (x, z) can get in.
    pub fn near(&self, p: [f32; 2], ground: &NavGrid) -> bool {
        (p[0] - self.pos[0]).hypot(p[1] - self.pos[1]) < REACH && self.landed(ground)
    }

    /// The camera while flying: behind and above it, looking a little ahead.
    pub fn camera(&self) -> (Vec3, Vec3) {
        let ahead = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let at = Vec3::new(self.pos[0], self.y + 1.5, self.pos[1]) + ahead * 4.0;
        (at - ahead * 18.0 + Vec3::Y * 6.0, at)
    }

    /// The body's matrix (16 floats): nose down as it speeds up.
    pub fn body(&self) -> [f32; 16] {
        self.matrix().to_cols_array()
    }

    fn matrix(&self) -> Mat4 {
        let pitch = (self.speed / FAST) * 0.25;
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(pitch),
            Vec3::new(self.pos[0], self.y, self.pos[1]),
        )
    }

    /// The rotor's matrix (16 floats), turning.
    pub fn rotor(&self) -> [f32; 16] {
        (self.matrix() * Mat4::from_translation(MAST) * Mat4::from_rotation_y(self.rotor))
            .to_cols_array()
    }
}

/// Boxes as the players' vertices (position, normal, colour each): centre, size, colour.
fn boxes(list: &[([f32; 3], [f32; 3], [f32; 3])]) -> Vec<f32> {
    let mut out = Vec::new();
    for (centre, size, colour) in list {
        let unit = crate::effects::cube(*colour);
        for v in unit.chunks(9) {
            for k in 0..3 {
                out.push(v[k] * size[k] + centre[k]);
            }
            out.extend(&v[3..9]);
        }
    }
    out
}

/// The helicopter's body (without the main rotor), +z its nose, its skids on y = 0.
pub fn body_mesh() -> Vec<f32> {
    const PAINT: [f32; 3] = [0.85, 0.3, 0.08];
    const DARK: [f32; 3] = [0.15, 0.15, 0.17];
    const GLASS: [f32; 3] = [0.12, 0.22, 0.38];
    boxes(&[
        ([0.0, 1.15, 0.3], [1.8, 1.4, 3.0], PAINT),
        ([0.0, 1.35, 1.82], [1.6, 0.9, 0.18], GLASS),
        ([0.91, 1.4, 0.7], [0.04, 0.7, 1.4], GLASS),
        ([-0.91, 1.4, 0.7], [0.04, 0.7, 1.4], GLASS),
        ([0.0, 1.45, -2.6], [0.36, 0.36, 3.6], PAINT),
        ([0.0, 1.95, -4.3], [0.1, 1.0, 0.6], PAINT),
        ([0.18, 1.95, -4.35], [0.04, 1.3, 0.16], DARK),
        ([0.0, 2.05, 0.3], [0.22, 0.3, 0.22], DARK),
        ([0.8, 0.08, 0.2], [0.12, 0.12, 3.4], DARK),
        ([-0.8, 0.08, 0.2], [0.12, 0.12, 3.4], DARK),
        ([0.8, 0.3, 0.9], [0.08, 0.45, 0.08], DARK),
        ([-0.8, 0.3, 0.9], [0.08, 0.45, 0.08], DARK),
        ([0.8, 0.3, -0.5], [0.08, 0.45, 0.08], DARK),
        ([-0.8, 0.3, -0.5], [0.08, 0.45, 0.08], DARK),
    ])
}

/// The main rotor: two long blades crossed, turning about its middle.
pub fn rotor_mesh() -> Vec<f32> {
    const DARK: [f32; 3] = [0.12, 0.12, 0.14];
    boxes(&[
        ([0.0, 0.0, 0.0], [8.6, 0.05, 0.3], DARK),
        ([0.0, 0.0, 0.0], [0.3, 0.05, 8.6], DARK),
        ([0.0, 0.05, 0.0], [0.4, 0.15, 0.4], DARK),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 100 m of open ground with a building (40 to 60 both ways) in the middle.
    fn town() -> NavGrid {
        let (w, h) = (100, 100);
        let mut heights = vec![0.0; w * h];
        for z in 40..60 {
            for x in 40..60 {
                heights[z * w + x] = f32::NAN;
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

    #[test]
    fn it_takes_off_flies_over_the_roofs_and_lands() {
        let g = town();
        let mut h = Heli::parked([20.0, 50.0], &g, 20.0).unwrap();
        assert!(h.landed(&g) && h.near(h.pos, &g));
        // Parked with room all round, out of the building.
        assert!(g.height_at(h.pos).is_some());
        // Nobody in it: it stays.
        let at = h.pos;
        h.step(1.0, 1.0, 0.0, 1.0, false, &g);
        assert_eq!(h.pos, at);
        // In it, facing the building (+x): the rotor spins up first, then it rises.
        h.manned = true;
        h.pos = [20.0, 50.0];
        h.yaw = std::f32::consts::FRAC_PI_2;
        for _ in 0..10 {
            h.step(0.1, 0.0, 0.0, 1.0, false, &g);
        }
        assert!(h.landed(&g), "still spinning up");
        for _ in 0..20 {
            h.step(0.1, 0.0, 0.0, 1.0, false, &g);
        }
        assert!(h.up(&g) > 5.0, "{}", h.up(&g));
        // Low, it cannot fly into the building.
        for _ in 0..80 {
            h.step(0.1, 1.0, 0.0, 0.0, false, &g);
        }
        assert!(h.pos[0] < 40.0 && h.speed == 0.0, "{:?}", h.pos);
        // Above the roofs (20 m, and 3 more) it passes over.
        for _ in 0..40 {
            h.step(0.1, 0.0, 0.0, 1.0, false, &g);
        }
        assert!(h.y > 23.0);
        for _ in 0..60 {
            h.step(0.1, 1.0, 0.0, 0.0, false, &g);
        }
        assert!(h.pos[0] > 60.0, "{:?}", h.pos);
        // Over the building it cannot come down below the roofs; past it, it lands.
        for _ in 0..30 {
            h.step(0.1, 1.0, 0.0, 0.0, false, &g);
        }
        assert!(h.pos[0] > 70.0);
        assert!(h.get_out(&g).is_none(), "not in the air");
        for _ in 0..200 {
            h.step(0.1, 0.0, 0.0, -1.0, false, &g);
        }
        assert!(h.landed(&g));
        let out = h.get_out(&g).unwrap();
        assert!(g.height_at(out).is_some());
        // It stays on the map.
        h.y = 30.0;
        for _ in 0..400 {
            h.step(0.1, 1.0, 0.0, 0.0, true, &g);
        }
        assert!(h.pos[0] < 99.0);
        // Steering right turns it right, as a car does.
        let yaw = h.yaw;
        h.step(0.1, 0.0, 1.0, 0.0, false, &g);
        assert!(h.yaw < yaw);
    }

    #[test]
    fn its_meshes_are_whole_boxes() {
        assert_eq!(body_mesh().len() % (36 * 9), 0);
        assert_eq!(rotor_mesh().len(), 3 * 36 * 9);
    }
}
