// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Light both players share: one sun with shadows, light from the sky and from the ground, a sky
//! that fades to the horizon and haze in the distance. The players only differ in how they draw.

use glam::{Mat4, Vec3};

/// Colours, linear (the players turn them into screen colours).
pub const SKY_TOP: [f32; 3] = [0.22, 0.42, 0.78];
pub const SKY_HORIZON: [f32; 3] = [0.62, 0.75, 0.88];
/// Light bounced off the ground, from below.
pub const GROUND: [f32; 3] = [0.34, 0.30, 0.25];
/// Sunlight, a little warm.
pub const SUN_COLOUR: [f32; 3] = [1.0, 0.95, 0.86];

/// The sky's colours and how hazy the air is, for the weather.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    pub top: [f32; 3],
    pub horizon: [f32; 3],
    pub ground: [f32; 3],
    pub sun: [f32; 3],
    /// Haze the weather adds, per metre (on top of the clear sky's).
    pub mist: f32,
    /// How bright the sun's glow in the sky is (none behind rain clouds).
    pub glow: f32,
}

impl Sky {
    /// Clear and blue; grey and dim under rain; pale, bright and white-hazy with snow. At `night`
    /// dark blue, lit by a pale moon where the sun was (and by the street lamps).
    pub fn of(weather: Option<crate::effects::Weather>, night: bool) -> Sky {
        use crate::effects::Weather;
        if night {
            let grey = if weather.is_some() { 0.012 } else { 0.0 };
            return Sky {
                top: [0.008 + grey, 0.012 + grey, 0.035 + grey],
                horizon: [0.03 + grey, 0.04 + grey, 0.075 + grey],
                ground: [0.015, 0.015, 0.018],
                sun: if weather.is_some() {
                    [0.03, 0.035, 0.05]
                } else {
                    [0.08, 0.1, 0.16]
                },
                mist: if weather == Some(Weather::Snow) {
                    0.0022
                } else {
                    0.0012
                },
                glow: 0.0,
            };
        }
        match weather {
            None => Sky {
                top: SKY_TOP,
                horizon: SKY_HORIZON,
                ground: GROUND,
                sun: SUN_COLOUR,
                mist: 0.0,
                glow: 0.8,
            },
            Some(Weather::Rain) => Sky {
                top: [0.36, 0.39, 0.44],
                horizon: [0.55, 0.58, 0.61],
                ground: [0.30, 0.29, 0.28],
                sun: [0.30, 0.31, 0.33],
                mist: 0.0015,
                glow: 0.0,
            },
            Some(Weather::Snow) => Sky {
                top: [0.62, 0.66, 0.72],
                horizon: [0.84, 0.86, 0.89],
                ground: [0.62, 0.62, 0.66],
                sun: [0.50, 0.52, 0.55],
                mist: 0.0022,
                glow: 0.1,
            },
        }
    }
}

/// Whether it is night: the page's address (`#...-night` or `#...-day`, for trying it out) over
/// the recipe's.
pub fn night_asked(hash: &str, recipe: bool) -> bool {
    if hash.contains("night") {
        true
    } else if hash.contains("day") {
        false
    } else {
        recipe
    }
}

/// Whether edges are smoothed (multisampling): the recipe's choice, unless the page's address
/// says `rough` (for measuring without it).
pub fn smooth_asked(hash: &str, recipe: bool) -> bool {
    recipe && !hash.contains("rough")
}

/// Whether bright things glow (bloom): the recipe's choice, unless the page's address says
/// `noglow`.
pub fn glow_asked(hash: &str, recipe: bool) -> bool {
    recipe && !hash.contains("noglow")
}

/// How strongly the glow is added over the picture.
pub const GLOW_STRENGTH: f32 = 1.3;

/// Whether corners are shaded (ambient occlusion): the recipe's choice, unless the page's address
/// says `noao`.
pub fn ao_asked(hash: &str, recipe: bool) -> bool {
    recipe && !hash.contains("noao")
}

/// Shade in corners, worked out from the picture's depth after it is drawn (the players' shaders
/// do the same as `crease`): how far round each pixel it looks, metres; how dark a full corner
/// gets; and how far from the camera it fades out.
pub const AO_REACH: [f32; 2] = [0.15, 0.4];
pub const AO_STRENGTH: f32 = 0.55;
pub const AO_FADE: [f32; 2] = [35.0, 60.0];
/// A dip smaller than this share of the depth counts for nothing (the depth picture is only so
/// fine).
pub const AO_BIAS: f32 = 0.002;

/// How shut in a point is by one pair of neighbours across it, from 0 (open: on a plane, or a
/// bump) to 1 (in a corner): `centre`, `a` and `b` are depths from the camera (metres) of the
/// pixel and of two pixels the same way on either side, about `reach` metres away there.
///
/// On a plane, 1 / depth changes evenly across the screen, so the middle's matches the mean of
/// its neighbours'; in a corner the middle lies behind them. A middle far behind both (a wall
/// seen past someone) is not in a corner but behind a gap: it counts for nothing.
pub fn crease(centre: f32, a: f32, b: f32, reach: f32) -> f32 {
    // A neighbour far nearer or further than the middle is something else (a person in front
    // of the ground, a wall seen past them): it says nothing about a corner here.
    if centre <= 0.0
        || a <= 0.0
        || b <= 0.0
        || (a - centre).abs().max((b - centre).abs()) > 2.0 * reach
    {
        return 0.0;
    }
    let dip = (0.5 * (1.0 / a + 1.0 / b) - 1.0 / centre) * centre * centre - AO_BIAS * centre;
    if dip <= 0.0 {
        return 0.0;
    }
    let edge = ((dip - reach) / reach).clamp(0.0, 1.0);
    let gap = 1.0 - edge * edge * (3.0 - 2.0 * edge);
    (dip / (0.5 * reach)).min(1.0) * gap
}

/// Whether a moving camera blurs what it sees (motion blur): the recipe's choice, unless the
/// page's address says `noblur`.
pub fn blur_asked(hash: &str, recipe: bool) -> bool {
    recipe && !hash.contains("noblur")
}

/// Motion blur: the picture is smeared along the way each point moved on the screen since the
/// last frame, this share of it (as a film camera's shutter, open half of each frame: a slow
/// frame rate smears more, which also hides its jerks).
pub const BLUR_SHUTTER: f32 = 0.5;
/// Nearer than the first distance nothing smears (the character and what it rides move with
/// the camera); from the second, all of it (metres).
pub const BLUR_NEAR: [f32; 2] = [8.0, 15.0];
/// At most this long a smear, as a share of the screen's width or height.
pub const BLUR_MOST: f32 = 0.04;

/// How a point at `ndc` (the screen from -1 to 1, and its depth as the camera's projection puts
/// it) moved on the screen since the last frame, in shares of the screen (0 to 1 across), given
/// `reproj`: the last frame's view and projection times the inverse of this one's.
pub fn smear(reproj: glam::Mat4, ndc: glam::Vec3) -> glam::Vec2 {
    let was = reproj * ndc.extend(1.0);
    let was = was.truncate().truncate() / was.w;
    (ndc.truncate() - was) * 0.5
}

/// Texels on a side of the shadow map.
pub const SHADOW_SIZE: u32 = 2048;

/// Towards the sun: high in the south-east, so shadows fall to the north-west and are easy to read.
pub fn sun() -> Vec3 {
    Vec3::new(0.5, 0.8, 0.35).normalize()
}

/// Where the shadow map looks: around what the camera looks at (`focus`), `half` metres either way,
/// or the whole map when the camera sees all of it.
pub fn shadow_area(map_lo: Vec3, map_hi: Vec3, focus: Option<Vec3>) -> (Vec3, f32) {
    match focus {
        Some(f) => (f, 45.0),
        None => {
            // Seen slanting from the sun, the map can be as wide as its diagonal.
            let half = (map_hi - map_lo).length() / 2.0 * 1.02;
            ((map_lo + map_hi) / 2.0, half.max(10.0))
        }
    }
}

/// Half the width of the second, finer shadow map near the camera (metres): about three times
/// as sharp as the first (`shadow_area`'s 45).
pub const NEAR_HALF: f32 = 15.0;

/// Where the finer shadow map near the camera looks: a little ahead of what the camera looks at
/// (`at`, from `eye`), where the character is and what it walks into.
pub fn near_shadow_area(eye: Vec3, at: Vec3) -> (Vec3, f32) {
    let ahead = Vec3::new(at.x - eye.x, 0.0, at.z - eye.z).normalize_or_zero();
    (at + ahead * (NEAR_HALF * 0.35), NEAR_HALF)
}

/// From the world to the shadow map: the sun's view of `half` metres around `centre`, moved only by
/// whole texels so shadow edges stay still while the camera moves. `gl_depth`: depth from -1 to 1
/// (WebGL) instead of 0 to 1 (wgpu). `reach`: how far above and below things can be, metres.
// glam 0.33 calls these by other names; the players use the same old ones.
#[allow(deprecated)]
pub fn shadow_matrix(centre: Vec3, half: f32, reach: f32, gl_depth: bool) -> Mat4 {
    let sun = sun();
    let view = Mat4::look_at_rh(sun * 1000.0, Vec3::ZERO, Vec3::Y);
    let c = view.transform_point3(centre);
    let texel = 2.0 * half / SHADOW_SIZE as f32;
    let (x, y) = ((c.x / texel).round() * texel, (c.y / texel).round() * texel);
    let depth = half * 2.0 + reach;
    let (near, far) = (-c.z - depth, -c.z + depth);
    let ortho = if gl_depth {
        Mat4::orthographic_rh_gl(x - half, x + half, y - half, y + half, near, far)
    } else {
        Mat4::orthographic_rh(x - half, x + half, y - half, y + half, near, far)
    };
    ortho * view
}

/// How thick the haze is: a light veil (about a tenth of the way to the sky colour) at the far
/// side of the map, more beyond it.
pub fn fog_density(map_lo: Vec3, map_hi: Vec3) -> f32 {
    let size = (map_hi.x - map_lo.x).max(map_hi.z - map_lo.z).max(50.0);
    0.33 / (1.6 * size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_map_holds_the_area_and_stays_still_within_a_texel() {
        let (lo, hi) = (
            Vec3::new(-200.0, -5.0, -150.0),
            Vec3::new(240.0, 40.0, 160.0),
        );
        let (c, half) = shadow_area(lo, hi, None);
        let m = shadow_matrix(c, half, hi.y - lo.y, false);
        for p in [
            lo,
            hi,
            Vec3::new(lo.x, 0.0, hi.z),
            Vec3::new(hi.x, 0.0, lo.z),
        ] {
            let q = m.project_point3(p);
            assert!(
                q.x.abs() <= 1.0 && q.y.abs() <= 1.0 && (0.0..=1.0).contains(&q.z),
                "{p} -> {q}"
            );
        }
        // As the camera moves, the map only ever moves by whole texels.
        let texel_clip = 2.0 / SHADOW_SIZE as f32;
        let first = shadow_matrix(Vec3::new(10.0, 0.0, 10.0), 45.0, 40.0, true);
        for k in 1..200 {
            let m = shadow_matrix(
                Vec3::new(10.0 + k as f32 * 0.013, 0.0, 10.0 - k as f32 * 0.007),
                45.0,
                40.0,
                true,
            );
            for d in [m.w_axis.x - first.w_axis.x, m.w_axis.y - first.w_axis.y] {
                let steps = d / texel_clip;
                assert!((steps - steps.round()).abs() < 0.02, "moved {steps} texels");
            }
        }
        let gl = shadow_matrix(c, half, 45.0, true).project_point3(c);
        assert!((-1.0..=1.0).contains(&gl.z));
    }

    #[test]
    fn glow_unless_turned_off() {
        assert!(glow_asked("n20-far", true));
        assert!(!glow_asked("n20-far-noglow", true));
        assert!(!glow_asked("", false));
    }

    #[test]
    fn corners_are_shut_in_planes_and_bumps_are_not() {
        // A camera 2 m over the ground, looking level along -z; a ray through screen height y
        // (at 1 m from the eye) meets the ground at depth 2 / -y, a wall at z = -10 at depth 10.
        let ground = |y: f32| 2.0 / -y;
        let wall = |_y: f32| 10.0;
        let at = |y: f32| ground(y).min(wall(y));
        let reach = AO_REACH[1];
        let px = 0.01; // the neighbours, this far up and down the screen
        // On the open ground, and on the wall: nothing.
        for y in [-0.6f32, -0.3, -0.25] {
            let c = crease(ground(y), ground(y + px), ground(y - px), reach);
            assert!(c < 0.02, "ground at {y}: {c}");
        }
        assert!(crease(10.0, 10.0, 10.0, reach) == 0.0);
        // Where the wall meets the ground (y = -0.2): shut in.
        let y = -0.2;
        let c = crease(at(y), at(y + px), at(y - px), reach);
        assert!(c > 0.3, "corner: {c}");
        // A bump (a ridge nearer than both sides): open.
        assert_eq!(crease(4.0, 4.5, 4.5, reach), 0.0);
        // A wall seen past someone 3 m nearer: a gap, not a corner; nor the ground seen next to
        // someone standing on it a metre and a half nearer.
        assert!(crease(10.0, 7.0, 7.0, reach) < 0.01);
        assert_eq!(crease(10.0, 8.4, 9.9, reach), 0.0);
        // The settings.
        assert!(ao_asked("n20", true) && !ao_asked("n20-noao", true) && !ao_asked("", false));
    }

    #[test]
    #[allow(deprecated)] // glam's older camera functions, as the players use
    fn the_camera_turning_or_going_smears_and_standing_still_does_not() {
        use glam::{Mat4, Vec3};
        let proj = Mat4::perspective_rh_gl(0.8, 1.0, 1.0, 2000.0);
        let look = |eye: Vec3, at: Vec3| proj * Mat4::look_at_rh(eye, at, Vec3::Y);
        let now = look(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0));
        // A point straight ahead, 20 m away, as this frame sees it.
        let p = now.project_point3(Vec3::new(0.0, 0.0, -20.0));
        // Standing still: nothing.
        assert!(smear(now * now.inverse(), p).length() < 1e-5);
        // Turned a little left since the last frame: the point was further left then, so it
        // moved right on the screen.
        let before = look(Vec3::ZERO, Vec3::new(0.05, 0.0, -1.0));
        let s = smear(before * now.inverse(), p);
        assert!(s.x > 0.01 && s.y.abs() < 1e-4, "{s}");
        // Going ahead: a point off to the side moves outwards; the one straight ahead stays.
        let before = look(Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, -1.0));
        let side = now.project_point3(Vec3::new(5.0, 0.0, -20.0));
        assert!(smear(before * now.inverse(), side).x > 0.002);
        assert!(smear(before * now.inverse(), p).length() < 1e-4);
        assert!(blur_asked("n3", true) && !blur_asked("n3-noblur", true));
    }

    #[test]
    fn the_near_shadow_map_holds_the_character_and_what_is_ahead() {
        let (eye, at) = (Vec3::new(0.0, 5.0, -8.0), Vec3::new(0.0, 1.0, 0.0));
        let (c, half) = near_shadow_area(eye, at);
        assert!(c.z > at.z && half == NEAR_HALF);
        let near = shadow_matrix(c, half, 60.0, true);
        let far = shadow_matrix(at, 45.0, 60.0, true);
        // The character, and 8 m ahead of it, are well inside the near map.
        for p in [at, Vec3::new(0.0, 0.0, 8.0), Vec3::new(3.0, 0.0, 2.0)] {
            let q = near.project_point3(p);
            assert!(q.x.abs() < 0.8 && q.y.abs() < 0.8, "{p} -> {q}");
        }
        // Three times finer: the same step moves three times as far on the near map.
        let step = |m: Mat4| {
            (m.project_point3(Vec3::X) - m.project_point3(Vec3::ZERO))
                .truncate()
                .length()
        };
        assert!((step(near) / step(far) - 3.0).abs() < 0.01);
    }
}
