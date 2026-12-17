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
/// A gem's colour; above 1, so it glows at night (and looks like gold glass by day).
pub const GEM: [f32; 3] = [2.0, 1.45, 0.15];

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Playing,
    /// Every gem taken.
    Won,
    /// The clock ran out.
    OutOfTime,
    /// No lives left.
    Caught,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Playing => "playing",
            State::Won => "won",
            State::OutOfTime => "time",
            State::Caught => "caught",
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
pub struct Game {
    gems: Vec<(Vec3, bool)>,
    /// Seconds left, if there is a clock.
    pub time: Option<f32>,
    /// Lives left, if walkers can catch the character.
    pub lives: Option<u32>,
    pub state: State,
    grace: f32,
    clock: f32,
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
            grace: if lives.is_some() { START_GRACE } else { 0.0 },
            clock: 0.0,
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
        for (g, taken) in &mut self.gems {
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
        self.state = if self.taken() == self.total() {
            State::Won
        } else if self.lives == Some(0) {
            State::Caught
        } else if self.time == Some(0.0) {
            State::OutOfTime
        } else {
            State::Playing
        };
        ev.ended = self.state != State::Playing;
    }

    /// The nearest gem not yet taken: how far (metres) and which way, as an angle from the way
    /// the camera looks (`look`, along the ground; positive to the right).
    pub fn nearest(&self, me: Vec3, look: Vec3) -> Option<(f32, f32)> {
        let g = self
            .gems
            .iter()
            .filter(|g| !g.1)
            .map(|g| g.0)
            .min_by(|a, b| a.distance_squared(me).total_cmp(&b.distance_squared(me)))?;
        let to = Vec3::new(g.x - me.x, 0.0, g.z - me.z);
        let look = Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::Z);
        let right = Vec3::new(-look.z, 0.0, look.x);
        Some((to.length(), to.dot(right).atan2(to.dot(look))))
    }

    /// Each gem not yet taken, turning and bobbing over the ground: its matrix (16 floats).
    pub fn instances(&self, out: &mut Vec<f32>) {
        for (i, (g, taken)) in self.gems.iter().enumerate() {
            if *taken {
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
    /// state (0 playing, 1 won, 2 out of time, 3 caught), metres to the nearest gem (-1: none
    /// left), its way from where the camera looks (radians, positive to the right), and 1 while
    /// the character cannot be caught.
    pub fn report(&self, hero: &crate::Hero) -> [f64; 8] {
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
            },
            far as f64,
            way as f64,
            if self.safe() { 1.0 } else { 0.0 },
        ]
    }

    /// How many gems are drawn (those not yet taken).
    pub fn left(&self) -> usize {
        self.total() - self.taken()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
