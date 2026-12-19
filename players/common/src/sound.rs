// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! When things make a sound: a foot touching the ground. Both players turn these moments into
//! sounds (see the players' audio code); nothing here plays anything.

use glam::{Mat4, Vec3};

/// Where the ears are for a camera at `eye` looking at `at`: near what it looks at (at most 15 m
/// from it), so a camera high over the town still hears the street it looks at.
pub fn ear(eye: Vec3, at: Vec3) -> Vec3 {
    let back = eye - at;
    at + back.normalize_or_zero() * back.length().min(15.0)
}

/// How a place echoes, for the sounds heard there (see `echo_at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Echo {
    /// How much of a sound comes back as a long blur of reflections (0 to 1): little in the open,
    /// more between houses, most under a roof.
    pub reverb: f32,
    /// How much comes back as a distinct echo off the walls round it (0 to 1), and after how long
    /// (seconds: there and back again at the speed of sound).
    pub slap: f32,
    pub delay: f32,
}

/// How far the walls round a place are looked for, metres.
pub const ECHO_REACH: f32 = 40.0;
/// The speed of sound, metres per second.
const SOUND_SPEED: f32 = 343.0;

/// How the place at `at` (x, z) on `ground` echoes: from how many of 16 ways round it a wall
/// (ground that cannot be walked on: a house, a wall) stands within `ECHO_REACH`, and how far;
/// under a roof (`sky`, one bit per cell, set where the sky is open; empty when not known) with
/// walls round at least half of it, it is a room.
pub fn echo_at(ground: &rr_nav::NavGrid, sky: &[u8], at: [f32; 2]) -> Echo {
    const WAYS: usize = 16;
    let step = ground.cell.max(0.25);
    let mut hits = Vec::new();
    for k in 0..WAYS {
        let a = k as f32 * std::f32::consts::TAU / WAYS as f32;
        let (dx, dz) = (a.cos(), a.sin());
        let mut d = step;
        while d <= ECHO_REACH {
            let p = [at[0] + dx * d, at[1] + dz * d];
            match ground.cell_of(p) {
                Some(c) if ground.walkable(c) => {}
                // A wall, a house, or the end of the map (not a wall: open).
                Some(_) => {
                    hits.push(d);
                    break;
                }
                None => break,
            }
            d += step;
        }
    }
    let closed = hits.len() as f32 / WAYS as f32;
    let far = if hits.is_empty() {
        ECHO_REACH
    } else {
        hits.iter().sum::<f32>() / hits.len() as f32
    };
    let roofed = !sky.is_empty()
        && ground
            .cell_of(at)
            .is_some_and(|c| sky.get(c / 8).is_some_and(|b| b >> (c % 8) & 1 == 0));
    // A roof with walls round it is a room (leaves overhead in the open are not).
    if roofed && closed >= 0.5 {
        return Echo {
            reverb: 0.55,
            slap: 0.15,
            delay: (2.0 * far.min(8.0) / SOUND_SPEED).max(0.02),
        };
    }
    Echo {
        reverb: 0.08 + 0.3 * closed,
        slap: (closed * 1.1 - 0.25).clamp(0.0, 0.45),
        delay: (2.0 * far / SOUND_SPEED).clamp(0.03, 0.25),
    }
}

/// What a footstep sounds of (the players turn it into a sound).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Underfoot {
    Hard,
    Stone,
    Grass,
    Earth,
    Snow,
    Wet,
    Water,
    Wood,
}

/// What is underfoot at `p` (x, z): built water (a pond, a river) first, then the map's ground
/// (`land`), with the weather on it: snow lying (`snow`, 0 to 1) over all but busy roads, and
/// hard ground wet in the rain.
pub fn underfoot(
    land: &crate::blaze::Land,
    built: &[crate::built::Piece],
    p: [f32; 2],
    rain: f32,
    snow: f32,
) -> Underfoot {
    use crate::blaze::Floor;
    let wading = built.iter().filter(|b| crate::built::is_water(b)).any(|b| {
        b.rects_among(built)
            .iter()
            .any(|r| p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3])
    });
    if wading {
        return Underfoot::Water;
    }
    let floor = land.floor_at(p);
    if snow > 0.2 && (floor != Floor::Road || snow > 0.5) {
        return Underfoot::Snow;
    }
    match floor {
        Floor::Grass => Underfoot::Grass,
        Floor::Earth => Underfoot::Earth,
        _ if rain > 0.1 => Underfoot::Wet,
        Floor::Stone => Underfoot::Stone,
        Floor::Wood => Underfoot::Wood,
        Floor::Road | Floor::None => Underfoot::Hard,
    }
}

/// Watches a model's feet: its lowest parts. A foot that was going down and starts to come up has
/// just touched the ground: that is a footstep, at that point.
pub struct Feet {
    /// The foot's node and its lowest point, in the node's own terms.
    feet: Vec<(usize, Vec3)>,
    /// Per body and foot: highest since it last landed, last height, whether it is coming down.
    seen: Vec<[f32; 3]>,
}

impl Feet {
    /// Finds the feet of `model` in its first pose (`rest`, its node matrices): the parts whose
    /// lowest point is within 15 cm of the lowest point of all, at most two.
    pub fn new(model: &rr_format::Model, rest: &[Mat4]) -> Feet {
        let mut lows: Vec<(f32, usize, Vec3)> = model
            .parts
            .iter()
            .filter_map(|p| {
                let m = rest.get(p.node as usize)?;
                p.vertices
                    .iter()
                    .map(|v| Vec3::new(v[0], v[1], v[2]))
                    .map(|v| (m.transform_point3(v).y, p.node as usize, v))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            })
            .collect();
        lows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let bottom = lows.first().map_or(0.0, |l| l.0);
        let feet = lows
            .into_iter()
            .filter(|l| l.0 < bottom + 0.15)
            .take(2)
            .map(|l| (l.1, l.2))
            .collect();
        Feet {
            feet,
            seen: Vec::new(),
        }
    }

    /// Looks at body `body` (its node matrices through `node`) and adds a point to `out` for every
    /// foot that has just touched the ground: it had risen at least a centimetre since it last
    /// landed, came down, and has stopped coming down.
    pub fn watch(&mut self, body: usize, node: impl Fn(usize) -> Mat4, out: &mut Vec<Vec3>) {
        let n = self.feet.len();
        if self.seen.len() < (body + 1) * n {
            self.seen.resize((body + 1) * n, [f32::NAN; 3]);
        }
        for (k, (foot, low)) in self.feet.iter().enumerate() {
            let p = node(*foot).transform_point3(*low);
            let [top, last, falling] = &mut self.seen[body * n + k];
            if last.is_nan() {
                (*top, *last, *falling) = (p.y, p.y, 0.0);
                continue;
            }
            if p.y < *last - 1e-4 {
                *falling = 1.0;
            } else if *falling > 0.5 {
                *falling = 0.0;
                if *top - *last > 0.01 {
                    out.push(Vec3::new(p.x, *last, p.z));
                }
                *top = *last;
            }
            *top = top.max(p.y);
            *last = p.y;
        }
    }

    /// The feet of `model`, found in the first frame of its first clip.
    pub fn of(model: &rr_format::Model) -> Feet {
        let mut rest = Vec::new();
        rr_anim::Rig::new(model).pose(0.0, &mut rest);
        Feet::new(model, &rest)
    }

    pub fn count(&self) -> usize {
        self.feet.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rr_format::{Model, Node, Part};

    fn biped() -> Model {
        let node = |parent: Option<u32>, t: [f32; 3]| Node {
            parent,
            translation: t,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let block = |y0: f32, y1: f32| {
            [[0.0, y0, 0.0], [0.1, y0, 0.0], [0.0, y1, 0.1]]
                .map(|p| [p[0], p[1], p[2], 0.0, 1.0, 0.0, 1.0, 1.0, 1.0])
                .to_vec()
        };
        Model {
            nodes: vec![
                node(None, [0.0, 1.0, 0.0]),
                node(Some(0), [0.2, -1.0, 0.0]),
                node(Some(0), [-0.2, -1.0, 0.0]),
            ],
            parts: vec![
                Part {
                    node: 0,
                    vertices: block(-0.2, 0.5),
                },
                Part {
                    node: 1,
                    vertices: block(0.0, 0.5),
                },
                Part {
                    node: 2,
                    vertices: block(0.0, 0.5),
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn finds_the_two_feet_and_hears_each_step() {
        let m = biped();
        let rest = [
            Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)),
            Mat4::from_translation(Vec3::new(0.2, 0.0, 0.0)),
            Mat4::from_translation(Vec3::new(-0.2, 0.0, 0.0)),
        ];
        let mut feet = Feet::new(&m, &rest);
        assert_eq!(feet.count(), 2);
        // Two seconds of walking: each foot lifts and lands once a second, half a second apart.
        let mut steps = Vec::new();
        for f in 0..120 {
            let t = f as f32 / 60.0;
            let lift = |phase: f32| (((t + phase) * std::f32::consts::TAU).sin() * 0.1).max(0.0);
            let mats = [
                rest[0],
                Mat4::from_translation(Vec3::new(0.2 + t, lift(0.0), 0.0)),
                Mat4::from_translation(Vec3::new(-0.2 + t, lift(0.5), 0.0)),
            ];
            feet.watch(0, |n| mats[n], &mut steps);
        }
        assert!(
            (3..=4).contains(&steps.len()),
            "{} steps in two seconds",
            steps.len()
        );
        assert!(
            steps.iter().all(|p| p.y.abs() < 0.01),
            "on the ground: {steps:?}"
        );
        // Standing still makes no sound.
        let mut quiet = Vec::new();
        for _ in 0..60 {
            feet.watch(1, |n| rest[n], &mut quiet);
        }
        assert!(quiet.is_empty());
    }

    #[test]
    fn a_street_echoes_more_than_a_field_and_a_room_most() {
        // 60 × 60 cells of a metre: all open ground, then a street 10 m wide between two rows of
        // houses (cells that cannot be walked on).
        let field = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.5,
            heights: vec![0.0; 3600],
        };
        let mut street = field.clone();
        for z in 0..60 {
            for x in 0..60 {
                if !(25..=35).contains(&x) {
                    street.heights[z * 60 + x] = f32::NAN;
                }
            }
        }
        let open = echo_at(&field, &[], [30.0, 30.0]);
        let between = echo_at(&street, &[], [30.0, 30.0]);
        assert_eq!(open.slap, 0.0);
        assert!(
            between.reverb > open.reverb && between.slap > 0.1,
            "{between:?}"
        );
        // The walls 5 to 6 m away each side: the echo comes back in about 35 ms.
        assert!((0.025..0.06).contains(&between.delay), "{between:?}");
        // Under a roof: a room.
        let sky = vec![0u8; 3600 / 8 + 1];
        let room = echo_at(&street, &sky, [30.0, 30.0]);
        assert!(room.reverb > between.reverb);
        // Under leaves in the open: not a room.
        assert_eq!(echo_at(&field, &sky, [30.0, 30.0]), open);
        // Open sky everywhere: as without knowing.
        let open_sky = vec![0xffu8; 3600 / 8 + 1];
        assert_eq!(echo_at(&street, &open_sky, [30.0, 30.0]), between);
    }
}
