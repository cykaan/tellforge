//! Where a frame's time goes, for the players' "Ölçüm" panel and log: the time each stage of a frame
//! takes on the CPU, and what was asked of the GPU (draws, triangles), averaged over a second.

/// The stages of a frame, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Walkers and the player's character.
    Crowd,
    Physics,
    /// Game rules and effects (rain, dust).
    Rules,
    Sound,
    /// Matrices into the GPU's buffers.
    Upload,
    /// Asking for the picture (the draw calls themselves; the GPU's own time is not seen here).
    Draw,
}

pub const STAGES: [Stage; 6] = [
    Stage::Crowd,
    Stage::Physics,
    Stage::Rules,
    Stage::Sound,
    Stage::Upload,
    Stage::Draw,
];

/// Sums over the current second.
#[derive(Debug, Default)]
pub struct Prof {
    ms: [f64; 6],
    last: f64,
    frames: u32,
    draws: u64,
    triangles: u64,
}

impl Prof {
    /// A frame starts at `now` (milliseconds).
    pub fn start(&mut self, now: f64) {
        self.last = now;
        self.frames += 1;
    }

    /// `stage` ended at `now`: the time since the last mark is its.
    pub fn lap(&mut self, stage: Stage, now: f64) {
        let i = STAGES.iter().position(|s| *s == stage).unwrap_or(0);
        self.ms[i] += (now - self.last).max(0.0);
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

    /// The averages per frame since the last call, and starts again: milliseconds for each stage
    /// (in the order of `STAGES`), then draws and triangles.
    pub fn take(&mut self) -> ([f64; 6], f64, f64) {
        let n = f64::from(self.frames.max(1));
        let out = (
            self.ms.map(|m| m / n),
            self.draws as f64 / n,
            self.triangles as f64 / n,
        );
        *self = Prof::default();
        out
    }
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
            p.lap(Stage::Crowd, t + 2.0);
            p.lap(Stage::Physics, t + 2.5);
            p.lap(Stage::Draw, t + 6.0);
            p.drew(100);
            p.drew(20);
        }
        let (ms, draws, tris) = p.take();
        assert_eq!(ms, [2.0, 0.5, 0.0, 0.0, 0.0, 3.5]);
        assert_eq!((draws, tris), (2.0, 120.0));
        assert_eq!(p.take().1, 0.0, "starts again");
    }
}
