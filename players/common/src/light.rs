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
}
