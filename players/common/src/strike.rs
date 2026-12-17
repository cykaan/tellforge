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
    } else if !has(&["savur", "swing"]) && has(&["tekme", "kick", "vur", "punch", "yumruk"]) {
        Some(Blow {
            reach: 1.7,
            half: 1.9,
            push: 2.2,
            after: 0.15,
        })
    } else if has(&["takla", "roll", "zıpla", "zipla", "jump", "atla"]) {
        Some(Blow {
            reach: 1.5,
            half: 1.6,
            push: 1.4,
            after: 0.6,
        })
    } else {
        Some(Blow {
            reach: 1.8,
            half: std::f32::consts::PI,
            push: 1.6,
            after: 0.25,
        })
    }
}

/// Which walkers (their indices in `walkers`, x z each) a blow lands on, from `at` facing `yaw`
/// (the angle from +z towards +x), and the way each is pushed (length 1).
pub fn struck(at: [f32; 2], yaw: f32, b: &Blow, walkers: &[[f32; 2]]) -> Vec<(usize, [f32; 2])> {
    let ahead = [yaw.sin(), yaw.cos()];
    walkers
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
        .collect()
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
