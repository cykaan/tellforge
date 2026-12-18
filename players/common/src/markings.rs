//! White dashes down the middle of the roads, found from the road cells alone (the map has no
//! road lines in it): each road cell's distance to the road's edge is worked out, and the cells
//! along the ridge of that distance are the road's middle. Only roads wide enough for two lanes
//! get a line; a dash of `DASH` metres comes every `EVERY` metres.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// How long a dash is and how far one is from the next (metres).
pub const DASH: f32 = 1.5;
pub const EVERY: f32 = 3.5;
/// A road gets a middle line when its middle is this far from both edges (metres).
pub const WIDE: f32 = 2.5;
/// At most this many dashes.
pub const MOST: usize = 1200;

/// The dashes for the road cells of `ground` that `road` (one bit per cell) says are road: a flat
/// white box each, a few centimetres over the road, along it.
pub fn dashes(ground: &NavGrid, road: &[u8]) -> Vec<Mat4> {
    let (w, h) = (ground.w, ground.h);
    let is_road =
        |i: usize| road.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1) && ground.walkable(i);
    // Distance to the nearest cell that is not road, in cells (two passes, 1 and √2 steps).
    let far = 1e6f32;
    let mut d: Vec<f32> = (0..w * h)
        .map(|i| if is_road(i) { far } else { 0.0 })
        .collect();
    let at = |x: i64, z: i64| {
        (x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < h)
            .then(|| z as usize * w + x as usize)
    };
    let steps = [
        (-1, 0, 1.0),
        (0, -1, 1.0),
        (-1, -1, std::f32::consts::SQRT_2),
        (1, -1, std::f32::consts::SQRT_2),
    ];
    for z in 0..h as i64 {
        for x in 0..w as i64 {
            let i = at(x, z).unwrap();
            if d[i] == 0.0 {
                continue;
            }
            for (dx, dz, c) in steps {
                // Off the map counts as the edge.
                let n = at(x + dx, z + dz).map_or(0.0, |j| d[j]);
                d[i] = d[i].min(n + c);
            }
        }
    }
    for z in (0..h as i64).rev() {
        for x in (0..w as i64).rev() {
            let i = at(x, z).unwrap();
            if d[i] == 0.0 {
                continue;
            }
            for (dx, dz, c) in steps {
                let n = at(x - dx, z - dz).map_or(0.0, |j| d[j]);
                d[i] = d[i].min(n + c);
            }
        }
    }
    let get = |x: i64, z: i64| at(x, z).map_or(0.0, |j| d[j]);
    let dirs = [(1i64, 0i64), (1, 1), (0, 1), (-1, 1)];
    let wide = WIDE / ground.cell;
    let mut out = Vec::new();
    for z in 0..h as i64 {
        for x in 0..w as i64 {
            let here = get(x, z);
            if here < wide {
                continue;
            }
            // Along the road the distance stays; across it, it falls on both sides.
            let (along, _) = dirs
                .iter()
                .map(|&(dx, dz)| ((dx, dz), get(x + dx, z + dz) + get(x - dx, z - dz)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            let across = (-along.1, along.0);
            if get(x + across.0, z + across.1) > here || get(x - across.0, z - across.1) > here {
                continue;
            }
            // Of two middle cells side by side (an even width), the one on the lower side only.
            if get(x + across.0, z + across.1) == here && (across.0 + across.1 * 3) > 0 {
                continue;
            }
            let i = at(x, z).unwrap();
            let p = ground.centre(i);
            let way = Vec3::new(along.0 as f32, 0.0, along.1 as f32).normalize();
            // Dashed: where along the road this cell is, in steps of `EVERY`.
            let s = (p[0] * way.x + p[1] * way.z) / EVERY;
            let step = ground.cell * (along.0.abs() + along.1.abs()) as f32 / EVERY;
            // The first cell in each stretch (a hair under one cell, so one cell, not two).
            if s.rem_euclid(1.0) >= step * 0.999 {
                continue;
            }
            let y = ground.height_at(p).unwrap_or(0.0);
            let yaw = way.z.atan2(way.x);
            out.push(Mat4::from_scale_rotation_translation(
                Vec3::new(DASH, 0.02, 0.14),
                Quat::from_rotation_y(-yaw),
                Vec3::new(p[0], y + 0.04, p[1]),
            ));
            if out.len() >= MOST {
                return out;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat ground 60 × 40 m with a road 8 m wide along X (z 16..24) and a lane 3 m wide along Z
    /// (x 40..43).
    fn grid() -> (NavGrid, Vec<u8>) {
        let (w, h) = (60usize, 40usize);
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.3,
            heights: vec![0.0; w * h],
        };
        let mut bits = vec![0u8; (w * h).div_ceil(8)];
        for z in 0..h {
            for x in 0..w {
                if (16..24).contains(&z) || (40..43).contains(&x) {
                    let i = z * w + x;
                    bits[i / 8] |= 1 << (i % 8);
                }
            }
        }
        (g, bits)
    }

    #[test]
    fn a_wide_road_gets_a_dashed_middle_line() {
        let (g, bits) = grid();
        let d = dashes(&g, &bits);
        // On the wide road, away from its ends and the crossing: down its middle (z = 20), one
        // dash every 3 to 4 m, along X.
        let mut xs: Vec<f32> = d
            .iter()
            .filter(|m| (8.0..36.0).contains(&m.w_axis.x) && (m.w_axis.z - 20.0).abs() < 3.0)
            .map(|m| {
                assert!(
                    (m.w_axis.z - 20.0).abs() < 0.6 && m.x_axis.x.abs() > 1.0,
                    "{m:?}"
                );
                m.w_axis.x
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        assert!((7..=9).contains(&xs.len()), "{xs:?}");
        for p in xs.windows(2) {
            assert!(p[1] - p[0] > 2.9 && p[1] - p[0] < 4.1, "{xs:?}");
        }
        // The narrow lane gets none (away from where it crosses the road).
        assert!(
            !d.iter().any(
                |m| (m.w_axis.x - 41.5).abs() < 2.0 && (m.w_axis.z < 12.0 || m.w_axis.z > 28.0)
            )
        );
    }
}
