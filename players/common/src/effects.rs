// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Effects: rain or snow falling around the camera, and puffs of dust where things land. They are
//! small boxes drawn many times (one draw each kind), worked out here; the players draw them.

use glam::{Mat4, Quat, Vec3};

/// What falls from the sky.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Rain,
    Snow,
}

impl Weather {
    /// "rain"/"yağmur" or "snow"/"kar"; anything else is a clear sky.
    pub fn named(s: &str) -> Option<Weather> {
        match s {
            "rain" | "yağmur" | "yagmur" => Some(Weather::Rain),
            "snow" | "kar" => Some(Weather::Snow),
            _ => None,
        }
    }

    /// How many fall at once around the camera at full `amount`.
    fn most(self) -> usize {
        match self {
            Weather::Rain => 1600,
            Weather::Snow => 1400,
        }
    }

    /// The colour each kind is drawn in.
    pub fn colour(self) -> [f32; 3] {
        match self {
            Weather::Rain => [0.66, 0.72, 0.8],
            Weather::Snow => [0.96, 0.97, 1.0],
        }
    }
}

/// The weather a page asks for in its address (`#...-rain`, `#...-snow` or `#...-clear`, for
/// trying it out), over the recipe's.
pub fn asked(hash: &str, recipe: Option<(Weather, f32)>) -> Option<(Weather, f32)> {
    if hash.contains("rain") {
        Some((Weather::Rain, 1.0))
    } else if hash.contains("snow") {
        Some((Weather::Snow, 1.0))
    } else if hash.contains("clear") {
        None
    } else {
        recipe
    }
}

/// The colour of dust.
pub const DUST: [f32; 3] = [0.8, 0.76, 0.68];
/// At most this many motes of dust at once.
pub const MOST_DUST: usize = 600;
/// Flakes nearer the camera than this are not drawn.
const CLOSE: f32 = 4.0;
/// Rain and snow fill a box this wide (half, in metres) around what the camera looks at ...
const AROUND: f32 = 24.0;
/// ... and this high above it.
const ABOVE: f32 = 22.0;

struct Flake {
    pos: Vec3,
    /// Its own speed and a turn, so not everything falls the same.
    fall: f32,
    spin: f32,
}

struct Mote {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

/// Everything the effects are made of now.
pub struct Effects {
    weather: Option<Weather>,
    flakes: Vec<Flake>,
    motes: Vec<Mote>,
    time: f32,
    seed: u32,
    /// Where the camera is: flakes right in front of it are not drawn (they would fill the view).
    eye: Vec3,
}

impl Effects {
    /// `amount` (0 to 1) of `weather` falling; `None` for a clear sky (dust still works).
    pub fn new(weather: Option<Weather>, amount: f32) -> Effects {
        let mut e = Effects {
            weather,
            flakes: Vec::new(),
            motes: Vec::new(),
            time: 0.0,
            seed: 0x9e37_79b9,
            eye: Vec3::splat(f32::MAX),
        };
        if let Some(w) = weather {
            let n = (w.most() as f32 * amount.clamp(0.0, 1.0)) as usize;
            for _ in 0..n {
                let pos = Vec3::new(e.random() * 2.0 - 1.0, e.random(), e.random() * 2.0 - 1.0)
                    * Vec3::new(AROUND, ABOVE, AROUND);
                let fall = match w {
                    Weather::Rain => 9.0 + 3.0 * e.random(),
                    Weather::Snow => 0.8 + 0.6 * e.random(),
                };
                let spin = e.random() * std::f32::consts::TAU;
                e.flakes.push(Flake { pos, fall, spin });
            }
        }
        e
    }

    pub fn weather(&self) -> Option<Weather> {
        self.weather
    }

    /// 0 to 1, a new one each call.
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// A puff of dust at `at` where something `size` metres across landed, bigger the harder it
    /// landed (`hard`, metres per second).
    pub fn puff(&mut self, at: Vec3, hard: f32, size: f32) {
        let scale = size.clamp(0.3, 4.0);
        let n = (hard * 2.0).clamp(6.0, 20.0) as usize;
        for _ in 0..n {
            if self.motes.len() >= MOST_DUST {
                self.motes.remove(0);
            }
            let a = self.random() * std::f32::consts::TAU;
            let out = 0.6 + 1.4 * self.random();
            let vel = Vec3::new(a.cos() * out, 0.4 + self.random() * 1.2, a.sin() * out)
                * (hard / 6.0).clamp(0.5, 1.6)
                * scale;
            let life = 0.8 + 0.8 * self.random();
            let size = (0.15 + 0.15 * self.random()) * scale;
            self.motes.push(Mote {
                pos: at + Vec3::Y * 0.1,
                vel,
                age: 0.0,
                life,
                size,
            });
        }
    }

    /// Moves everything on by `dt` seconds; rain and snow stay around `focus` (what the camera
    /// looks at, from `eye`), so the camera is always in it.
    pub fn update(&mut self, dt: f32, focus: Vec3, eye: Vec3) {
        let dt = dt.clamp(0.0, 0.1);
        self.eye = eye;
        self.time += dt;
        let wind = Vec3::new(0.8, 0.0, 0.3);
        let snow = self.weather == Some(Weather::Snow);
        let t = self.time;
        for f in &mut self.flakes {
            let drift = if snow {
                Vec3::new((t * 0.7 + f.spin).sin(), 0.0, (t * 0.5 + f.spin).cos()) * 0.4
            } else {
                Vec3::ZERO
            };
            f.pos += (Vec3::NEG_Y * f.fall + wind * if snow { 0.5 } else { 1.0 } + drift) * dt;
            // Kept in the box around the focus: what falls out of the bottom starts at the top,
            // what drifts out of one side comes in at the other.
            let rel = f.pos - focus;
            let wrap = |v: f32, half: f32| (v + half).rem_euclid(2.0 * half) - half;
            f.pos = focus
                + Vec3::new(
                    wrap(rel.x, AROUND),
                    if rel.y < -2.0 {
                        rel.y + ABOVE
                    } else {
                        rel.y.min(ABOVE)
                    },
                    wrap(rel.z, AROUND),
                );
        }
        for m in &mut self.motes {
            m.age += dt;
            m.vel *= 1.0 - (2.5 * dt).min(0.9); // the air slows it
            m.vel.y -= 0.6 * dt; // and it settles slowly
            m.pos += m.vel * dt;
        }
        self.motes.retain(|m| m.age < m.life);
    }

    /// How many flakes (or drops) there are; their matrices come from `flakes`.
    pub fn flake_count(&self) -> usize {
        self.flakes.len()
    }

    /// Each raindrop or snowflake's matrix (16 floats, column by column), appended to `out`.
    pub fn flakes(&self, out: &mut Vec<f32>) {
        let snow = self.weather == Some(Weather::Snow);
        for f in &self.flakes {
            if f.pos.distance_squared(self.eye) < CLOSE * CLOSE {
                out.extend([0.0; 16]); // nothing drawn: all its corners at one point
                continue;
            }
            let m = if snow {
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(0.07),
                    Quat::from_rotation_y(f.spin + self.time) * Quat::from_rotation_x(f.spin),
                    f.pos,
                )
            } else {
                // A thin streak along the way it falls (slanted a little by the wind).
                let way = (Vec3::NEG_Y * f.fall + Vec3::new(0.8, 0.0, 0.3)).normalize();
                Mat4::from_scale_rotation_translation(
                    Vec3::new(0.018, 0.55, 0.018),
                    Quat::from_rotation_arc(Vec3::NEG_Y, way),
                    f.pos,
                )
            };
            out.extend(m.to_cols_array());
        }
    }

    pub fn dust_count(&self) -> usize {
        self.motes.len()
    }

    /// Each mote of dust's matrix (16 floats), appended to `out`: it grows as it spreads, then
    /// shrinks away.
    pub fn dust(&self, out: &mut Vec<f32>) {
        for m in &self.motes {
            let k = m.age / m.life;
            let s = m.size * (1.0 + 5.0 * k) * (1.0 - k * k);
            let turn = Quat::from_rotation_y(m.life * 7.0 + m.age);
            out.extend(
                Mat4::from_scale_rotation_translation(Vec3::splat(s), turn, m.pos).to_cols_array(),
            );
        }
    }
}

/// A cut stone 1 m high in one colour: six facets above, six longer ones below (vertices as
/// [`cube`]'s, and as many of them).
pub fn jewel(colour: [f32; 3]) -> Vec<f32> {
    let at = |i: usize| {
        let a = std::f32::consts::TAU * i as f32 / 6.0;
        Vec3::new(a.cos() * 0.46, 0.14, a.sin() * 0.46)
    };
    let mut v = Vec::with_capacity(36 * 9);
    for i in 0..6 {
        let (a, b) = (at(i), at(i + 1));
        // Facets by turns a little lighter and darker, so it sparkles as it turns.
        let c = colour.map(|x| x * if i % 2 == 0 { 1.0 } else { 0.78 });
        for t in [[b, a, Vec3::Y * 0.5], [a, b, Vec3::Y * -0.5]] {
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
            for p in t {
                v.extend(p.to_array());
                v.extend(n.to_array());
                v.extend(c);
            }
        }
    }
    v
}

/// What a floating thing in `colour` is drawn as: a gem a cut stone, anything else a cube.
pub fn floating(colour: [f32; 3]) -> Vec<f32> {
    if colour == crate::rules::GEM {
        jewel(colour)
    } else {
        cube(colour)
    }
}

/// A box 1 m across in one colour, as the players' vertices (position, normal, colour; 36 corners).
pub fn cube(colour: [f32; 3]) -> Vec<f32> {
    let mut v = Vec::with_capacity(36 * 9);
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let n = std::array::from_fn::<f32, 3, _>(|k| if k == axis { sign } else { 0.0 });
            let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |a: f32, b: f32| {
                let mut p = [0.0f32; 3];
                p[axis] = 0.5 * sign;
                p[u] = 0.5 * a;
                p[w] = 0.5 * b * sign;
                p
            };
            for (a, b) in [
                (-1.0, -1.0),
                (1.0, -1.0),
                (1.0, 1.0),
                (-1.0, -1.0),
                (1.0, 1.0),
                (-1.0, 1.0),
            ] {
                v.extend(corner(a, b));
                v.extend(n);
                v.extend(colour);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jewel_is_closed_and_faces_out() {
        let v = jewel([1.0, 0.8, 0.1]);
        assert_eq!(v.len(), cube([1.0; 3]).len());
        for c in v.as_chunks::<9>().0 {
            assert!(Vec3::from_slice(&c[..3]).dot(Vec3::from_slice(&c[3..6])) > 0.0);
        }
    }

    #[test]
    fn rain_falls_and_stays_around_the_camera() {
        let mut e = Effects::new(Some(Weather::Rain), 0.5);
        assert_eq!(e.flake_count(), 800);
        let mut focus = Vec3::new(100.0, 5.0, -40.0);
        let before: Vec<f32> = e.flakes.iter().map(|f| f.pos.y).collect();
        e.update(0.05, focus, focus + Vec3::new(0.0, 5.0, 9.0));
        // Everything fell (or wrapped to the top), nothing stood still.
        let moved = e
            .flakes
            .iter()
            .zip(&before)
            .filter(|(f, y)| f.pos.y != **y)
            .count();
        assert_eq!(moved, 800);
        // The camera walks away: the rain goes with it.
        for _ in 0..200 {
            focus += Vec3::new(0.1, 0.0, 0.05);
            e.update(1.0 / 60.0, focus, focus + Vec3::new(0.0, 5.0, 9.0));
        }
        for f in &e.flakes {
            let r = f.pos - focus;
            assert!(r.x.abs() <= AROUND + 0.01 && r.z.abs() <= AROUND + 0.01);
            assert!(r.y >= -2.5 && r.y <= ABOVE + 0.01, "{r:?}");
        }
        let mut out = Vec::new();
        e.flakes(&mut out);
        assert_eq!(out.len(), 800 * 16);
        // None drawn within 4 m of the camera.
        let eye = focus + Vec3::new(0.0, 5.0, 9.0);
        for m in out.chunks(16) {
            let at = Vec3::new(m[12], m[13], m[14]);
            assert!(m[15] == 0.0 || at.distance(eye) >= CLOSE);
        }
    }

    #[test]
    fn snow_falls_slowly_and_clear_sky_has_none() {
        let mut e = Effects::new(Some(Weather::Snow), 1.0);
        let y0: f32 = e.flakes.iter().map(|f| f.pos.y).sum::<f32>() / e.flakes.len() as f32;
        e.update(0.05, Vec3::ZERO, Vec3::splat(1000.0));
        let y1: f32 = e.flakes.iter().map(|f| f.pos.y).sum::<f32>() / e.flakes.len() as f32;
        assert!(
            y0 - y1 > 0.0 && y0 - y1 < 0.2,
            "snow fell {} m in 0.05 s",
            y0 - y1
        );
        assert_eq!(Effects::new(None, 1.0).flake_count(), 0);
        assert_eq!(Weather::named("yağmur"), Some(Weather::Rain));
        assert_eq!(Weather::named("kar"), Some(Weather::Snow));
        assert_eq!(Weather::named("none"), None);
        let recipe = Some((Weather::Rain, 0.4));
        assert_eq!(asked("#n100-near", recipe), recipe);
        assert_eq!(asked("#n100-snow", recipe), Some((Weather::Snow, 1.0)));
        assert_eq!(asked("#n100-clear", recipe), None);
    }

    #[test]
    fn dust_rises_spreads_and_is_gone_in_two_seconds() {
        let mut e = Effects::new(None, 0.0);
        e.puff(Vec3::new(3.0, 1.0, 3.0), 8.0, 1.0);
        let n = e.dust_count();
        assert!((6..=20).contains(&n));
        for _ in 0..30 {
            e.update(1.0 / 60.0, Vec3::ZERO, Vec3::splat(1000.0));
        }
        let mut out = Vec::new();
        e.dust(&mut out);
        let spread = out
            .chunks(16)
            .map(|m| Vec3::new(m[12] - 3.0, 0.0, m[14] - 3.0).length())
            .fold(0.0f32, f32::max);
        assert!(spread > 0.3, "it spread {spread} m");
        assert!(out.chunks(16).all(|m| m[13] > 1.0), "it rose");
        for _ in 0..120 {
            e.update(1.0 / 60.0, Vec3::ZERO, Vec3::splat(1000.0));
        }
        assert_eq!(e.dust_count(), 0);
        // Many puffs: never more than MOST_DUST motes.
        for i in 0..200 {
            e.puff(Vec3::splat(i as f32), 20.0, 1.5);
        }
        assert_eq!(e.dust_count(), MOST_DUST);
        assert_eq!(cube(DUST).len(), 36 * 9);
    }
}
