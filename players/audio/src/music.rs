// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Music made on the spot: a slow pad of chords and a few soft plucked notes over it, chosen bar by
//! bar from a short progression. What plays when is worked out here (and tested); `Audio` turns it
//! into sound.

/// The feel of the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Bright, in C major.
    Day,
    /// Darker and sparser, in A minor.
    Night,
}

/// Seconds a step (an eighth note) lasts at the calm pace; `urgent` music goes 1.35 times faster.
pub const STEP: f64 = 60.0 / 84.0 / 2.0;
/// Steps a chord lasts.
pub const BAR: u32 = 16;

/// One note to play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Frequency, Hz.
    pub hz: f32,
    /// How long it sounds, seconds.
    pub length: f64,
    /// How loud, 0 to 1 (before the music's own level).
    pub loud: f32,
    /// A held chord tone (true) or a plucked note.
    pub pad: bool,
}

fn hz(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

/// The chords, as MIDI notes, bar after bar.
fn chords(mood: Mood) -> [[i32; 3]; 4] {
    match mood {
        // C, A minor, F, G
        Mood::Day => [[60, 64, 67], [57, 60, 64], [53, 57, 60], [55, 59, 62]],
        // A minor, F, C, G
        Mood::Night => [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]],
    }
}

/// The notes plucks are picked from (a pentatonic scale, an octave above the chords).
fn scale(mood: Mood) -> [i32; 5] {
    match mood {
        Mood::Day => [72, 74, 76, 79, 81],
        Mood::Night => [69, 72, 74, 76, 79],
    }
}

/// A number from 0 to 1 for a step, the same every time for the same step and seed.
fn chance(step: u32, seed: u32, salt: u32) -> f32 {
    let mut x = step.wrapping_mul(0x9e37_79b9) ^ seed ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// What starts at `step` (counting from the start of the music).
pub fn notes(step: u32, mood: Mood, seed: u32, out: &mut Vec<Note>) {
    out.clear();
    let bar = (step / BAR) as usize % 4;
    let chord = chords(mood)[bar];
    let bar_seconds = STEP * BAR as f64;
    if step.is_multiple_of(BAR) {
        // The chord, held for the whole bar (a little longer, so bars run into each other).
        for (k, m) in chord.iter().enumerate() {
            out.push(Note {
                hz: hz(*m),
                length: bar_seconds * 1.1,
                loud: if k == 0 { 1.0 } else { 0.8 },
                pad: true,
            });
        }
        // And its root an octave lower.
        out.push(Note {
            hz: hz(chord[0] - 12),
            length: bar_seconds * 1.1,
            loud: 0.9,
            pad: true,
        });
    }
    // Plucks: likelier on the beat, fewer at night; a chord tone more often than not.
    let on_beat = step.is_multiple_of(2);
    let likely = match (mood, on_beat) {
        (Mood::Day, true) => 0.55,
        (Mood::Day, false) => 0.2,
        (Mood::Night, true) => 0.3,
        (Mood::Night, false) => 0.08,
    };
    if chance(step, seed, 1) < likely {
        let m = if chance(step, seed, 2) < 0.6 {
            chord[(chance(step, seed, 3) * 3.0) as usize % 3] + 12
        } else {
            scale(mood)[(chance(step, seed, 4) * 5.0) as usize % 5]
        };
        out.push(Note {
            hz: hz(m),
            length: if mood == Mood::Night { 1.6 } else { 1.0 },
            loud: 0.6 + 0.4 * chance(step, seed, 5),
            pad: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bar_starts_with_its_chord_and_plucks_fit_the_key() {
        let mut out = Vec::new();
        for mood in [Mood::Day, Mood::Night] {
            let key: Vec<i32> = match mood {
                Mood::Day => vec![0, 2, 4, 5, 7, 9, 11],   // C major
                Mood::Night => vec![9, 11, 0, 2, 4, 5, 7], // A minor
            };
            let (mut plucks, mut pads) = (0, 0);
            for step in 0..BAR * 8 {
                notes(step, mood, 7, &mut out);
                let held = out.iter().filter(|n| n.pad).count();
                assert_eq!(held, if step % BAR == 0 { 4 } else { 0 });
                pads += held;
                for n in &out {
                    let midi = (69.0 + 12.0 * (n.hz / 440.0).log2()).round() as i32;
                    assert!(key.contains(&midi.rem_euclid(12)), "{midi} out of key");
                    if !n.pad {
                        plucks += 1;
                        assert!(n.length >= 1.0 && n.loud > 0.0 && n.loud <= 1.0);
                    }
                }
            }
            // Some plucks, not on every step.
            assert!(
                plucks > 8 && plucks < (BAR * 8) as usize / 2,
                "{plucks} plucks"
            );
            assert_eq!(pads, 8 * 4);
        }
        // The same steps make the same music.
        let (mut a, mut b) = (Vec::new(), Vec::new());
        notes(33, Mood::Day, 7, &mut a);
        notes(33, Mood::Day, 7, &mut b);
        assert_eq!(a, b);
    }
}
