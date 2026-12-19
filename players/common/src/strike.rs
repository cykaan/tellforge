// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The character's actions landing on walkers: a kick or a swing knocks down the walkers in front
//! of it, within reach. Kept apart from the character's own code: it only reads where the
//! character stands and which way it faces.

/// What one action does to walkers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// How far it reaches (metres, centre to centre).
    pub reach: f32,
    /// How wide, either side of the way the character faces (radians).
    pub half: f32,
    /// How far a walker it lands on is pushed (metres).
    pub push: f32,
    /// Seconds after the action begins that it lands.
    pub after: f32,
    /// A shot: it lands only on the nearest one in its way.
    pub shot: bool,
}

/// What an action does, by its name: a greeting nothing; a kick lands in front and to the sides,
/// hard ("savur",
/// a swing, is not a kick though it ends in "vur"); a roll lands at its end; anything else is a
/// swing all round (the character does not turn to whoever is near, so a swing reaches them
/// wherever they are).
pub fn blow(name: &str) -> Option<Blow> {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["selam", "wave", "greet", "bekle"]) {
        None
    } else if has(&["ateş", "ates", "shoot", "fire", "tüfek", "tabanca", "silah"]) {
        // A shot: far and narrow (a little help aiming), the nearest one in the way only.
        Some(Blow {
            reach: SHOT_REACH,
            half: 0.3,
            push: 2.6,
            after: 0.35,
            shot: true,
        })
    } else if !has(&["savur", "swing"])
        && has(&[
            "tekme", "kick", "vur", "punch", "yumruk", "saldır", "bite", "şahlan", "rear",
        ])
    {
        Some(Blow {
            reach: 1.7,
            half: 1.9,
            push: 2.2,
            after: 0.15,
            shot: false,
        })
    } else if has(&["takla", "roll", "zıpla", "zipla", "jump", "atla"]) {
        Some(Blow {
            reach: 1.5,
            half: 1.6,
            push: 1.4,
            after: 0.6,
            shot: false,
        })
    } else {
        Some(Blow {
            reach: 1.8,
            half: std::f32::consts::PI,
            push: 1.6,
            after: 0.25,
            shot: false,
        })
    }
}

/// How far a shot goes, metres.
pub const SHOT_REACH: f32 = 28.0;

/// Which walkers (their indices in `walkers`, x z each) a blow lands on, from `at` facing `yaw`
/// (the angle from +z towards +x), and the way each is pushed (length 1). A shot lands on the
/// nearest one only.
pub fn struck(at: [f32; 2], yaw: f32, b: &Blow, walkers: &[[f32; 2]]) -> Vec<(usize, [f32; 2])> {
    let ahead = [yaw.sin(), yaw.cos()];
    let mut hit: Vec<(usize, [f32; 2])> = walkers
        .iter()
        .enumerate()
        .filter_map(|(i, w)| {
            let d = [w[0] - at[0], w[1] - at[1]];
            let len = d[0].hypot(d[1]);
            if len > b.reach {
                return None;
            }
            // Right on top of it: pushed the way the character faces.
            if len < 1e-3 {
                return Some((i, ahead));
            }
            let way = [d[0] / len, d[1] / len];
            let cos = way[0] * ahead[0] + way[1] * ahead[1];
            (cos >= b.half.cos()).then_some((i, way))
        })
        .collect();
    if b.shot {
        let far = |i: usize| (walkers[i][0] - at[0]).hypot(walkers[i][1] - at[1]);
        hit.sort_by(|x, y| far(x.0).total_cmp(&far(y.0)));
        hit.truncate(1);
    }
    hit
}

/// A shot's streak, from `from` to `to`, as a matrix (16 floats) for a 1 m cube: thin and long.
pub fn streak(from: glam::Vec3, to: glam::Vec3) -> [f32; 16] {
    let d = to - from;
    let len = d.length().max(0.01);
    let turn = glam::Quat::from_rotation_arc(glam::Vec3::Z, d / len);
    glam::Mat4::from_scale_rotation_translation(
        glam::Vec3::new(0.07, 0.07, len),
        turn,
        (from + to) / 2.0,
    )
    .to_cols_array()
}

/// An action under way, until it lands.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub blow: Blow,
    left: f32,
}

impl Swing {
    pub fn new(blow: Blow) -> Swing {
        Swing {
            blow,
            left: blow.after,
        }
    }

    /// `dt` seconds on; true once, when it lands.
    pub fn lands(&mut self, dt: f32) -> bool {
        let was = self.left;
        self.left -= dt;
        was > 0.0 && self.left <= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_lands_on_the_nearest_in_its_way_far_off() {
        let shot = blow("ateş").unwrap();
        assert!(shot.shot && blow("tabanca").is_some_and(|b| b.shot));
        // Facing +z: two in the way, one beside, one past its reach.
        let walkers = [[0.0, 20.0], [0.5, 12.0], [6.0, 0.0], [0.0, 40.0]];
        let hit = struck([0.0, 0.0], 0.0, &shot, &walkers);
        assert_eq!(hit.iter().map(|h| h.0).collect::<Vec<_>>(), [1]);
        // Its streak is as long as the way.
        let m = streak(glam::Vec3::ZERO, glam::Vec3::new(0.0, 0.0, 12.0));
        assert!((m[10] - 12.0).abs() < 1e-4 && (m[14] - 6.0).abs() < 1e-4);
    }

    #[test]
    fn a_kick_lands_in_front_only() {
        let kick = blow("tekme").unwrap();
        // Facing +z: one in front, one beside, one behind, one too far.
        let walkers = [[0.0, 1.2], [1.2, 0.0], [0.0, -1.2], [0.0, 3.0]];
        let hit = struck([0.0, 0.0], 0.0, &kick, &walkers);
        assert_eq!(hit.iter().map(|h| h.0).collect::<Vec<_>>(), [0, 1]);
        // Each pushed away from the character.
        assert!((hit[0].1[1] - 1.0).abs() < 1e-5 && (hit[1].1[0] - 1.0).abs() < 1e-5);
        // A swing goes all round: also the one behind, still not the one too far.
        let swing = blow("savur").unwrap();
        let hit = struck([0.0, 0.0], 0.0, &swing, &walkers);
        assert_eq!(hit.iter().map(|h| h.0).collect::<Vec<_>>(), [0, 1, 2]);
        // A greeting lands on no one.
        assert!(blow("Selam").is_none());
    }

    #[test]
    fn a_swing_lands_once_after_its_time() {
        let mut s = Swing::new(blow("tekme").unwrap());
        assert!(!s.lands(0.1));
        assert!(s.lands(0.1));
        assert!(!s.lands(0.1));
    }
}
