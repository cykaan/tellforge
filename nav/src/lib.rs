// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge walking.
//!
//! - [`NavGrid`]: the ground as a grid of 1 m cells (by default): the height to stand at in each
//!   cell, or nothing where no one can walk (inside or on top of buildings, under trees, too
//!   steep). The factory makes it from the map; the player gets it as a tiny `.rrn` file (which
//!   cells are walkable) and works the heights out from the map itself.
//! - [`Finder`]: the shortest way between two cells (A*), straightened where the way is clear.
//! - [`Crowd`]: walkers that keep choosing somewhere new to go and walk there, following the
//!   ground's height and keeping a little apart.
//!
//! No dependencies, plain arrays, so both players and the factory can use it.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// The ground, cell by cell. Cell `(i, k)` has its centre at
/// `origin + (i, k) * cell` (x, z); `heights[k * w + i]` is NaN where no one can walk.
#[derive(Debug, Clone, PartialEq)]
pub struct NavGrid {
    pub origin: [f32; 2],
    pub cell: f32,
    pub w: usize,
    pub h: usize,
    /// Highest step between two neighbouring cells that a walker takes, metres.
    pub max_step: f32,
    pub heights: Vec<f32>,
}

impl NavGrid {
    pub fn walkable(&self, i: usize) -> bool {
        self.heights.get(i).is_some_and(|h| !h.is_nan())
    }

    /// The cell a point is in, if it is on the grid.
    pub fn cell_of(&self, p: [f32; 2]) -> Option<usize> {
        let i = ((p[0] - self.origin[0]) / self.cell).round();
        let k = ((p[1] - self.origin[1]) / self.cell).round();
        (i >= 0.0 && k >= 0.0 && (i as usize) < self.w && (k as usize) < self.h)
            .then(|| k as usize * self.w + i as usize)
    }

    pub fn centre(&self, i: usize) -> [f32; 2] {
        [
            self.origin[0] + (i % self.w) as f32 * self.cell,
            self.origin[1] + (i / self.w) as f32 * self.cell,
        ]
    }

    /// Ground height at a point, blended from the walkable cells around it that are on the same
    /// level as the cell the point is in (so a roof's edge does not lift the street beside it).
    pub fn height_at(&self, p: [f32; 2]) -> Option<f32> {
        let own = self
            .cell_of(p)
            .map(|i| self.heights[i])
            .filter(|h| !h.is_nan());
        let fx = (p[0] - self.origin[0]) / self.cell;
        let fz = (p[1] - self.origin[1]) / self.cell;
        let (i0, k0) = (fx.floor(), fz.floor());
        let (tx, tz) = (fx - i0, fz - k0);
        let (mut sum, mut weight) = (0.0f32, 0.0f32);
        for (di, dk, wgt) in [
            (0, 0, (1.0 - tx) * (1.0 - tz)),
            (1, 0, tx * (1.0 - tz)),
            (0, 1, (1.0 - tx) * tz),
            (1, 1, tx * tz),
        ] {
            let (i, k) = (i0 as i64 + di, k0 as i64 + dk);
            if i < 0 || k < 0 || i as usize >= self.w || k as usize >= self.h {
                continue;
            }
            let h = self.heights[k as usize * self.w + i as usize];
            let level = own.is_none_or(|o| (h - o).abs() <= self.max_step);
            if !h.is_nan() && wgt > 0.0 && level {
                sum += h * wgt;
                weight += wgt;
            }
        }
        if weight > 0.0 {
            return Some(sum / weight);
        }
        self.cell_of(p)
            .map(|i| self.heights[i])
            .filter(|h| !h.is_nan())
    }

    /// The walkable neighbours of a cell a walker can step to (no cutting corners, no steps
    /// higher than `max_step`), with the distance to each in cells.
    fn neighbours(&self, i: usize, out: &mut Vec<(usize, f32)>) {
        out.clear();
        let (x, z) = ((i % self.w) as i64, (i / self.w) as i64);
        let h = self.heights[i];
        let ok = |x: i64, z: i64| -> Option<usize> {
            if x < 0 || z < 0 || x as usize >= self.w || z as usize >= self.h {
                return None;
            }
            let j = z as usize * self.w + x as usize;
            let hj = self.heights[j];
            (!hj.is_nan() && (hj - h).abs() <= self.max_step).then_some(j)
        };
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if let Some(j) = ok(x + dx, z + dz) {
                out.push((j, 1.0));
            }
        }
        for (dx, dz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if let (Some(j), Some(_), Some(_)) = (ok(x + dx, z + dz), ok(x + dx, z), ok(x, z + dz))
            {
                out.push((j, std::f32::consts::SQRT_2));
            }
        }
    }

    /// No one can stand anywhere in the rectangle from `lo` to `hi` (x, z) any more: something
    /// solid was put there. Gives how many cells it took.
    pub fn block(&mut self, lo: [f32; 2], hi: [f32; 2]) -> usize {
        let cell = |v: f32, o: f32| ((v - o) / self.cell).floor() as i64;
        let (x0, x1) = (cell(lo[0], self.origin[0]), cell(hi[0], self.origin[0]));
        let (z0, z1) = (cell(lo[1], self.origin[1]), cell(hi[1], self.origin[1]));
        let mut n = 0;
        for z in z0.max(0)..=z1.min(self.h as i64 - 1) {
            for x in x0.max(0)..=x1.min(self.w as i64 - 1) {
                let i = z as usize * self.w + x as usize;
                if !self.heights[i].is_nan() {
                    self.heights[i] = f32::NAN;
                    n += 1;
                }
            }
        }
        n
    }

    /// Whether each cell can be walked on, as a list (to give back to `reopen` later).
    pub fn open_cells(&self) -> Vec<bool> {
        (0..self.heights.len()).map(|i| self.walkable(i)).collect()
    }

    /// Opens again the cells in `lo`..`hi` that were walkable in `was` (see `open_cells`) and are
    /// not in any of `still` (x0, z0, x1, z1: what still stands there): each gets the height of
    /// the walkable cells round it. Returns how many were opened.
    pub fn reopen(
        &mut self,
        lo: [f32; 2],
        hi: [f32; 2],
        was: &[bool],
        still: &[[f32; 4]],
    ) -> usize {
        let cell = |v: f32, o: f32| ((v - o) / self.cell).floor() as i64;
        let (x0, x1) = (cell(lo[0], self.origin[0]), cell(hi[0], self.origin[0]));
        let (z0, z1) = (cell(lo[1], self.origin[1]), cell(hi[1], self.origin[1]));
        let mut todo = Vec::new();
        for z in z0.max(0)..=z1.min(self.h as i64 - 1) {
            for x in x0.max(0)..=x1.min(self.w as i64 - 1) {
                let i = z as usize * self.w + x as usize;
                let c = self.centre(i);
                let stands = still
                    .iter()
                    .any(|r| c[0] >= r[0] && c[0] <= r[2] && c[1] >= r[1] && c[1] <= r[3]);
                if self.heights[i].is_nan() && was.get(i) == Some(&true) && !stands {
                    todo.push(i);
                }
            }
        }
        // From the edges inwards: each pass fills the cells next to walkable ones.
        let mut opened = 0;
        for _ in 0..8 {
            let mut set = Vec::new();
            for &i in &todo {
                if !self.heights[i].is_nan() {
                    continue;
                }
                let (x, z) = ((i % self.w) as i64, (i / self.w) as i64);
                let (mut sum, mut n) = (0.0, 0.0);
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= self.w as i64 || nz >= self.h as i64 {
                        continue;
                    }
                    let h = self.heights[nz as usize * self.w + nx as usize];
                    if !h.is_nan() {
                        sum += h;
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    set.push((i, sum / n));
                }
            }
            if set.is_empty() {
                break;
            }
            opened += set.len();
            for (i, h) in set {
                self.heights[i] = h;
            }
        }
        opened
    }

    /// The walkable cell nearest to `p`, looking at most `most` cells away each way.
    pub fn nearest_walkable(&self, p: [f32; 2], most: usize) -> Option<usize> {
        let fx = ((p[0] - self.origin[0]) / self.cell).round() as i64;
        let fz = ((p[1] - self.origin[1]) / self.cell).round() as i64;
        for ring in 0..=most as i64 {
            let mut best: Option<(f32, usize)> = None;
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dz.abs() != ring {
                        continue;
                    }
                    let (x, z) = (fx + dx, fz + dz);
                    if x < 0 || z < 0 || x >= self.w as i64 || z >= self.h as i64 {
                        continue;
                    }
                    let i = z as usize * self.w + x as usize;
                    let d = (dx * dx + dz * dz) as f32;
                    if self.walkable(i) && best.is_none_or(|b| d < b.0) {
                        best = Some((d, i));
                    }
                }
            }
            if let Some((_, i)) = best {
                return Some(i);
            }
        }
        None
    }

    /// How far every cell is from `start` along the ground, metres (infinite where it cannot be
    /// reached).
    pub fn distances(&self, start: usize) -> Vec<f32> {
        let mut d = vec![f32::INFINITY; self.heights.len()];
        if !self.walkable(start) {
            return d;
        }
        d[start] = 0.0;
        let mut heap = BinaryHeap::new();
        heap.push(Reverse((0u32, start)));
        let mut next = Vec::new();
        while let Some(Reverse((k, i))) = heap.pop() {
            if f32::from_bits(k) > d[i] {
                continue;
            }
            self.neighbours(i, &mut next);
            for &(j, c) in &next {
                let nd = d[i] + c * self.cell;
                if nd < d[j] {
                    d[j] = nd;
                    heap.push(Reverse((nd.to_bits(), j)));
                }
            }
        }
        d
    }

    /// True when a walker at `from` can take a small step to `to`: onto a walkable cell, and not up
    /// or down a step too high. From a cell no one should be on (a bad start), any walkable cell.
    pub fn can_step(&self, from: [f32; 2], to: [f32; 2]) -> bool {
        match (self.cell_of(from), self.cell_of(to)) {
            (Some(a), Some(b)) => {
                self.walkable(b)
                    && (!self.walkable(a)
                        || (self.heights[a] - self.heights[b]).abs() <= self.max_step)
            }
            _ => false,
        }
    }

    /// Whether one standing at `a` sees `b`: nothing that cannot be walked on (a house, a wall)
    /// in between. Slopes and steps do not hide.
    pub fn sees(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (d / (self.cell * 0.5)).ceil().max(1.0) as usize;
        (1..n).all(|s| {
            let t = s as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            self.cell_of(p).is_some_and(|c| self.walkable(c))
        })
    }

    /// How far from `a` towards `b` one sees before something hides the way (a house, a wall):
    /// `b` itself if nothing does.
    pub fn sight_to(&self, a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (d / (self.cell * 0.5)).ceil().max(1.0) as usize;
        let mut last = a;
        for s in 1..=n {
            let t = s as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if !self.cell_of(p).is_some_and(|c| self.walkable(c)) {
                return last;
            }
            last = p;
        }
        b
    }

    /// True when a walker can go straight from `a` to `b`: every cell on the way is walkable and
    /// no step between them is too high.
    pub fn line_clear(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let n = (d / (self.cell * 0.25)).ceil().max(1.0) as usize;
        let mut prev: Option<usize> = None;
        for s in 0..=n {
            let t = s as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            // Half a walker's width either side, so straightened ways do not scrape walls.
            let side = [
                -(b[1] - a[1]) / d.max(1e-6) * 0.4,
                (b[0] - a[0]) / d.max(1e-6) * 0.4,
            ];
            for q in [
                p,
                [p[0] + side[0], p[1] + side[1]],
                [p[0] - side[0], p[1] - side[1]],
            ] {
                match self.cell_of(q) {
                    Some(c) if self.walkable(c) => {}
                    _ => return false,
                }
            }
            let c = self.cell_of(p).unwrap();
            if let Some(pc) = prev
                && pc != c
                && (self.heights[pc] - self.heights[c]).abs() > self.max_step
            {
                return false;
            }
            prev = Some(c);
        }
        true
    }
}

/// The grid that covers a set of points with cells of `cell` metres: (origin, w, h).
pub fn layout(positions: &[[f32; 3]], cell: f32) -> ([f32; 2], usize, usize) {
    if positions.is_empty() {
        return ([0.0; 2], 0, 0);
    }
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in positions {
        lo = [lo[0].min(p[0]), lo[1].min(p[2])];
        hi = [hi[0].max(p[0]), hi[1].max(p[2])];
    }
    let (w, h) = (
        ((hi[0] - lo[0]) / cell) as usize + 1,
        ((hi[1] - lo[1]) / cell) as usize + 1,
    );
    ([lo[0] + cell / 2.0, lo[1] + cell / 2.0], w, h)
}

/// Every surface over every cell centre: (cell, height) for each triangle that lies over it
/// (walls, seen edge-on from above, do not count), sorted by cell and then from low to high.
fn surfaces(
    positions: &[[f32; 3]],
    indices: &[u32],
    origin: [f32; 2],
    cell: f32,
    w: usize,
    h: usize,
) -> Vec<(u32, f32)> {
    let mut hits: Vec<(u32, f32)> = Vec::new();
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| positions.get(i as usize).copied().unwrap_or([f32::NAN; 3]));
        let det = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        if det.abs() < 1e-9 || det.is_nan() {
            continue; // seen edge-on from above (a wall) or broken
        }
        let to_cell = |v: f32, o: f32| (v - o) / cell;
        let (x0, x1) = (a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]));
        let (z0, z1) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2]));
        let i0 = to_cell(x0, origin[0]).ceil().max(0.0) as usize;
        let k0 = to_cell(z0, origin[1]).ceil().max(0.0) as usize;
        let i1 = (to_cell(x1, origin[0]).floor() as i64).min(w as i64 - 1);
        let k1 = (to_cell(z1, origin[1]).floor() as i64).min(h as i64 - 1);
        if i1 < 0 || k1 < 0 {
            continue;
        }
        for k in k0..=k1 as usize {
            for i in i0..=i1 as usize {
                let (px, pz) = (origin[0] + i as f32 * cell, origin[1] + k as f32 * cell);
                let u = ((px - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (pz - a[2])) / det;
                let v = ((b[0] - a[0]) * (pz - a[2]) - (px - a[0]) * (b[2] - a[2])) / det;
                const E: f32 = -1e-5;
                if u >= E && v >= E && u + v <= 1.0 - E {
                    hits.push((
                        (k * w + i) as u32,
                        a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]),
                    ));
                }
            }
        }
    }
    hits.sort_unstable_by(|p, q| p.0.cmp(&q.0).then(p.1.total_cmp(&q.1)));
    hits
}

/// Where someone can stand in every cell: the lowest surface (with the kerbs and roads laid on
/// it: surfaces less than 0.6 m apart count as one, the top one) that has `room` metres free over
/// it, so also under a tree; NaN where there is no such floor. The second list says which cells
/// have nothing at all over that floor (open sky). Inside buildings there is such a floor too; the
/// factory's other checks leave those out.
///
/// The factory and the player both work the heights out with this, from the same packed map, so
/// they always agree: that is why the ground file needs no heights.
pub fn floors(
    positions: &[[f32; 3]],
    indices: &[u32],
    origin: [f32; 2],
    cell: f32,
    w: usize,
    h: usize,
    room: f32,
) -> (Vec<f32>, Vec<bool>) {
    let (mut out, mut open) = (vec![f32::NAN; w * h], vec![false; w * h]);
    let hits = surfaces(positions, indices, origin, cell, w, h);
    let mut s = 0;
    while s < hits.len() {
        let c = hits[s].0 as usize;
        let mut e = s;
        while e < hits.len() && hits[e].0 as usize == c {
            e += 1;
        }
        // From the lowest surface up, as a ray going up from below would meet them.
        let mut floor = hits[s].1;
        let mut found = None;
        for &(_, y) in &hits[s + 1..e] {
            if y < floor + 0.005 {
                continue; // the same surface, or laid right on it
            }
            if y - floor < 0.6 {
                floor = y;
            } else {
                found = Some((y - floor >= room).then_some((floor, false)));
                break;
            }
        }
        if let Some((y, sky)) = found.unwrap_or(Some((floor, true))) {
            out[c] = y;
            open[c] = sky;
        }
        s = e;
    }
    (out, open)
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Seconds until two discs `body` apart at the centres touch, each keeping its velocity; 0 if
/// they already overlap and are getting closer, `f32::MAX` if they never touch.
fn time_to_touch(p: [f32; 2], v: [f32; 2], q: [f32; 2], u: [f32; 2], body: f32) -> f32 {
    let (dx, dz) = (q[0] - p[0], q[1] - p[1]);
    let (wx, wz) = (v[0] - u[0], v[1] - u[1]);
    let closing = dx * wx + dz * wz; // > 0: getting closer
    let c = dx * dx + dz * dz - body * body;
    if c < 0.0 {
        return if closing > 0.0 { 0.0 } else { f32::MAX };
    }
    let a = wx * wx + wz * wz;
    let disc = closing * closing - a * c;
    if closing <= 0.0 || disc < 0.0 || a < 1e-9 {
        return f32::MAX;
    }
    (closing - disc.sqrt()) / a
}

/// Walkers sorted into 3 m squares, to find who is near whom quickly.
struct Buckets(HashMap<(i32, i32), Vec<usize>>);

impl Buckets {
    const SIZE: f32 = 3.0;

    fn new(walkers: &[Walker]) -> Buckets {
        let mut m: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, w) in walkers.iter().enumerate() {
            m.entry(Self::key(w.pos)).or_default().push(i);
        }
        Buckets(m)
    }

    fn key(p: [f32; 2]) -> (i32, i32) {
        (
            (p[0] / Self::SIZE).floor() as i32,
            (p[1] / Self::SIZE).floor() as i32,
        )
    }

    /// Everyone in the 3 x 3 squares around `p` (so everyone within 3 m, and some further).
    fn around(&self, p: [f32; 2]) -> impl Iterator<Item = usize> + '_ {
        let (x, z) = Self::key(p);
        (-1..=1)
            .flat_map(move |dz| (-1..=1).filter_map(move |dx| self.0.get(&(x + dx, z + dz))))
            .flatten()
            .copied()
    }
}

const MAGIC: &[u8; 4] = b"RRN2";

/// Head room a walker needs over its floor, metres.
pub const ROOM: f32 = 1.9;

/// `.rrn` layout (little-endian): `RRN2`, f32 origin x, origin z, cell, max step, u32 w, h, then
/// one bit per cell: can someone walk there. Heights are not stored: the player works them out
/// from the map with [`floors`], exactly as the factory did, so the file is tiny.
pub fn encode(g: &NavGrid) -> Vec<u8> {
    let mut o = MAGIC.to_vec();
    for f in [g.origin[0], g.origin[1], g.cell, g.max_step] {
        o.extend_from_slice(&f.to_le_bytes());
    }
    o.extend_from_slice(&(g.w as u32).to_le_bytes());
    o.extend_from_slice(&(g.h as u32).to_le_bytes());
    let mut bits = vec![0u8; g.heights.len().div_ceil(8)];
    for (i, h) in g.heights.iter().enumerate() {
        if !h.is_nan() {
            bits[i / 8] |= 1 << (i % 8);
        }
    }
    o.extend_from_slice(&bits);
    o
}

/// Reads a `.rrn` file; the heights come from the map it was made for (its positions and
/// triangles, as the player has them).
pub fn decode(b: &[u8], positions: &[[f32; 3]], indices: &[u32]) -> Result<NavGrid, String> {
    let cut = || "ground file (.rrn) is cut short".to_string();
    if b.get(..4) != Some(MAGIC) {
        return Err("not a Tellforge ground file (.rrn)".into());
    }
    let f = |i: usize| -> Result<f32, String> {
        Ok(f32::from_le_bytes(
            b.get(i..i + 4).ok_or_else(cut)?.try_into().unwrap(),
        ))
    };
    let u = |i: usize| -> Result<usize, String> {
        Ok(u32::from_le_bytes(b.get(i..i + 4).ok_or_else(cut)?.try_into().unwrap()) as usize)
    };
    let (origin, cell, max_step) = ([f(4)?, f(8)?], f(12)?, f(16)?);
    let (w, h) = (u(20)?, u(24)?);
    let n = w
        .checked_mul(h)
        .filter(|n| *n <= 1 << 28)
        .ok_or("ground file is too large")?;
    if cell.is_nan() || cell <= 0.0 {
        return Err("ground file has a bad cell size".into());
    }
    let bits = b.get(28..28 + n.div_ceil(8)).ok_or_else(cut)?;
    let mut heights = floors(positions, indices, origin, cell, w, h, ROOM).0;
    for (i, hgt) in heights.iter_mut().enumerate() {
        if bits[i / 8] & (1 << (i % 8)) == 0 {
            *hgt = f32::NAN;
        }
    }
    Ok(NavGrid {
        origin,
        cell,
        w,
        h,
        max_step,
        heights,
    })
}

/// Finds ways across a grid (A*). Keeps its working memory between searches.
#[derive(Default)]
pub struct Finder {
    cost: Vec<f32>,
    from: Vec<u32>,
    seen: Vec<u32>,
    round: u32,
    open: BinaryHeap<(Reverse<u32>, u32)>,
    near: Vec<(usize, f32)>,
    /// The search under way (`begin`): from where, to where.
    asked: (usize, usize),
}

/// How a search done a little at a time stands (`Finder::go_on`).
#[derive(Debug, Clone, PartialEq)]
pub enum Search {
    /// Not done yet: go on next frame.
    Going,
    /// The cells of the way, both ends included.
    Found(Vec<usize>),
    /// There is no way.
    Nowhere,
}

impl Finder {
    /// Which stretch of joined-up ground each cell is in (0: none can stand there): between two
    /// stretches there is no way.
    pub fn areas(&mut self, g: &NavGrid) -> Vec<u32> {
        let mut area = vec![0u32; g.heights.len()];
        let (mut n, mut open) = (0, Vec::new());
        for first in 0..area.len() {
            if area[first] != 0 || !g.walkable(first) {
                continue;
            }
            n += 1;
            area[first] = n;
            open.push(first);
            while let Some(i) = open.pop() {
                g.neighbours(i, &mut self.near);
                for &(j, _) in &self.near {
                    if area[j] == 0 {
                        area[j] = n;
                        open.push(j);
                    }
                }
            }
        }
        area
    }

    /// The cells from `start` to `goal`, both included, or `None` when there is no way within
    /// `limit` looked-at cells.
    pub fn path(
        &mut self,
        g: &NavGrid,
        start: usize,
        goal: usize,
        limit: usize,
    ) -> Option<Vec<usize>> {
        if !self.begin(g, start, goal) {
            return None;
        }
        let mut nodes = limit;
        match self.go_on(g, &mut nodes) {
            Search::Found(way) => Some(way),
            _ => None,
        }
    }

    /// Starts a search to be done a little at a time (`go_on`), so that a long one does not hold
    /// up a frame. Gives false when an end cannot be stood on. Another search with this finder
    /// ends this one.
    pub fn begin(&mut self, g: &NavGrid, start: usize, goal: usize) -> bool {
        if !g.walkable(start) || !g.walkable(goal) {
            return false;
        }
        let n = g.heights.len();
        if self.cost.len() != n {
            self.cost = vec![0.0; n];
            self.from = vec![0; n];
            self.seen = vec![0; n];
            self.round = 0;
        }
        self.round = self.round.wrapping_add(1);
        if self.round == 0 {
            self.seen.fill(0);
            self.round = 1;
        }
        self.asked = (start, goal);
        self.open.clear();
        self.cost[start] = 0.0;
        self.from[start] = start as u32;
        self.seen[start] = self.round;
        // Non-negative f32s sort the same as their bits. (The first is taken first whatever its guess.)
        self.open.push((Reverse(0), start as u32));
        true
    }

    /// Goes on with the search begun, looking at `nodes` cells at most, and takes those looked at
    /// off `nodes`.
    pub fn go_on(&mut self, g: &NavGrid, nodes: &mut usize) -> Search {
        let (start, goal) = self.asked;
        let (gx, gz) = ((goal % g.w) as f32, (goal / g.w) as f32);
        let guess = |i: usize| {
            let (dx, dz) = (((i % g.w) as f32 - gx).abs(), ((i / g.w) as f32 - gz).abs());
            dx.max(dz) + (std::f32::consts::SQRT_2 - 1.0) * dx.min(dz)
        };
        loop {
            // Asked before taking one: what is left waits for the next call.
            if *nodes == 0 && !self.open.is_empty() {
                return Search::Going;
            }
            let Some((_, i)) = self.open.pop() else {
                return Search::Nowhere;
            };
            let i = i as usize;
            if i == goal {
                let mut way = vec![goal];
                let mut c = goal;
                while c != start {
                    c = self.from[c] as usize;
                    way.push(c);
                }
                way.reverse();
                return Search::Found(way);
            }
            *nodes -= 1;
            let mut near = std::mem::take(&mut self.near);
            g.neighbours(i, &mut near);
            for &(j, d) in &near {
                let c = self.cost[i] + d;
                if self.seen[j] != self.round || c < self.cost[j] {
                    self.seen[j] = self.round;
                    self.cost[j] = c;
                    self.from[j] = i as u32;
                    self.open
                        .push((Reverse((c + guess(j)).to_bits()), j as u32));
                }
            }
            self.near = near;
        }
    }
}

/// Turns a way of cells into a few straight legs: from each corner, goes as far as the way stays
/// clear.
pub fn straighten(g: &NavGrid, cells: &[usize]) -> Vec<[f32; 2]> {
    let pts: Vec<[f32; 2]> = cells.iter().map(|&c| g.centre(c)).collect();
    if pts.len() <= 2 {
        return pts;
    }
    let mut out = vec![pts[0]];
    let mut a = 0;
    while a < pts.len() - 1 {
        let mut b = a + 1;
        // Furthest point still in straight sight (checked from far to near, in jumps).
        let mut far = pts.len() - 1;
        while far > b {
            if g.line_clear(pts[a], pts[far]) {
                b = far;
                break;
            }
            far = b + (far - b) / 2;
        }
        while b + 1 < pts.len() && g.line_clear(pts[a], pts[b + 1]) {
            b += 1;
        }
        out.push(pts[b]);
        a = b;
    }
    out
}

/// One walker of a [`Crowd`].
#[derive(Debug, Clone)]
pub struct Walker {
    /// Where it is (x, z) and the ground height there.
    pub pos: [f32; 2],
    pub y: f32,
    /// Which way it faces: the angle from +z towards +x, radians.
    pub yaw: f32,
    /// Where in its step cycle it is, 0 to 1, so walkers do not all step together.
    pub phase: f32,
    way: Vec<[f32; 2]>,
    next: usize,
    /// How it moved in the last step, metres per second (x, z): what the others expect it to do.
    vel: [f32; 2],
}

impl Walker {
    /// The rest of the way it is walking: the corners still ahead of it.
    pub fn way_ahead(&self) -> &[[f32; 2]] {
        self.way.get(self.next..).unwrap_or(&[])
    }

    /// Puts it somewhere else at once (out of ground that was taken away under it); it picks a
    /// new way from there.
    pub fn put(&mut self, pos: [f32; 2], y: f32) {
        self.pos = pos;
        self.y = y;
        self.way.clear();
        self.next = 0;
        self.vel = [0.0; 2];
    }
}

pub struct Crowd {
    pub walkers: Vec<Walker>,
    /// Walking speed, metres per second (match the walk animation so feet do not slide).
    pub speed: f32,
    /// How far away a new place to go is picked, metres.
    pub range: f32,
    /// Look ahead and steer round each other (on by default); off, walkers only step aside once
    /// they touch.
    pub avoid: bool,
    /// Others the walkers make way for, though they are not walkers themselves (the player's
    /// character): where each is and how it moves (x, z each). Set before each step.
    pub guests: Vec<([f32; 2], [f32; 2])>,
    /// How many walkers (the first ones) come after `prey` once it is within `SIGHT`; they run at
    /// `chase_speed` and do not make way for it.
    pub chasers: usize,
    pub chase_speed: f32,
    /// Where the one the chasers come after is (x, z). Set before each step.
    pub prey: Option<[f32; 2]>,
    /// Seconds until each chaser looks for the way to the prey again, whether it is after it, and
    /// seconds it keeps still after a catch.
    hunt: Vec<(f32, bool, f32)>,
    /// Where each chaser last knew the prey to be, and how many seconds ago (it saw it, or was
    /// told by one that did).
    known: Vec<Option<([f32; 2], f32)>>,
    /// Where the prey was a step ago, and how it moves (x, z, metres per second).
    prey_was: Option<[f32; 2]>,
    prey_vel: [f32; 2],
    /// Seconds each chaser still lies in wait where it lost the prey (standing still, watching).
    waiting: Vec<f32>,
    /// Walkers knocked down: seconds till they walk again, and how they slide meanwhile (velocity,
    /// seconds).
    down: Vec<(f32, [f32; 2], f32)>,
    finder: Finder,
    /// Where the walkers go next is found by a finder of its own, a little each step, for one
    /// walker at a time: which, how many places it has tried, and the cells still to look at for
    /// this one (`None` in the middle: no search begun).
    planner: Finder,
    planning: Option<(usize, u32, Option<usize>)>,
    /// Stepped before: at the very first step everyone finds a way at once.
    begun: bool,
    seed: u64,
    turn: usize,
}

/// What a chaser is about (see `Crowd::chaser_view`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChaserView {
    pub hunting: bool,
    pub known: Option<([f32; 2], f32)>,
    pub waiting: f32,
    pub down: bool,
}

/// Chasers come after their prey when it is this near (metres); farther away they walk about.
pub const SIGHT: f32 = 30.0;
/// A chaser knocked down keeps away this much longer after it gets up, seconds: knocking one
/// down buys time.
pub const KNOCKED_REST: f32 = 2.5;
/// Chasers look for the way to their prey this often (seconds; a little more, so they spread).
const HUNT_EVERY: f32 = 0.5;
/// How many cells the walkers' searches for a new place look at in one step, at most (a fraction
/// of a millisecond): a long search goes on in the next steps, so no frame waits for it.
const PLAN_NODES: usize = 2_000;
/// The same for the chasers' (who must not wait long: the prey runs on).
const CHASE_NODES: usize = 4_000;
/// A chaser that loses sight of its prey goes where it was last seen and looks round there; after
/// this long there (seconds) without seeing it again it gives up.
pub const MEMORY: f32 = 8.0;
/// A chaser that sees the prey tells the others this near it (metres) where it is.
pub const CALLS: f32 = 18.0;
/// A chaser that gives up searching lies in wait there this long (seconds) before it walks on.
pub const WAITS: f32 = 6.0;
/// With this many after the prey or more, those farthest from it run on ahead of where it is
/// going (this many seconds ahead) to cut it off, rather than come up behind it.
const CUT_OFF_FROM: usize = 3;
const CUT_OFF: f32 = 3.0;
/// Farther than this from their prey (metres), chasers come at it from different sides, each
/// aiming this far to one side of it ...
const FLANK_FROM: f32 = 7.0;
const FLANK: f32 = 4.0;
/// ... and at where it will be by the time they get there, at most this many seconds ahead.
const LEAD: f32 = 1.2;

/// Walkers keep this far (metres, centre to centre) from a guest when they can see it coming...
const GUEST_BERTH: f32 = 1.2;
/// ... and are pushed apart from it only when nearer than this (less than a body: someone who runs
/// into a walker still touches it).
const GUEST_GAP: f32 = 0.6;

impl Crowd {
    /// Walkers at the given places (each moved to the nearest cell it can stand on).
    pub fn new(g: &NavGrid, starts: &[[f32; 2]], speed: f32, seed: u64) -> Crowd {
        let mut c = Crowd {
            walkers: Vec::new(),
            speed,
            range: 50.0,
            avoid: true,
            guests: Vec::new(),
            chasers: 0,
            chase_speed: speed * 1.9,
            prey: None,
            hunt: Vec::new(),
            known: Vec::new(),
            prey_was: None,
            prey_vel: [0.0; 2],
            waiting: Vec::new(),
            down: Vec::new(),
            finder: Finder::default(),
            planner: Finder::default(),
            planning: None,
            begun: false,
            seed: seed | 1,
            turn: 0,
        };
        for &s in starts {
            let p = c.snap(g, s).unwrap_or(s);
            let (phase, yaw) = (c.rand(), c.rand() * std::f32::consts::TAU);
            c.walkers.push(Walker {
                pos: p,
                y: g.height_at(p).unwrap_or(0.0),
                yaw,
                phase,
                way: Vec::new(),
                next: 0,
                vel: [0.0; 2],
            });
        }
        c
    }

    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// The nearest cell centre someone can stand on, looking up to 5 cells around.
    fn snap(&self, g: &NavGrid, p: [f32; 2]) -> Option<[f32; 2]> {
        let c = g.cell_of(p)?;
        if g.walkable(c) {
            return Some(p);
        }
        let (x, z) = ((c % g.w) as i64, (c / g.w) as i64);
        let mut best: Option<(i64, usize)> = None;
        for dz in -5..=5 {
            for dx in -5..=5 {
                let (i, k) = (x + dx, z + dz);
                if i >= 0 && k >= 0 && (i as usize) < g.w && (k as usize) < g.h {
                    let j = k as usize * g.w + i as usize;
                    let d = dx * dx + dz * dz;
                    if g.walkable(j) && best.is_none_or(|b| d < b.0) {
                        best = Some((d, j));
                    }
                }
            }
        }
        best.map(|b| g.centre(b.1))
    }

    /// Moves every walker `dt` seconds on. Walkers with nowhere to go pick a new place (a few
    /// searches per call, so a big crowd does not stall a frame).
    pub fn step(&mut self, g: &NavGrid, dt: f32) {
        // A slow frame (a hitch on a phone) makes the walkers slower for a moment, not jump ahead.
        let dt = dt.clamp(0.0, 0.1);
        let n = self.walkers.len();
        self.chase(g, dt);
        // (All at the start, before anything is seen to move; then only so many cells a step.)
        let mut nodes = if self.begun { PLAN_NODES } else { usize::MAX };
        self.begun = true;
        let mut tries = 0;
        for _ in 0..n {
            if nodes == 0 || tries >= 24 {
                break;
            }
            let i = match self.planning {
                Some((i, ..)) if i < n => i,
                _ => {
                    self.turn = (self.turn + 1) % n;
                    self.turn
                }
            };
            let resting = self.hunt.get(i).is_some_and(|h| h.2 > 0.0)
                || self.is_down(i)
                || self.waiting.get(i).is_some_and(|w| *w > 0.0);
            if self.walkers[i].next >= self.walkers[i].way.len() && !self.hunting(i) && !resting {
                tries += 1;
                self.plan(g, i, &mut nodes);
            } else {
                self.planning = None;
            }
        }

        // Who is near whom (where everyone was at the start of this step).
        let near = Buckets::new(&self.walkers);
        let mut moves = Vec::with_capacity(n);
        for i in 0..n {
            // Knocked down: it slides a little, then lies still till it gets up.
            if let Some(&(_, slide, t)) = self.down.get(i).filter(|d| d.0 > 0.0) {
                // Only as long as the slide lasts, even within this step.
                let k = if dt > 0.0 {
                    (t.max(0.0) / dt).min(1.0)
                } else {
                    0.0
                };
                moves.push([slide[0] * k, slide[1] * k]);
                continue;
            }
            let hunting = self.hunting(i);
            let speed = if hunting {
                self.chase_speed
            } else {
                self.speed
            };
            let w = &mut self.walkers[i];
            // Way points reached (or as good as) are passed.
            while w.next < w.way.len() && dist(w.pos, w.way[w.next]) < 0.3 {
                w.next += 1;
            }
            let wish = match w.way.get(w.next) {
                Some(t) => {
                    let (dx, dz) = (t[0] - w.pos[0], t[1] - w.pos[1]);
                    let d = (dx * dx + dz * dz).sqrt().max(1e-6);
                    let v = speed.min(d / dt.max(1e-4));
                    [dx / d * v, dz / d * v]
                }
                None => [0.0, 0.0],
            };
            let v = if self.avoid {
                self.steer(g, i, wish, &near, !hunting)
            } else {
                wish
            };
            moves.push(v);
        }
        for (w, v) in self.walkers.iter_mut().zip(moves) {
            let to = [w.pos[0] + v[0] * dt, w.pos[1] + v[1] * dt];
            // Never onto a cell no one can walk on or up a step too high (steering round others
            // can take a walker off its line): stop and find a new way instead.
            // (A body thrown fast goes far in a step: all the way must be clear, not a wall
            // jumped over.)
            let far = (v[0] * dt).hypot(v[1] * dt) > g.cell * 0.5;
            if !g.can_step(w.pos, to) || (far && !g.line_clear(w.pos, to)) {
                w.way.clear();
                w.next = 0;
                w.vel = [0.0; 2];
                continue;
            }
            w.pos = to;
            w.vel = v;
            let fast = v[0] * v[0] + v[1] * v[1] > (0.2 * self.speed).powi(2);
            if fast {
                // Turn smoothly, the short way round.
                let want = v[0].atan2(v[1]);
                let mut diff = (want - w.yaw).rem_euclid(std::f32::consts::TAU);
                if diff > std::f32::consts::PI {
                    diff -= std::f32::consts::TAU;
                }
                let most = 5.0 * dt;
                w.yaw += diff.clamp(-most, most);
            }
        }
        for d in &mut self.down {
            d.0 -= dt;
            d.2 -= dt;
        }
        self.keep_apart(g);
        for w in &mut self.walkers {
            if let Some(y) = g.height_at(w.pos) {
                w.y = y;
            }
        }
    }

    /// The velocity walker `i` takes: of a few directions (up to 90° either side of where it
    /// wants to go) and speeds, the one that best balances keeping to its wish against bumping
    /// into someone soon. Others are expected to keep going as they did in the last step. Only
    /// velocities that keep it on walkable ground for the next half second count.
    /// A chaser (`polite` false) does not make way for the guests: it is after one of them.
    fn steer(
        &self,
        g: &NavGrid,
        i: usize,
        wish: [f32; 2],
        near: &Buckets,
        polite: bool,
    ) -> [f32; 2] {
        const BODY: f32 = 0.75; // two walkers' half-widths together, metres
        const AHEAD: f32 = 3.0; // seconds looked ahead
        let w = &self.walkers[i];
        let wish_speed = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
        if wish_speed < 1e-4 {
            return [0.0; 2];
        }
        let others: Vec<usize> = near
            .around(w.pos)
            .filter(|&j| j != i && dist(self.walkers[j].pos, w.pos) < 8.0)
            .collect();
        let guests: Vec<&([f32; 2], [f32; 2])> = self
            .guests
            .iter()
            .filter(|g| polite && dist(g.0, w.pos) < 10.0)
            .collect();
        if others.is_empty() && guests.is_empty() {
            return wish;
        }
        let touch = |v: [f32; 2]| {
            let mut soonest = f32::MAX;
            for &j in &others {
                let o = &self.walkers[j];
                soonest = soonest.min(time_to_touch(w.pos, v, o.pos, o.vel, BODY));
            }
            for g in &guests {
                soonest = soonest.min(time_to_touch(w.pos, v, g.0, g.1, GUEST_BERTH));
            }
            soonest
        };
        let base = wish[0].atan2(wish[1]);
        let mut best = ([0.0f32; 2], f32::MAX);
        for turn in [0.0f32, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05, 1.57, -1.57] {
            for pace in [1.0f32, 0.6, 0.3] {
                let (a, sp) = (base + turn, wish_speed * pace);
                let v = [a.sin() * sp, a.cos() * sp];
                if !g.can_step(w.pos, [w.pos[0] + v[0] * 0.5, w.pos[1] + v[1] * 0.5]) {
                    continue;
                }
                let soonest = touch(v);
                let off = ((v[0] - wish[0]).powi(2) + (v[1] - wish[1]).powi(2)).sqrt() / wish_speed;
                // Passing on the right is a little cheaper, so two walkers face to face agree.
                let side = if turn > 0.0 { 0.05 } else { 0.0 };
                let danger = if soonest < AHEAD {
                    1.5 / soonest.max(0.05) - 1.5 / AHEAD
                } else {
                    0.0
                };
                let cost = off + side + danger;
                if cost < best.1 {
                    best = (v, cost);
                }
            }
        }
        // Standing still is the last resort.
        let still = touch([0.0; 2]);
        let still_cost = 1.0
            + if still < AHEAD {
                1.5 / still.max(0.05) - 1.5 / AHEAD
            } else {
                0.0
            };
        if still_cost < best.1 {
            [0.0; 2]
        } else {
            best.0
        }
    }

    /// Chasers within `radius` of `at` stop for `secs` seconds (after catching someone there), so
    /// one catch is not followed by another straight away.
    pub fn calm(&mut self, at: [f32; 2], radius: f32, secs: f32) {
        for i in 0..self.chasers.min(self.walkers.len()).min(self.hunt.len()) {
            if dist(self.walkers[i].pos, at) < radius {
                self.hunt[i] = (secs, false, secs);
                self.walkers[i].way.clear();
                self.walkers[i].next = 0;
            }
        }
    }

    /// Walker `i` is knocked down, pushed `push` metres along `way` (length 1) over a moment, and
    /// lies `secs` seconds before it walks again (a chaser stops coming meanwhile, and
    /// `KNOCKED_REST` seconds after).
    pub fn knock(&mut self, i: usize, way: [f32; 2], push: f32, secs: f32) {
        self.knock_over(i, way, push, 0.3, secs);
    }

    /// As `knock`, the push taking `slide` seconds (a walker thrown through the air goes on as
    /// long as it flies).
    pub fn knock_over(&mut self, i: usize, way: [f32; 2], push: f32, slide: f32, secs: f32) {
        if i >= self.walkers.len() {
            return;
        }
        let slide_secs = slide.max(0.05);
        if self.down.len() < self.walkers.len() {
            self.down.resize(self.walkers.len(), (0.0, [0.0; 2], 0.0));
        }
        let v = push / slide_secs;
        self.down[i] = (secs, [way[0] * v, way[1] * v], slide_secs);
        self.walkers[i].way.clear();
        self.walkers[i].next = 0;
        if let Some(h) = self.hunt.get_mut(i) {
            *h = (secs + KNOCKED_REST, false, secs + KNOCKED_REST);
        }
    }

    /// Puts walker `i` at `at` (on the nearest cell someone can stand on), to walk on from there.
    pub fn put(&mut self, g: &NavGrid, i: usize, at: [f32; 2]) {
        let Some(p) = self.snap(g, at) else {
            return;
        };
        if let Some(w) = self.walkers.get_mut(i) {
            w.pos = p;
            w.y = g.height_at(p).unwrap_or(w.y);
            w.way.clear();
            w.next = 0;
        }
    }

    /// Whether walker `i` is down just now.
    pub fn is_down(&self, i: usize) -> bool {
        self.down.get(i).is_some_and(|d| d.0 > 0.0)
    }

    /// Puts the walkers farthest from `from` first, so the chasers (the first ones) start far
    /// from whoever they will chase.
    pub fn far_first(&mut self, from: [f32; 2]) {
        self.walkers
            .sort_by(|a, b| dist(b.pos, from).total_cmp(&dist(a.pos, from)));
        self.down.clear();
    }

    /// How alert chaser `i` is: 2 it sees the prey (or did within the last second), 1 it comes to
    /// look (heard something, or lost sight of it), 0 neither.
    pub fn alert(&self, i: usize) -> u8 {
        if !self.hunting(i) {
            return 0;
        }
        match self.known.get(i).copied().flatten() {
            Some((_, age)) if age < 1.0 => 2,
            _ => 1,
        }
    }

    /// What chaser `i` is about, for a look inside (the players' debug view): after the prey or
    /// not, where it last knew the prey to be and how many seconds ago, and how long it still
    /// lies in wait. None for one that is not a chaser.
    pub fn chaser_view(&self, i: usize) -> Option<ChaserView> {
        (i < self.chasers.min(self.walkers.len())).then(|| ChaserView {
            hunting: self.hunting(i),
            known: self.known.get(i).copied().flatten(),
            waiting: self.waiting.get(i).copied().unwrap_or(0.0).max(0.0),
            down: self.is_down(i),
        })
    }

    /// Whether walker `i` is after the prey just now.
    pub fn hunting(&self, i: usize) -> bool {
        self.hunt.get(i).is_some_and(|h| h.1)
    }

    /// The chasers after the prey. One sees it when it is within `SIGHT` with nothing in between
    /// (behind a house it is hidden); it calls to the other chasers within `CALLS`. Each finds the
    /// way, now and then, to where it knows the prey is: a little ahead of it if it runs, and from
    /// a side of its own when several come. One that lost sight of it goes where it was last
    /// known and looks round there; after `MEMORY` seconds without news it walks about again.
    fn chase(&mut self, g: &NavGrid, dt: f32) {
        let n = self.chasers.min(self.walkers.len());
        self.hunt.resize(n, (0.0, false, 0.0));
        self.known.resize(n, None);
        self.waiting.resize(n, 0.0);
        for w in &mut self.waiting {
            *w = (*w - dt).max(0.0);
        }
        let Some(prey) = self.prey else {
            self.hunt.iter_mut().for_each(|h| h.1 = false);
            self.known.iter_mut().for_each(|k| *k = None);
            self.prey_was = None;
            return;
        };
        if let Some(was) = self.prey_was
            && dt > 0.0
        {
            let v = [(prey[0] - was[0]) / dt, (prey[1] - was[1]) / dt];
            // Smoothed: one jump (a teleport, a frame late) is not a run.
            let k = (dt * 6.0).min(1.0);
            self.prey_vel = [
                self.prey_vel[0] + (v[0].clamp(-12.0, 12.0) - self.prey_vel[0]) * k,
                self.prey_vel[1] + (v[1].clamp(-12.0, 12.0) - self.prey_vel[1]) * k,
            ];
        }
        self.prey_was = Some(prey);
        // Time counts from when it gets there (a quarter as fast on the way: a place it cannot
        // reach is given up too, in the end).
        for (i, k) in self.known.iter_mut().enumerate() {
            if let Some(k) = k {
                let there = dist(self.walkers[i].pos, k.0) < 3.0;
                k.1 += if there { dt } else { dt * 0.25 };
            }
        }
        // Each looks now and then (not all at once): whether it sees the prey.
        let mut looks = vec![false; n];
        let mut calls = Vec::new();
        for i in 0..n {
            let here = self.walkers[i].pos;
            if self.hunt[i].2 > 0.0 {
                self.hunt[i].2 -= dt;
                continue;
            }
            self.hunt[i].0 -= dt;
            if self.hunt[i].0 > 0.0 {
                continue;
            }
            self.hunt[i].0 = HUNT_EVERY * (1.0 + 0.4 * self.rand());
            looks[i] = true;
            if dist(here, prey) <= SIGHT && g.sees(here, prey) {
                self.known[i] = Some((prey, 0.0));
                calls.push(here);
            }
        }
        // Those who see it call to the others near them.
        for c in calls {
            for j in 0..n {
                let fresh = self.known[j].is_some_and(|k| k.1 == 0.0);
                if !fresh && self.hunt[j].2 <= 0.0 && dist(self.walkers[j].pos, c) < CALLS {
                    self.known[j] = Some((prey, 0.0));
                    looks[j] = true;
                }
            }
        }
        // Who is after it, nearest first: with enough of them the farthest cut it off.
        let mut after: Vec<(f32, usize)> = (0..n)
            .filter(|&i| self.hunt[i].2 <= 0.0 && self.known[i].is_some_and(|k| k.1 <= MEMORY))
            .map(|i| (dist(self.walkers[i].pos, prey), i))
            .collect();
        after.sort_by(|a, b| a.0.total_cmp(&b.0));
        let cutters: Vec<usize> = if after.len() >= CUT_OFF_FROM {
            after[CUT_OFF_FROM - 1..].iter().map(|a| a.1).collect()
        } else {
            Vec::new()
        };
        let running = self.prey_vel[0].hypot(self.prey_vel[1]) > 1.5;
        // Each after it takes a side of its own: the order they come in.
        let mut side = 0usize;
        // Their searches share this many cells a step; those left over look again next step.
        let mut nodes = CHASE_NODES;
        for i in 0..n {
            if self.hunt[i].2 > 0.0 {
                continue;
            }
            let known = self.known[i].filter(|k| k.1 <= MEMORY);
            let Some((at, age)) = known else {
                self.known[i] = None;
                if self.hunt[i].1 {
                    // Given up: it lies in wait where it is a while, watching.
                    self.hunt[i].1 = false;
                    self.walkers[i].way.clear();
                    self.walkers[i].next = 0;
                    self.waiting[i] = WAITS;
                }
                continue;
            };
            self.waiting[i] = 0.0;
            side += 1;
            self.hunt[i].1 = true;
            if !looks[i] {
                continue;
            }
            let here = self.walkers[i].pos;
            let arrived = self.walkers[i].next >= self.walkers[i].way.len();
            let goal = if age == 0.0 && running && cutters.contains(&i) {
                // Ahead of where it runs, to meet it there.
                [
                    at[0] + self.prey_vel[0] * CUT_OFF,
                    at[1] + self.prey_vel[1] * CUT_OFF,
                ]
            } else if age == 0.0 {
                let d = dist(here, at);
                // Where it will be when this one gets there.
                let t = (d / self.chase_speed.max(0.1)).min(LEAD);
                let ahead = [at[0] + self.prey_vel[0] * t, at[1] + self.prey_vel[1] * t];
                if d > FLANK_FROM {
                    // From a side: the first straight on, the next to the left, then the right.
                    let turn = match side % 3 {
                        1 => 0.0,
                        2 => 1.0,
                        _ => -1.0,
                    };
                    let (ux, uz) = ((here[0] - at[0]) / d, (here[1] - at[1]) / d);
                    [ahead[0] - uz * turn * FLANK, ahead[1] + ux * turn * FLANK]
                } else {
                    ahead
                }
            } else if dist(here, at) > 2.0 && !arrived {
                // On its way to where it was last known.
                continue;
            } else if dist(here, at) > 2.0 {
                at
            } else if arrived {
                // There, and not seen: it looks round about.
                let a = self.rand() * std::f32::consts::TAU;
                let r = 2.0 + 5.0 * self.rand();
                [at[0] + a.sin() * r, at[1] + a.cos() * r]
            } else {
                continue;
            };
            if nodes == 0 {
                self.hunt[i].0 = 0.0;
                continue;
            }
            let goal = self.snap(g, goal).unwrap_or(at);
            nodes = nodes.saturating_sub(self.go(g, i, goal));
        }
    }

    /// A noise at `at` heard `reach` metres off (a shot, a crash, running feet): every chaser
    /// within reach, not resting, comes to look, as if it had seen the prey there just now.
    pub fn noise(&mut self, at: [f32; 2], reach: f32) {
        let n = self.chasers.min(self.walkers.len());
        self.hunt.resize(n, (0.0, false, 0.0));
        self.known.resize(n, None);
        self.waiting.resize(n, 0.0);
        for i in 0..n {
            if self.hunt[i].2 > 0.0 || dist(self.walkers[i].pos, at) > reach {
                continue;
            }
            let fresher = self.known[i].is_some_and(|k| k.1 == 0.0);
            if !fresher {
                // Heard, not seen: it comes to where the noise was, and looks round there.
                // (Known a second ago: it comes to look, it has not seen it.)
                self.known[i] = Some((at, 1.0));
                self.hunt[i].0 = 0.0;
                self.waiting[i] = 0.0;
                self.walkers[i].way.clear();
                self.walkers[i].next = 0;
            }
        }
    }

    /// Chaser `i` sets off for `goal`: straight when nothing is in between, else along the ways.
    /// Gives how many cells it looked at.
    fn go(&mut self, g: &NavGrid, i: usize, goal: [f32; 2]) -> usize {
        let mut looked = 0;
        let here = self.walkers[i].pos;
        if g.line_clear(here, goal) {
            self.walkers[i].way = vec![goal];
        } else {
            let (Some(start), Some(end)) = (
                g.cell_of(here).filter(|c| g.walkable(*c)),
                g.cell_of(goal).filter(|c| g.walkable(*c)),
            ) else {
                return looked;
            };
            let limit = ((SIGHT * 1.5 / g.cell) as usize).pow(2) * 2;
            let mut nodes = limit;
            self.finder.begin(g, start, end);
            let got = self.finder.go_on(g, &mut nodes);
            looked = limit - nodes;
            let Search::Found(cells) = got else {
                return looked;
            };
            let mut way = straighten(g, &cells);
            way.push(goal);
            self.walkers[i].way = way;
        }
        self.walkers[i].next = 0;
        looked
    }

    /// A new place within `range` and the way there.
    /// Sends walker `i` to `to` (the nearest place near it that it can stand on) by the shortest
    /// way; from there it walks about again. False when there is no way, or no such walker.
    pub fn send(&mut self, g: &NavGrid, i: usize, to: [f32; 2]) -> bool {
        let Some(w) = self.walkers.get(i) else {
            return false;
        };
        let here = w.pos;
        let Some(start) = g.cell_of(here).filter(|c| g.walkable(*c)) else {
            return false;
        };
        let Some(goal) = g
            .cell_of(to)
            .filter(|c| g.walkable(*c))
            .or_else(|| g.nearest_walkable(to, 12))
        else {
            return false;
        };
        let far = dist(here, to) + 40.0;
        let limit = ((far / g.cell) as usize).pow(2) * 6;
        match self.finder.path(g, start, goal, limit) {
            Some(cells) => {
                self.walkers[i].way = straighten(g, &cells);
                self.walkers[i].next = 0;
                true
            }
            None => false,
        }
    }

    fn plan(&mut self, g: &NavGrid, i: usize, nodes: &mut usize) {
        let here = self.walkers[i].pos;
        let Some(start) = g.cell_of(here).filter(|c| g.walkable(*c)) else {
            self.planning = None;
            if let Some(p) = self.snap(g, here) {
                self.walkers[i].way = vec![p];
                self.walkers[i].next = 0;
            }
            return;
        };
        // A chaser out of sight of its prey still drifts towards it (to somewhere near it), so a
        // game of getting away has someone to get away from.
        let drift = self.prey.filter(|_| i < self.chasers);
        // The search begun for it before goes on; else a first place is tried.
        let (mut tried, mut left) = match self.planning.take() {
            Some((j, tried, left)) if j == i => (tried, left),
            _ => (0, None),
        };
        loop {
            if let Some(most) = left.take() {
                // With as much as this step has left, and no more than its own.
                let had = most.min(*nodes);
                let mut now = had;
                let got = self.planner.go_on(g, &mut now);
                *nodes -= had - now;
                match got {
                    Search::Found(cells) => {
                        // Starts at its own cell's centre: the way is only known to be clear from
                        // there.
                        self.walkers[i].way = straighten(g, &cells);
                        self.walkers[i].next = 0;
                        return;
                    }
                    Search::Going if most > had => {
                        self.planning = Some((i, tried, Some(most - had)));
                        return;
                    }
                    _ => {}
                }
            }
            if tried == 8 {
                return;
            }
            if *nodes == 0 {
                self.planning = Some((i, tried, None));
                return;
            }
            tried += 1;
            let (a, r) = (
                self.rand() * std::f32::consts::TAU,
                self.range * (0.3 + 0.7 * self.rand()),
            );
            let (goal, far) = match drift {
                Some(p) => {
                    let r = 15.0 * self.rand();
                    (
                        [p[0] + a.sin() * r, p[1] + a.cos() * r],
                        dist(here, p) + 20.0,
                    )
                }
                None => ([here[0] + a.sin() * r, here[1] + a.cos() * r], self.range),
            };
            let Some(gc) = g.cell_of(goal).filter(|c| g.walkable(*c)) else {
                continue;
            };
            let limit = ((far / g.cell) as usize).pow(2) * 6;
            left = self.planner.begin(g, start, gc).then_some(limit);
        }
    }

    /// Walkers closer than a body's width step aside from each other (never onto a cell no one
    /// can walk on, nor up or down a step too high).
    fn keep_apart(&mut self, g: &NavGrid) {
        const GAP: f32 = 0.9;
        let mut buckets: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, w) in self.walkers.iter().enumerate() {
            buckets
                .entry((
                    (w.pos[0] / GAP).floor() as i32,
                    (w.pos[1] / GAP).floor() as i32,
                ))
                .or_default()
                .push(i);
        }
        let mut push = vec![[0.0f32; 2]; self.walkers.len()];
        // Out of a guest's way (only the walker moves; chasers stay on it).
        for (i, (w, p)) in self.walkers.iter().zip(push.iter_mut()).enumerate() {
            if self.hunt.get(i).is_some_and(|h| h.1) {
                continue;
            }
            for g in &self.guests {
                let (dx, dz) = (w.pos[0] - g.0[0], w.pos[1] - g.0[1]);
                let d = dx.hypot(dz);
                if d < GUEST_GAP && d > 1e-4 {
                    let s = GUEST_GAP - d;
                    *p = [p[0] + dx / d * s, p[1] + dz / d * s];
                }
            }
        }
        for (&(bx, bz), list) in &buckets {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(other) = buckets.get(&(bx + dx, bz + dz)) else {
                        continue;
                    };
                    for &a in list {
                        for &b in other {
                            if a >= b {
                                continue;
                            }
                            let (pa, pb) = (self.walkers[a].pos, self.walkers[b].pos);
                            let (ddx, ddz) = (pb[0] - pa[0], pb[1] - pa[1]);
                            let d = (ddx * ddx + ddz * ddz).sqrt();
                            if d < GAP {
                                let (ux, uz) = if d > 1e-4 {
                                    (ddx / d, ddz / d)
                                } else {
                                    (1.0, 0.0)
                                };
                                let s = (GAP - d) * 0.5;
                                push[a] = [push[a][0] - ux * s, push[a][1] - uz * s];
                                push[b] = [push[b][0] + ux * s, push[b][1] + uz * s];
                            }
                        }
                    }
                }
            }
        }
        for (w, p) in self.walkers.iter_mut().zip(push) {
            let to = [w.pos[0] + p[0], w.pos[1] + p[1]];
            let here = g.cell_of(w.pos).map(|c| g.heights[c]);
            let ok = g.cell_of(to).is_some_and(|c| {
                g.walkable(c) && here.is_some_and(|h| (g.heights[c] - h).abs() <= g.max_step)
            });
            if p != [0.0; 2] && ok {
                w.pos = to;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_ground_to_stand_on() {
        let mut g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 20,
            h: 20,
            max_step: 0.5,
            heights: vec![0.0; 400],
        };
        g.block([0.0, 0.0], [9.0, 19.0]);
        assert_eq!(g.nearest_walkable([5.0, 5.0], 10), Some(5 * 20 + 10));
        assert_eq!(g.nearest_walkable([5.0, 5.0], 3), None, "too far to look");
        assert_eq!(
            g.nearest_walkable([12.0, 3.0], 5),
            Some(3 * 20 + 12),
            "already there"
        );
    }

    #[test]
    fn something_solid_takes_the_ground_it_stands_on() {
        let mut g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 10,
            h: 10,
            max_step: 0.5,
            heights: vec![0.0; 100],
        };
        assert_eq!(g.block([2.2, 2.2], [3.8, 4.5]), 2 * 3);
        assert!(!g.walkable(g.cell_of([3.0, 4.0]).unwrap()));
        assert!(g.walkable(g.cell_of([4.5, 4.0]).unwrap()));
        assert!(!g.can_step([1.5, 3.0], [2.5, 3.0]));
        // Off the map: nothing.
        assert_eq!(g.block([20.0, 20.0], [30.0, 30.0]), 0);
    }

    #[test]
    fn a_walker_is_put_on_ground_it_can_stand_on() {
        let mut heights = vec![1.0f32; 400];
        heights[10 * 20 + 10] = f32::NAN;
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 20,
            h: 20,
            max_step: 0.5,
            heights,
        };
        let mut c = Crowd::new(&g, &[[2.0, 2.0]], 1.4, 1);
        c.put(&g, 0, [15.5, 4.5]);
        assert_eq!((c.walkers[0].pos, c.walkers[0].y), ([15.5, 4.5], 1.0));
        // Onto a cell no one stands on: the nearest one that is.
        c.put(&g, 0, [10.5, 10.5]);
        assert!(g.walkable(g.cell_of(c.walkers[0].pos).unwrap()));
        assert!(dist(c.walkers[0].pos, [10.5, 10.5]) < 1.5);
    }

    #[test]
    fn cells_blocked_open_again_but_not_where_something_still_stands() {
        let mut g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 20,
            h: 20,
            max_step: 0.5,
            heights: vec![0.5; 400],
        };
        // A house that was always there.
        g.heights[5 * 20 + 15] = f32::NAN;
        let was = g.open_cells();
        // A wall along z = 5 from x = 0 to 19, then broken from x = 8 to 12.
        assert_eq!(g.block([0.0, 5.1], [19.9, 5.6]), 19);
        let opened = g.reopen(
            [7.0, 4.0],
            [16.0, 6.0],
            &was,
            &[[0.0, 4.6, 8.6, 5.6], [11.6, 4.6, 19.9, 5.6]],
        );
        assert_eq!(opened, 3, "x = 9, 10, 11");
        for x in 9..12 {
            assert_eq!(g.heights[5 * 20 + x], 0.5);
        }
        assert!(g.heights[5 * 20 + 8].is_nan() && g.heights[5 * 20 + 12].is_nan());
        assert!(g.heights[5 * 20 + 15].is_nan(), "the house stays");
        assert!(
            Finder::default()
                .path(&g, 2 * 20 + 10, 8 * 20 + 10, 10_000)
                .is_some()
        );
    }

    #[test]
    fn a_thrown_walker_stops_at_a_wall_not_past_it() {
        let mut heights = vec![0.0; 1600];
        // A wall one cell thick across x = 30.
        for z in 0..40 {
            heights[z * 40 + 30] = f32::NAN;
        }
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 40,
            h: 40,
            max_step: 0.5,
            heights,
        };
        let mut c = Crowd::new(&g, &[[20.5, 20.5]], 1.4, 3);
        c.step(&g, 0.1);
        c.knock_over(0, [1.0, 0.0], 30.0, 1.5, 4.0);
        for _ in 0..30 {
            c.step(&g, 0.1);
        }
        let x = c.walkers[0].pos[0];
        assert!(x > 25.0 && x < 30.0, "{x}");
    }

    #[test]
    fn a_knocked_walker_slides_lies_and_walks_on() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 40,
            h: 40,
            max_step: 0.5,
            heights: vec![0.0; 1600],
        };
        let mut c = Crowd::new(&g, &[[20.0, 20.0]], 1.4, 3);
        c.step(&g, 0.05);
        let at = c.walkers[0].pos;
        c.knock(0, [1.0, 0.0], 2.0, 1.5);
        for _ in 0..10 {
            c.step(&g, 0.05);
        }
        // Pushed about 2 m the way it was hit, and down.
        assert!(
            (c.walkers[0].pos[0] - at[0] - 2.0).abs() < 0.3,
            "{:?} {at:?}",
            c.walkers[0].pos
        );
        assert!(c.is_down(0));
        let lying = c.walkers[0].pos;
        for _ in 0..15 {
            c.step(&g, 0.05);
        }
        assert!(dist(c.walkers[0].pos, lying) < 0.05, "it lies still");
        for _ in 0..40 {
            c.step(&g, 0.05);
        }
        assert!(!c.is_down(0));
        assert!(dist(c.walkers[0].pos, lying) > 0.5, "up and walking again");
    }

    #[test]
    fn a_search_done_a_little_at_a_time_finds_the_same_way() {
        // A wall across the middle with a gap at one end.
        let mut heights = vec![0.0; 60 * 60];
        for x in 0..55 {
            heights[30 * 60 + x] = f32::NAN;
        }
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.5,
            heights,
        };
        let (a, b) = (5 * 60 + 5, 55 * 60 + 5);
        let whole = Finder::default().path(&g, a, b, 100_000).unwrap();
        let mut f = Finder::default();
        assert!(f.begin(&g, a, b));
        let mut steps = 0;
        let way = loop {
            let mut nodes = 50;
            steps += 1;
            match f.go_on(&g, &mut nodes) {
                Search::Going => assert_eq!(nodes, 0),
                Search::Found(w) => break w,
                Search::Nowhere => panic!("no way"),
            }
        };
        assert_eq!(way, whole);
        assert!(steps > 5, "{steps}");
    }

    #[test]
    fn chasers_come_after_the_prey_and_lose_it_far_away() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 120,
            h: 40,
            max_step: 0.5,
            heights: vec![0.0; 120 * 40],
        };
        let mut c = Crowd::new(&g, &[[10.0, 20.0], [10.0, 22.0], [12.0, 20.0]], 1.4, 7);
        c.chasers = 2;
        c.prey = Some([30.0, 20.0]);
        c.guests = vec![([30.0, 20.0], [0.0, 0.0])];
        for _ in 0..200 {
            c.step(&g, 0.05);
        }
        // 10 s at 2.66 m/s: both chasers have reached the prey; the third has not come.
        for w in &c.walkers[..2] {
            assert!(dist(w.pos, [30.0, 20.0]) < 1.2, "{:?}", w.pos);
        }
        assert!(c.hunting(0) && c.hunting(1) && !c.hunting(2));
        // After a catch they keep still a moment, then come again.
        c.calm([30.0, 20.0], 3.0, 2.0);
        let at = c.walkers[0].pos;
        c.step(&g, 0.05);
        assert!(!c.hunting(0) && dist(c.walkers[0].pos, at) < 1.0);
        for _ in 0..60 {
            c.step(&g, 0.05);
        }
        assert!(c.hunting(0));
        // Far away now: they go on to where they last saw it and look round, then give up.
        c.prey = Some([115.0, 20.0]);
        c.guests.clear();
        c.step(&g, 0.05);
        assert!(c.hunting(0) && c.hunting(1));
        for _ in 0..((MEMORY + 0.5) / 0.05) as usize {
            c.step(&g, 0.05);
        }
        assert!(
            dist(c.walkers[0].pos, [30.0, 20.0]) < 9.0,
            "{:?}",
            c.walkers[0].pos
        );
        assert!(!c.hunting(0) && !c.hunting(1));
        // ... but drift towards it at a walk (55 m to go), and see it again.
        for _ in 0..1000 {
            c.step(&g, 0.05);
        }
        assert!(c.hunting(0) && c.hunting(1));
        assert!(!c.hunting(2));
    }

    /// Open flat ground 80 m square with a house (unwalkable) from x 38 to 42, z 10 to 50.
    fn with_a_house() -> NavGrid {
        let (w, h) = (80, 80);
        let mut heights = vec![0.0; w * h];
        for z in 10..=50 {
            for x in 38..=42 {
                heights[z * w + x] = f32::NAN;
            }
        }
        NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.5,
            heights,
        }
    }

    #[test]
    fn a_walker_sent_somewhere_goes_round_the_house_to_get_there() {
        let g = with_a_house();
        let mut c = Crowd::new(&g, &[[30.0, 30.0]], 1.4, 5);
        // The other side of the house: round it, not through it.
        assert!(c.send(&g, 0, [50.5, 30.5]));
        assert!(!c.send(&g, 3, [50.5, 30.5]), "no such walker");
        let mut nearest = f32::MAX;
        // About 50 m round the house's end, at 1.4 m a second.
        for _ in 0..1200 {
            c.step(&g, 0.05);
            let p = c.walkers[0].pos;
            assert!(
                !(38.5..42.5).contains(&p[0]) || !(10.5..50.5).contains(&p[1]),
                "through the wall at {p:?}"
            );
            nearest = nearest.min(dist(p, [50.5, 30.5]));
        }
        assert!(nearest < 1.0, "got within {nearest} m");
    }

    #[test]
    fn behind_a_house_the_prey_is_hidden_till_someone_sees_it_and_calls() {
        let g = with_a_house();
        assert!(!g.sees([30.0, 30.0], [50.0, 30.0]) && g.sees([30.0, 60.0], [50.0, 60.0]));
        // One sees up to the house's side.
        let to = g.sight_to([30.0, 30.0], [50.0, 30.0]);
        assert!(to[0] > 36.9 && to[0] < 38.0, "{to:?}");
        assert_eq!(g.sight_to([30.0, 60.0], [50.0, 60.0]), [50.0, 60.0]);
        // A chaser 20 m from the prey with the house in between: it does not see it.
        let mut c = Crowd::new(&g, &[[30.0, 30.0], [30.0, 70.0]], 1.4, 5);
        c.chasers = 2;
        c.range = 1.0;
        c.prey = Some([50.0, 30.0]);
        for _ in 0..20 {
            c.step(&g, 0.05);
        }
        assert!(!c.hunting(0) && !c.hunting(1));
        // The prey steps out to where the other one sees it (z 60, 30 m off): it comes, and
        // calls to the first (within 18 m? no: 30 m away), which stays.
        c.prey = Some([45.0, 62.0]);
        for _ in 0..20 {
            c.step(&g, 0.05);
        }
        assert!(c.hunting(1) && !c.hunting(0));
        assert_eq!(c.alert(1), 2, "it sees it");
        // With the first near enough to hear, it comes too, round the house.
        let mut c = Crowd::new(&g, &[[34.0, 52.0], [30.0, 66.0]], 1.4, 5);
        c.chasers = 2;
        c.range = 1.0;
        c.prey = Some([50.0, 30.0]);
        for _ in 0..10 {
            c.step(&g, 0.05);
        }
        assert!(!c.hunting(0) || g.sees(c.walkers[0].pos, [50.0, 30.0]));
        c.prey = Some([46.0, 64.0]);
        for _ in 0..20 {
            c.step(&g, 0.05);
        }
        assert!(c.hunting(0) && c.hunting(1));
    }

    #[test]
    fn a_noise_draws_them_and_one_that_gives_up_lies_in_wait() {
        let g = with_a_house();
        // A chaser behind the house from the prey: it does not see it ...
        let mut c = Crowd::new(&g, &[[30.0, 30.0], [5.0, 75.0]], 1.4, 5);
        c.chasers = 2;
        c.range = 1.0;
        c.prey = Some([50.0, 30.0]);
        for _ in 0..20 {
            c.step(&g, 0.05);
        }
        assert!(!c.hunting(0));
        // ... but hears a shot there (40 m): it comes round the house to look. The other, 60 m
        // off, does not hear it.
        c.noise([50.0, 30.0], 40.0);
        for _ in 0..20 {
            c.step(&g, 0.05);
        }
        assert!(c.hunting(0) && !c.hunting(1));
        assert_eq!(c.alert(0), 1, "it comes to look, not seeing");
        assert_eq!(c.alert(1), 0);
        // (Round the end of the house: some 50 m.)
        for _ in 0..500 {
            c.step(&g, 0.05);
        }
        assert!(
            dist(c.walkers[0].pos, [50.0, 30.0]) < 12.0,
            "{:?}",
            c.walkers[0].pos
        );
        // The prey gone far: it searches, gives up and then waits where it is, not moving.
        c.prey = Some([75.0, 75.0]);
        let mut waited = None;
        for _ in 0..((MEMORY + 2.0) / 0.05) as usize {
            c.step(&g, 0.05);
            if !c.hunting(0) && waited.is_none() {
                waited = Some(c.walkers[0].pos);
            }
        }
        let at = waited.expect("it gave up");
        for _ in 0..((WAITS - 2.5) / 0.05) as usize {
            c.step(&g, 0.05);
        }
        assert!(
            dist(c.walkers[0].pos, at) < 0.5,
            "it waits: {at:?} {:?}",
            c.walkers[0].pos
        );
    }

    #[test]
    fn the_farthest_run_ahead_to_cut_a_runner_off() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 100,
            max_step: 0.5,
            heights: vec![0.0; 10_000],
        };
        // Four chasers south of a prey running east, at 10, 12, 20 and 25 m.
        let starts = [[30.0, 40.0], [30.0, 38.0], [30.0, 30.0], [30.0, 25.0]];
        let mut c = Crowd::new(&g, &starts, 1.4, 9);
        c.chasers = 4;
        let mut p = [30.0, 50.0];
        for _ in 0..30 {
            p[0] += 4.0 * 0.05;
            c.prey = Some(p);
            c.step(&g, 0.05);
        }
        // The two farthest aim well ahead of it (3 s at 4 m/s: 12 m on); the nearest at it.
        let aim = |k: usize| *c.walkers[k].way.last().unwrap();
        for k in [2, 3] {
            assert!(
                aim(k)[0] > p[0] + 8.0,
                "{k} cuts it off: {:?} / {p:?}",
                aim(k)
            );
        }
        assert!(aim(0)[0] < p[0] + 6.0, "{:?} / {p:?}", aim(0));
    }

    #[test]
    fn chasers_come_from_different_sides_and_ahead_of_a_runner() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 100,
            max_step: 0.5,
            heights: vec![0.0; 10_000],
        };
        // Three chasers together, 25 m south of the prey, standing still.
        let starts = [[50.0, 20.0], [50.5, 20.0], [49.5, 20.0]];
        let mut c = Crowd::new(&g, &starts, 1.4, 9);
        c.chasers = 3;
        let prey = [50.0, 45.0];
        c.prey = Some(prey);
        let mut spread = 0.0f32;
        for _ in 0..60 {
            c.step(&g, 0.05);
            let xs: Vec<f32> = c.walkers.iter().map(|w| w.pos[0]).collect();
            let far = c.walkers.iter().all(|w| dist(w.pos, prey) > FLANK_FROM);
            if far {
                spread = spread.max(
                    xs.iter().copied().fold(f32::MIN, f32::max)
                        - xs.iter().copied().fold(f32::MAX, f32::min),
                );
            }
        }
        assert!(spread > 3.0, "they fan out: {spread}");
        // A prey running east: a chaser to the south aims ahead of it, east of where it is.
        let mut c = Crowd::new(&g, &[[50.0, 30.0]], 1.4, 9);
        c.chasers = 1;
        let mut p = [50.0, 45.0];
        // (Long enough for it to look again once it runs.)
        for _ in 0..30 {
            p[0] += 4.0 * 0.05;
            c.prey = Some(p);
            c.step(&g, 0.05);
        }
        let aim = *c.walkers[0].way.last().unwrap();
        assert!(
            aim[0] > p[0] + 1.0,
            "it heads it off: aims at {aim:?}, prey at {p:?}"
        );
    }

    #[test]
    fn walkers_make_way_for_a_guest() {
        // Open flat ground; walkers head along a line through someone standing in the way.
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.4,
            heights: vec![0.0; 3600],
        };
        for avoid in [true, false] {
            let mut c = Crowd::new(&g, &[[10.0, 30.0], [10.0, 31.0], [10.0, 29.0]], 1.4, 3);
            c.avoid = avoid;
            c.guests = vec![([30.0, 30.0], [0.0, 0.0])];
            for w in &mut c.walkers {
                w.way = vec![[50.0, w.pos[1]]];
                w.next = 0;
            }
            let mut nearest = f32::MAX;
            for _ in 0..60 * 40 {
                c.step(&g, 1.0 / 60.0);
                for w in &c.walkers {
                    nearest = nearest.min(dist(w.pos, [30.0, 30.0]));
                }
                if c.walkers.iter().all(|w| w.pos[0] > 40.0) {
                    break;
                }
            }
            let past = c.walkers.iter().filter(|w| w.pos[0] > 40.0).count();
            if avoid {
                assert_eq!(past, 3, "all got by");
                assert!(nearest > 0.8, "came within {nearest} m");
            } else {
                // Without looking ahead they are only pushed out of the guest's way at the last moment.
                assert!(nearest < 0.8);
            }
        }
    }

    /// 40 x 40 cells: a slope rising 0.1 m per cell to the east, a wall across the middle with a
    /// gap at the north end, and a raised block (a roof) no one can reach.
    fn yard() -> NavGrid {
        let (w, h) = (40, 40);
        let mut heights = vec![0.0; w * h];
        for k in 0..h {
            for i in 0..w {
                let wall = i == 20 && k < 35;
                let roof = (5..10).contains(&i) && (5..10).contains(&k);
                heights[k * w + i] = if wall {
                    f32::NAN
                } else if roof {
                    12.0
                } else {
                    i as f32 * 0.1
                };
            }
        }
        NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights,
        }
    }

    /// A 30 x 30 m slope (rising 0.1 m per metre east) with a 4 m tall block standing on it.
    fn hill_with_block() -> (Vec<[f32; 3]>, Vec<u32>) {
        let mut pos = vec![
            [0.0, 0.0, 0.0],
            [30.0, 3.0, 0.0],
            [30.0, 3.0, 30.0],
            [0.0, 0.0, 30.0],
        ];
        let mut idx = vec![0, 1, 2, 0, 2, 3];
        let roof = [
            [10.0, 5.0, 10.0],
            [14.0, 5.4, 10.0],
            [14.0, 5.4, 14.0],
            [10.0, 5.0, 14.0],
        ];
        pos.extend(roof);
        idx.extend([4, 5, 6, 4, 6, 7]);
        // A wall, seen edge-on from above: ignored.
        pos.extend([[10.0, 0.0, 10.0], [10.0, 5.0, 10.0], [10.0, 5.0, 14.0]]);
        idx.extend([8, 9, 10]);
        (pos, idx)
    }

    #[test]
    fn floors_are_where_you_can_stand() {
        let (pos, idx) = hill_with_block();
        let (origin, w, h) = layout(&pos, 1.0);
        let (fl, open) = floors(&pos, &idx, origin, 1.0, w, h, ROOM);
        let at = |x: f32, z: f32| {
            ((x - origin[0]).round() as usize) + ((z - origin[1]).round() as usize) * w
        };
        assert!(
            (fl[at(5.5, 5.5)] - 0.55).abs() < 1e-4 && open[at(5.5, 5.5)],
            "open slope: {}",
            fl[at(5.5, 5.5)]
        );
        // Under the roof (3.9 m over the slope there): room to stand, no open sky.
        let u = at(12.5, 12.5);
        assert!(
            (fl[u] - 1.25).abs() < 1e-4 && !open[u],
            "under the roof: {}",
            fl[u]
        );
        // Not enough head room for a 4.5 m tall walker.
        assert!(floors(&pos, &idx, origin, 1.0, w, h, 4.5).0[u].is_nan());
        // A kerb 0.15 m over the ground counts as the floor.
        let mut kerb = pos.clone();
        let base = kerb.len() as u32;
        kerb.extend([
            [1.0, 0.25, 1.0],
            [4.0, 0.55, 1.0],
            [4.0, 0.55, 4.0],
            [1.0, 0.25, 4.0],
        ]);
        let mut ki = idx.clone();
        ki.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        let k = floors(&kerb, &ki, origin, 1.0, w, h, ROOM).0[at(2.5, 2.5)];
        assert!((k - 0.4).abs() < 1e-4, "kerb: {k}");
    }

    #[test]
    fn ground_file_is_only_the_walkable_cells_and_gives_back_the_same_heights() {
        let (pos, idx) = hill_with_block();
        let (origin, w, h) = layout(&pos, 1.0);
        let mut heights = floors(&pos, &idx, origin, 1.0, w, h, ROOM).0;
        for (i, v) in heights.iter_mut().enumerate() {
            if i % 7 == 0 {
                *v = f32::NAN;
            }
        }
        let g = NavGrid {
            origin,
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights,
        };
        let e = encode(&g);
        assert_eq!(e.len(), 28 + (w * h).div_ceil(8));
        let d = decode(&e, &pos, &idx).unwrap();
        assert_eq!(
            (d.w, d.h, d.cell, d.origin, d.max_step),
            (g.w, g.h, g.cell, g.origin, g.max_step)
        );
        for (a, b) in d.heights.iter().zip(&g.heights) {
            assert!(a.is_nan() && b.is_nan() || a == b, "{a} vs {b}");
        }
    }

    #[test]
    fn broken_ground_files_are_refused() {
        let (pos, idx) = hill_with_block();
        let e = encode(&yard());
        for cut in [0, 3, 20, 27, e.len() - 1] {
            assert!(decode(&e[..cut], &pos, &idx).is_err(), "cut at {cut}");
        }
        let mut huge = e.clone();
        huge[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge, &pos, &idx).is_err());
        assert!(decode(b"RRN1", &pos, &idx).is_err());
    }

    #[test]
    fn the_way_goes_round_the_wall_through_the_gap() {
        let g = yard();
        let (a, b) = (
            g.cell_of([10.0, 2.0]).unwrap(),
            g.cell_of([30.0, 2.0]).unwrap(),
        );
        let way = Finder::default().path(&g, a, b, 100_000).unwrap();
        assert!(way.iter().all(|c| g.walkable(*c)));
        assert!(
            way.iter().any(|c| c / g.w >= 35),
            "goes through the gap at the north end"
        );
        let legs = straighten(&g, &way);
        assert!(
            legs.len() < way.len() / 4,
            "{} legs for {} cells",
            legs.len(),
            way.len()
        );
        for l in legs.windows(2) {
            assert!(g.line_clear(l[0], l[1]));
        }
    }

    #[test]
    fn no_way_onto_the_roof() {
        let g = yard();
        let (a, roof) = (
            g.cell_of([2.0, 2.0]).unwrap(),
            g.cell_of([7.0, 7.0]).unwrap(),
        );
        assert!(Finder::default().path(&g, a, roof, 100_000).is_none());
    }

    #[test]
    fn crowd_walks_on_the_ground_and_follows_the_slope() {
        let g = yard();
        let starts: Vec<[f32; 2]> = (0..30)
            .map(|i| [2.0 + (i % 6) as f32 * 2.5, 15.0 + (i / 6) as f32 * 2.5])
            .collect();
        let mut c = Crowd::new(&g, &starts, 1.5, 7);
        c.range = 25.0;
        let first: Vec<[f32; 2]> = c.walkers.iter().map(|w| w.pos).collect();
        let mut crossed = false;
        for _ in 0..60 * 60 {
            c.step(&g, 1.0 / 60.0);
            for w in &c.walkers {
                let cell = g.cell_of(w.pos).unwrap();
                assert!(g.walkable(cell), "walker off the ground at {:?}", w.pos);
                assert!(
                    (w.y - w.pos[0] * 0.1).abs() < 0.2,
                    "height {} at {:?}, way {:?}, next {}",
                    w.y,
                    w.pos,
                    w.way,
                    w.next
                );
                crossed |= w.pos[0] > 21.0;
            }
        }
        let moved = c
            .walkers
            .iter()
            .zip(&first)
            .filter(|(w, f)| (w.pos[0] - f[0]).abs() + (w.pos[1] - f[1]).abs() > 3.0)
            .count();
        assert!(moved > 25, "only {moved} of 30 went somewhere");
        assert!(crossed, "someone found the way past the wall");
    }

    /// Two groups of eight walk at each other down a corridor 8 m wide. Counts, frame by frame,
    /// the pairs whose bodies touch (centres under 0.8 m apart), and who gets through.
    fn corridor(avoid: bool) -> (usize, usize) {
        let (w, h) = (60, 12);
        let heights = (0..w * h)
            .map(|i| {
                if i / w == 0 || i / w == h - 1 {
                    f32::NAN
                } else {
                    0.0
                }
            })
            .collect();
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights,
        };
        let mut starts = Vec::new();
        for k in 0..8 {
            starts.push([4.0 + (k % 2) as f32, 2.0 + k as f32]);
        }
        for k in 0..8 {
            starts.push([55.0 + (k % 2) as f32, 2.0 + k as f32]);
        }
        let mut c = Crowd::new(&g, &starts, 1.4, 3);
        c.avoid = avoid;
        let goals: Vec<[f32; 2]> = c
            .walkers
            .iter()
            .map(|w| [if w.pos[0] < 30.0 { 56.0 } else { 4.0 }, w.pos[1]])
            .collect();
        for (w, goal) in c.walkers.iter_mut().zip(&goals) {
            w.way = vec![*goal];
            w.next = 0;
        }
        let (mut overlaps, mut through) = (0, vec![false; 16]);
        for _ in 0..60 * 50 {
            c.step(&g, 1.0 / 60.0);
            for a in 0..16 {
                through[a] |= dist(c.walkers[a].pos, goals[a]) < 1.0;
                // Once through, a walker would go somewhere new; keep it at its goal.
                if through[a] {
                    c.walkers[a].way = vec![goals[a]];
                    c.walkers[a].next = 0;
                }
                for b in a + 1..16 {
                    if dist(c.walkers[a].pos, c.walkers[b].pos) < 0.8 {
                        overlaps += 1;
                    }
                }
            }
        }
        (overlaps, through.iter().filter(|t| **t).count())
    }

    #[test]
    fn walkers_steer_round_each_other() {
        let (with, through_with) = corridor(true);
        let (without, through_without) = corridor(false);
        eprintln!(
            "looking ahead: {through_with} of 16 through, {with} touching pair-frames; \
             only stepping aside: {through_without} through, {without} touching"
        );
        assert!(
            through_with >= 15,
            "looking ahead, only {through_with} of 16 got through"
        );
        assert!(
            through_with > through_without,
            "looking ahead is what gets them past each other"
        );
        assert!(
            with < 60,
            "looking ahead, walkers touched for {with} pair-frames"
        );
    }

    #[test]
    fn walkers_keep_apart() {
        let g = yard();
        let starts = vec![[3.0, 3.0]; 5];
        let mut c = Crowd::new(&g, &starts, 0.0, 1);
        for _ in 0..120 {
            c.step(&g, 1.0 / 60.0);
        }
        for a in 0..5 {
            for b in a + 1..5 {
                let (p, q) = (c.walkers[a].pos, c.walkers[b].pos);
                assert!(((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() > 0.5);
            }
        }
    }
}
