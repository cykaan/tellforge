// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Game rules, kept apart from the character itself: things to collect, a clock, lives lost to the
//! crowd, and winning or losing. They only read where the player's character is (and where the
//! walkers are); the character's own code knows nothing of them.

use glam::{Mat4, Quat, Vec3};

/// How near (metres, along the ground) the character must come to take a gem.
pub const REACH: f32 = 1.4;
/// How near a walker must come to catch the character (a touch: the character is kept 0.8 m from
/// walkers, see `stumble::GAP`).
pub const CAUGHT: f32 = 0.85;
/// After being caught, this many seconds when it cannot be caught again.
pub const GRACE: f32 = 2.0;
/// At the start too, to get out of the crowd it starts in.
pub const START_GRACE: f32 = 3.0;
/// How fast chasers run, metres per second: faster than the character walks (1.3), slower than
/// it runs (5.3), so running gets away.
pub const CHASE: f32 = 2.8;
/// A race without a clock is laid out as if it had this many seconds, so a good run takes about
/// two minutes (70% of it).
pub const RACE_FIT: f32 = 170.0;
/// A gem's colour; above 1, so it glows at night (and looks like gold glass by day).
pub const GEM: [f32; 3] = [2.0, 1.45, 0.15];

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Playing,
    /// Every gem taken (or, with nothing to collect, the clock ran out with lives left).
    Won,
    /// The clock ran out.
    OutOfTime,
    /// No lives left.
    Caught,
    /// A rule of the game's own said so.
    Lost,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Playing => "playing",
            State::Won => "won",
            State::OutOfTime => "time",
            State::Caught => "caught",
            State::Lost => "lost",
        }
    }
}

/// What happened this step, for sounds and the screen.
#[derive(Default, Debug)]
pub struct Events {
    /// Gems taken, where they were.
    pub taken: Vec<Vec3>,
    /// The character was caught by a walker.
    pub caught: bool,
    /// The game ended this step.
    pub ended: bool,
}

/// A game in progress.
#[derive(Clone, Debug)]
pub struct Game {
    gems: Vec<(Vec3, bool)>,
    /// Seconds left, if there is a clock.
    pub time: Option<f32>,
    /// Lives left, if walkers can catch the character.
    pub lives: Option<u32>,
    pub state: State,
    /// A race: the gems are checkpoints, taken one after another in their order; only the next
    /// one is shown.
    pub ordered: bool,
    /// The game has rules of its own (`script`): only they win it, also when every gem is taken
    /// (a clock running out or lives running out still lose it).
    pub scripted: bool,
    grace: f32,
    clock: f32,
    /// Seconds played (the clock stops when the game ends).
    played: f32,
}

impl Game {
    /// Gems at `gems` (x, ground height, z), `time` seconds to take them all, `lives` (walkers
    /// catch the character when given).
    pub fn new(gems: Vec<Vec3>, time: Option<f32>, lives: Option<u32>) -> Game {
        Game {
            gems: gems.into_iter().map(|g| (g, false)).collect(),
            time,
            lives,
            state: State::Playing,
            ordered: false,
            scripted: false,
            grace: if lives.is_some() { START_GRACE } else { 0.0 },
            clock: 0.0,
            played: 0.0,
        }
    }

    /// From the factory's list: gems as x, y, z each.
    pub fn from_flat(gems: &[f32], time: Option<f32>, lives: Option<u32>) -> Game {
        let gems = gems
            .as_chunks::<3>()
            .0
            .iter()
            .map(|g| Vec3::from_array(*g))
            .collect();
        Game::new(gems, time, lives)
    }

    pub fn taken(&self) -> usize {
        self.gems.iter().filter(|g| g.1).count()
    }

    /// Where the game stands, as one line of a saved game (see `save`): time and lives left,
    /// seconds played, the clock, and which gems are taken.
    pub fn save_line(&self) -> String {
        let opt = |v: Option<String>| v.unwrap_or_else(|| "-".into());
        format!(
            "game {} {} {} {} {}",
            opt(self.time.map(|t| t.to_string())),
            opt(self.lives.map(|l| l.to_string())),
            self.played,
            self.clock,
            // "-" for no gems, so the line keeps its five values.
            if self.gems.is_empty() {
                "-".to_string()
            } else {
                self.gems
                    .iter()
                    .map(|g| if g.1 { '1' } else { '0' })
                    .collect::<String>()
            }
        )
    }

    /// Takes up a line made by `save_line`; an error if it does not fit this game.
    pub fn load_line(&mut self, words: &[&str]) -> Result<(), String> {
        let [time, lives, played, clock, gems] = words else {
            return Err("game: five values".into());
        };
        let gems = if *gems == "-" { "" } else { gems };
        if gems.len() != self.gems.len() {
            return Err("game: another game's gems".into());
        }
        let num = |v: &str| v.parse::<f32>().map_err(|_| format!("game: {v:?}"));
        self.time = if *time == "-" { None } else { Some(num(time)?) };
        self.lives = if *lives == "-" {
            None
        } else {
            Some(lives.parse().map_err(|_| format!("game: {lives:?}"))?)
        };
        self.played = num(played)?;
        self.clock = num(clock)?;
        for (g, c) in self.gems.iter_mut().zip(gems.chars()) {
            g.1 = c == '1';
        }
        self.state = State::Playing;
        // A moment's grace, as at the start, so it is not caught the moment it is back.
        if self.lives.is_some() {
            self.grace = START_GRACE;
        }
        Ok(())
    }

    pub fn total(&self) -> usize {
        self.gems.len()
    }

    /// Whether the character can be caught just now (it blinks while it cannot).
    pub fn safe(&self) -> bool {
        self.grace > 0.0
    }

    /// One step of `dt` seconds with the character at `me` (where it stands) and the walkers at
    /// `walkers` (x, z).
    pub fn step(&mut self, dt: f32, me: Vec3, walkers: &[[f32; 2]], ev: &mut Events) {
        ev.taken.clear();
        ev.caught = false;
        ev.ended = false;
        self.clock += dt;
        if self.state != State::Playing {
            return;
        }
        self.played += dt;
        let next = self.taken();
        for (k, (g, taken)) in self.gems.iter_mut().enumerate() {
            if self.ordered && k != next {
                continue;
            }
            let flat = Vec3::new(g.x - me.x, 0.0, g.z - me.z).length();
            if !*taken && flat < REACH && (g.y - me.y).abs() < 2.5 {
                *taken = true;
                ev.taken.push(*g);
            }
        }
        self.grace = (self.grace - dt).max(0.0);
        if let Some(lives) = &mut self.lives
            && self.grace == 0.0
            && walkers
                .iter()
                .any(|w| (w[0] - me.x).powi(2) + (w[1] - me.z).powi(2) < CAUGHT * CAUGHT)
        {
            *lives = lives.saturating_sub(1);
            self.grace = GRACE;
            ev.caught = true;
        }
        if let Some(t) = &mut self.time {
            *t = (*t - dt).max(0.0);
        }
        self.state = if self.scripted && self.state != State::Playing {
            self.state
        } else if self.total() > 0 && self.taken() == self.total() && !self.scripted {
            State::Won
        } else if self.lives == Some(0) {
            State::Caught
        } else if self.time == Some(0.0) {
            // With nothing to collect, holding out till the end wins.
            if self.total() == 0 && !self.scripted {
                State::Won
            } else {
                State::OutOfTime
            }
        } else if self.total() == 0 && self.time.is_none() && !self.scripted {
            State::Won
        } else {
            State::Playing
        };
        ev.ended = self.state != State::Playing;
    }

    /// The nearest gem not yet taken (in a race, the next checkpoint): how far (metres) and which way, as an angle from the way
    /// the camera looks (`look`, along the ground; positive to the right).
    pub fn nearest(&self, me: Vec3, look: Vec3) -> Option<(f32, f32)> {
        let g = if self.ordered {
            self.gems.get(self.taken())?.0
        } else {
            self.gems
                .iter()
                .filter(|g| !g.1)
                .map(|g| g.0)
                .min_by(|a, b| a.distance_squared(me).total_cmp(&b.distance_squared(me)))?
        };
        let to = Vec3::new(g.x - me.x, 0.0, g.z - me.z);
        let look = Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::Z);
        let right = Vec3::new(-look.z, 0.0, look.x);
        Some((to.length(), to.dot(right).atan2(to.dot(look))))
    }

    /// Each gem not yet taken, turning and bobbing over the ground: its matrix (16 floats).
    pub fn instances(&self, out: &mut Vec<f32>) {
        let next = self.taken();
        for (i, (g, taken)) in self.gems.iter().enumerate() {
            if *taken || (self.ordered && i != next) {
                continue;
            }
            let t = self.clock + i as f32 * 0.7;
            let at = *g + Vec3::Y * (1.0 + 0.15 * (t * 2.0).sin());
            let turn = Quat::from_rotation_y(t * 1.5)
                * Quat::from_rotation_x(std::f32::consts::FRAC_PI_4)
                * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
            out.extend(
                Mat4::from_scale_rotation_translation(Vec3::splat(0.45), turn, at).to_cols_array(),
            );
        }
    }

    /// One step with `hero` as the character (read only: where it stands and where its camera
    /// looks).
    pub fn play(&mut self, dt: f32, hero: &crate::Hero, walkers: &[[f32; 2]], ev: &mut Events) {
        let me = Vec3::new(hero.pos[0], hero.y, hero.pos[1]);
        self.step(dt, me, walkers, ev);
    }

    /// For the page: gems taken, gems in all, seconds left (-1: no clock), lives (-1: none), the
    /// state (0 playing, 1 won, 2 out of time, 3 caught, 4 lost by a rule), metres to the nearest gem (-1: none
    /// left), its way from where the camera looks (radians, positive to the right), and 1 while
    /// the character cannot be caught, and seconds played.
    pub fn report(&self, hero: &crate::Hero) -> [f64; 9] {
        let me = Vec3::new(hero.pos[0], hero.y, hero.pos[1]);
        let (eye, at) = hero.camera();
        let (far, way) = self.nearest(me, at - eye).unwrap_or((-1.0, 0.0));
        [
            self.taken() as f64,
            self.total() as f64,
            self.time.map_or(-1.0, |t| t as f64),
            self.lives.map_or(-1.0, |l| l as f64),
            match self.state {
                State::Playing => 0.0,
                State::Won => 1.0,
                State::OutOfTime => 2.0,
                State::Caught => 3.0,
                State::Lost => 4.0,
            },
            far as f64,
            way as f64,
            if self.safe() { 1.0 } else { 0.0 },
            self.played as f64,
        ]
    }

    /// Ends the game now, won or lost (a rule of the game's own said so).
    pub fn end(&mut self, won: bool) {
        if self.state == State::Playing {
            self.state = if won { State::Won } else { State::Lost };
        }
    }

    /// How many gems are drawn: those not yet taken (in a race, only the next).
    pub fn left(&self) -> usize {
        let left = self.total() - self.taken();
        if self.ordered { left.min(1) } else { left }
    }
}

/// The gems of a game: the ones the factory placed (x, y, z each), or, for a game told on the
/// spot, `collect` of them placed here from where the player starts (`player` as the factory
/// writes it: walk x z, run x z, start x z, ...).
///
/// With `reach`, one place far away to get to instead: a good run takes 70% of the clock (or 40 s).
pub fn gems_or_placed(
    gems: &[f32],
    collect: usize,
    time: Option<f32>,
    ground: Option<&rr_nav::NavGrid>,
    player: &[f32],
    reach: bool,
) -> Vec<f32> {
    if let (true, true, Some(g), [_, _, rx, rz, x, z, ..]) =
        (reach, gems.is_empty(), ground, player)
    {
        let run = rx.hypot(*rz).max(1.0);
        let run_for = time.map_or(40.0, |t| t * 0.7);
        return far_place(g, [*x, *z], run, run_for).map_or(Vec::new(), |p| p.to_vec());
    }
    match (gems.is_empty(), ground, player) {
        (true, Some(g), [_, _, rx, rz, x, z, ..]) if collect > 0 => {
            gems_for(g, [*x, *z], collect, time, rx.hypot(*rz).max(1.0))
                .0
                .into_iter()
                .flatten()
                .collect()
        }
        _ => gems.to_vec(),
    }
}

// Where gems go (the factory places them when it builds a game; a player places them itself
// for a game told on the spot).

/// How long a good run takes to take every gem, seconds: the nearest gem each time, along the
/// streets (about 1.4 times the straight line), running at `run` metres per second.
pub fn gem_run(start: [f32; 2], gems: &[[f32; 3]], run: f32) -> f32 {
    let mut at = start;
    let mut left: Vec<[f32; 2]> = gems.iter().map(|g| [g[0], g[2]]).collect();
    let mut way = 0.0;
    while !left.is_empty() {
        let d = |q: &[f32; 2]| (q[0] - at[0]).hypot(q[1] - at[1]);
        let k = (0..left.len())
            .min_by(|&a, &b| d(&left[a]).total_cmp(&d(&left[b])))
            .expect("not empty");
        way += d(&left[k]);
        at = left.swap_remove(k);
    }
    way * 1.4 / run.max(0.5)
}

/// The gems in the order a good run takes them from `start`: each time the nearest one left
/// (checkpoints for a race).
pub fn tour(start: [f32; 2], gems: &[f32]) -> Vec<f32> {
    let mut left: Vec<[f32; 3]> = gems.as_chunks::<3>().0.to_vec();
    let mut at = start;
    let mut out = Vec::with_capacity(gems.len());
    while !left.is_empty() {
        let d = |q: &[f32; 3]| (q[0] - at[0]).hypot(q[2] - at[1]);
        let k = (0..left.len())
            .min_by(|&a, &b| d(&left[a]).total_cmp(&d(&left[b])))
            .expect("not empty");
        let g = left.remove(k);
        at = [g[0], g[2]];
        out.extend(g);
    }
    out
}

/// Gems for a goal: over the whole map without a clock; with one, as near the start as needed
/// for a good run to take about 70% of the time. Also returns that run's seconds.
pub fn gems_for(
    g: &rr_nav::NavGrid,
    start: [f32; 2],
    collect: usize,
    time: Option<f32>,
    run: f32,
) -> (Vec<[f32; 3]>, f32) {
    let mut within = (g.w.max(g.h) as f32) * g.cell;
    loop {
        let gems = gem_places(g, start, collect, within);
        let secs = gem_run(start, &gems, run);
        match time {
            Some(t) if secs > 0.7 * t && within > 40.0 && gems.len() == collect => {
                within *= 0.85;
            }
            _ => return (gems, secs),
        }
    }
}

/// Places for `n` gems on ground the player can reach (the ground file is one connected piece),
/// no farther than `within` metres from where it starts: spread out, as far apart as they fit,
/// none right next to the start.
pub fn gem_places(g: &rr_nav::NavGrid, start: [f32; 2], n: usize, within: f32) -> Vec<[f32; 3]> {
    if n == 0 {
        return Vec::new();
    }
    let mut cells: Vec<usize> = (0..g.heights.len())
        .filter(|&i| {
            let p = g.centre(i);
            g.walkable(i) && (p[0] - start[0]).hypot(p[1] - start[1]) <= within
        })
        .collect();
    // The same shuffle every build, so a recipe always makes the same game.
    let mut seed = 0x2545_f491u32;
    for k in (1..cells.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        cells.swap(k, seed as usize % (k + 1));
    }
    let size = ((g.w.max(g.h) as f32) * g.cell).min(within * 2.0);
    let mut apart = size / (n as f32).sqrt();
    let away = 15.0f32;
    loop {
        let mut out: Vec<[f32; 3]> = Vec::new();
        for &i in &cells {
            let p = g.centre(i);
            let d2 = |q: [f32; 2]| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
            if d2(start) < away * away || out.iter().any(|q| d2([q[0], q[2]]) < apart * apart) {
                continue;
            }
            out.push([p[0], g.heights[i], p[1]]);
            if out.len() == n {
                return out;
            }
        }
        if apart < 2.0 {
            return out;
        }
        apart *= 0.85;
    }
}

/// Where the place to reach is in a "get there" game: as far along the ground from `start` as a
/// good run takes `run_for` seconds at `run` m/s (or as far as the ground goes), x, height, z.
pub fn far_place(g: &rr_nav::NavGrid, start: [f32; 2], run: f32, run_for: f32) -> Option<[f32; 3]> {
    let s = g.cell_of(start)?;
    let d = g.distances(s);
    let want = run * run_for;
    let (i, _) = d
        .iter()
        .enumerate()
        .filter(|(_, d)| d.is_finite())
        .min_by(|a, b| (a.1 - want).abs().total_cmp(&(b.1 - want).abs()))?;
    let p = g.centre(i);
    Some([p[0], g.heights[i], p[1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_out_wins_when_there_is_nothing_to_collect() {
        let mut g = Game::new(Vec::new(), Some(10.0), Some(2));
        let mut ev = Events::default();
        g.step(5.0, Vec3::ZERO, &[], &mut ev);
        assert_eq!(g.state, State::Playing);
        g.step(5.0, Vec3::ZERO, &[], &mut ev);
        assert_eq!(g.state, State::Won);
        // Caught twice before the end: lost.
        let mut g = Game::new(Vec::new(), Some(60.0), Some(2));
        for _ in 0..4 {
            g.step(2.5, Vec3::ZERO, &[[0.1, 0.0]], &mut ev);
        }
        assert_eq!(g.state, State::Caught);
    }

    #[test]
    fn a_race_takes_checkpoints_in_order() {
        let gems = tour(
            [0.0, 0.0],
            &[20.0, 0.0, 0.0, 10.0, 0.0, 0.0, 30.0, 0.0, 0.0],
        );
        assert_eq!(gems, [10.0, 0.0, 0.0, 20.0, 0.0, 0.0, 30.0, 0.0, 0.0]);
        let mut g = Game::from_flat(&gems, None, None);
        g.ordered = true;
        let mut ev = Events::default();
        assert_eq!(g.left(), 1);
        // The third is passed first: it does not count yet.
        g.step(1.0, Vec3::new(30.0, 0.0, 0.0), &[], &mut ev);
        assert_eq!(g.taken(), 0);
        for x in [10.0, 30.0, 20.0, 30.0] {
            g.step(1.0, Vec3::new(x, 0.0, 0.0), &[], &mut ev);
        }
        assert_eq!(g.state, State::Won);
        // Five seconds played; after the end the clock stands still.
        g.step(1.0, Vec3::ZERO, &[], &mut ev);
        assert_eq!(g.played, 5.0);
    }

    #[test]
    fn no_gems_asked_none_placed() {
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 20,
            h: 20,
            max_step: 0.5,
            heights: vec![0.0; 400],
        };
        assert!(gem_places(&g, [5.0, 5.0], 0, 100.0).is_empty());
        assert_eq!(gems_for(&g, [5.0, 5.0], 0, Some(60.0), 5.0).0.len(), 0);
    }

    #[test]
    fn the_place_to_reach_is_far_along_the_ground() {
        // A corridor 100 m long; start at one end.
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 3,
            max_step: 0.5,
            heights: vec![0.0; 300],
        };
        let p = far_place(&g, [0.5, 1.5], 5.0, 10.0).unwrap();
        assert!((p[0] - 50.5).abs() < 1.1, "{p:?}");
        let p = far_place(&g, [0.5, 1.5], 5.0, 100.0).unwrap();
        assert!(p[0] > 98.0, "as far as the ground goes: {p:?}");
        let player = [1.0, 0.0, 5.0, 0.0, 0.5, 1.5];
        let gems = gems_or_placed(&[], 1, Some(20.0), Some(&g), &player, true);
        assert_eq!(gems.len(), 3);
        assert!((gems[0] - 70.5).abs() < 1.1, "{gems:?}");
    }

    fn gems() -> Vec<Vec3> {
        vec![Vec3::new(10.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 20.0)]
    }

    #[test]
    fn taking_every_gem_wins() {
        let mut g = Game::new(gems(), Some(60.0), None);
        let mut ev = Events::default();
        g.step(0.1, Vec3::new(9.0, 0.0, 0.5), &[], &mut ev);
        assert_eq!(ev.taken.len(), 1);
        assert_eq!((g.taken(), g.left(), g.state), (1, 1, State::Playing));
        // The same gem is not taken twice.
        g.step(0.1, Vec3::new(10.0, 0.0, 0.0), &[], &mut ev);
        assert!(ev.taken.is_empty());
        // Far above a gem (on a roof) does not take it.
        g.step(0.1, Vec3::new(0.0, 5.0, 20.0), &[], &mut ev);
        assert!(ev.taken.is_empty());
        g.step(0.1, Vec3::new(0.3, 0.0, 19.5), &[], &mut ev);
        assert_eq!(g.state, State::Won);
        assert!(ev.ended);
        let mut out = Vec::new();
        g.instances(&mut out);
        assert!(out.is_empty());
        // After the end nothing changes.
        g.step(100.0, Vec3::ZERO, &[], &mut ev);
        assert!(!ev.ended && g.state == State::Won && (g.time.unwrap() - 59.6).abs() < 1e-4);
    }

    #[test]
    fn the_clock_runs_out() {
        let mut g = Game::new(gems(), Some(1.0), None);
        let mut ev = Events::default();
        for _ in 0..9 {
            g.step(0.1, Vec3::ZERO, &[], &mut ev);
        }
        assert_eq!(g.state, State::Playing);
        g.step(0.2, Vec3::ZERO, &[], &mut ev);
        assert!(ev.ended && g.state == State::OutOfTime && g.time == Some(0.0));
    }

    #[test]
    fn walkers_catch_but_not_twice_at_once() {
        let mut g = Game::new(gems(), None, Some(2));
        let mut ev = Events::default();
        let me = Vec3::new(50.0, 0.0, 50.0);
        let near = [[50.5, 50.0]];
        // Not at the very start.
        for _ in 0..29 {
            g.step(0.1, me, &near, &mut ev);
            assert!(!ev.caught && g.safe());
        }
        g.step(0.2, me, &near, &mut ev);
        assert!(ev.caught && g.lives == Some(1) && g.safe());
        // Still touching: safe for two seconds.
        for _ in 0..19 {
            g.step(0.1, me, &near, &mut ev);
            assert!(!ev.caught);
        }
        g.step(0.2, me, &near, &mut ev);
        assert!(ev.caught && g.lives == Some(0) && g.state == State::Caught && ev.ended);
        // Without lives walkers never catch.
        let mut g = Game::new(gems(), None, None);
        g.step(0.1, me, &near, &mut ev);
        assert!(!ev.caught && g.state == State::Playing);
    }

    #[test]
    fn the_nearest_gem_is_shown_the_right_way() {
        let g = Game::new(gems(), None, None);
        // Looking along +z from the start: the gem at x = 10 is nearest, to one side.
        let (d, a) = g.nearest(Vec3::ZERO, Vec3::Z).unwrap();
        assert!((d - 10.0).abs() < 1e-4);
        assert!((a.abs() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        // Looking straight at it: dead ahead.
        let (_, a) = g.nearest(Vec3::ZERO, Vec3::X).unwrap();
        assert!(a.abs() < 1e-4);
        let mut out = Vec::new();
        g.instances(&mut out);
        assert_eq!(out.len(), 2 * 16);
        let flat = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        assert_eq!(Game::from_flat(&flat, None, None).total(), 2);
    }
}
