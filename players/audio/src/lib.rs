//! Rustreal sound in the browser. Every sound is made on the spot from noise and tones (Web Audio),
//! so a game carries no sound files: footsteps, boxes bumping, and the sound of the place (wind or
//! a far city hum). Sounds come from where they happen: louder near the camera, from the side
//! they are on.
//!
//! Browsers only let a page make sound after a tap or a key; the page makes the audio context then
//! (`window.RR_AUDIO`) and [`Audio::attach`] picks it up.

use wasm_bindgen::JsCast;
use web_sys::{AudioBuffer, AudioContext, AudioNode, BiquadFilterType, GainNode};

/// At most this many sounds at once; more would only blur together (and cost a phone).
const VOICES: usize = 24;

pub struct Audio {
    ctx: AudioContext,
    out: GainNode,
    noise: AudioBuffer,
    /// When the sounds playing now end (context time, seconds).
    ends: Vec<f64>,
    seed: u32,
}

/// What the place sounds like when nothing happens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ambient {
    None,
    Wind,
    City,
}

impl Ambient {
    pub fn named(s: &str) -> Ambient {
        match s {
            "none" | "yok" => Ambient::None,
            "wind" | "rüzgâr" | "ruzgar" | "rüzgar" => Ambient::Wind,
            // "city", "şehir" and anything else: the far hum of a town.
            _ => Ambient::City,
        }
    }
}

impl Audio {
    /// The page's audio context, once it has one (after the first tap or key), with the sound of
    /// the place already going.
    pub fn attach(ambient: Ambient) -> Option<Audio> {
        let window = web_sys::window()?;
        let ctx: AudioContext = js_sys::Reflect::get(&window, &"RR_AUDIO".into())
            .ok()?
            .dyn_into()
            .ok()?;
        let out = ctx.create_gain().ok()?;
        out.gain().set_value(0.8);
        out.connect_with_audio_node(&ctx.destination()).ok()?;
        // For tests and recordings: the page can listen to everything here.
        let _ = js_sys::Reflect::set(&window, &"RR_MASTER".into(), &out);
        let rate = ctx.sample_rate();
        let noise = ctx.create_buffer(1, (rate * 2.0) as u32, rate).ok()?;
        let mut seed = 0x9e37_79b9u32;
        let samples: Vec<f32> = (0..(rate * 2.0) as usize)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
            })
            .collect();
        noise.copy_to_channel(&samples, 0).ok()?;
        let mut a = Audio {
            ctx,
            out,
            noise,
            ends: Vec::new(),
            seed,
        };
        a.place(ambient);
        Some(a)
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / u32::MAX as f32
    }

    /// Where the ears are: at the camera, looking at `at`.
    pub fn listen(&self, eye: [f32; 3], at: [f32; 3]) {
        let l = self.ctx.listener();
        l.set_position(eye[0] as f64, eye[1] as f64, eye[2] as f64);
        let f = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
        l.set_orientation(f[0] as f64, f[1] as f64, f[2] as f64, 0.0, 1.0, 0.0);
    }

    /// A free voice, or `None` when enough is playing already.
    fn voice(&mut self, length: f64) -> Option<f64> {
        let now = self.ctx.current_time();
        self.ends.retain(|e| *e > now);
        if self.ends.len() >= VOICES {
            return None;
        }
        self.ends.push(now + length);
        Some(now)
    }

    /// A node that places a sound at `p` and sends it out.
    fn at(&self, p: [f32; 3], near: f32) -> Option<AudioNode> {
        let pan = self.ctx.create_panner().ok()?;
        pan.set_panning_model(web_sys::PanningModelType::Equalpower);
        pan.set_distance_model(web_sys::DistanceModelType::Inverse);
        pan.set_ref_distance(near as f64);
        pan.set_rolloff_factor(1.3);
        pan.set_max_distance(300.0);
        pan.set_position(p[0] as f64, p[1] as f64, p[2] as f64);
        pan.connect_with_audio_node(&self.out).ok()?;
        Some(pan.into())
    }

    /// Noise through a filter, shaped by a quick rise and a fall, into `to`.
    #[allow(clippy::too_many_arguments)]
    fn burst(
        &mut self,
        t: f64,
        kind: BiquadFilterType,
        freq: f32,
        q: f32,
        loud: f32,
        fall: f64,
        to: &AudioNode,
    ) -> Option<()> {
        let src = self.ctx.create_buffer_source().ok()?;
        src.set_buffer(Some(&self.noise));
        let filter = self.ctx.create_biquad_filter().ok()?;
        filter.set_type(kind);
        filter.frequency().set_value(freq);
        filter.q().set_value(q);
        let env = self.ctx.create_gain().ok()?;
        let g = env.gain();
        g.set_value_at_time(0.0, t).ok()?;
        g.linear_ramp_to_value_at_time(loud, t + 0.004).ok()?;
        g.exponential_ramp_to_value_at_time(0.0005, t + fall).ok()?;
        src.connect_with_audio_node(&filter).ok()?;
        filter.connect_with_audio_node(&env).ok()?;
        env.connect_with_audio_node(to).ok()?;
        let start = self.rand() as f64 * 1.5;
        src.start_with_when_and_grain_offset(t, start).ok()?;
        let s: &web_sys::AudioScheduledSourceNode = src.as_ref();
        s.stop_with_when(t + fall + 0.02).ok()?;
        Some(())
    }

    /// A short low tone that drops in pitch: the body of a step or a bump.
    #[allow(clippy::too_many_arguments)]
    fn knock(
        &self,
        t: f64,
        from: f32,
        to_hz: f32,
        loud: f32,
        fall: f64,
        to: &AudioNode,
    ) -> Option<()> {
        let osc = self.ctx.create_oscillator().ok()?;
        osc.set_type(web_sys::OscillatorType::Sine);
        let f = osc.frequency();
        f.set_value_at_time(from, t).ok()?;
        f.exponential_ramp_to_value_at_time(to_hz, t + fall * 0.6)
            .ok()?;
        let env = self.ctx.create_gain().ok()?;
        let g = env.gain();
        g.set_value_at_time(0.0, t).ok()?;
        g.linear_ramp_to_value_at_time(loud, t + 0.004).ok()?;
        g.exponential_ramp_to_value_at_time(0.0005, t + fall).ok()?;
        osc.connect_with_audio_node(&env).ok()?;
        env.connect_with_audio_node(to).ok()?;
        let s: &web_sys::AudioScheduledSourceNode = osc.as_ref();
        s.start_with_when(t).ok()?;
        s.stop_with_when(t + fall + 0.02).ok()
    }

    /// A footstep at `p` (`loud` from 0 to 1): a soft knock and a short scuff, a little different
    /// each time.
    pub fn step(&mut self, p: [f32; 3], loud: f32) {
        let Some(t) = self.voice(0.15) else { return };
        let Some(to) = self.at(p, 3.0) else { return };
        let (f, l) = (
            600.0 + self.rand() * 600.0,
            (0.8 + self.rand() * 0.4) * loud,
        );
        let pitch = 90.0 + self.rand() * 40.0;
        let _ = self.knock(t, pitch, pitch * 0.6, 0.5 * l, 0.07, &to);
        let _ = self.burst(t, BiquadFilterType::Lowpass, f, 0.8, l, 0.08, &to);
        let f2 = 2200.0 + self.rand() * 800.0;
        let _ = self.burst(t, BiquadFilterType::Bandpass, f2, 1.5, l * 0.3, 0.04, &to);
    }

    /// Something heavy landing at `p`; `hard` is how suddenly it stopped (metres per second).
    pub fn bump(&mut self, p: [f32; 3], hard: f32) {
        let Some(t) = self.voice(0.4) else { return };
        let Some(to) = self.at(p, 4.0) else { return };
        let loud = (hard / 12.0).clamp(0.1, 1.0);
        let _ = self.knock(t, 120.0, 45.0, loud, 0.3, &to);
        let _ = self.burst(
            t,
            BiquadFilterType::Lowpass,
            900.0,
            0.7,
            0.9 * loud,
            0.12,
            &to,
        );
    }

    /// The sound of the place, going round and round: wind that rises and falls, or the low hum of
    /// a town far off.
    fn place(&mut self, kind: Ambient) {
        let go = || -> Option<()> {
            if kind == Ambient::None {
                return Some(());
            }
            let src = self.ctx.create_buffer_source().ok()?;
            src.set_buffer(Some(&self.noise));
            src.set_loop(true);
            let filter = self.ctx.create_biquad_filter().ok()?;
            let level = self.ctx.create_gain().ok()?;
            match kind {
                Ambient::Wind => {
                    filter.set_type(BiquadFilterType::Bandpass);
                    filter.frequency().set_value(500.0);
                    filter.q().set_value(0.6);
                    level.gain().set_value(0.06);
                    // The wind rises and falls over about fifteen seconds.
                    let slow = self.ctx.create_oscillator().ok()?;
                    slow.frequency().set_value(0.07);
                    let depth = self.ctx.create_gain().ok()?;
                    depth.gain().set_value(300.0);
                    slow.connect_with_audio_node(&depth).ok()?;
                    depth.connect_with_audio_param(&filter.frequency()).ok()?;
                    slow.start().ok()?;
                }
                _ => {
                    filter.set_type(BiquadFilterType::Lowpass);
                    filter.frequency().set_value(220.0);
                    filter.q().set_value(0.5);
                    level.gain().set_value(0.06);
                }
            }
            src.connect_with_audio_node(&filter).ok()?;
            filter.connect_with_audio_node(&level).ok()?;
            level.connect_with_audio_node(&self.out).ok()?;
            src.start().ok()
        };
        let _ = go();
    }

    /// Rain on the town: a steady hiss with drops in it, `amount` 0 to 1 as loud as it gets.
    pub fn rain(&mut self, amount: f32) {
        let go = || -> Option<()> {
            let src = self.ctx.create_buffer_source().ok()?;
            src.set_buffer(Some(&self.noise));
            src.set_loop(true);
            let low = self.ctx.create_biquad_filter().ok()?;
            low.set_type(BiquadFilterType::Highpass);
            low.frequency().set_value(900.0);
            let high = self.ctx.create_biquad_filter().ok()?;
            high.set_type(BiquadFilterType::Lowpass);
            high.frequency().set_value(7000.0);
            let level = self.ctx.create_gain().ok()?;
            level.gain().set_value(0.05 * amount.clamp(0.0, 1.0));
            src.connect_with_audio_node(&low).ok()?;
            low.connect_with_audio_node(&high).ok()?;
            high.connect_with_audio_node(&level).ok()?;
            level.connect_with_audio_node(&self.out).ok()?;
            src.start().ok()
        };
        let _ = go();
    }

    /// Notes one after another (`gap` seconds apart), straight to the ears (not from a place).
    /// Game sounds (gems, being caught, the end) always play: they are few and they matter, so
    /// they do not wait for room among the footsteps.
    fn tune(&mut self, notes: &[f32], gap: f64, loud: f32, fall: f64) {
        let t = self.ctx.current_time();
        let out: AudioNode = self.out.clone().into();
        for (k, f) in notes.iter().enumerate() {
            let at = t + k as f64 * gap;
            let _ = self.knock(at, *f, *f * 1.002, loud, fall, &out);
            // A quieter octave above, for a bell-like ring.
            let _ = self.knock(at, *f * 2.0, *f * 2.004, loud * 0.25, fall * 0.6, &out);
        }
    }

    /// A gem taken: two quick rising notes.
    pub fn chime(&mut self) {
        self.tune(&[1318.5, 1760.0], 0.08, 0.16, 0.35);
    }

    /// Caught by a walker: a dull thump.
    pub fn hurt(&mut self) {
        let t = self.ctx.current_time();
        let out: AudioNode = self.out.clone().into();
        let _ = self.knock(t, 170.0, 55.0, 0.5, 0.3, &out);
        let _ = self.burst(t, BiquadFilterType::Lowpass, 500.0, 0.7, 0.25, 0.2, &out);
    }

    /// The end of a game: rising notes when it is won, falling ones when it is lost.
    pub fn end(&mut self, won: bool) {
        if won {
            self.tune(&[523.3, 659.3, 784.0, 1046.5], 0.12, 0.18, 0.6);
        } else {
            self.tune(&[392.0, 329.6, 261.6], 0.2, 0.18, 0.7);
        }
    }

    /// The sound clock, seconds.
    pub fn clock(&self) -> f64 {
        self.ctx.current_time()
    }

    /// How many sounds are playing right now.
    pub fn playing(&mut self) -> usize {
        let now = self.ctx.current_time();
        self.ends.retain(|e| *e > now);
        self.ends.len()
    }
}

/// Of `points`, the `n` nearest to `ear`, nearest first, within `reach` metres.
pub fn nearest(points: &[[f32; 3]], ear: [f32; 3], reach: f32, n: usize) -> Vec<([f32; 3], f32)> {
    let mut near: Vec<([f32; 3], f32)> = points
        .iter()
        .map(|p| {
            (
                *p,
                ((p[0] - ear[0]).powi(2) + (p[1] - ear[1]).powi(2) + (p[2] - ear[2]).powi(2))
                    .sqrt(),
            )
        })
        .filter(|(_, d)| *d < reach)
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    near.truncate(n);
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_picks_the_closest_within_reach() {
        let pts = [
            [10.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
        ];
        let n = nearest(&pts, [0.0; 3], 50.0, 2);
        assert_eq!(n.iter().map(|x| x.0[0]).collect::<Vec<_>>(), vec![1.0, 3.0]);
    }

    #[test]
    fn ambient_names() {
        assert_eq!(Ambient::named("rüzgâr"), Ambient::Wind);
        assert_eq!(Ambient::named("yok"), Ambient::None);
        assert_eq!(Ambient::named("city"), Ambient::City);
    }
}
