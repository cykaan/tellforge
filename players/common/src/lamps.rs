// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Street lamps: posts the factory placed along the streets, and at night the light they give.
//! Only the lamps nearest to what the camera looks at light up their surroundings (the players have
//! room for `LIT` lights); every lamp's head glows, near or far.

use glam::{Mat4, Quat, Vec3};

/// How many lamps light their surroundings at once.
pub const LIT: usize = 12;
/// How high a lamp's light is above the ground, metres.
pub const HEAD: f32 = 4.2;
/// The colour of the light: warm, like sodium lamps.
pub const LIGHT: [f32; 3] = [1.0, 0.72, 0.42];
/// A lamp's head is drawn this colour; any colour above 1 is drawn as it is, unlit (it glows).
pub const GLOW: [f32; 3] = [2.0, 1.7, 1.2];

/// The lamps on a map.
pub struct Lamps {
    pub places: Vec<Vec3>,
    /// Lamps knocked over: the axis each turns about (along the ground) and seconds since.
    fallen: Vec<Option<(Vec3, f32)>>,
}

/// How long a lamp takes to fall flat, seconds, and how far over it lies (radians: its arm and
/// head keep it a little off the ground).
const TOPPLES: f32 = 0.9;
const FLAT: f32 = 1.48;
/// How near a lamp's post must be to a car's side to be hit, metres.
const POST: f32 = 0.15;

impl Lamps {
    /// From the factory's list: x, ground height, z for each lamp.
    pub fn from_flat(list: &[f32]) -> Lamps {
        Lamps {
            places: list
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| Vec3::from_array(*p))
                .collect(),
            fallen: Vec::new(),
        }
    }

    /// The `LIT` lamps nearest to `focus`, each as (where its light is, how strong 0 to 1): the
    /// farthest of them fade out, so lights do not pop on and off as the camera moves. Unused
    /// ones are zero.
    pub fn nearest(&self, focus: Vec3) -> [[f32; 4]; LIT] {
        // (A lamp knocked over gives no light.)
        let mut by: Vec<(f32, Vec3)> = self
            .places
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.is_down(*i))
            .map(|(_, p)| (p.distance_squared(focus), *p))
            .collect();
        let n = by.len().min(LIT + 1);
        if n > 0 {
            by.select_nth_unstable_by(n - 1, |a, b| a.0.total_cmp(&b.0));
        }
        by.truncate(n);
        by.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Beyond the lamp just past the last lit one, nothing; strength rises to full over a
        // quarter of that distance (at least 10 m).
        let edge = if by.len() > LIT {
            by[LIT].0.sqrt()
        } else {
            f32::MAX
        };
        let mut out = [[0.0; 4]; LIT];
        for (o, (d, p)) in out.iter_mut().zip(&by) {
            let strength = ((edge - d.sqrt()) / (edge * 0.25).max(10.0)).clamp(0.0, 1.0);
            *o = [p.x, p.y + HEAD, p.z, strength];
        }
        out
    }

    /// Each lamp's matrix (16 floats), appended to `out`: standing, or falling over about its
    /// foot.
    pub fn instances(&self, out: &mut Vec<f32>) {
        for (i, p) in self.places.iter().enumerate() {
            let m = match self.fallen.get(i).copied().flatten() {
                Some((axis, t)) => {
                    let k = (t / TOPPLES).min(1.0);
                    // Faster and faster, as a fall goes; a small bounce once down.
                    let bounce = if t > TOPPLES {
                        0.06 * (-(t - TOPPLES) * 8.0).exp() * ((t - TOPPLES) * 25.0).sin().abs()
                    } else {
                        0.0
                    };
                    let a = FLAT * k * k - bounce;
                    Mat4::from_translation(*p) * Mat4::from_quat(Quat::from_axis_angle(axis, a))
                }
                None => Mat4::from_translation(*p),
            };
            out.extend(m.to_cols_array());
        }
    }

    /// Whether lamp `i` has been knocked over.
    pub fn is_down(&self, i: usize) -> bool {
        self.fallen.get(i).is_some_and(Option::is_some)
    }

    /// Whether any lamp has been knocked over (their matrices then change).
    pub fn any_down(&self) -> bool {
        self.fallen.iter().any(Option::is_some)
    }

    /// Falling lamps go on falling, `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        for (_, t) in self.fallen.iter_mut().flatten() {
            *t += dt;
        }
    }

    /// A car (`body`: where it stands, x z; `yaw`; half its length and width) going `vel` (x z)
    /// runs into the standing lamps in its way: each falls the way the car goes. Returns those it
    /// knocked over.
    pub fn run_into(
        &mut self,
        body: [f32; 2],
        yaw: f32,
        half: [f32; 2],
        vel: [f32; 2],
    ) -> Vec<usize> {
        let speed = vel[0].hypot(vel[1]);
        if speed < 1.5 {
            return Vec::new();
        }
        let (s, c) = yaw.sin_cos();
        let mut hit = Vec::new();
        for (i, p) in self.places.iter().enumerate() {
            if self.fallen.get(i).is_some_and(Option::is_some) {
                continue;
            }
            let (dx, dz) = (p.x - body[0], p.z - body[1]);
            let along = dx * s + dz * c;
            let side = dx * c - dz * s;
            if along.abs() < half[0] + POST && side.abs() < half[1] + POST {
                hit.push(i);
            }
        }
        if !hit.is_empty() {
            self.fallen.resize(self.places.len(), None);
            let way = Vec3::new(vel[0], 0.0, vel[1]) / speed;
            let axis = Vec3::Y.cross(way).normalize_or(Vec3::X);
            for &i in &hit {
                self.fallen[i] = Some((axis, 0.0));
            }
        }
        hit
    }
}

/// A lamp: a dark post and an arm, with a glowing head at `HEAD` metres (vertices as the players
/// take them: position, normal, colour).
pub fn post() -> Vec<f32> {
    let dark = [0.12, 0.12, 0.13];
    let mut v = Vec::new();
    let mut piece = |size: Vec3, at: Vec3, colour: [f32; 3]| {
        let cube = crate::effects::cube(colour);
        for c in cube.as_chunks::<9>().0 {
            v.extend((Vec3::new(c[0], c[1], c[2]) * size + at).to_array());
            v.extend_from_slice(&c[3..9]);
        }
    };
    piece(
        Vec3::new(0.14, HEAD + 0.2, 0.14),
        Vec3::Y * (HEAD + 0.2) / 2.0,
        dark,
    );
    piece(
        Vec3::new(0.6, 0.12, 0.12),
        Vec3::new(0.3, HEAD + 0.35, 0.0),
        dark,
    );
    piece(
        Vec3::new(0.5, 0.18, 0.32),
        Vec3::new(0.55, HEAD + 0.2, 0.0),
        GLOW,
    );
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_lamps_light_and_the_farthest_fade() {
        // A row of 30 lamps 20 m apart along x.
        let flat: Vec<f32> = (0..30).flat_map(|i| [i as f32 * 20.0, 1.0, 0.0]).collect();
        let lamps = Lamps::from_flat(&flat);
        let lit = lamps.nearest(Vec3::new(5.0, 0.0, 0.0));
        // The 12 nearest: x = 0 .. 220, lit at 4.2 m over the ground.
        let mut xs: Vec<f32> = lit.iter().map(|l| l[0]).collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs, (0..12).map(|i| i as f32 * 20.0).collect::<Vec<_>>());
        assert!(lit.iter().all(|l| (l[1] - 5.2).abs() < 1e-5));
        // Full strength near, fading at the edge (the 13th is 235 m away, the 12th 215 m).
        assert_eq!(lit[0][3], 1.0);
        assert!(lit[11][3] > 0.0 && lit[11][3] < 1.0);
        // Fewer lamps than lights: all at full strength, the rest off.
        let few = Lamps::from_flat(&flat[..9]).nearest(Vec3::ZERO);
        assert_eq!(few.iter().filter(|l| l[3] == 1.0).count(), 3);
        assert_eq!(few.iter().filter(|l| l[3] == 0.0).count(), LIT - 3);
        let mut out = Vec::new();
        lamps.instances(&mut out);
        assert_eq!(out.len(), 30 * 16);
        assert_eq!(post().len(), 3 * 36 * 9);
    }

    #[test]
    fn a_car_knocks_a_lamp_over_and_it_goes_out() {
        let flat: Vec<f32> = vec![10.0, 0.0, 10.0, 10.0, 0.0, 30.0];
        let mut lamps = Lamps::from_flat(&flat);
        // A car going +z, its front just at the first lamp; slowly it knocks nothing over.
        let half = [2.1, 0.9];
        assert!(
            lamps
                .run_into([10.3, 8.0], 0.0, half, [0.0, 1.0])
                .is_empty()
        );
        assert_eq!(lamps.run_into([10.3, 8.0], 0.0, half, [0.0, 12.0]), vec![0]);
        assert!(lamps.is_down(0) && !lamps.is_down(1));
        // Once down it is not hit again.
        assert!(
            lamps
                .run_into([10.3, 8.0], 0.0, half, [0.0, 12.0])
                .is_empty()
        );
        // It falls the way the car went (+z), flat on the ground after a second, and is dark.
        for _ in 0..90 {
            lamps.step(1.0 / 60.0);
        }
        let mut out = Vec::new();
        lamps.instances(&mut out);
        let m = Mat4::from_cols_slice(&out[..16]);
        let head = m.transform_point3(Vec3::Y * HEAD);
        assert!(head.z > 10.0 + HEAD * 0.95 && head.y < 0.5, "{head}");
        assert_eq!(
            Mat4::from_cols_slice(&out[16..32]),
            Mat4::from_translation(Vec3::new(10.0, 0.0, 30.0))
        );
        let lit = lamps.nearest(Vec3::new(10.0, 0.0, 10.0));
        assert_eq!(lit.iter().filter(|l| l[3] > 0.0).count(), 1);
        assert_eq!(lit[0][2], 30.0);
    }
}
