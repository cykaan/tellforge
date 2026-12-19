// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The map in pieces: its triangles sorted into squares on the ground, each piece with the box
//! around it, so a frame draws only the pieces a view can see. The map file stays as it is; the
//! players sort its triangles once, when they load it.

use crate::View;
use glam::Vec3;

/// The side of a piece, in metres.
pub const SIDE: f32 = 48.0;

/// One piece: its triangles' corners are `first .. first + count` in the sorted order.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub first: u32,
    pub count: u32,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// The pieces of a map, in the order their corners are.
pub struct Pieces(pub Vec<Piece>);

impl Pieces {
    /// Sorts a map's triangles (`indices`, three per triangle) into pieces by where their middle
    /// is. Returns the indices in the new order and the pieces.
    pub fn sort(positions: &[[f32; 3]], indices: &[u32]) -> (Vec<u32>, Pieces) {
        let corner = |i: u32| Vec3::from(positions[i as usize]);
        let tris = indices.len() / 3;
        let mut lo = Vec3::splat(f32::MAX);
        for &i in indices {
            lo = lo.min(corner(i));
        }
        let key = |t: usize| {
            let m =
                (corner(indices[t * 3]) + corner(indices[t * 3 + 1]) + corner(indices[t * 3 + 2]))
                    / 3.0;
            (
                ((m.z - lo.z) / SIDE).floor() as i32,
                ((m.x - lo.x) / SIDE).floor() as i32,
            )
        };
        let mut order: Vec<(i32, i32, usize)> = (0..tris)
            .map(|t| {
                let (r, c) = key(t);
                (r, c, t)
            })
            .collect();
        order.sort_unstable();
        let mut sorted = Vec::with_capacity(tris * 3);
        let mut pieces: Vec<Piece> = Vec::new();
        let mut last = None;
        for (r, c, t) in order {
            let tri = &indices[t * 3..t * 3 + 3];
            if last != Some((r, c)) {
                last = Some((r, c));
                pieces.push(Piece {
                    first: sorted.len() as u32,
                    count: 0,
                    lo: Vec3::splat(f32::MAX),
                    hi: Vec3::splat(f32::MIN),
                });
            }
            let p = pieces.last_mut().expect("just pushed");
            for &i in tri {
                p.lo = p.lo.min(corner(i));
                p.hi = p.hi.max(corner(i));
            }
            p.count += 3;
            sorted.extend_from_slice(tri);
        }
        (sorted, Pieces(pieces))
    }

    /// The runs of corners (first, count) of the pieces `view` can see, neighbours joined into one
    /// run, appended to `out`; `None` sees everything.
    pub fn seen(&self, view: Option<&View>, out: &mut Vec<(u32, u32)>) {
        out.clear();
        for p in &self.0 {
            let centre = (p.lo + p.hi) / 2.0;
            let radius = (p.hi - p.lo).length() / 2.0;
            if view.is_some_and(|v| !v.sees(centre, radius)) {
                continue;
            }
            match out.last_mut() {
                Some((f, n)) if *f + *n == p.first => *n += p.count,
                _ => out.push((p.first, p.count)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Mat4;

    /// A flat 480 m square of 2 m triangles.
    fn ground() -> (Vec<[f32; 3]>, Vec<u32>) {
        let n = 241;
        let positions = (0..n * n)
            .map(|i| [(i % n) as f32 * 2.0, 0.0, (i / n) as f32 * 2.0])
            .collect();
        let mut indices = Vec::new();
        for r in 0..n - 1 {
            for c in 0..n - 1 {
                let a = (r * n + c) as u32;
                indices.extend([
                    a,
                    a + n as u32,
                    a + 1,
                    a + 1,
                    a + n as u32,
                    a + n as u32 + 1,
                ]);
            }
        }
        (positions, indices)
    }

    #[test]
    fn every_triangle_is_in_one_piece_and_a_near_view_sees_few() {
        let (positions, indices) = ground();
        let (sorted, pieces) = Pieces::sort(&positions, &indices);
        // The same triangles, each once.
        let mut a: Vec<[u32; 3]> = indices.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
        let mut b: Vec<[u32; 3]> = sorted.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
        assert_eq!(pieces.0.len(), 100, "10 x 10 pieces of 48 m");
        let mut all = Vec::new();
        pieces.seen(None, &mut all);
        assert_eq!(all, vec![(0, sorted.len() as u32)]);
        // A street-level camera in a corner, looking along the edge: a few pieces.
        let eye = Vec3::new(5.0, 2.0, 5.0);
        #[allow(deprecated)]
        let vp = Mat4::perspective_rh_gl(0.8, 1.6, 1.0, 120.0)
            * Mat4::look_at_rh(eye, eye + Vec3::new(1.0, -0.1, 0.2), Vec3::Y);
        let mut runs = Vec::new();
        pieces.seen(Some(&View::of(vp)), &mut runs);
        let drawn: u32 = runs.iter().map(|r| r.1).sum();
        assert!(
            drawn * 10 < sorted.len() as u32,
            "{drawn} of {}",
            sorted.len()
        );
        // Every triangle in view is in a drawn run.
        let v = View::of(vp);
        for (t, tri) in sorted.chunks(3).enumerate() {
            let m = tri
                .iter()
                .map(|&i| Vec3::from(positions[i as usize]))
                .sum::<Vec3>()
                / 3.0;
            if v.sees(m, 0.0) {
                let at = t as u32 * 3;
                assert!(
                    runs.iter().any(|(f, n)| at >= *f && at < f + n),
                    "missing {m:?}"
                );
            }
        }
    }
}
