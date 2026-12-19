// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Where a frame's time goes, for the players' "Ölçüm" panel and log: the time each stage of a
//! frame takes on the CPU, and what was asked of the GPU (draws, triangles), averaged over a
//! second; the time between frames for the last few seconds (to see stutters), and the slowest
//! frame of the second with its stages (to see what made it slow).

/// The stages of a frame, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The walkers: their steps, the chasers' thinking, their poses.
    Walkers,
    /// The player's character, and what it drives or flies.
    Hero,
    /// Broken bits, fire, smoke, explosions, barrels.
    Effects,
    /// The other cars.
    Cars,
    Physics,
    /// Game rules and effects (rain, dust).
    Rules,
    Sound,
    /// Matrices into the GPU's buffers.
    Upload,
    /// Asking for the picture (the draw calls themselves; the GPU's own time is not seen here).
    Draw,
}

pub const STAGES: [Stage; 9] = [
    Stage::Walkers,
    Stage::Hero,
    Stage::Effects,
    Stage::Cars,
    Stage::Physics,
    Stage::Rules,
    Stage::Sound,
    Stage::Upload,
    Stage::Draw,
];
const N: usize = STAGES.len();

/// How many frames' times are kept (about 4 seconds at 60 a second).
pub const HISTORY: usize = 240;

/// What one second came to: the averages per frame, and its slowest frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Milliseconds a frame for each stage, in the order of `STAGES`.
    pub ms: [f64; N],
    pub draws: f64,
    pub triangles: f64,
    /// The longest time from one frame to the next (milliseconds), and that frame's stages.
    pub worst: f64,
    pub worst_ms: [f64; N],
    /// Frames that took over twice the second's average: stutters.
    pub stutters: u32,
}

/// Sums over the current second, and the frames of the last few seconds.
#[derive(Debug)]
pub struct Prof {
    ms: [f64; N],
    /// The current frame's own stages.
    now: [f64; N],
    last: f64,
    began: Option<f64>,
    frames: u32,
    draws: u64,
    triangles: u64,
    worst: (f64, [f64; N]),
    /// This second's times between frames.
    gaps: Vec<f64>,
    /// The last `HISTORY` times between frames, oldest first.
    history: std::collections::VecDeque<f32>,
}

impl Default for Prof {
    fn default() -> Self {
        Prof {
            ms: [0.0; N],
            now: [0.0; N],
            last: 0.0,
            began: None,
            frames: 0,
            draws: 0,
            triangles: 0,
            worst: (0.0, [0.0; N]),
            gaps: Vec::new(),
            history: std::collections::VecDeque::with_capacity(HISTORY),
        }
    }
}

impl Prof {
    /// A frame starts at `now` (milliseconds); the one before it ends.
    pub fn start(&mut self, now: f64) {
        if let Some(b) = self.began {
            let gap = (now - b).max(0.0);
            if self.history.len() == HISTORY {
                self.history.pop_front();
            }
            self.history.push_back(gap as f32);
            self.gaps.push(gap);
            if gap > self.worst.0 {
                self.worst = (gap, self.now);
            }
        }
        self.now = [0.0; N];
        self.began = Some(now);
        self.last = now;
        self.frames += 1;
    }

    /// `stage` ended at `now`: the time since the last mark is its.
    pub fn lap(&mut self, stage: Stage, now: f64) {
        let i = STAGES.iter().position(|s| *s == stage).unwrap_or(0);
        let t = (now - self.last).max(0.0);
        self.ms[i] += t;
        self.now[i] += t;
        self.last = now;
    }

    /// A draw of `triangles` triangles was asked for.
    pub fn drew(&mut self, triangles: u64) {
        self.draws += 1;
        self.triangles += triangles;
    }

    /// `draws` draws with `triangles` triangles in all were asked for.
    pub fn drew_all(&mut self, draws: u64, triangles: u64) {
        self.draws += draws;
        self.triangles += triangles;
    }

    /// The times between the last frames (milliseconds), oldest first.
    pub fn history(&self) -> Vec<f32> {
        self.history.iter().copied().collect()
    }

    /// The second since the last call, and starts the next (the history is kept).
    pub fn take(&mut self) -> Report {
        let n = f64::from(self.frames.max(1));
        let mean = self.gaps.iter().sum::<f64>() / (self.gaps.len().max(1) as f64);
        let out = Report {
            ms: self.ms.map(|m| m / n),
            draws: self.draws as f64 / n,
            triangles: self.triangles as f64 / n,
            worst: self.worst.0,
            worst_ms: self.worst.1,
            stutters: self
                .gaps
                .iter()
                .filter(|&&g| g > 2.0 * mean && g > 20.0)
                .count() as u32,
        };
        self.ms = [0.0; N];
        self.frames = 0;
        self.draws = 0;
        self.triangles = 0;
        self.worst = (0.0, [0.0; N]);
        self.gaps.clear();
        out
    }
}

/// The stage that took the most of `ms` (in the order of `STAGES`), and its time.
pub fn biggest(ms: &[f64; N]) -> (Stage, f64) {
    let (i, t) = ms
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or((0, 0.0), |(i, t)| (i, *t));
    (STAGES[i], t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_add_up_per_frame() {
        let mut p = Prof::default();
        for f in 0..4 {
            let t = f as f64 * 20.0;
            p.start(t);
            p.lap(Stage::Walkers, t + 2.0);
            p.lap(Stage::Physics, t + 2.5);
            p.lap(Stage::Draw, t + 6.0);
            p.drew(100);
            p.drew(20);
        }
        let r = p.take();
        assert_eq!(r.ms, [2.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 3.5]);
        assert_eq!((r.draws, r.triangles), (2.0, 120.0));
        assert_eq!(p.take().draws, 0.0, "starts again");
    }

    #[test]
    fn a_slow_frame_is_caught_with_what_made_it_slow() {
        let mut p = Prof::default();
        let mut t = 0.0;
        for f in 0..60 {
            p.start(t);
            // Frame 30: the walkers take 40 ms.
            let walkers = if f == 30 { 40.0 } else { 3.0 };
            p.lap(Stage::Walkers, t + walkers);
            p.lap(Stage::Draw, t + walkers + 2.0);
            t += (walkers + 2.0).max(16.7);
        }
        p.start(t);
        let r = p.take();
        assert!((r.worst - 42.0).abs() < 1e-9, "{r:?}");
        assert_eq!(biggest(&r.worst_ms), (Stage::Walkers, 40.0));
        assert_eq!(r.stutters, 1);
        let h = p.history();
        assert_eq!(h.len(), 60);
        assert!(h.iter().filter(|&&g| g > 40.0).count() == 1);
        // The history keeps going across seconds, at most `HISTORY` long.
        for _ in 0..300 {
            t += 16.7;
            p.start(t);
        }
        assert_eq!(p.history().len(), HISTORY);
    }
}
