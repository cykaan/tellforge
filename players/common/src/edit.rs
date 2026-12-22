// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! What the page's editor needs from the player: where the camera looks (to show its marks over
//! the map), and the point of the ground under a tap.

use glam::{Mat4, Vec3, Vec4};

/// The point of walkable ground seen at `ndc` (x and y from -1 to 1, up is +1) through `view_proj`
/// from `eye`: x, ground height, z. `None` when the ray meets no ground someone can stand on
/// within 3 km.
pub fn pick(view_proj: Mat4, eye: Vec3, ndc: [f32; 2], ground: &rr_nav::NavGrid) -> Option<Vec3> {
    // Any depth inside the view gives a point on the ray (for both depth ranges, -1..1 and 0..1).
    let p = view_proj.inverse() * Vec4::new(ndc[0], ndc[1], 0.5, 1.0);
    if p.w.abs() < 1e-9 {
        return None;
    }
    let dir = (p.truncate() / p.w - eye).normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }
    let step = (ground.cell * 0.5).max(0.1);
    let mut t = 0.0;
    while t < 3000.0 {
        let q = eye + dir * t;
        if let Some(c) = ground.cell_of([q.x, q.z])
            && ground.walkable(c)
            && q.y <= ground.heights[c]
        {
            return Some(Vec3::new(q.x, ground.heights[c], q.z));
        }
        t += step;
    }
    None
}

/// Where `p` shows on the page, x and y from -1 to 1 (up is +1), or `None` behind the camera.
pub fn on_screen(view_proj: Mat4, p: Vec3) -> Option<[f32; 2]> {
    let c = view_proj * p.extend(1.0);
    (c.w > 1e-6).then(|| [c.x / c.w, c.y / c.w])
}

/// Hands the page the camera (`window.RR_VIEW`: view-projection matrix, 16 numbers) and the map's
/// bounds (`window.RR_MAP`: lowest x y z, highest x y z), and answers
/// its tap (`window.RR_PICK` = [x, y] from -1 to 1 → `window.RR_PICKED` = [x, height, z, 1], or
/// [0, 0, 0, 0] when no ground is there).
#[cfg(target_arch = "wasm32")]
pub fn serve_page(view_proj: Mat4, eye: Vec3, ground: Option<&rr_nav::NavGrid>, map: (Vec3, Vec3)) {
    let g = js_sys::global();
    let b = [map.0.x, map.0.y, map.0.z, map.1.x, map.1.y, map.1.z];
    let _ = js_sys::Reflect::set(&g, &"RR_MAP".into(), &js_sys::Float32Array::from(&b[..]));
    let _ = js_sys::Reflect::set(
        &g,
        &"RR_VIEW".into(),
        &js_sys::Float32Array::from(&view_proj.to_cols_array()[..]),
    );
    let Ok(ask) = js_sys::Reflect::get(&g, &"RR_PICK".into()) else {
        return;
    };
    if ask.is_undefined() || ask.is_null() {
        return;
    }
    let a = js_sys::Array::from(&ask);
    let ndc = [
        a.get(0).as_f64().unwrap_or(0.0) as f32,
        a.get(1).as_f64().unwrap_or(0.0) as f32,
    ];
    let hit = ground.and_then(|gr| pick(view_proj, eye, ndc, gr));
    let out = match hit {
        Some(p) => [p.x, p.y, p.z, 1.0],
        None => [0.0; 4],
    };
    let _ = js_sys::Reflect::set(
        &g,
        &"RR_PICKED".into(),
        &js_sys::Float32Array::from(&out[..]),
    );
    let _ = js_sys::Reflect::set(&g, &"RR_PICK".into(), &wasm_bindgen::JsValue::NULL);
}

/// Outside the browser there is no page.
#[cfg(not(target_arch = "wasm32"))]
pub fn serve_page(_: Mat4, _: Vec3, _: Option<&rr_nav::NavGrid>, _: (Vec3, Vec3)) {}

/// Where the page's editor puts the camera (`window.RR_EYE` = eye x y z, looked-at x y z), when it
/// has: it moves and zooms the view of a game with no one to play.
#[cfg(target_arch = "wasm32")]
pub fn page_camera() -> Option<(Vec3, Vec3)> {
    let v = js_sys::Reflect::get(&js_sys::global(), &"RR_EYE".into()).ok()?;
    if v.is_undefined() || v.is_null() {
        return None;
    }
    let a = js_sys::Array::from(&v);
    if a.length() < 6 {
        return None;
    }
    let n = |i| a.get(i).as_f64().unwrap_or(0.0) as f32;
    Some((Vec3::new(n(0), n(1), n(2)), Vec3::new(n(3), n(4), n(5))))
}

/// Outside the browser there is no page.
#[cfg(not(target_arch = "wasm32"))]
pub fn page_camera() -> Option<(Vec3, Vec3)> {
    None
}

/// A camera the page sets for filming, in `window.RR_CAM`: where it is and what it looks at (x y z
/// each), then 0 for places in the world, 1 for places round the driven car (to its right, up,
/// ahead of it), 2 the same but turned the way a drift car goes.
#[cfg(target_arch = "wasm32")]
pub fn film_camera(car: Option<&crate::traffic::Car>) -> Option<(Vec3, Vec3)> {
    let v = js_sys::Reflect::get(&js_sys::global(), &"RR_CAM".into()).ok()?;
    if !js_sys::Array::is_array(&v) {
        return None;
    }
    let v: Vec<f32> = js_sys::Array::from(&v)
        .iter()
        .filter_map(|x| x.as_f64().map(|x| x as f32))
        .collect();
    film_place(&v, car)
}

/// `film_camera` from its numbers.
pub fn film_place(v: &[f32], car: Option<&crate::traffic::Car>) -> Option<(Vec3, Vec3)> {
    let [a, b, c, d, e, f, how] = *v else {
        return None;
    };
    let (eye, at) = (Vec3::new(a, b, c), Vec3::new(d, e, f));
    if how < 0.5 {
        return Some((eye, at));
    }
    let car = car?;
    let yaw = match car.ride.drift {
        Some(d) if how > 1.5 => d.view(),
        _ => car.yaw,
    };
    let (s, co) = yaw.sin_cos();
    let o = Vec3::new(car.pos[0], car.y, car.pos[1]);
    let put =
        |p: Vec3| o + Vec3::new(-co, 0.0, s) * p.x + Vec3::Y * p.y + Vec3::new(s, 0.0, co) * p.z;
    Some((put(eye), put(at)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(deprecated)] // glam's older camera functions, as the players use
    fn a_tap_finds_the_ground_under_it() {
        // Flat ground 100 x 100 at height 2, with a block no one can stand on in the middle.
        let mut heights = vec![2.0f32; 100 * 100];
        for z in 40..60 {
            for x in 40..60 {
                heights[z * 100 + x] = f32::NAN;
            }
        }
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 100,
            max_step: 0.5,
            heights,
        };
        // Looking straight down from 80 m over (20, 20); both depth conventions.
        let eye = Vec3::new(20.0, 80.0, 20.0);
        let view = Mat4::look_at_rh(eye, Vec3::new(20.0, 0.0, 20.0), -Vec3::Z);
        for proj in [
            Mat4::perspective_rh_gl(0.8, 1.0, 1.0, 2000.0),
            Mat4::perspective_rh(0.8, 1.0, 1.0, 2000.0),
        ] {
            let vp = proj * view;
            let p = pick(vp, eye, [0.0, 0.0], &g).unwrap();
            assert!((p - Vec3::new(20.0, 2.0, 20.0)).length() < 0.6, "{p:?}");
            // And back to the middle of the screen.
            let s = on_screen(vp, p).unwrap();
            assert!(s[0].abs() < 0.02 && s[1].abs() < 0.02, "{s:?}");
            // Off the ground altogether: nothing.
            assert!(pick(vp, eye, [0.99, 0.99], &g).is_none());
        }
        // Onto the block no one can stand on, from straight above it: nothing.
        let eye = Vec3::new(50.0, 80.0, 50.0);
        let vp = Mat4::perspective_rh_gl(0.2, 1.0, 1.0, 2000.0)
            * Mat4::look_at_rh(eye, Vec3::new(50.0, 0.0, 50.0), -Vec3::Z);
        assert!(pick(vp, eye, [0.0, 0.0], &g).is_none());
    }

    #[test]
    fn a_film_camera_rides_with_the_car() {
        let mut c = crate::traffic::Car::parked([10.0, 20.0], std::f32::consts::FRAC_PI_2, 0);
        c.y = 1.0;
        // Facing +x: ahead is +x, its right is +z.
        let v = [2.0, 1.0, 5.0, 0.0, 0.0, 0.0, 1.0];
        let (eye, at) = film_place(&v, Some(&c)).unwrap();
        assert!((eye - Vec3::new(15.0, 2.0, 22.0)).length() < 1e-4, "{eye}");
        assert!((at - Vec3::new(10.0, 1.0, 20.0)).length() < 1e-4);
        assert!(film_place(&v, None).is_none() && film_place(&[1.0], Some(&c)).is_none());
    }
}
