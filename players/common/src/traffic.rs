//! Cars on the map's roads: each picks a place along the roads, finds the way there and drives it
//! on the right, slowing for corners and stopping for whoever is in front (people, the player's
//! character, other cars).

use glam::{Mat4, Quat, Vec3};
use rr_nav::{Finder, NavGrid};

/// Cruising speed, metres per second (about 25 km/h: town streets with people about).
pub const CRUISE: f32 = 7.0;
/// Speeding up and braking, metres per second each second.
const GAS: f32 = 2.5;
const BRAKE: f32 = 7.0;
/// How far ahead a car looks for someone in its way, metres, and how wide its lane is (half).
const LOOK: f32 = 9.0;
const HALF: f32 = 1.3;
/// How far right of the road's middle a car keeps, metres.
const KEEP_RIGHT: f32 = 1.4;
/// Driving by the player's character: top speed (about 50 km/h, 80 with run), backwards, how
/// quickly it speeds up, brakes and rolls to a stop, metres per second (each second).
pub const DRIVE_TOP: f32 = 14.0;
pub const DRIVE_FAST: f32 = 22.0;
const REVERSE: f32 = 4.0;
const DRIVE_GAS: f32 = 6.0;
const DRIVE_BRAKE: f32 = 14.0;
const COAST: f32 = 3.0;
/// Front to back wheels, metres, and how far the front wheels turn (about tan 35°).
const WHEELBASE: f32 = 2.6;
const STEER: f32 = 0.7;
/// How near the character must stand to a car's side to get in, metres.
pub const REACH: f32 = 1.8;
/// A car is this long and wide, metres (its body; see `car_mesh`).
pub const LENGTH: f32 = 4.2;
pub const WIDTH: f32 = 1.8;

/// One car.
#[derive(Clone, Debug)]
pub struct Car {
    pub pos: [f32; 2],
    pub y: f32,
    pub yaw: f32,
    pub speed: f32,
    way: Vec<[f32; 2]>,
    next: usize,
    /// Which of the colours it is painted.
    pub paint: usize,
    /// Seconds it has stood waiting for another car (two at a crossing could wait for each other
    /// for ever: after a while one goes on, minding people still).
    waited: f32,
    /// Taken by the player's character: it drives it, or left it parked. It no longer goes its
    /// own way.
    pub kept: bool,
}

/// The cars and the roads they drive on.
pub struct Traffic {
    pub cars: Vec<Car>,
    roads: NavGrid,
    /// The road cells, and the road with a cell more all round (a car's wheels may run over the
    /// kerb in a corner; it is only stopped when it would leave that).
    cells: Vec<usize>,
    wide: Vec<bool>,
    finder: Finder,
    seed: u64,
}

/// How many colours cars come in (one mesh each).
pub const PAINTS: usize = 4;

impl Traffic {
    /// `count` cars on the cells of `ground` that `road` (one bit per cell) says are road.
    pub fn new(ground: &NavGrid, road: &[u8], count: usize, seed: u64) -> Traffic {
        let mut roads = ground.clone();
        for (i, h) in roads.heights.iter_mut().enumerate() {
            let on = road.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
            if !on {
                *h = f32::NAN;
            }
        }
        let cells: Vec<usize> = (0..roads.heights.len())
            .filter(|&i| roads.walkable(i))
            .collect();
        let mut wide = vec![false; roads.heights.len()];
        for &c in &cells {
            let (x, z) = ((c % roads.w) as i64, (c / roads.w) as i64);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (i, k) = (x + dx, z + dz);
                    if i >= 0 && k >= 0 && (i as usize) < roads.w && (k as usize) < roads.h {
                        wide[k as usize * roads.w + i as usize] = true;
                    }
                }
            }
        }
        let mut t = Traffic {
            cars: Vec::new(),
            roads,
            cells: cells.clone(),
            wide,
            finder: Finder::default(),
            seed: seed | 1,
        };
        if cells.is_empty() {
            return t;
        }
        for k in 0..count {
            // Spread out: a different stretch of road for each.
            let mut pick = cells[(t.rand() * cells.len() as f32) as usize % cells.len()];
            for _ in 0..20 {
                let p = t.roads.centre(pick);
                if t.cars.iter().all(|c| dist(c.pos, p) > 15.0) {
                    break;
                }
                pick = cells[(t.rand() * cells.len() as f32) as usize % cells.len()];
            }
            let pos = t.roads.centre(pick);
            let yaw = t.rand() * std::f32::consts::TAU;
            t.cars.push(Car {
                pos,
                y: t.roads.height_at(pos).unwrap_or(0.0),
                yaw,
                speed: 0.0,
                way: Vec::new(),
                next: 0,
                paint: k % PAINTS,
                waited: 0.0,
                kept: false,
            });
        }
        t
    }

    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A new place on the roads 40 to 160 m away, and the way there, on the right.
    fn plan(&mut self, i: usize) {
        let here = self.cars[i].pos;
        self.cars[i].way.clear();
        self.cars[i].next = 0;
        // From the road cell nearest to where it is (it may be over the kerb).
        let Some(start) = self.nearest_road(here) else {
            return;
        };
        for _ in 0..12 {
            let r = self.rand();
            let gc = self.cells[(r * self.cells.len() as f32) as usize % self.cells.len()];
            let d = dist(here, self.roads.centre(gc));
            if !(40.0..160.0).contains(&d) {
                continue;
            }
            if let Some(cells) = self.finder.path(&self.roads, start, gc, 60_000) {
                let way = rr_nav::straighten(&self.roads, &cells);
                self.cars[i].way = keep_right(&self.roads, &way);
                return;
            }
        }
    }

    /// The road cell nearest to `p`, looking up to 3 cells round.
    fn nearest_road(&self, p: [f32; 2]) -> Option<usize> {
        let c = self.roads.cell_of(p)?;
        let (x, z) = ((c % self.roads.w) as i64, (c / self.roads.w) as i64);
        let mut best: Option<(i64, usize)> = None;
        for dz in -3..=3i64 {
            for dx in -3..=3i64 {
                let (i, k) = (x + dx, z + dz);
                if i < 0 || k < 0 || i as usize >= self.roads.w || k as usize >= self.roads.h {
                    continue;
                }
                let j = k as usize * self.roads.w + i as usize;
                if self.roads.walkable(j) && best.is_none_or(|b| dx * dx + dz * dz < b.0) {
                    best = Some((dx * dx + dz * dz, j));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Moves the cars `dt` seconds on. `people` (x, z) are in the road and to be stopped for;
    /// a car never drives into anyone it can see in time.
    pub fn step(&mut self, dt: f32, people: &[[f32; 2]]) {
        let dt = dt.clamp(0.0, 0.1);
        for i in 0..self.cars.len() {
            if !self.cars[i].kept && self.cars[i].next >= self.cars[i].way.len() {
                self.plan(i);
            }
        }
        let others: Vec<([f32; 2], f32)> = self.cars.iter().map(|c| (c.pos, c.yaw)).collect();
        for (i, c) in self.cars.iter_mut().enumerate() {
            if c.kept {
                continue;
            }
            while c.next < c.way.len() && dist(c.pos, c.way[c.next]) < 3.0 {
                c.next += 1;
            }
            let Some(&target) = c.way.get(c.next) else {
                c.speed = (c.speed - BRAKE * dt).max(0.0);
                continue;
            };
            // Turn towards the next point of the way, as fast as speed allows.
            let want = (target[0] - c.pos[0]).atan2(target[1] - c.pos[1]);
            let diff = turn_to(c.yaw, want);
            let most = 1.6 * dt * (0.3 + c.speed / CRUISE);
            c.yaw += diff.clamp(-most, most);
            // Slower round corners: the sharper the turn ahead, the slower.
            let after = c.way.get(c.next + 1).map_or(0.0, |n| {
                let a = (n[0] - target[0]).atan2(n[1] - target[1]);
                turn_to(want, a).abs()
            });
            let near_turn = dist(c.pos, target) < 12.0;
            let mut limit = CRUISE
                * if near_turn {
                    1.0 - 0.55 * (after / 1.6).min(1.0)
                } else {
                    1.0
                };
            limit *= 1.0 - 0.6 * (diff.abs() / 1.2).min(1.0);
            // Someone in the lane ahead: stop short of them. Other cars count across a car's
            // width more (they may come from the side at a crossing).
            let ahead = [c.yaw.sin(), c.yaw.cos()];
            let in_way = |p: [f32; 2], half: f32| {
                let (dx, dz) = (p[0] - c.pos[0], p[1] - c.pos[1]);
                let along = dx * ahead[0] + dz * ahead[1];
                let side = (dx * ahead[1] - dz * ahead[0]).abs();
                (along > 0.0 && along < LOOK && side < half).then_some(along)
            };
            let mut room = f32::MAX;
            for p in people {
                if let Some(a) = in_way(*p, HALF + 0.3) {
                    room = room.min(a);
                }
            }
            let mut car_room = f32::MAX;
            for (j, (p, yaw)) in others.iter().enumerate() {
                if j == i {
                    continue;
                }
                let Some(a) = in_way(*p, WIDTH + 0.2) else {
                    continue;
                };
                let gap = a - LENGTH / 2.0;
                // Going the same way: follow it. Crossing or coming the other way: the car with
                // the lower number goes first. About to touch: everyone stops; and one that has
                // waited long goes on (cars are kept apart below).
                let same_way = turn_to(c.yaw, *yaw).abs() < 1.0;
                let touching = gap < LENGTH / 2.0 + 0.5;
                if c.waited < 3.0 && (same_way || j < i || touching) {
                    car_room = car_room.min(gap);
                }
            }
            if car_room < 3.0 && c.speed < 0.3 {
                c.waited += dt;
            } else if c.speed > 1.0 {
                c.waited = 0.0;
            }
            let room = room.min(car_room);
            if room < f32::MAX {
                // Stopped 2.5 m (a body and a bit) short of them, at most.
                limit = limit.min(((room - LENGTH / 2.0 - 1.5).max(0.0) * 1.2).min(CRUISE));
            }
            c.speed = if c.speed > limit {
                (c.speed - BRAKE * dt).max(limit)
            } else {
                (c.speed + GAS * dt).min(limit)
            };
            let to = [
                c.pos[0] + c.yaw.sin() * c.speed * dt,
                c.pos[1] + c.yaw.cos() * c.speed * dt,
            ];
            if self
                .roads
                .cell_of(to)
                .is_some_and(|k| self.roads.walkable(k))
            {
                c.pos = to;
            } else {
                // Off the road: stop and find a new way from here.
                c.speed = 0.0;
                c.way.clear();
            }
            if let Some(y) = self.roads.height_at(c.pos).or_else(|| {
                self.roads
                    .cell_of(c.pos)
                    .map(|k| self.roads.heights[k])
                    .filter(|h| !h.is_nan())
            }) {
                c.y += (y - c.y) * (1.0 - (-10.0 * dt).exp());
            }
        }
        // Never inside each other: cars nearer than a car's width are moved apart (along the
        // road, as far as it goes).
        let n = self.cars.len();
        for a in 0..n {
            for b in a + 1..n {
                let (pa, pb) = (self.cars[a].pos, self.cars[b].pos);
                let d = dist(pa, pb);
                if d < WIDTH && d > 1e-4 {
                    let push = (WIDTH - d) / 2.0 / d;
                    let (dx, dz) = ((pb[0] - pa[0]) * push, (pb[1] - pa[1]) * push);
                    for (k, s) in [(a, -1.0f32), (b, 1.0)] {
                        let c = &mut self.cars[k];
                        let to = [c.pos[0] + s * dx, c.pos[1] + s * dz];
                        if self.roads.cell_of(to).is_some_and(|q| self.wide[q]) {
                            c.pos = to;
                        }
                    }
                }
            }
        }
    }

    /// Whether a car runs into someone at `p` (x, z) right now: the car's front over them while it
    /// still goes faster than 2 m/s. Returns the way the car pushes them (x, z, length 1).
    pub fn hits(&self, p: [f32; 2]) -> Option<[f32; 2]> {
        self.cars.iter().find_map(|c| {
            let ahead = [c.yaw.sin(), c.yaw.cos()];
            let (dx, dz) = (p[0] - c.pos[0], p[1] - c.pos[1]);
            let along = dx * ahead[0] + dz * ahead[1];
            let side = (dx * ahead[1] - dz * ahead[0]).abs();
            (c.speed > 2.0 && along > 0.0 && along < LENGTH / 2.0 + 0.6 && side < WIDTH / 2.0 + 0.3)
                .then_some(ahead)
        })
    }

    /// Moves `p` (x, z) out of any car it is inside (a car's body and a hand's breadth round it).
    pub fn push_out(&self, p: &mut [f32; 2]) {
        for c in &self.cars {
            let (s, co) = c.yaw.sin_cos();
            let (dx, dz) = (p[0] - c.pos[0], p[1] - c.pos[1]);
            let along = dx * s + dz * co;
            let side = dx * co - dz * s;
            let (hl, hw) = (LENGTH / 2.0 + 0.35, WIDTH / 2.0 + 0.35);
            if along.abs() < hl && side.abs() < hw {
                // Out the nearer way: past the side or past an end.
                let (a, b) = if hw - side.abs() < hl - along.abs() {
                    (along, hw * side.signum())
                } else {
                    (hl * along.signum(), side)
                };
                *p = [c.pos[0] + a * s + b * co, c.pos[1] + a * co - b * s];
            }
        }
    }

    /// The car nearest `p` (x, z) whose side is within `reach` metres, to get into.
    pub fn nearest(&self, p: [f32; 2], reach: f32) -> Option<usize> {
        self.cars
            .iter()
            .enumerate()
            .map(|(i, c)| (i, dist(c.pos, p)))
            .filter(|&(_, d)| d < reach + LENGTH / 2.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The player's character gets into car `i`: from now on only `drive` moves it.
    pub fn take(&mut self, i: usize) {
        if let Some(c) = self.cars.get_mut(i) {
            c.kept = true;
            c.speed = c.speed.min(2.0);
        }
    }

    /// Drives car `i` `dt` seconds on: `gas` forward (below 0, brake then back), `steer` to the
    /// right (-1 to 1), `fast` for top speed. It stays on `ground` (where people can walk: roads,
    /// squares, open land) and stops against anything else, and against the other cars. Returns
    /// how fast it was going when it ran into something, or 0.
    pub fn drive(
        &mut self,
        i: usize,
        dt: f32,
        gas: f32,
        steer: f32,
        fast: bool,
        ground: &NavGrid,
    ) -> f32 {
        let dt = dt.clamp(0.0, 0.1);
        let others: Vec<[f32; 2]> = self
            .cars
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != i)
            .map(|(_, c)| c.pos)
            .collect();
        let Some(c) = self.cars.get_mut(i) else {
            return 0.0;
        };
        let top = if fast { DRIVE_FAST } else { DRIVE_TOP };
        let toward = |v: f32, to: f32, by: f32| v + (to - v).clamp(-by, by);
        c.speed = if gas > 0.1 {
            if c.speed < -0.2 {
                toward(c.speed, 0.0, DRIVE_BRAKE * dt)
            } else {
                toward(c.speed, top * gas.min(1.0), DRIVE_GAS * dt)
            }
        } else if gas < -0.1 {
            if c.speed > 0.2 {
                toward(c.speed, 0.0, DRIVE_BRAKE * dt)
            } else {
                toward(c.speed, -REVERSE * (-gas).min(1.0), DRIVE_GAS * dt)
            }
        } else {
            toward(c.speed, 0.0, COAST * dt)
        };
        // Like a car: it turns only while it moves, tighter when slow, the other way backwards.
        let rate = (c.speed / WHEELBASE * STEER).clamp(-2.2, 2.2);
        c.yaw -= steer.clamp(-1.0, 1.0) * rate * dt;
        let step = c.speed * dt;
        let next = [c.pos[0] + c.yaw.sin() * step, c.pos[1] + c.yaw.cos() * step];
        // Its front (or back, going backwards) corners must be on the ground, and clear of cars.
        let ahead = if c.speed >= 0.0 { 1.0 } else { -1.0 } * LENGTH / 2.0;
        let (s, co) = c.yaw.sin_cos();
        let corner = |side: f32| {
            [
                next[0] + s * ahead + co * side,
                next[1] + co * ahead - s * side,
            ]
        };
        let open = [-WIDTH / 2.0, 0.0, WIDTH / 2.0]
            .iter()
            .all(|&side| ground.height_at(corner(side)).is_some())
            && others.iter().all(|o| dist(*o, next) > LENGTH * 0.9);
        if open {
            c.pos = next;
            if let Some(y) = ground.height_at(next) {
                c.y = y;
            }
            0.0
        } else {
            let was = c.speed.abs();
            c.speed = 0.0;
            was
        }
    }

    /// Where the character gets out of car `i`: beside it (the left, else the right, else behind),
    /// on `ground`. The car stays where it is.
    pub fn get_out(&mut self, i: usize, ground: &NavGrid) -> Option<[f32; 2]> {
        let c = self.cars.get_mut(i)?;
        c.speed = 0.0;
        let (s, co) = c.yaw.sin_cos();
        let side = WIDTH / 2.0 + 0.8;
        let back = LENGTH / 2.0 + 0.8;
        [
            [c.pos[0] + co * side, c.pos[1] - s * side],
            [c.pos[0] - co * side, c.pos[1] + s * side],
            [c.pos[0] - s * back, c.pos[1] - co * back],
            [c.pos[0] + s * back, c.pos[1] + co * back],
        ]
        .into_iter()
        .find(|p| ground.height_at(*p).is_some())
    }

    /// Whether car `i`, as it goes now, runs into someone at `p` (x, z): its front (or back,
    /// reversing) over them above 2 m/s. Returns the way they are pushed (x, z, length 1).
    pub fn runs_over(&self, i: usize, p: [f32; 2]) -> Option<[f32; 2]> {
        let c = self.cars.get(i)?;
        let way = if c.speed >= 0.0 { 1.0 } else { -1.0 };
        let ahead = [c.yaw.sin() * way, c.yaw.cos() * way];
        let (dx, dz) = (p[0] - c.pos[0], p[1] - c.pos[1]);
        let along = dx * ahead[0] + dz * ahead[1];
        let side = (dx * ahead[1] - dz * ahead[0]).abs();
        (c.speed.abs() > 2.0
            && along > 0.0
            && along < LENGTH / 2.0 + 0.6
            && side < WIDTH / 2.0 + 0.3)
            .then_some(ahead)
    }

    /// Where the camera is and what it looks at while driving car `i`: behind and above it.
    pub fn camera(&self, i: usize) -> Option<(Vec3, Vec3)> {
        let c = self.cars.get(i)?;
        let at = Vec3::new(c.pos[0], c.y + 1.2, c.pos[1]);
        let behind = Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos()) * -8.0;
        Some((at + behind + Vec3::Y * 2.6, at))
    }

    /// Where the cars are and how they move (x, z each), for people to keep clear of.
    pub fn moving(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
        self.cars
            .iter()
            .map(|c| (c.pos, [c.yaw.sin() * c.speed, c.yaw.cos() * c.speed]))
    }

    /// Each car of `paint` as a matrix (16 floats), appended to `out`.
    pub fn instances(&self, paint: usize, out: &mut Vec<f32>) {
        for c in self.cars.iter().filter(|c| c.paint == paint) {
            let m = Mat4::from_rotation_translation(
                Quat::from_rotation_y(c.yaw),
                Vec3::new(c.pos[0], c.y, c.pos[1]),
            );
            out.extend(m.to_cols_array());
        }
    }

    pub fn count(&self, paint: usize) -> usize {
        self.cars.iter().filter(|c| c.paint == paint).count()
    }
}

/// The colours cars come in.
pub const COLOURS: [[f32; 3]; PAINTS] = [
    [0.55, 0.06, 0.05], // red
    [0.08, 0.18, 0.45], // blue
    [0.75, 0.75, 0.72], // white
    [0.06, 0.06, 0.07], // black
];

/// Corners of a car's mesh (eleven boxes).
pub const CORNERS: u32 = 11 * 36;

/// A car facing +z, standing on y = 0: body, cabin with dark windows, four wheels, and lights that
/// glow (colours above 1). Vertices as the players take them (position, normal, colour).
pub fn car_mesh(paint: [f32; 3]) -> Vec<f32> {
    let mut v = Vec::new();
    let mut piece = |size: Vec3, at: Vec3, colour: [f32; 3]| {
        let cube = crate::effects::cube(colour);
        for c in cube.as_chunks::<9>().0 {
            v.extend((Vec3::new(c[0], c[1], c[2]) * size + at).to_array());
            v.extend_from_slice(&c[3..9]);
        }
    };
    let (w, l) = (WIDTH, LENGTH);
    piece(Vec3::new(w, 0.65, l), Vec3::new(0.0, 0.62, 0.0), paint);
    piece(
        Vec3::new(w * 0.86, 0.5, l * 0.5),
        Vec3::new(0.0, 1.18, -0.15),
        [0.05, 0.07, 0.1],
    );
    piece(
        Vec3::new(w * 0.8, 0.06, l * 0.46),
        Vec3::new(0.0, 1.45, -0.15),
        paint,
    );
    for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        piece(
            Vec3::new(0.25, 0.6, 0.6),
            Vec3::new(x * (w / 2.0 - 0.05), 0.3, z * (l / 2.0 - 0.8)),
            [0.03, 0.03, 0.03],
        );
    }
    for x in [-0.6, 0.6] {
        piece(
            Vec3::new(0.32, 0.14, 0.05),
            Vec3::new(x, 0.72, l / 2.0),
            [2.0, 1.9, 1.6],
        );
        piece(
            Vec3::new(0.32, 0.14, 0.05),
            Vec3::new(x, 0.72, -l / 2.0),
            [1.6, 0.1, 0.08],
        );
    }
    v
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The shorter way round from one angle to another.
fn turn_to(from: f32, to: f32) -> f32 {
    let d = (to - from).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI {
        d - std::f32::consts::TAU
    } else {
        d
    }
}

/// The way moved to the right of the road's middle (where there is road there): points every 3 m,
/// each moved `KEEP_RIGHT` m to the right of the way it goes.
fn keep_right(roads: &NavGrid, way: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for leg in way.windows(2) {
        let (a, b) = (leg[0], leg[1]);
        let len = dist(a, b);
        if len < 1e-3 {
            continue;
        }
        let (ux, uz) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
        // Right of going (ux, uz), y up: forward × up = (-uz, ux).
        let right = [-uz, ux];
        let steps = (len / 3.0).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let q = [p[0] + right[0] * KEEP_RIGHT, p[1] + right[1] * KEEP_RIGHT];
            let ok = roads.cell_of(q).is_some_and(|c| roads.walkable(c));
            out.push(if ok { q } else { p });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square block of roads 8 m wide round a 60 m block, everything else off the road.
    fn town() -> (NavGrid, Vec<u8>) {
        let (w, h) = (90, 90);
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w,
            h,
            max_step: 0.4,
            heights: vec![0.0; w * h],
        };
        let mut bits = vec![0u8; (w * h).div_ceil(8)];
        for z in 0..h {
            for x in 0..w {
                let ring = |v: usize| (10..18).contains(&v) || (72..80).contains(&v);
                let inside = (10..80).contains(&x) && (10..80).contains(&z);
                if inside && (ring(x) || ring(z)) {
                    let i = z * w + x;
                    bits[i / 8] |= 1 << (i % 8);
                }
            }
        }
        (g, bits)
    }

    #[test]
    fn cars_drive_the_roads_and_keep_on_them() {
        let (g, bits) = town();
        let mut t = Traffic::new(&g, &bits, 4, 9);
        assert_eq!(t.cars.len(), 4);
        let mut fastest = 0.0f32;
        let mut went = 0.0;
        let mut closest = f32::MAX;
        for _ in 0..60 * 60 {
            let before: Vec<[f32; 2]> = t.cars.iter().map(|c| c.pos).collect();
            t.step(1.0 / 60.0, &[]);
            for (c, b) in t.cars.iter().zip(&before) {
                assert!(
                    t.roads.walkable(t.roads.cell_of(c.pos).unwrap()),
                    "off the road at {:?}",
                    c.pos
                );
                went += dist(c.pos, *b);
                fastest = fastest.max(c.speed);
            }
            for (i, a) in t.cars.iter().enumerate() {
                for b in &t.cars[i + 1..] {
                    let d = dist(a.pos, b.pos);
                    if d < closest {
                        closest = d;
                    }
                }
            }
        }
        eprintln!("closest two cars came: {closest} m");

        // Never inside each other (passing in opposite lanes they come by side by side).
        assert!(closest > 1.5, "cars {closest} m apart");
        assert!(fastest > CRUISE * 0.9 && fastest <= CRUISE + 1e-3);
        assert!(went > 4.0 * 60.0 * 2.0, "they drove {went} m in a minute");
    }

    #[test]
    fn the_character_drives_a_car_it_gets_into() {
        let (g, bits) = town();
        let mut t = Traffic::new(&g, &bits, 1, 3);
        t.cars[0].pos = [45.0, 30.0];
        t.cars[0].yaw = 0.0;
        assert_eq!(t.nearest([47.0, 30.0], REACH), Some(0));
        assert_eq!(t.nearest([55.0, 30.0], REACH), None);
        t.take(0);
        // Its own way no longer moves it.
        t.step(1.0, &[]);
        assert_eq!(t.cars[0].pos, [45.0, 30.0]);
        // Gas: ahead (+z), speeding up.
        for _ in 0..30 {
            t.drive(0, 0.05, 1.0, 0.0, false, &g);
        }
        let c = t.cars[0].clone();
        assert!(c.speed > 7.0 && c.speed <= DRIVE_TOP, "{}", c.speed);
        assert!(
            c.pos[1] > 34.0 && (c.pos[0] - 45.0).abs() < 1e-3,
            "{:?}",
            c.pos
        );
        // Something ahead of it at speed is run over.
        assert!(t.runs_over(0, [45.0, c.pos[1] + 2.0]).is_some());
        assert!(t.runs_over(0, [45.0, c.pos[1] - 3.0]).is_none());
        // Steering right turns it to the right (-x when going +z), as the camera sees it.
        for _ in 0..10 {
            t.drive(0, 0.05, 1.0, 1.0, false, &g);
        }
        assert!(t.cars[0].yaw < -0.2 && t.cars[0].pos[0] < 45.0);
        // Braking stops it; it does not turn standing still.
        for _ in 0..40 {
            t.drive(0, 0.05, -1.0, 0.0, false, &g);
            if t.cars[0].speed <= 0.0 {
                break;
            }
        }
        let yaw = t.cars[0].yaw;
        t.cars[0].speed = 0.0;
        t.drive(0, 0.05, 0.0, 1.0, false, &g);
        assert_eq!(t.cars[0].yaw, yaw);
        // At the edge of the ground it stops.
        t.cars[0].yaw = 0.0;
        t.cars[0].pos = [45.0, 80.0];
        let mut bumped = 0.0;
        for _ in 0..100 {
            bumped = t.drive(0, 0.05, 1.0, 0.0, true, &g).max(bumped);
        }
        assert!(
            t.cars[0].pos[1] < 90.0 - LENGTH / 2.0 + 0.5,
            "{:?}",
            t.cars[0].pos
        );
        assert!(bumped > 0.0);
        // Out: beside it, on the ground.
        let out = t.get_out(0, &g).unwrap();
        assert!((dist(out, t.cars[0].pos) - (WIDTH / 2.0 + 0.8)).abs() < 1e-3);
        assert_eq!(t.cars[0].speed, 0.0);
    }

    #[test]
    fn a_car_stops_for_someone_in_the_road() {
        let (g, bits) = town();
        let mut t = Traffic::new(&g, &bits, 1, 3);
        // Down the west road southwards, someone standing 30 m ahead in its lane.
        let c = &mut t.cars[0];
        c.pos = [13.0, 20.0];
        c.yaw = 0.0;
        c.speed = CRUISE;
        c.way = vec![[13.0, 70.0]];
        c.next = 0;
        let person = [13.0, 50.0];
        for _ in 0..60 * 10 {
            t.step(1.0 / 60.0, &[person]);
            assert!(t.hits(person).is_none());
        }
        let c = &t.cars[0];
        assert!(c.speed < 0.1, "it stopped ({} m/s)", c.speed);
        assert!(
            person[1] - c.pos[1] > LENGTH / 2.0,
            "short of them at {:?}",
            c.pos
        );
        // Someone stepping out right in front of a car going fast is hit.
        let mut t = Traffic::new(&g, &bits, 1, 3);
        let c = &mut t.cars[0];
        c.pos = [13.0, 20.0];
        c.yaw = 0.0;
        c.speed = CRUISE;
        assert_eq!(t.hits([13.2, 22.5]), Some([0.0, 1.0]));
        let mut out = Vec::new();
        t.instances(t.cars[0].paint, &mut out);
        assert_eq!(out.len(), 16);
        assert_eq!(car_mesh(COLOURS[0]).len(), CORNERS as usize * 9);
        // Someone inside a car's body is put just outside it.
        let mut p = [13.3, 20.5];
        t.push_out(&mut p);
        let c = &t.cars[0];
        let (dx, dz) = (p[0] - c.pos[0], p[1] - c.pos[1]);
        assert!(
            dx.abs() >= WIDTH / 2.0 + 0.34 || dz.abs() >= LENGTH / 2.0 + 0.34,
            "{p:?}"
        );
    }
}
