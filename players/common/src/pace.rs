// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Keeps a game smooth on whatever it runs on: when the graphics card cannot keep up, the picture
//! is drawn a little smaller and plainer (step by step, [`LEVELS`]), and finer again once there is
//! room. Only the time between frames is known in a browser, so that is what is watched; when it
//! is the processor that is slow, a smaller picture would not help, and nothing is changed.

/// How the picture is drawn: how large (1: every pixel of the screen), how many samples a pixel
/// its edges are smoothed with, and whether corners are shaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub scale: f32,
    pub samples: i32,
    pub corners: bool,
}

/// From the finest to the plainest, what is missed least given up first.
pub const LEVELS: [Level; 6] = [
    level(1.0, 4, true),
    level(0.85, 4, true),
    level(0.8, 2, false),
    level(0.68, 2, false),
    level(0.6, 0, false),
    level(0.45, 0, false),
];

const fn level(scale: f32, samples: i32, corners: bool) -> Level {
    Level {
        scale,
        samples,
        corners,
    }
}

/// Frames further apart than this are smooth enough (about 52 a second), milliseconds.
const SMOOTH: f64 = 19.2;
/// How long is looked at before deciding, seconds of frames.
const LOOK: f64 = 1.0;
/// The first frames are left out: a page still loading is slow for other reasons.
const WARM: f64 = 2.0;
/// How long all must be well before a finer picture is tried, and how long after it failed.
const WELL: f64 = 8.0;
const AGAIN: f64 = 60.0;

/// Watches the frames and says how to draw.
#[derive(Debug)]
pub struct Pace {
    at: usize,
    /// Time looked at, frames in it, and the processor's part of it (milliseconds).
    span: f64,
    frames: u32,
    work: f64,
    warm: f64,
    /// Looks in a row that were slow; how long all has been well.
    slow: u32,
    well: f64,
    /// The finest level that was too much, and how long until it is tried again.
    too_much: Option<(usize, f64)>,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace {
            at: 0,
            span: 0.0,
            frames: 0,
            work: 0.0,
            warm: WARM * 1000.0,
            slow: 0,
            well: 0.0,
            too_much: None,
        }
    }
}

impl Pace {
    pub fn level(&self) -> Level {
        LEVELS[self.at]
    }

    /// Which level it is at, 0 the finest.
    pub fn at(&self) -> usize {
        self.at
    }

    /// One more frame, `gap` ms after the last, `work` ms of it the processor's. Whether the
    /// level changed.
    pub fn frame(&mut self, gap: f64, work: f64) -> bool {
        // The page was hidden, or something was loaded: not how fast frames are drawn.
        if !(0.0..1000.0).contains(&gap) || gap == 0.0 {
            return false;
        }
        if self.warm > 0.0 {
            self.warm -= gap;
            return false;
        }
        if let Some((_, left)) = &mut self.too_much {
            *left -= gap;
        }
        self.span += gap;
        self.work += work;
        self.frames += 1;
        if self.span < LOOK * 1000.0 {
            return false;
        }
        let (mean, work) = (
            self.span / f64::from(self.frames),
            self.work / f64::from(self.frames),
        );
        let span = self.span;
        (self.span, self.work, self.frames) = (0.0, 0.0, 0);
        if mean > SMOOTH {
            self.well = 0.0;
            // The processor's fault: a smaller picture is no quicker.
            if work > mean * 0.6 {
                self.slow = 0;
                return false;
            }
            self.slow += 1;
            // Twice in a row, unless it is very slow.
            if (self.slow < 2 && mean < 2.0 * SMOOTH) || self.at + 1 == LEVELS.len() {
                return false;
            }
            self.too_much = Some((self.at, AGAIN * 1000.0));
            self.slow = 0;
            self.at += 1;
            if mean > 3.0 * SMOOTH {
                self.at = (self.at + 1).min(LEVELS.len() - 1);
            }
            return true;
        }
        self.slow = 0;
        self.well += span;
        if self.at > 0
            && self.well > WELL * 1000.0
            && self
                .too_much
                .is_none_or(|(k, left)| self.at - 1 > k || left <= 0.0)
        {
            self.well = 0.0;
            self.at -= 1;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card that needs `full` ms for the whole picture on a 60 Hz screen: played `seconds`.
    fn play(p: &mut Pace, full: f64, work: f64, seconds: f64) -> Vec<usize> {
        let (mut t, mut seen) = (0.0, vec![p.at()]);
        while t < seconds * 1000.0 {
            let l = p.level();
            let kind = 0.35 + 0.12 * f64::from(l.samples) + if l.corners { 0.17 } else { 0.0 };
            let need = (full * f64::from(l.scale * l.scale) * kind).max(work);
            let gap = (need / 16.7).ceil() * 16.7;
            t += gap;
            if p.frame(gap, work) {
                seen.push(p.at());
            }
        }
        seen
    }

    #[test]
    fn a_strong_card_keeps_the_finest_picture() {
        assert_eq!(play(&mut Pace::default(), 9.0, 2.0, 60.0), [0]);
    }

    #[test]
    fn a_weak_card_gets_a_plainer_picture_and_stays_there() {
        let mut p = Pace::default();
        let seen = play(&mut p, 34.0, 2.0, 50.0);
        assert!(
            p.at() > 0 && seen.windows(2).all(|w| w[1] > w[0]),
            "{seen:?}"
        );
        // Smooth now; a finer one is tried once a minute at the most.
        let more = play(&mut p, 34.0, 2.0, 180.0);
        assert!(more.len() <= 7, "{more:?}");
        // Plugged in, the card faster: the finest again.
        play(&mut p, 9.0, 2.0, 200.0);
        assert_eq!(p.at(), 0);
    }

    #[test]
    fn a_slow_processor_or_a_hidden_page_changes_nothing() {
        assert_eq!(play(&mut Pace::default(), 9.0, 40.0, 60.0), [0]);
        let mut p = Pace::default();
        for _ in 0..100 {
            assert!(!p.frame(5000.0, 1.0));
        }
    }
}
