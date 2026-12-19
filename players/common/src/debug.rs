// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! A look inside a running game, for finding faults: what the game "sees" drawn over the picture,
//! and the same told in numbers for the page.
//!
//! Marks (drawn as glowing boxes with the broken bits, see `debris::MARK`):
//! - red tiles along the edges of the ground the character cannot walk on, near it: what is in
//!   its way (a wall, a house, water's edge, a barrel);
//! - yellow lines along the way each chaser is walking;
//! - a cyan line from a chaser that sees the character to it;
//! - a purple box where a chaser that lost the character last knew it to be;
//! - a blue box over a chaser lying in wait.
//!
//! The numbers (`numbers`): the frame, where the character is, then for each chaser how far it
//! is, what it is about (`State`) and how long ago it knew where the character was.

use crate::debris::{MARK, MARKS};
use glam::{Mat4, Quat, Vec3};
use rr_nav::{ChaserView, NavGrid};

pub const BLOCKED: usize = MARK;
pub const WAY: usize = MARK + 1;
pub const SEES: usize = MARK + 2;
pub const KNOWN: usize = MARK + 3;
pub const WAITS: usize = MARK + 4;

/// How far round the character the ground is shown, metres.
pub const RADIUS: f32 = 12.0;

/// What a chaser is about, as the page is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Walking about: not after the character.
    Roams = 0,
    /// After the character, seeing it.
    Sees = 1,
    /// After the character, going where it last knew it to be.
    Searches = 2,
    /// Lying in wait where it lost it.
    Waits = 3,
    /// Knocked down.
    Down = 4,
}

/// One chaser as `Walkers::chaser_views` gives it: where it is, what it is about, its way ahead.
pub type Chaser = ([f32; 2], ChaserView, Vec<[f32; 2]>);

/// What a chaser is about.
pub fn state(v: &ChaserView) -> State {
    if v.down {
        State::Down
    } else if v.waiting > 0.0 {
        State::Waits
    } else if !v.hunting {
        State::Roams
    } else if v.known.is_some_and(|k| k.1 < 1.0) {
        State::Sees
    } else {
        State::Searches
    }
}

/// A thin bar from `a` to `b`.
fn bar(a: Vec3, b: Vec3, thick: f32) -> Mat4 {
    let d = b - a;
    let len = d.length().max(1e-3);
    let turn = Quat::from_rotation_arc(Vec3::X, d / len);
    Mat4::from_scale_rotation_translation(Vec3::new(len, thick, thick), turn, (a + b) / 2.0)
}

/// Ground height at `p`, or `y` where there is none (blocked ground has no height).
fn height(g: &NavGrid, p: [f32; 2], y: f32) -> f32 {
    g.height_at(p).unwrap_or(y)
}

/// The marks for this frame: the ground round the character at `me` (height `y`) as `ground`
/// has it, and the chasers.
pub fn marks(
    ground: &NavGrid,
    me: [f32; 2],
    y: f32,
    chasers: &[Chaser],
    out: &mut Vec<(Mat4, usize)>,
) {
    out.clear();
    // The edges of blocked ground: blocked cells next to one that can be walked on.
    let c = ground.cell;
    let reach = (RADIUS / c).ceil() as i64;
    if let Some(centre) = ground.cell_of(me) {
        let (cx, cz) = ((centre % ground.w) as i64, (centre / ground.w) as i64);
        let at = |x: i64, z: i64| -> Option<usize> {
            (x >= 0 && z >= 0 && (x as usize) < ground.w && (z as usize) < ground.h)
                .then(|| z as usize * ground.w + x as usize)
        };
        let mut n = 0;
        'cells: for dz in -reach..=reach {
            for dx in -reach..=reach {
                if (dx * dx + dz * dz) as f32 * c * c > RADIUS * RADIUS {
                    continue;
                }
                let Some(i) = at(cx + dx, cz + dz) else {
                    continue;
                };
                if ground.walkable(i) {
                    continue;
                }
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(ox, oz)| {
                    at(cx + dx + ox, cz + dz + oz).is_some_and(|j| ground.walkable(j))
                });
                if !edge {
                    continue;
                }
                let p = ground.centre(i);
                out.push((
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(c * 0.85, 0.06, c * 0.85),
                        Quat::IDENTITY,
                        Vec3::new(p[0], height(ground, p, y) + 0.05, p[1]),
                    ),
                    BLOCKED,
                ));
                n += 1;
                if n >= MARKS {
                    break 'cells;
                }
            }
        }
    }
    for (pos, view, way) in chasers {
        let at = |p: [f32; 2], up: f32| Vec3::new(p[0], height(ground, p, y) + up, p[1]);
        // Its way, a little off the ground.
        let mut from = at(*pos, 0.15);
        for p in way {
            let to = at(*p, 0.15);
            out.push((bar(from, to, 0.07), WAY));
            from = to;
        }
        match state(view) {
            State::Sees => {
                out.push((
                    bar(at(*pos, 1.5), Vec3::new(me[0], y + 1.2, me[1]), 0.05),
                    SEES,
                ));
            }
            State::Searches => {
                if let Some((k, _)) = view.known {
                    out.push((
                        Mat4::from_scale_rotation_translation(
                            Vec3::splat(0.45),
                            Quat::IDENTITY,
                            at(k, 0.4),
                        ),
                        KNOWN,
                    ));
                    out.push((bar(at(*pos, 0.4), at(k, 0.4), 0.03), KNOWN));
                }
            }
            State::Waits => {
                out.push((
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(0.5, 0.12, 0.5),
                        Quat::IDENTITY,
                        at(*pos, 2.4),
                    ),
                    WAITS,
                ));
            }
            State::Roams | State::Down => {}
        }
    }
}

/// The numbers for the page (`window.RR_DEBUG`): the frame, the character's x, y, z, how many
/// chasers, then for each its distance, `State` and seconds since it knew where the character
/// was (-1 if it never did), nearest first.
pub fn numbers(frame: u64, me: [f32; 2], y: f32, chasers: &[Chaser]) -> Vec<f64> {
    let mut each: Vec<[f64; 3]> = chasers
        .iter()
        .map(|(p, v, _)| {
            [
                f64::from((p[0] - me[0]).hypot(p[1] - me[1])),
                f64::from(state(v) as u8),
                v.known.map_or(-1.0, |k| f64::from(k.1)),
            ]
        })
        .collect();
    each.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out = vec![
        frame as f64,
        f64::from(me[0]),
        f64::from(y),
        f64::from(me[1]),
        each.len() as f64,
    ];
    out.extend(each.into_iter().flatten());
    out
}

/// Whether the page asked for one frame to be played while paused (`window.RR_STEP`); taken
/// out so it counts once.
#[cfg(target_arch = "wasm32")]
pub fn step_asked() -> bool {
    let g = js_sys::global();
    let asked = js_sys::Reflect::get(&g, &"RR_STEP".into()).is_ok_and(|v| v.is_truthy());
    if asked {
        let _ = js_sys::Reflect::set(&g, &"RR_STEP".into(), &false.into());
    }
    asked
}

#[cfg(not(target_arch = "wasm32"))]
pub fn step_asked() -> bool {
    false
}

/// Whether the page has the debug view on (`window.RR_DEBUG_ON`).
#[cfg(target_arch = "wasm32")]
pub fn on() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &"RR_DEBUG_ON".into()).is_ok_and(|v| v.is_truthy())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn on() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground 20 x 20 m in half-metre cells, with a wall of blocked cells across it at x = 5.
    fn ground() -> NavGrid {
        let (w, h) = (40, 40);
        let mut heights = vec![0.0; w * h];
        for z in 0..h {
            heights[z * w + 30] = f32::NAN;
        }
        NavGrid {
            origin: [-5.0, -10.0],
            cell: 0.5,
            w,
            h,
            max_step: 0.3,
            heights,
        }
    }

    fn view(hunting: bool, known: Option<([f32; 2], f32)>, waiting: f32) -> ChaserView {
        ChaserView {
            hunting,
            known,
            waiting,
            down: false,
        }
    }

    #[test]
    fn blocked_edges_and_chasers_are_marked() {
        let g = ground();
        let chasers: Vec<Chaser> = vec![
            (
                [0.0, 4.0],
                view(true, Some(([0.0, 0.0], 0.2)), 0.0),
                vec![[0.0, 2.0], [0.0, 0.5]],
            ),
            (
                [2.0, -4.0],
                view(true, Some(([1.0, 1.0], 3.0)), 0.0),
                vec![],
            ),
            ([-2.0, -2.0], view(false, None, 4.0), vec![]),
            ([-3.0, 3.0], view(false, None, 0.0), vec![[-3.0, 5.0]]),
        ];
        let mut out = Vec::new();
        marks(&g, [0.0, 0.0], 0.0, &chasers, &mut out);
        let of = |k: usize| out.iter().filter(|m| m.1 == k).count();
        // The wall at x = 10 is 10 m off: within 12 m, it is marked where it is near.
        assert!(of(BLOCKED) > 10, "{}", of(BLOCKED));
        assert!(
            out.iter()
                .filter(|m| m.1 == BLOCKED)
                .all(|m| (m.0.w_axis.x - 10.0).abs() < 0.01)
        );
        assert_eq!(of(WAY), 3);
        assert_eq!(of(SEES), 1);
        assert_eq!(of(KNOWN), 2);
        assert_eq!(of(WAITS), 1);
        let n = numbers(7, [0.0, 0.0], 0.0, &chasers);
        assert_eq!(&n[..5], &[7.0, 0.0, 0.0, 0.0, 4.0]);
        // Nearest first: the waiting one (2.8 m), then...
        assert_eq!(n[6], State::Waits as u8 as f64);
        let states: Vec<f64> = n[5..].chunks(3).map(|c| c[1]).collect();
        assert!(states.contains(&(State::Sees as u8 as f64)));
        assert!(states.contains(&(State::Searches as u8 as f64)));
        assert!(states.contains(&(State::Roams as u8 as f64)));
    }
}
