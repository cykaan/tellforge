// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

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
/// How hard the tyres hold the road sideways, metres per second each second: turning harder than
/// this slides the car (a little over it at full lock and top speed, more with run).
const GRIP: f32 = 10.0;
/// Sliding sideways faster than this (metres per second) rolls the car over; tripping on
/// something (a kerb it cannot go over, a wall) rolls it from `TRIP`.
pub const ROLL_SLIDE: f32 = 8.0;
const TRIP: f32 = 3.0;
/// Rolling or lying on its roof it slides to a stop, metres per second each second.
const SCRAPE: f32 = 7.0;
const FALL: f32 = 9.8;
/// Skid marks kept on the ground (the oldest go first), and how far apart, metres.
pub const MARKS: usize = 900;
const MARK_EVERY: f32 = 0.35;
/// A drift car: how hard its tyres hold sideways, how fast full lock turns it (radians a second),
/// how strongly it comes back in line with the way it goes, and how hard it pulls.
const DRIFT_GRIP: f32 = 9.5;
const DRIFT_TURN: f32 = 2.1;
const DRIFT_LINE: f32 = 2.2;
const DRIFT_GAS: f32 = 9.0;
/// A slide counts from this fast sideways (metres per second), and ends this long after (seconds).
const DRIFT_FROM: f32 = 2.5;
const DRIFT_ENDS: f32 = 0.9;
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
    /// Seconds it has faced its way and could not go (its way leaves the road just there).
    blocked: f32,
    /// Taken by the player's character: it drives it, or left it parked. It no longer goes its
    /// own way.
    pub kept: bool,
    /// How it moves when driven: sliding, rolling, in the air.
    pub ride: Ride,
}

/// A driven car's own motion, past going where it points: its tyres slide when it turns harder
/// than they hold, a hard slide rolls it over (it may land on its wheels or on its roof), it
/// leaves the ground over a crest and bounces off what it runs into.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    /// Which way and how fast it goes (x, z), metres per second.
    pub vel: [f32; 2],
    /// Going up (metres per second), and whether it is off the ground.
    pub vy: f32,
    pub air: bool,
    /// Turned over about its length (radians, 0 on its wheels, π on its roof) and how fast.
    pub roll: f32,
    pub spin: f32,
    /// Its nose up (radians) and its lean in a turn (radians, as it is drawn).
    pub pitch: f32,
    pub lean: f32,
    /// Sliding sideways just now, metres per second.
    pub slide: f32,
    /// On its roof: it no longer drives.
    pub wrecked: bool,
    /// Metres gone since the last skid mark.
    marked: f32,
    /// Set up for drifting: it slides easily, holds a slide on the gas and never rolls over.
    pub drift: Option<Drift>,
    /// How hurt it is (the hits it took, metres per second, added up; on its roof it is done
    /// for), seconds it has burnt, and whether it has blown up.
    pub damage: f32,
    pub burnt: f32,
    pub blown: bool,
}

/// A drift car's slide and its points.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drift {
    /// Pulled by the player: the back wheels lock and let go.
    pub handbrake: bool,
    /// How fast it turns just now (radians a second).
    turn: f32,
    /// Which way the camera looks (radians): between where it points and where it goes.
    view: f32,
    /// This slide's points so far, how long it has gone on, and how long ago it last slid.
    pub points: f32,
    pub time: f32,
    since: f32,
    /// Points of the slides that ended well, not yet taken by the game.
    pub earned: f32,
    /// Slides lost by running into something.
    pub lost: u32,
}

impl Drift {
    /// Which way it is seen from behind (radians): see `Traffic::camera`.
    pub fn view(&self) -> f32 {
        self.view
    }

    /// What the slide's points are multiplied by: one more every two seconds, five at most.
    pub fn times(&self) -> f32 {
        (1.0 + (self.time / 2.0).floor()).min(5.0)
    }

    /// `dt` seconds on: sliding `side` m/s sideways at `speed`, or run into something (`hit`).
    fn count(&mut self, dt: f32, side: f32, speed: f32, hit: bool) {
        if hit && self.points > 0.0 {
            self.lost += 1;
            (self.points, self.time) = (0.0, 0.0);
        } else if side > DRIFT_FROM && speed > 4.0 {
            self.points += side * speed * dt * 1.5;
            self.time += dt;
            self.since = 0.0;
        } else if self.points > 0.0 {
            self.since += dt;
            if self.since > DRIFT_ENDS {
                self.earned += (self.points * self.times()).round();
                (self.points, self.time) = (0.0, 0.0);
            }
        }
    }
}

impl Ride {
    /// Rolling over just now (not yet come to rest).
    pub fn rolling(&self) -> bool {
        self.spin != 0.0
    }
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
    /// Which joined-up stretch of road each cell is in: a car is never sent where no road goes.
    areas: Vec<u32>,
    /// The car a way is being looked for, and from which cell: a little each step, one car at a
    /// time, so that no frame waits for a long search.
    planning: Option<(usize, usize)>,
    turn: usize,
    seed: u64,
    /// Skid marks: where (x, y, z) and which way (radians), a ring of `MARKS`.
    marks: Vec<[f32; 4]>,
    next_mark: usize,
}

/// How many road cells the searches for the cars' ways look at in one step, at most.
const PLAN_CELLS: usize = 2_000;

/// How many colours cars come in (one mesh each).
pub const PAINTS: usize = 5;
/// The drift car's own colour: no other car has it.
pub const DRIFT_PAINT: usize = PAINTS - 1;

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
        let mut finder = Finder::default();
        let areas = finder.areas(&roads);
        let mut t = Traffic {
            cars: Vec::new(),
            roads,
            cells: cells.clone(),
            wide,
            finder,
            areas,
            planning: None,
            turn: 0,
            seed: seed | 1,
            marks: Vec::new(),
            next_mark: 0,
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
                paint: k % DRIFT_PAINT,
                waited: 0.0,
                blocked: 0.0,
                kept: false,
                ride: Ride::default(),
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

    /// Finds cars their next way: to a new place on the roads 40 to 160 m from where the last one
    /// ends, on the right. A car on the last leg of its way is given the next one, so it drives
    /// on without stopping. Looks at `PLAN_CELLS` cells at most; a long search goes on next step.
    fn plan(&mut self) {
        let mut nodes = PLAN_CELLS;
        for _ in 0..self.cars.len() {
            if nodes == 0 {
                return;
            }
            let (i, start) = match self.planning {
                // Taken by the player, or thrown off its way, since: looked for afresh.
                Some((i, _)) if self.cars[i].kept => {
                    self.planning = None;
                    continue;
                }
                Some(p) => p,
                None => {
                    self.turn = (self.turn + 1) % self.cars.len();
                    let i = self.turn;
                    let c = &self.cars[i];
                    if c.kept || c.next + 1 < c.way.len() {
                        continue;
                    }
                    let from = c.way.last().copied().unwrap_or(c.pos);
                    // From the road cell nearest to it (it may be over the kerb).
                    let Some(start) = self.nearest_road(from) else {
                        continue;
                    };
                    let Some(goal) = self.somewhere(start) else {
                        continue;
                    };
                    self.finder.begin(&self.roads, start, goal);
                    (i, start)
                }
            };
            match self.finder.go_on(&self.roads, &mut nodes) {
                rr_nav::Search::Going => self.planning = Some((i, start)),
                rr_nav::Search::Nowhere => self.planning = None,
                rr_nav::Search::Found(cells) => {
                    self.planning = None;
                    let way = rr_nav::straighten(&self.roads, &cells);
                    let way = keep_right(&self.roads, &way);
                    let c = &mut self.cars[i];
                    // What it has driven is forgotten; what is left of its way comes first.
                    c.way.drain(..c.next.min(c.way.len()));
                    c.next = 0;
                    c.way.extend(way);
                }
            }
        }
    }

    /// A road cell 40 to 160 m from `start` that a road goes to (`None` when none came up).
    fn somewhere(&mut self, start: usize) -> Option<usize> {
        let (here, area) = (self.roads.centre(start), self.areas[start]);
        (0..40).find_map(|_| {
            let r = self.rand();
            let gc = self.cells[(r * self.cells.len() as f32) as usize % self.cells.len()];
            let d = dist(here, self.roads.centre(gc));
            ((40.0..160.0).contains(&d) && self.areas[gc] == area).then_some(gc)
        })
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
        self.plan();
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
            let on_road = |p: [f32; 2]| {
                self.roads
                    .cell_of(p)
                    .is_some_and(|k| self.roads.walkable(k))
            };
            // Pushed over the kerb by another car, it drives along it back onto the road.
            let over = !on_road(c.pos) && self.roads.cell_of(to).is_some_and(|k| self.wide[k]);
            if on_road(to) || over {
                c.pos = to;
            } else {
                // Off the road: stop, and turn where it stands towards its way. Facing it and
                // still in the way of something, find a new one from here.
                c.speed = 0.0;
                c.blocked = if diff.abs() < 0.2 {
                    c.blocked + dt
                } else {
                    0.0
                };
                if c.blocked > 1.0 {
                    c.blocked = 0.0;
                    c.way.clear();
                    c.next = 0;
                    if self.planning.is_some_and(|p| p.0 == i) {
                        self.planning = None;
                    }
                }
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
            if !c.ride.wrecked && !c.ride.rolling() {
                c.ride.vel = [c.yaw.sin() * c.speed, c.yaw.cos() * c.speed];
            }
        }
    }

    /// Puts a drift car on the road for the character to drive: on the widest piece of road not too
    /// far from `at`, facing its longest way. Gives its number (none if there is no room).
    pub fn drift_car(&mut self, at: [f32; 2]) -> Option<usize> {
        let r = &self.roads;
        let on = |x: f32, z: f32| r.cell_of([x, z]).is_some_and(|c| self.wide[c]);
        let clear = |p: [f32; 2], a: f32, most: f32| {
            let mut d = 0.0;
            while d < most && on(p[0] + a.sin() * d, p[1] + a.cos() * d) {
                d += 1.0;
            }
            d
        };
        let ways = |n: usize| (0..n).map(move |k| k as f32 * std::f32::consts::TAU / n as f32);
        // The nearest road decides which stretch: one it can be driven from.
        let near = |c: &usize| dist(r.centre(*c), at);
        let home = *self
            .cells
            .iter()
            .min_by(|a, b| near(a).total_cmp(&near(b)))?;
        let (area, reach) = (self.areas[home], near(&home) + 120.0);
        let mut best: Option<(f32, [f32; 2], f32)> = None;
        for &c in &self.cells {
            let p = r.centre(c);
            if self.areas[c] != area
                || dist(p, at) > reach
                || self.cars.iter().any(|o| dist(o.pos, p) < LENGTH * 2.0)
            {
                continue;
            }
            // Room round it, and the longest straight ahead with some behind.
            let room = ways(8).map(|a| clear(p, a, 10.0)).fold(f32::MAX, f32::min);
            if room < 2.0 {
                continue;
            }
            let (long, yaw) = ways(24)
                .map(|a| (clear(p, a, 70.0), a))
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            let score = room * 2.0 + long * 0.5 - dist(p, at) * 0.1;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, p, yaw));
            }
        }
        let (_, p, yaw) = best?;
        let mut car = Car::parked(p, yaw, DRIFT_PAINT);
        car.y = r.height_at(p).unwrap_or(0.0);
        car.ride.drift = Some(Drift {
            view: yaw,
            ..Drift::default()
        });
        self.cars.push(car);
        Some(self.cars.len() - 1)
    }

    /// Points of car `i`'s slides that ended well since this was last asked.
    pub fn earned(&mut self, i: usize) -> f32 {
        self.cars
            .get_mut(i)
            .and_then(|c| c.ride.drift.as_mut())
            .map_or(0.0, |d| std::mem::take(&mut d.earned))
    }

    /// Drives car `i` `dt` seconds on: `gas` forward (below 0, brake then back), `steer` to the
    /// right (-1 to 1), `fast` for top speed. It stays on `ground` (where people can walk: roads,
    /// squares, open land) and bounces off anything else, and off the other cars. Turning hard
    /// at speed it slides; sliding too hard, or into something, it rolls over; over a crest it
    /// leaves the ground. Returns how hard it hit something (metres per second), or 0.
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
        let mut hit = 0.0f32;
        let mut marks = Vec::new();
        let Some(c) = self.cars.get_mut(i) else {
            return 0.0;
        };
        // Small steps, so a fast car neither passes through a wall nor shakes on a slope.
        let n = (dt / 0.02).ceil().max(1.0);
        for _ in 0..n as usize {
            hit = hit.max(ride_step(
                c,
                dt / n,
                gas,
                steer,
                fast,
                ground,
                &others,
                &mut marks,
            ));
        }
        for m in marks {
            if self.marks.len() < MARKS {
                self.marks.push(m);
            } else {
                self.marks[self.next_mark] = m;
            }
            self.next_mark = (self.next_mark + 1) % MARKS;
        }
        hit
    }

    /// Where the character gets out of car `i`: beside it (the left, else the right, else behind),
    /// on `ground`. The car stays where it is.
    pub fn get_out(&mut self, i: usize, ground: &NavGrid) -> Option<[f32; 2]> {
        let c = self.cars.get_mut(i)?;
        c.speed = 0.0;
        if !c.ride.rolling() {
            c.ride.vel = [0.0; 2];
        }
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
        // A drift is seen from behind where it goes, lower and nearer, so the slide shows.
        if let Some(d) = c.ride.drift {
            let ahead = Vec3::new(d.view.sin(), 0.0, d.view.cos());
            return Some((at - ahead * 8.2 + Vec3::Y * 2.1, at + ahead * 2.5));
        }
        let behind = Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos()) * -8.0;
        Some((at + behind + Vec3::Y * 2.6, at))
    }

    /// Car `i`'s headlights: between them, and the way they point (a little down). None once it is
    /// wrecked.
    pub fn beam(&self, i: usize) -> Option<(Vec3, Vec3)> {
        let c = self.cars.get(i).filter(|c| !c.ride.wrecked)?;
        let m = c.matrix();
        Some((
            m.transform_point3(Vec3::new(0.0, 0.61, LENGTH / 2.0 + 0.1)),
            m.transform_vector3(Vec3::new(0.0, -0.045, 1.0)).normalize(),
        ))
    }

    /// Where the cars are and how they move (x, z each), for people to keep clear of.
    pub fn moving(&self) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
        self.cars.iter().map(|c| {
            let v = if c.kept {
                c.ride.vel
            } else {
                [c.yaw.sin() * c.speed, c.yaw.cos() * c.speed]
            };
            (c.pos, v)
        })
    }

    /// Each car of `paint` as a matrix (16 floats), appended to `out`; `PAINTS` for the skid marks.
    pub fn instances(&self, paint: usize, out: &mut Vec<f32>) {
        if paint == PAINTS {
            for m in &self.marks {
                let at = Vec3::new(m[0], m[1] + 0.03, m[2]);
                out.extend(
                    Mat4::from_rotation_translation(Quat::from_rotation_y(m[3]), at)
                        .to_cols_array(),
                );
            }
            return;
        }
        for c in self.cars.iter().filter(|c| c.paint == paint) {
            out.extend(c.matrix().to_cols_array());
        }
    }

    pub fn count(&self, paint: usize) -> usize {
        if paint == PAINTS {
            return self.marks.len();
        }
        self.cars.iter().filter(|c| c.paint == paint).count()
    }

    /// How many matrices `instances` may give for one paint at most.
    pub fn most(&self) -> usize {
        (self.cars.len() + 1).max(MARKS)
    }
}

impl Car {
    /// A car standing at `pos` facing `yaw`, painted `paint`, going nowhere of its own.
    pub fn parked(pos: [f32; 2], yaw: f32, paint: usize) -> Car {
        Car {
            pos,
            y: 0.0,
            yaw,
            speed: 0.0,
            way: Vec::new(),
            next: 0,
            paint,
            waited: 0.0,
            blocked: 0.0,
            kept: true,
            ride: Ride::default(),
        }
    }

    /// Where it is and how it is turned: on its heading, then tipped over (nose up, rolled,
    /// leaning in a turn) about its middle, and lifted so that it rests on its lowest corner.
    pub fn matrix(&self) -> Mat4 {
        let r = &self.ride;
        let tip = Quat::from_rotation_x(-r.pitch) * Quat::from_rotation_z(r.roll + r.lean);
        let mid = Vec3::new(0.0, 0.75, 0.0);
        // The lowest corner of its box once tipped: lift it to stand there, not sink.
        let mut low = 0.0f32;
        for x in [-WIDTH / 2.0, WIDTH / 2.0] {
            for y in [0.0, 1.5] {
                for z in [-LENGTH / 2.0, LENGTH / 2.0] {
                    low = low.min((tip * (Vec3::new(x, y, z) - mid) + mid).y);
                }
            }
        }
        let lift = -low;
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(self.yaw),
            Vec3::new(self.pos[0], self.y + lift, self.pos[1]),
        ) * Mat4::from_translation(mid)
            * Mat4::from_quat(tip)
            * Mat4::from_translation(-mid)
    }
}

/// One small step of a driven car (see `Traffic::drive`). Skid marks it leaves go to `marks`.
#[allow(clippy::too_many_arguments)]
fn ride_step(
    c: &mut Car,
    dt: f32,
    gas: f32,
    steer: f32,
    fast: bool,
    ground: &NavGrid,
    others: &[[f32; 2]],
    marks: &mut Vec<[f32; 4]>,
) -> f32 {
    let toward = |v: f32, to: f32, by: f32| v + (to - v).clamp(-by, by);
    let r = &mut c.ride;
    let (s, co) = c.yaw.sin_cos();
    // Ahead, and to the right (steering right turns it that way, see below).
    let fwd = [s, co];
    let right = [-co, s];
    let mut f = r.vel[0] * fwd[0] + r.vel[1] * fwd[1];
    let mut side = r.vel[0] * right[0] + r.vel[1] * right[1];
    let on_wheels = !r.air && !r.rolling() && !r.wrecked && !r.blown;
    let mut braking = false;
    if on_wheels {
        let top = if fast { DRIVE_FAST } else { DRIVE_TOP };
        f = if gas > 0.1 {
            if f < -0.2 {
                braking = true;
                toward(f, 0.0, DRIVE_BRAKE * dt)
            } else if r.drift.is_some_and(|d| d.handbrake) {
                toward(f, 0.0, COAST * dt)
            } else {
                let pull = if r.drift.is_some() {
                    DRIFT_GAS
                } else {
                    DRIVE_GAS
                };
                toward(f, top * gas.min(1.0), pull * dt)
            }
        } else if gas < -0.1 {
            if f > 0.2 {
                braking = f > 6.0;
                toward(f, 0.0, DRIVE_BRAKE * dt)
            } else {
                toward(f, -REVERSE * (-gas).min(1.0), DRIVE_GAS * dt)
            }
        } else {
            toward(f, 0.0, COAST * dt)
        };
        // Like a car: it turns only while it moves, tighter when slow, the other way backwards;
        // at speed no tighter than a little past what the tyres hold, so a hard turn slides.
        let most = (GRIP * if fast { 1.7 } else { 1.3 } / f.abs().max(0.1)).min(2.2);
        // Sliding, the front tyres hold less too: it turns less, so a slide settles (a little
        // sideways normally, hard with run).
        let rate = (f / WHEELBASE * STEER).clamp(-most, most)
            / (1.0 + side.abs() / if fast { 18.0 } else { 3.0 });
        let turn = match &mut r.drift {
            None => steer.clamp(-1.0, 1.0) * rate,
            // Set up for drifting: full lock turns it faster than the tyres turn its way, so the
            // back comes round; it settles at an angle, held on the gas, and straightens by
            // itself when let go. (Slowly it turns like any car.)
            Some(d) => {
                let angle = side.atan2(f.abs().max(1.0));
                let most = (f.abs() / WHEELBASE * STEER).min(1.0);
                let (more, line) = if d.handbrake { (1.35, 0.5) } else { (1.0, 1.0) };
                let want = steer.clamp(-1.0, 1.0) * DRIFT_TURN * more * f.signum()
                    + angle * DRIFT_LINE * line;
                d.turn = toward(d.turn, want * most, dt * 9.0);
                d.turn
            }
        };
        c.yaw -= turn * dt;
        // The car turned under its motion: what went ahead now goes partly sideways.
        let (s2, co2) = c.yaw.sin_cos();
        let v = [fwd[0] * f + right[0] * side, fwd[1] * f + right[1] * side];
        let (fwd2, right2) = ([s2, co2], [-co2, s2]);
        f = v[0] * fwd2[0] + v[1] * fwd2[1];
        side = v[0] * right2[0] + v[1] * right2[1];
        // The tyres take the sideways part back, as far as they hold; a slide scrubs speed.
        let held = dt
            * match r.drift {
                None => GRIP,
                Some(d) if d.handbrake => DRIFT_GRIP * 0.7,
                Some(_) => DRIFT_GRIP,
            };
        let slid = (side.abs() - held).max(0.0);
        side = side.signum() * slid;
        f = toward(f, 0.0, slid.min(4.0) * 0.35 * dt);
        r.lean = toward(r.lean, (-turn * f * 0.004).clamp(-0.08, 0.08), dt * 0.6);
        r.vel = [
            fwd2[0] * f + right2[0] * side,
            fwd2[1] * f + right2[1] * side,
        ];
        if side.abs() > ROLL_SLIDE && r.drift.is_none() {
            start_roll(r, side);
        }
    } else {
        // Rolling, on its roof, or in the air: no say in where it goes. On the ground it scrapes.
        if !r.air {
            let sp = r.vel[0].hypot(r.vel[1]);
            let by = if r.rolling() { SCRAPE * 1.4 } else { SCRAPE } * dt;
            let k = if sp > 1e-3 {
                (sp - by).max(0.0) / sp
            } else {
                0.0
            };
            r.vel = [r.vel[0] * k, r.vel[1] * k];
        }
        r.lean = toward(r.lean, 0.0, dt);
    }
    r.slide = side.abs();
    // Rolling: as fast as it slides along, till it slows; then it settles on wheels or roof.
    if r.rolling() {
        let sp = r.vel[0].hypot(r.vel[1]);
        r.spin = r.spin.signum() * (sp / 3.0).clamp(2.0, 6.0);
        r.roll += r.spin * dt;
        // Once over it goes at least onto its roof: a car tipped past its side does not stand
        // up again by itself.
        if sp < 2.5 && !r.air && r.roll.abs() > std::f32::consts::PI * 0.8 {
            r.spin = 0.0;
        }
    } else if r.roll != 0.0 {
        let half = std::f32::consts::PI;
        let rest = (r.roll / half).round() * half;
        r.roll = toward(r.roll, rest, dt * 4.0);
        if r.roll == rest {
            let up = (rest / half).round() as i64 % 2 == 0;
            r.wrecked = !up;
            r.roll = if up { 0.0 } else { half };
        }
    }
    // Where it goes: clear of the edge of the ground (all four corners) and of other cars.
    let step = [r.vel[0] * dt, r.vel[1] * dt];
    let next = [c.pos[0] + step[0], c.pos[1] + step[1]];
    let (s, co) = c.yaw.sin_cos();
    let corner = |p: [f32; 2], a: f32, b: f32| [p[0] + s * a + co * b, p[1] + co * a - s * b];
    let (hl, hw) = (LENGTH / 2.0, WIDTH / 2.0);
    // On ground means on a cell someone can walk on: a wall one cell thick stops it too. (A
    // corner already off the ground, as a car parked over a kerb has, does not hold it.)
    let on = |p: [f32; 2]| ground.cell_of(p).is_some_and(|k| ground.walkable(k));
    let open = [
        (hl, hw),
        (hl, -hw),
        (-hl, hw),
        (-hl, -hw),
        (hl, 0.0),
        (-hl, 0.0),
    ]
    .iter()
    .all(|&(a, b)| on(corner(next, a, b)) || !on(corner(c.pos, a, b)))
        && others.iter().all(|o| dist(*o, next) > LENGTH * 0.9);
    let mut hit = 0.0;
    if open {
        let gone = step[0].hypot(step[1]);
        c.pos = next;
        // Up and down: on the ground it follows it, unless the ground falls away faster than it
        // would fall (over a crest at speed): then it flies.
        let below = ground.height_at(next).unwrap_or(c.y);
        if r.air {
            r.vy -= FALL * dt;
            c.y += r.vy * dt;
            if c.y <= below {
                hit = (-r.vy - 4.0).max(0.0);
                c.y = below;
                r.vy = 0.0;
                r.air = false;
                // Landing hard while sliding trips it over.
                if r.slide > TRIP && hit > 0.0 && !r.rolling() && r.drift.is_none() {
                    start_roll(r, side);
                }
            }
        } else {
            let climb = (below - c.y) / dt.max(1e-4);
            // (How fast it climbs, smoothed: a kerb is a bump, not a ramp to fly off.)
            if climb < r.vy - FALL * dt * 1.5 && r.vy > 2.5 {
                r.air = true;
                r.vy -= FALL * dt;
                c.y += r.vy * dt;
            } else {
                r.vy += (climb.clamp(-20.0, 20.0) - r.vy) * (dt * 8.0).min(1.0);
                c.y = below;
            }
        }
        // Nose up or down: along the ground, or as it flies.
        let along = |a: f32| ground.height_at([next[0] + s * a, next[1] + co * a]);
        let want = if r.air {
            (r.vy / f.abs().max(4.0)).atan() * 0.6
        } else {
            match (along(hl), along(-hl)) {
                (Some(a), Some(b)) => ((a - b) / LENGTH).atan(),
                _ => 0.0,
            }
        };
        r.pitch = toward(r.pitch, want, dt * 2.5);
        // Skid marks from the back wheels while it slides or brakes hard on the ground.
        if !r.air && !r.wrecked && (r.slide > 2.0 || braking || r.rolling()) {
            r.marked += gone;
            if r.marked > MARK_EVERY {
                r.marked = 0.0;
                let way = r.vel[0].atan2(r.vel[1]);
                for b in [-0.75, 0.75] {
                    let p = [c.pos[0] - s * 1.3 + co * b, c.pos[1] - co * 1.3 - s * b];
                    let y = ground.height_at(p).unwrap_or(c.y);
                    marks.push([p[0], y, p[1], way]);
                }
            }
        } else {
            r.marked = MARK_EVERY;
        }
    } else {
        // It runs into something: it bounces back off it, a little; sliding into it sideways
        // trips it over.
        let sp = r.vel[0].hypot(r.vel[1]);
        hit = sp;
        if r.slide > TRIP && !r.rolling() && !r.wrecked && r.drift.is_none() {
            start_roll(r, side);
            r.vel = [-r.vel[0] * 0.2, -r.vel[1] * 0.2];
        } else {
            r.vel = [-r.vel[0] * 0.3, -r.vel[1] * 0.3];
        }
    }
    c.speed = r.vel[0] * c.yaw.sin() + r.vel[1] * c.yaw.cos();
    // A slide's points; the camera comes round to where it goes.
    if let Some(d) = &mut r.drift {
        let sp = r.vel[0].hypot(r.vel[1]);
        d.count(dt, r.slide, sp, hit > 2.0);
        let goes = if sp > 2.0 && c.speed > 0.0 {
            c.yaw + turn_to(c.yaw, r.vel[0].atan2(r.vel[1])) * 0.75
        } else {
            c.yaw
        };
        d.view += turn_to(d.view, goes) * (dt * 5.0).min(1.0);
    }
    // Hard knocks hurt it (a drift car only loses its slide); on its roof it is done for.
    if hit > 4.0 && r.drift.is_none() {
        r.damage += hit;
    }
    if r.wrecked {
        r.damage = r.damage.max(WRECKED);
    }
    hit
}

/// How hurt a car must be to smoke, and to catch fire; on its roof it counts as this hurt.
pub const SMOKES: f32 = 20.0;
pub const BURNS: f32 = 60.0;
const WRECKED: f32 = 100.0;
/// A car that burns smokes this long, burns this long more, then blows up (seconds).
pub const CATCHES: f32 = 4.0;
pub const BLOWS: f32 = 12.0;

/// The car starts rolling over, the way it slides (`side`, to the right above 0): it hops up.
fn start_roll(r: &mut Ride, side: f32) {
    r.spin = if side > 0.0 { 1.0 } else { -1.0 } * 3.0;
    if !r.air {
        r.air = true;
        r.vy = 2.5;
    }
}

/// A skid mark on the ground: a dark strip, facing +z (vertices as `car_mesh`'s).
pub fn mark_mesh() -> Vec<f32> {
    let mut v = Vec::new();
    for c in crate::effects::cube([0.02, 0.02, 0.02]).as_chunks::<9>().0 {
        v.extend((Vec3::new(c[0], c[1], c[2]) * Vec3::new(0.24, 0.01, 0.72)).to_array());
        v.extend_from_slice(&c[3..9]);
    }
    v
}

/// The meshes `instances` draws, by paint: the cars', then the skid marks'.
pub fn meshes() -> Vec<Vec<f32>> {
    let mut m: Vec<Vec<f32>> = COLOURS.iter().map(|p| car_mesh(*p)).collect();
    drift_kit(&mut m[DRIFT_PAINT]);
    m.push(mark_mesh());
    m
}

/// Gas and steering from the page's input, which shortens a push on two keys at once (W and D) to
/// length 1, as walking wants: a car wants both whole (full gas and full lock).
pub fn whole(ahead: f32, right: f32) -> (f32, f32) {
    let most = ahead.abs().max(right.abs());
    if most < 1e-4 {
        return (ahead, right);
    }
    let k = (ahead.hypot(right) / most).min(1.5);
    ((ahead * k).clamp(-1.0, 1.0), (right * k).clamp(-1.0, 1.0))
}

/// The colours cars come in.
pub const COLOURS: [[f32; 3]; PAINTS] = [
    [0.55, 0.06, 0.05], // red
    [0.08, 0.18, 0.45], // blue
    [0.75, 0.75, 0.72], // white
    [0.06, 0.06, 0.07], // black
    [1.0, 0.17, 0.015], // the drift car's orange
];

/// What makes a car a drift car: a wing over the boot, black stripes, skirts, and a glow under it.
fn drift_kit(v: &mut Vec<f32>) {
    const BLACK: [f32; 3] = [0.03, 0.03, 0.035];
    const GLOW: [f32; 3] = [0.1, 1.5, 2.2];
    let l = LENGTH / 2.0;
    let mut piece = |size: [f32; 3], mid: [f32; 3], colour: [f32; 3]| {
        for c in crate::effects::cube(colour).as_chunks::<9>().0 {
            let at = Vec3::new(c[0], c[1], c[2]) * Vec3::from(size) + Vec3::from(mid);
            v.extend(at.to_array());
            v.extend_from_slice(&c[3..9]);
        }
    };
    piece([1.62, 0.045, 0.34], [0.0, 1.27, -l + 0.16], BLACK);
    for x in [-1.0f32, 1.0] {
        piece([0.04, 0.24, 0.4], [x * 0.81, 1.24, -l + 0.16], BLACK);
        piece([0.05, 0.36, 0.12], [x * 0.5, 1.08, -l + 0.22], BLACK);
        // Stripes along the bonnet and the roof; skirts, with the glow behind them.
        piece([0.16, 0.02, 0.86], [x * 0.17, 0.885, 0.7 * l], BLACK);
        piece([0.16, 0.02, 1.02], [x * 0.17, 1.49, -0.175 * l], BLACK);
        piece([0.06, 0.12, 1.75], [x * 0.88, 0.24, 0.0], BLACK);
        piece([0.05, 0.04, 1.7], [x * 0.8, 0.16, 0.0], GLOW);
    }
    piece([1.5, 0.05, 0.2], [0.0, 0.29, l + 0.02], BLACK);
}

/// A car facing +z, standing on y = 0: a body with a bonnet and a boot, a cabin of glass between
/// painted pillars, wheels with hubs in dark arches, mirrors, and lights that glow (colours above
/// 1). Vertices as the players take them (position, normal, colour).
pub fn car_mesh(paint: [f32; 3]) -> Vec<f32> {
    const GLASS: [f32; 3] = [0.05, 0.07, 0.1];
    const RUBBER: [f32; 3] = [0.025, 0.025, 0.028];
    const TRIM: [f32; 3] = [0.05, 0.05, 0.055];
    const RIM: [f32; 3] = [0.5, 0.52, 0.55];
    let mut v: Vec<f32> = Vec::new();
    // Flat, facing away from `from`.
    let mut face = |p: &[Vec3], from: Vec3, colour: [f32; 3]| {
        for k in 1..p.len() - 1 {
            let (a, mut b, mut c) = (p[0], p[k], p[k + 1]);
            let mut n = (b - a).cross(c - a);
            if n.length_squared() < 1e-9 {
                continue;
            }
            if n.dot((a + b + c) / 3.0 - from) < 0.0 {
                std::mem::swap(&mut b, &mut c);
                n = -n;
            }
            let n = n.normalize();
            for q in [a, b, c] {
                v.extend(q.to_array());
                v.extend(n.to_array());
                v.extend(colour);
            }
        }
    };
    let at = Vec3::new;
    let (w, l) = (WIDTH / 2.0, LENGTH / 2.0);
    // The body from nose to tail: how far along, how high its top is, how wide there.
    let line = [
        (l, 0.56, 0.8),
        (0.965 * l, 0.72, 0.87),
        (0.5 * l, 0.86, 0.9),
        (0.42 * l, 0.89, 0.9),
        (-0.7 * l, 0.93, 0.9),
        (-0.95 * l, 0.87, 0.87),
        (-l, 0.6, 0.8),
    ];
    let mid = at(0.0, 0.6, 0.0);
    let ring = |&(z, y, k): &(f32, f32, f32)| {
        // Floor, belt (the widest), top edge.
        let belt = (y - 0.14).min(0.68);
        let low = if z.abs() > 0.96 * l { 0.36 } else { 0.28 };
        [
            at(w * k * 0.9, low, z),
            at(w * (k + 0.1), belt, z),
            at(w * k * 0.9, y, z),
        ]
    };
    let flip = |p: Vec3| at(-p.x, p.y, p.z);
    for s in line.windows(2) {
        let (a, b) = (ring(&s[0]), ring(&s[1]));
        for k in 0..2 {
            let q = [a[k], b[k], b[k + 1], a[k + 1]];
            face(&q, mid, paint);
            face(&q.map(flip), mid, paint);
        }
        face(&[a[2], b[2], flip(b[2]), flip(a[2])], mid, paint);
        face(&[a[0], b[0], flip(b[0]), flip(a[0])], mid, TRIM);
    }
    for e in [&line[0], &line[line.len() - 1]] {
        let r = ring(e);
        face(
            &[r[0], r[1], r[2], flip(r[2]), flip(r[1]), flip(r[0])],
            mid,
            paint,
        );
    }
    // The cabin: glass leaning in to a painted roof, pillars at its corners and in the middle.
    let foot = [at(0.76, 0.88, 0.44 * l), at(0.76, 0.92, -0.72 * l)];
    let head = [at(0.6, 1.42, 0.13 * l), at(0.6, 1.42, -0.48 * l)];
    let cab = at(0.0, 1.1, -0.1 * l);
    let side = [foot[0], foot[1], head[1], head[0]];
    face(&side, cab, GLASS);
    face(&side.map(flip), cab, GLASS);
    for k in 0..2 {
        face(
            &[foot[k], head[k], flip(head[k]), flip(foot[k])],
            cab,
            GLASS,
        );
    }
    let brow = [at(0.63, 1.41, 0.15 * l), at(0.63, 1.41, -0.5 * l)];
    let roof = [at(0.54, 1.49, 0.08 * l), at(0.54, 1.49, -0.43 * l)];
    face(
        &[roof[0], roof[1], flip(roof[1]), flip(roof[0])],
        cab,
        paint,
    );
    let edge = [brow[0], brow[1], roof[1], roof[0]];
    face(&edge, cab, paint);
    face(&edge.map(flip), cab, paint);
    for k in 0..2 {
        face(
            &[brow[k], roof[k], flip(roof[k]), flip(brow[k])],
            cab,
            paint,
        );
    }
    let mut beam = |a: Vec3, b: Vec3, t: f32, colour: [f32; 3]| {
        let c = (a + b) / 2.0;
        let ring = |p: Vec3| [(t, t), (t, -t), (-t, -t), (-t, t)].map(|(x, z)| p + at(x, 0.0, z));
        let (p, q) = (ring(a), ring(b));
        for k in 0..4 {
            let n = (k + 1) % 4;
            face(&[p[k], q[k], q[n], p[n]], c, colour);
        }
    };
    let middle = (at(0.77, 0.9, -0.14 * l), at(0.61, 1.42, -0.17 * l));
    for (a, b) in [(foot[0], head[0]), (foot[1], head[1]), middle] {
        beam(a, b, 0.035, paint);
        beam(flip(a), flip(b), 0.035, paint);
    }
    // Wheels: tyre, rim and a dark arch behind, twelve-sided.
    for (x, z) in [(1.0f32, 0.62f32), (-1.0, 0.62), (1.0, -0.62), (-1.0, -0.62)] {
        let round = |r: f32, out: f32| -> [Vec3; 12] {
            std::array::from_fn(|i| {
                let a = std::f32::consts::TAU * (i as f32 + 0.5) / 12.0;
                at(x * out, (0.33 + a.sin() * r).max(0.0), z * l + a.cos() * r)
            })
        };
        let hub = at(x * 0.5, 0.33, z * l);
        let (outer, inner) = (round(0.33, 0.93), round(0.33, 0.68));
        for i in 0..12 {
            let n = (i + 1) % 12;
            face(&[outer[i], inner[i], inner[n], outer[n]], hub, RUBBER);
        }
        face(&round(0.41, 0.905), hub, TRIM);
        face(&outer, hub, RUBBER);
        face(&round(0.2, 0.94), hub, RIM);
        face(&round(0.07, 0.945), hub, TRIM);
    }
    let mut piece = |size: Vec3, mid: Vec3, colour: [f32; 3]| {
        for c in crate::effects::cube(colour).as_chunks::<9>().0 {
            v.extend((at(c[0], c[1], c[2]) * size + mid).to_array());
            v.extend_from_slice(&c[3..9]);
        }
    };
    // Bumpers, the grille, lights, plates, mirrors.
    for z in [1.0f32, -1.0] {
        piece(at(1.56, 0.13, 0.1), at(0.0, 0.41, z * (l - 0.03)), TRIM);
        piece(
            at(0.42, 0.1, 0.02),
            at(0.0, 0.42, z * (l + 0.025)),
            [0.75, 0.75, 0.72],
        );
    }
    piece(at(0.74, 0.1, 0.04), at(0.0, 0.57, l - 0.02), TRIM);
    for x in [-0.57, 0.57] {
        piece(at(0.34, 0.11, 0.08), at(x, 0.61, l - 0.03), [2.0, 1.9, 1.6]);
        piece(
            at(0.34, 0.12, 0.06),
            at(x, 0.68, -l + 0.04),
            [1.6, 0.1, 0.08],
        );
        piece(
            at(0.16, 0.1, 0.09),
            at(x * 1.6, 0.98, 0.33 * l),
            paint.map(|c| c * 0.9),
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
                // (Over the kerb by a wheel at most, when one makes room for another.)
                assert!(
                    t.wide[t.roads.cell_of(c.pos).unwrap()],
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
    fn a_car_over_the_kerb_drives_back_onto_the_road() {
        let (g, bits) = town();
        let mut t = Traffic::new(&g, &bits, 1, 5);
        // Half a metre past the edge of the road (it ends at 18).
        t.cars[0].pos = [18.5, 40.0];
        for _ in 0..60 * 20 {
            t.step(1.0 / 60.0, &[]);
        }
        let c = &t.cars[0];
        assert!(t.roads.walkable(t.roads.cell_of(c.pos).unwrap()));
        assert!(dist(c.pos, [18.5, 40.0]) > 5.0, "stuck at {:?}", c.pos);
    }

    #[test]
    fn a_road_no_car_can_get_to_is_never_looked_for() {
        // Two rings of road with nothing between them: a way is only sought within its own.
        let (g, mut bits) = town();
        for x in 42..46 {
            for z in 42..46 {
                let i = z * 90 + x;
                bits[i / 8] |= 1 << (i % 8);
            }
        }
        let mut t = Traffic::new(&g, &bits, 0, 5);
        let start = t.roads.cell_of([14.0, 14.0]).unwrap();
        for _ in 0..200 {
            if let Some(c) = t.somewhere(start) {
                assert_eq!(t.areas[c], t.areas[start]);
            }
        }
        assert_ne!(
            t.areas[t.roads.cell_of([44.0, 44.0]).unwrap()],
            t.areas[start]
        );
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
        t.cars[0].ride.vel = [0.0; 2];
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
        // Its mesh is as long and wide as it is taken to be (its wheels and mirrors a little
        // over), and stands on the ground.
        let m = car_mesh(COLOURS[0]);
        let far = |k: usize| {
            m.iter()
                .skip(k)
                .step_by(9)
                .fold(0.0f32, |a, b| a.max(b.abs()))
        };
        assert!((far(0) - WIDTH / 2.0).abs() < 0.1 && (far(2) - LENGTH / 2.0).abs() < 0.05);
        assert!(
            m.iter()
                .skip(1)
                .step_by(9)
                .all(|y| (-0.001..1.5).contains(y))
        );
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

    /// Open flat ground, 200 m square; `ramp` raises a strip across it (z from 60 to 80 rises to
    /// 4 m, then a drop).
    fn field(ramp: bool) -> NavGrid {
        let (w, h) = (200, 200);
        let mut heights = vec![0.0; w * h];
        if ramp {
            for z in 60..80 {
                for x in 0..w {
                    heights[z * w + x] = (z - 60) as f32 * 0.2;
                }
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

    fn driven(g: &NavGrid, at: [f32; 2]) -> Traffic {
        let mut t = Traffic::new(g, &vec![0u8; (g.w * g.h).div_ceil(8)], 0, 3);
        t.cars.push(Car {
            pos: at,
            y: 0.0,
            yaw: 0.0,
            speed: 0.0,
            way: Vec::new(),
            next: 0,
            paint: 0,
            waited: 0.0,
            blocked: 0.0,
            kept: false,
            ride: Ride::default(),
        });
        t.take(0);
        t
    }

    #[test]
    fn a_thin_wall_stops_a_car() {
        let mut g = field(false);
        // A wall one cell thick across z = 40.
        for x in 0..g.w {
            g.heights[40 * g.w + x] = f32::NAN;
        }
        let mut t = driven(&g, [100.0, 20.0]);
        let mut hit = 0.0f32;
        for _ in 0..80 {
            hit = hit.max(t.drive(0, 0.05, 1.0, 0.0, false, &g));
        }
        assert!(
            hit > 5.0 && t.cars[0].pos[1] < 40.0 - LENGTH / 2.0,
            "{:?}",
            t.cars[0].pos
        );
    }

    #[test]
    fn two_keys_at_once_are_full_gas_and_full_lock() {
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let (g, s) = whole(h, h);
        assert!((g - 1.0).abs() < 1e-5 && (s - 1.0).abs() < 1e-5);
        assert_eq!(whole(1.0, 0.0), (1.0, 0.0));
        assert_eq!(whole(0.0, 0.0), (0.0, 0.0));
        let (g, s) = whole(0.4, -0.2);
        assert!((g - 0.4472).abs() < 1e-3 && (s + 0.2236).abs() < 1e-3);
    }

    #[test]
    fn a_drift_car_holds_a_slide_earns_points_and_loses_them_in_a_crash() {
        let g = field(false);
        let mut t = driven(&g, [100.0, 60.0]);
        t.cars[0].ride.drift = Some(Drift::default());
        for _ in 0..40 {
            t.drive(0, 0.05, 1.0, 0.0, false, &g);
        }
        assert!(t.cars[0].ride.slide < 0.5);
        // Full lock on the gas: it slides at an angle and keeps on, never rolling over.
        let (mut least, mut most) = (f32::MAX, 0.0f32);
        for k in 0..120 {
            t.drive(0, 0.05, 1.0, 1.0, false, &g);
            let r = &t.cars[0].ride;
            assert!(!r.rolling() && !r.wrecked);
            let sp = r.vel[0].hypot(r.vel[1]);
            let angle = (r.slide / sp.max(0.1)).asin().to_degrees();
            if k > 30 {
                (least, most) = (least.min(angle), most.max(angle));
                assert!(sp > 5.0, "too slow: {sp}");
            }
        }
        assert!(least > 15.0 && most < 70.0, "{least} to {most} degrees");
        let d = t.cars[0].ride.drift.unwrap();
        assert!(d.points > 100.0 && d.times() >= 3.0, "{d:?}");
        assert_eq!(t.earned(0), 0.0, "not before the slide ends");
        // Let go: it straightens, and the points are its own, once.
        for _ in 0..50 {
            t.drive(0, 0.05, 0.4, 0.0, false, &g);
        }
        assert!(t.cars[0].ride.slide < 0.5);
        assert!(t.earned(0) > 300.0 && t.earned(0) == 0.0);
        // Into something while sliding: this slide is lost.
        let mut d = Drift {
            points: 50.0,
            ..Drift::default()
        };
        d.count(0.1, 5.0, 10.0, true);
        assert_eq!((d.points, d.earned, d.lost), (0.0, 0.0, 1));
    }

    #[test]
    fn a_drift_car_starts_on_the_road_facing_along_it() {
        let (g, bits) = town();
        let mut t = Traffic::new(&g, &bits, 0, 5);
        let i = t.drift_car([45.0, 30.0]).unwrap();
        t.take(i);
        let (c, start) = (&t.cars[i], t.cars[i].pos);
        assert!(t.roads.walkable(t.roads.cell_of(c.pos).unwrap()) && c.paint == DRIFT_PAINT);
        for _ in 0..50 {
            t.drive(i, 0.05, 1.0, 0.0, false, &g);
        }
        assert!(dist(t.cars[i].pos, start) > 15.0);
    }

    #[test]
    fn a_hard_turn_slides_a_harder_one_rolls_it_and_a_ramp_throws_it() {
        let g = field(false);
        let mut t = driven(&g, [100.0, 20.0]);
        // Slowly, a full turn holds the road: no sliding, no marks.
        for _ in 0..40 {
            t.drive(0, 0.05, 0.4, 1.0, false, &g);
            assert!(t.cars[0].ride.slide < 1.0, "{}", t.cars[0].ride.slide);
        }
        assert_eq!(t.count(PAINTS), 0);
        // At top speed with run, a full turn slides it and leaves marks.
        let mut t = driven(&g, [100.0, 20.0]);
        for _ in 0..80 {
            t.drive(0, 0.05, 1.0, 0.0, true, &g);
        }
        let mut most = 0.0f32;
        for _ in 0..12 {
            t.drive(0, 0.05, 1.0, 1.0, true, &g);
            most = most.max(t.cars[0].ride.slide);
        }
        assert!(most > 2.0, "slid {most}");
        assert!(t.count(PAINTS) > 2);
        let mut out = Vec::new();
        t.instances(PAINTS, &mut out);
        assert_eq!(out.len(), t.count(PAINTS) * 16);
        // Kept on, the slide grows till it rolls over; it comes to rest on wheels or roof.
        let mut rolled = false;
        for _ in 0..200 {
            // (Hands off once it rolls: on its wheels again it would drive on.)
            let gas = if rolled { 0.0 } else { 1.0 };
            t.drive(0, 0.05, gas, gas, true, &g);
            rolled |= t.cars[0].ride.rolling();
        }
        let r = t.cars[0].ride;
        assert!(rolled, "{r:?}");
        assert!(!r.rolling() && !r.air, "{r:?}");
        assert!(r.roll == 0.0 || r.wrecked, "{r:?}");
        assert!(r.vel[0].hypot(r.vel[1]) < 3.0, "{r:?}");
        // On its roof it no longer drives.
        if r.wrecked {
            let at = t.cars[0].pos;
            for _ in 0..40 {
                t.drive(0, 0.05, 1.0, 0.0, false, &g);
            }
            assert!(dist(at, t.cars[0].pos) < 1.0);
            let m = t.cars[0].matrix();
            assert!(m.transform_vector3(Vec3::Y).y < -0.9, "upside down");
        }
        // Fast up a ramp and off its end: it flies, then lands further on.
        let g = field(true);
        let mut t = driven(&g, [100.0, 10.0]);
        let mut flew = false;
        let mut top = 0.0f32;
        for _ in 0..200 {
            t.drive(0, 0.05, 1.0, 0.0, true, &g);
            let c = &t.cars[0];
            if c.ride.air {
                flew = true;
                top = top.max(c.y - g.height_at(c.pos).unwrap());
            }
        }
        assert!(flew && top > 1.0, "top {top}");
        assert!(!t.cars[0].ride.air && t.cars[0].pos[1] > 100.0);
        // A wall straight ahead: it bounces back a little, not through it.
        let mut t = driven(&g, [100.0, 180.0]);
        let mut hit = 0.0f32;
        for _ in 0..60 {
            hit = hit.max(t.drive(0, 0.05, 1.0, 0.0, false, &g));
        }
        assert!(hit > 2.0 && t.cars[0].pos[1] < 200.0 - LENGTH / 2.0);
    }
}
