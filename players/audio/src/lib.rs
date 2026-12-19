// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge sound in the browser. Every sound is made on the spot from noise and tones (Web Audio),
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
    music: Option<Playing>,
    /// The driven car's engine, while there is one: two low saw tones through a filter.
    engine: Option<Engine>,
    /// How the place echoes: a long blur of reflections and a distinct echo off the walls.
    room: Option<Room>,
}

/// The echo of the place: everything heard goes into a reverb (`blur`, its share `blur_level`)
/// and a delay with a little of it fed back, darker each time (`slap`, `slap_level`).
struct Room {
    blur_level: GainNode,
    slap: web_sys::DelayNode,
    slap_level: GainNode,
}

/// What is underfoot, for how a footstep sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Asphalt and other hard ground: a knock and a scuff.
    Hard,
    /// Stone, paving: a harder, brighter click.
    Stone,
    /// Grass: a soft swish.
    Grass,
    /// Bare earth: a dull thud.
    Earth,
    /// Snow lying: a crunch.
    Snow,
    /// Hard ground in the rain: a knock with a splash.
    Wet,
    /// Wading in water.
    Water,
    /// Wooden boards: a hollow knock.
    Wood,
}

/// The ways a walker makes itself heard (see `Chatter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say {
    /// A low "hm-hm" to itself.
    Hum,
    /// A short laugh.
    Laugh,
    Cough,
    /// A whistled bit of a tune.
    Whistle,
    /// "Hey!" to someone.
    Call,
    /// Knocked down: a pained "oof".
    Ouch,
}

/// When the walkers near the ears say something: now and then (every 1.2 to 3.5 s) one of those
/// near (within `CHATTER_REACH`) says one of the everyday things.
#[derive(Clone, Debug)]
pub struct Chatter {
    wait: f32,
    seed: u32,
}

/// How near a walker must be to be heard chattering, metres.
pub const CHATTER_REACH: f32 = 18.0;

impl Default for Chatter {
    fn default() -> Chatter {
        Chatter {
            wait: 1.0,
            seed: 0x51ab_c0de,
        }
    }
}

impl Chatter {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / u32::MAX as f32
    }

    /// `dt` seconds on, with `near` the walkers that may speak (which, and how far from the
    /// ears): which one says what, when it is time.
    pub fn step(&mut self, dt: f32, near: &[(usize, f32)]) -> Option<(usize, Say)> {
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        self.wait = 1.2 + 2.3 * self.rand();
        let close: Vec<usize> = near
            .iter()
            .filter(|w| w.1 < CHATTER_REACH)
            .map(|w| w.0)
            .collect();
        if close.is_empty() {
            return None;
        }
        let who = close[(self.rand() * close.len() as f32) as usize % close.len()];
        let r = self.rand();
        let say = match r {
            r if r < 0.32 => Say::Hum,
            r if r < 0.5 => Say::Laugh,
            r if r < 0.64 => Say::Cough,
            r if r < 0.8 => Say::Whistle,
            _ => Say::Call,
        };
        Some((who, say))
    }
}

/// Walker `i`'s voice: how high it is against an ordinary one (low men to children), the same
/// every time.
pub fn voice_of(i: usize) -> f32 {
    let mut h = (i as u32).wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    0.75 + 0.75 * (h % 1000) as f32 / 1000.0
}

struct Engine {
    low: web_sys::OscillatorNode,
    high: web_sys::OscillatorNode,
    filter: web_sys::BiquadFilterNode,
    level: GainNode,
}

/// Through a wall (or a house) a sound comes this muffled: only what is below this (Hz), at this
/// share of its loudness.
const MUFFLE_HZ: f32 = 650.0;
const MUFFLE_LOUD: f32 = 0.45;

pub mod music;
pub use music::Mood;

/// Music going on: its own level, its feel, and the next step to play (and when).
struct Playing {
    out: GainNode,
    mood: Mood,
    step: u32,
    next: f64,
    seed: u32,
    notes: Vec<music::Note>,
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
            music: None,
            engine: None,
            room: None,
        };
        a.room = a.new_room();
        a.place(ambient);
        Some(a)
    }

    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / u32::MAX as f32
    }

    /// The echo of the place, made once: a reverb whose reflections are noise dying away over a
    /// second and a half, and a delay fed back on itself through a soft filter.
    fn new_room(&self) -> Option<Room> {
        let rate = self.ctx.sample_rate();
        let len = (rate * 1.6) as usize;
        let ir = self.ctx.create_buffer(2, len as u32, rate).ok()?;
        let mut seed = 0x2545_f491u32;
        for ch in 0..2 {
            let samples: Vec<f32> = (0..len)
                .map(|k| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    let n = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    let t = k as f32 / len as f32;
                    n * (1.0 - t).powf(3.0) * 0.5
                })
                .collect();
            ir.copy_to_channel(&samples, ch).ok()?;
        }
        let blur = self.ctx.create_convolver().ok()?;
        blur.set_buffer(Some(&ir));
        let blur_level = self.ctx.create_gain().ok()?;
        blur_level.gain().set_value(0.0);
        self.out.connect_with_audio_node(&blur).ok()?;
        blur.connect_with_audio_node(&blur_level).ok()?;
        blur_level
            .connect_with_audio_node(&self.ctx.destination())
            .ok()?;
        let slap = self.ctx.create_delay_with_max_delay_time(1.0).ok()?;
        slap.delay_time().set_value(0.05);
        let back = self.ctx.create_gain().ok()?;
        back.gain().set_value(0.3);
        let dark = self.ctx.create_biquad_filter().ok()?;
        dark.set_type(BiquadFilterType::Lowpass);
        dark.frequency().set_value(2500.0);
        let slap_level = self.ctx.create_gain().ok()?;
        slap_level.gain().set_value(0.0);
        self.out.connect_with_audio_node(&slap).ok()?;
        slap.connect_with_audio_node(&dark).ok()?;
        dark.connect_with_audio_node(&back).ok()?;
        back.connect_with_audio_node(&slap).ok()?;
        dark.connect_with_audio_node(&slap_level).ok()?;
        slap_level
            .connect_with_audio_node(&self.ctx.destination())
            .ok()?;
        Some(Room {
            blur_level,
            slap,
            slap_level,
        })
    }

    /// How the place where the ears are echoes now (see `rr_play::sound::echo_at`): its reverb
    /// and echo (0 to 1) and the echo's delay (seconds). Changes glide over half a second.
    pub fn echo(&self, reverb: f32, slap: f32, delay: f32) {
        let Some(r) = &self.room else { return };
        let t = self.ctx.current_time();
        let _ = r
            .blur_level
            .gain()
            .set_target_at_time(reverb.clamp(0.0, 1.0) * 0.7, t, 0.5);
        let _ = r
            .slap_level
            .gain()
            .set_target_at_time(slap.clamp(0.0, 1.0) * 0.5, t, 0.5);
        let _ = r
            .slap
            .delay_time()
            .set_target_at_time(delay.clamp(0.01, 0.9), t, 0.5);
    }

    /// A walker at `p` says something (`say`), its voice `pitch` times an ordinary one's (see
    /// `voice_of`); `muffled` through a wall.
    pub fn say(&mut self, p: [f32; 3], say: Say, pitch: f32, muffled: bool) {
        let Some(t) = self.voice(1.0) else { return };
        let Some(to) = self.at_through(p, 3.0, muffled) else {
            return;
        };
        let k = pitch.clamp(0.5, 2.0);
        let jitter = 0.95 + self.rand() * 0.1;
        let k = k * jitter;
        match say {
            Say::Hum => {
                let _ = self.voiced(t, 140.0 * k, 150.0 * k, 0.05, 0.25, &to);
                let _ = self.voiced(t + 0.3, 165.0 * k, 130.0 * k, 0.05, 0.32, &to);
            }
            Say::Laugh => {
                for n in 0..4 {
                    let f = (240.0 - n as f32 * 12.0) * k;
                    let _ = self.voiced(t + n as f64 * 0.14, f, f * 0.9, 0.07, 0.1, &to);
                    let _ = self.burst(
                        t + n as f64 * 0.14,
                        BiquadFilterType::Bandpass,
                        1800.0 * k,
                        2.0,
                        0.03,
                        0.06,
                        &to,
                    );
                }
            }
            Say::Cough => {
                for n in 0..2 {
                    let at = t + n as f64 * 0.24;
                    let _ = self.burst(
                        at,
                        BiquadFilterType::Bandpass,
                        900.0 * k,
                        1.2,
                        0.14,
                        0.13,
                        &to,
                    );
                    let _ = self.knock(at, 160.0 * k, 110.0 * k, 0.08, 0.1, &to);
                }
            }
            Say::Whistle => {
                let notes = [1.0, 1.26, 1.5, 1.26, 1.33];
                for (n, m) in notes.iter().enumerate() {
                    let f = 1100.0 * m * k.sqrt();
                    let _ = self.whistled(t + n as f64 * 0.16, f, 0.04, 0.15, &to);
                }
            }
            Say::Call => {
                let _ = self.voiced(t, 250.0 * k, 390.0 * k, 0.12, 0.26, &to);
            }
            Say::Ouch => {
                let _ = self.voiced(t, 330.0 * k, 170.0 * k, 0.16, 0.3, &to);
                let _ = self.burst(t, BiquadFilterType::Lowpass, 600.0, 0.7, 0.08, 0.12, &to);
            }
        }
    }

    /// A pure whistled note (a sine) at `hz`, with a little wobble.
    fn whistled(&self, t: f64, hz: f32, loud: f32, fall: f64, to: &AudioNode) -> Option<()> {
        let osc = self.ctx.create_oscillator().ok()?;
        osc.set_type(web_sys::OscillatorType::Sine);
        let f = osc.frequency();
        f.set_value_at_time(hz * 0.97, t).ok()?;
        f.linear_ramp_to_value_at_time(hz, t + 0.03).ok()?;
        let env = self.ctx.create_gain().ok()?;
        let g = env.gain();
        g.set_value_at_time(0.0, t).ok()?;
        g.linear_ramp_to_value_at_time(loud, t + 0.02).ok()?;
        g.linear_ramp_to_value_at_time(loud * 0.8, t + fall * 0.8)
            .ok()?;
        g.linear_ramp_to_value_at_time(0.0, t + fall).ok()?;
        osc.connect_with_audio_node(&env).ok()?;
        env.connect_with_audio_node(to).ok()?;
        let s: &web_sys::AudioScheduledSourceNode = osc.as_ref();
        s.start_with_when(t).ok()?;
        s.stop_with_when(t + fall + 0.02).ok()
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

    /// A node that places a sound at `p` and sends it out; `muffled`, it comes as through a wall.
    fn at_through(&self, p: [f32; 3], near: f32, muffled: bool) -> Option<AudioNode> {
        let to = self.at(p, near)?;
        if !muffled {
            return Some(to);
        }
        let low = self.ctx.create_biquad_filter().ok()?;
        low.set_type(BiquadFilterType::Lowpass);
        low.frequency().set_value(MUFFLE_HZ);
        low.q().set_value(0.5);
        let level = self.ctx.create_gain().ok()?;
        level.gain().set_value(MUFFLE_LOUD);
        low.connect_with_audio_node(&level).ok()?;
        level.connect_with_audio_node(&to).ok()?;
        Some(low.into())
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
        self.step_on(p, loud, Ground::Hard);
    }

    /// A footstep at `p` on `ground`: each sounds of its own (see `Ground`), a little different
    /// each time.
    pub fn step_on(&mut self, p: [f32; 3], loud: f32, ground: Ground) {
        let long = if ground == Ground::Water { 0.3 } else { 0.15 };
        let Some(t) = self.voice(long) else { return };
        let Some(to) = self.at(p, 3.0) else { return };
        let l = (0.8 + self.rand() * 0.4) * loud;
        let pitch = 90.0 + self.rand() * 40.0;
        let (f, f2) = (600.0 + self.rand() * 600.0, 2200.0 + self.rand() * 800.0);
        use BiquadFilterType::{Bandpass, Highpass, Lowpass};
        match ground {
            Ground::Hard | Ground::Wet => {
                let _ = self.knock(t, pitch, pitch * 0.6, 0.5 * l, 0.07, &to);
                let _ = self.burst(t, Lowpass, f, 0.8, l, 0.08, &to);
                let _ = self.burst(t, Bandpass, f2, 1.5, l * 0.3, 0.04, &to);
                if ground == Ground::Wet {
                    // A splash on top.
                    let _ = self.burst(t + 0.01, Highpass, 2800.0, 0.7, l * 0.35, 0.1, &to);
                }
            }
            Ground::Stone => {
                // A harder, brighter click.
                let _ = self.knock(t, pitch * 1.6, pitch, 0.45 * l, 0.05, &to);
                let _ = self.burst(t, Highpass, 2600.0 + f, 1.0, l * 0.5, 0.05, &to);
            }
            Ground::Grass => {
                // A soft swish of blades, hardly a knock.
                let _ = self.knock(t, pitch * 0.8, pitch * 0.5, 0.12 * l, 0.06, &to);
                let _ = self.burst(t, Bandpass, f2 + 800.0, 0.6, l * 0.35, 0.14, &to);
            }
            Ground::Earth => {
                // A dull thud.
                let _ = self.knock(t, pitch * 0.75, pitch * 0.45, 0.6 * l, 0.09, &to);
                let _ = self.burst(t, Lowpass, 380.0 + f * 0.2, 0.7, l * 0.8, 0.09, &to);
            }
            Ground::Snow => {
                // A crunch: a few tiny bursts close together.
                for k in 0..4 {
                    let at = t + k as f64 * 0.025 + self.rand() as f64 * 0.01;
                    let hz = 1500.0 + self.rand() * 1800.0;
                    let _ = self.burst(at, Bandpass, hz, 2.0, l * 0.35, 0.03, &to);
                }
                let _ = self.knock(t, pitch * 0.7, pitch * 0.5, 0.2 * l, 0.08, &to);
            }
            Ground::Wood => {
                // A hollow knock: low, ringing a little under the boards.
                let _ = self.knock(t, pitch * 0.6, pitch * 0.5, 0.9 * l, 0.14, &to);
                let _ = self.burst(t, Bandpass, 240.0 + f * 0.1, 4.0, l * 0.5, 0.12, &to);
            }
            Ground::Water => {
                // Wading: a slosh and a splash.
                let _ = self.burst(t, Bandpass, 700.0 + f * 0.3, 0.5, l * 0.9, 0.25, &to);
                let _ = self.burst(t + 0.03, Highpass, 3000.0, 0.7, l * 0.4, 0.18, &to);
            }
        }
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

    /// Starts music of this `mood` (or changes it), quietly under everything else.
    pub fn music(&mut self, mood: Mood) {
        if let Some(m) = &mut self.music {
            m.mood = mood;
            return;
        }
        let Ok(out) = self.ctx.create_gain() else {
            return;
        };
        out.gain().set_value(0.22);
        if out.connect_with_audio_node(&self.out).is_err() {
            return;
        }
        let next = self.ctx.current_time() + 0.3;
        let seed = self.seed;
        self.music = Some(Playing {
            out,
            mood,
            step: 0,
            next,
            seed,
            notes: Vec::new(),
        });
    }

    /// Plays the music's next notes, a little ahead of time; call every frame. `urgent` music goes
    /// faster (the clock is running out).
    pub fn tick_music(&mut self, urgent: bool) {
        let now = self.ctx.current_time();
        let Some(mut m) = self.music.take() else {
            return;
        };
        // After a pause (the page hidden) start again from now rather than catching up.
        if m.next < now {
            m.next = now + 0.05;
        }
        while m.next < now + 0.6 {
            music::notes(m.step, m.mood, m.seed, &mut m.notes);
            for n in &m.notes {
                let _ = if n.pad {
                    self.pad(m.next, n, &m.out)
                } else {
                    self.pluck(m.next, n, &m.out)
                };
            }
            m.step = m.step.wrapping_add(1);
            m.next += music::STEP / if urgent { 1.35 } else { 1.0 };
        }
        self.music = Some(m);
    }

    /// A held chord tone: two slightly apart soft waves, slowly in and out.
    fn pad(&self, t: f64, n: &music::Note, to: &GainNode) -> Option<()> {
        let filter = self.ctx.create_biquad_filter().ok()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.frequency().set_value(900.0);
        let env = self.ctx.create_gain().ok()?;
        let g = env.gain();
        let top = 0.045 * n.loud;
        g.set_value_at_time(0.0, t).ok()?;
        g.linear_ramp_to_value_at_time(top, t + 1.2).ok()?;
        g.set_value_at_time(top, t + (n.length - 1.5).max(1.3))
            .ok()?;
        g.linear_ramp_to_value_at_time(0.0, t + n.length).ok()?;
        filter.connect_with_audio_node(&env).ok()?;
        env.connect_with_audio_node(to).ok()?;
        for detune in [1.0f32, 1.004] {
            let osc = self.ctx.create_oscillator().ok()?;
            osc.set_type(web_sys::OscillatorType::Triangle);
            osc.frequency().set_value(n.hz * detune);
            osc.connect_with_audio_node(&filter).ok()?;
            let s: &web_sys::AudioScheduledSourceNode = osc.as_ref();
            s.start_with_when(t).ok()?;
            s.stop_with_when(t + n.length + 0.05).ok()?;
        }
        Some(())
    }

    /// A plucked note: quick to sound, slow to fade.
    fn pluck(&self, t: f64, n: &music::Note, to: &GainNode) -> Option<()> {
        let out: AudioNode = to.clone().into();
        self.knock(t, n.hz, n.hz * 1.001, 0.07 * n.loud, n.length, &out)
    }

    /// A swing through the air (an action): noise swept up and down, `long` seconds.
    pub fn whoosh(&mut self, long: f64) {
        let go = || -> Option<()> {
            let t = self.ctx.current_time();
            let src = self.ctx.create_buffer_source().ok()?;
            src.set_buffer(Some(&self.noise));
            let filter = self.ctx.create_biquad_filter().ok()?;
            filter.set_type(BiquadFilterType::Bandpass);
            filter.q().set_value(1.2);
            let f = filter.frequency();
            f.set_value_at_time(400.0, t).ok()?;
            f.exponential_ramp_to_value_at_time(1800.0, t + long * 0.45)
                .ok()?;
            f.exponential_ramp_to_value_at_time(500.0, t + long).ok()?;
            let env = self.ctx.create_gain().ok()?;
            let g = env.gain();
            g.set_value_at_time(0.0, t).ok()?;
            g.linear_ramp_to_value_at_time(0.22, t + long * 0.4).ok()?;
            g.linear_ramp_to_value_at_time(0.0, t + long).ok()?;
            src.connect_with_audio_node(&filter).ok()?;
            filter.connect_with_audio_node(&env).ok()?;
            env.connect_with_audio_node(&self.out).ok()?;
            src.start_with_when(t).ok()?;
            let s: &web_sys::AudioScheduledSourceNode = src.as_ref();
            s.stop_with_when(t + long + 0.02).ok()
        };
        let _ = go();
    }

    /// Something landing or hitting, `after` seconds from now.
    pub fn thud(&mut self, after: f64, hard: f32) {
        let t = self.ctx.current_time() + after;
        let out: AudioNode = self.out.clone().into();
        let _ = self.knock(t, 140.0, 50.0, 0.35 * hard, 0.25, &out);
        let _ = self.burst(
            t,
            BiquadFilterType::Lowpass,
            700.0,
            0.7,
            0.15 * hard,
            0.12,
            &out,
        );
    }

    /// Something breaking at `p`: a crunch, then glass tinkling down, as hard as `hard` (0 to 1);
    /// `muffled` through a wall.
    pub fn smash(&mut self, p: [f32; 3], hard: f32, muffled: bool) {
        let t = self.ctx.current_time();
        let Some(out) = self.at_through(p, 6.0, muffled) else {
            return;
        };
        let _ = self.burst(
            t,
            BiquadFilterType::Lowpass,
            900.0,
            0.8,
            0.4 * hard,
            0.18,
            &out,
        );
        for k in 0..6 {
            let at = t + 0.03 + f64::from(k) * 0.045 + f64::from(self.rand()) * 0.03;
            let f = 3200.0 + self.rand() * 2600.0;
            let _ = self.burst(
                at,
                BiquadFilterType::Bandpass,
                f,
                12.0,
                0.3 * hard,
                0.12,
                &out,
            );
        }
    }

    /// Tyres squealing in a slide at `p`, as hard as `hard` (0 to 1): a short whine over hiss.
    pub fn screech(&mut self, p: [f32; 3], hard: f32) {
        let t = self.ctx.current_time();
        let Some(out) = self.at(p, 6.0) else {
            return;
        };
        let _ = self.burst(
            t,
            BiquadFilterType::Bandpass,
            1900.0,
            9.0,
            0.25 * hard,
            0.22,
            &out,
        );
        let _ = self.knock(t, 1500.0, 1380.0, 0.05 * hard, 0.2, &out);
    }

    /// A chaser at `p` calls out: a sharp rising "hey!" when it sees the character (`sees`), a low
    /// questioning "hm?" when it comes to look; `muffled` through a wall.
    pub fn cry(&mut self, p: [f32; 3], sees: bool, muffled: bool) {
        let Some(t) = self.voice(0.5) else { return };
        let Some(to) = self.at_through(p, 4.0, muffled) else {
            return;
        };
        let lift = 0.9 + self.rand() * 0.25;
        if sees {
            let _ = self.voiced(t, 260.0 * lift, 420.0 * lift, 0.22, 0.32, &to);
            let _ = self.burst(t, BiquadFilterType::Bandpass, 1400.0, 3.0, 0.08, 0.15, &to);
        } else {
            let _ = self.voiced(t, 180.0 * lift, 150.0 * lift, 0.1, 0.22, &to);
            let _ = self.voiced(t + 0.25, 150.0 * lift, 210.0 * lift, 0.1, 0.25, &to);
        }
    }

    /// A voice-like tone (a saw through a soft filter) gliding from `from` to `to_hz`.
    fn voiced(
        &self,
        t: f64,
        from: f32,
        to_hz: f32,
        loud: f32,
        fall: f64,
        to: &AudioNode,
    ) -> Option<()> {
        let osc = self.ctx.create_oscillator().ok()?;
        osc.set_type(web_sys::OscillatorType::Sawtooth);
        let f = osc.frequency();
        f.set_value_at_time(from, t).ok()?;
        f.linear_ramp_to_value_at_time(to_hz, t + fall * 0.8).ok()?;
        let filter = self.ctx.create_biquad_filter().ok()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.frequency().set_value(1100.0);
        let env = self.ctx.create_gain().ok()?;
        let g = env.gain();
        g.set_value_at_time(0.0, t).ok()?;
        g.linear_ramp_to_value_at_time(loud, t + 0.03).ok()?;
        g.exponential_ramp_to_value_at_time(0.0005, t + fall).ok()?;
        osc.connect_with_audio_node(&filter).ok()?;
        filter.connect_with_audio_node(&env).ok()?;
        env.connect_with_audio_node(to).ok()?;
        let s: &web_sys::AudioScheduledSourceNode = osc.as_ref();
        s.start_with_when(t).ok()?;
        s.stop_with_when(t + fall + 0.02).ok()
    }

    /// The engine's sound, made and started (silent till `engine` raises it).
    fn new_engine(&self) -> Option<Engine> {
        let low = self.ctx.create_oscillator().ok()?;
        low.set_type(web_sys::OscillatorType::Sawtooth);
        let high = self.ctx.create_oscillator().ok()?;
        high.set_type(web_sys::OscillatorType::Square);
        let filter = self.ctx.create_biquad_filter().ok()?;
        filter.set_type(BiquadFilterType::Lowpass);
        filter.q().set_value(2.0);
        let level = self.ctx.create_gain().ok()?;
        level.gain().set_value(0.0);
        low.connect_with_audio_node(&filter).ok()?;
        high.connect_with_audio_node(&filter).ok()?;
        filter.connect_with_audio_node(&level).ok()?;
        level.connect_with_audio_node(&self.out).ok()?;
        low.start().ok()?;
        high.start().ok()?;
        Some(Engine {
            low,
            high,
            filter,
            level,
        })
    }

    /// The driven car's engine: `speed` metres per second and `gas` (0 to 1) set its pitch and
    /// how hard it works; `on` false lets it die away (out of the car).
    pub fn engine(&mut self, on: bool, speed: f32, gas: f32) {
        if self.engine.is_none() {
            if !on {
                return;
            }
            self.engine = self.new_engine();
        }
        let Some(e) = &self.engine else { return };
        let t = self.ctx.current_time();
        let (hz, loud) = engine_tone(on, speed, gas);
        let _ = e.low.frequency().set_target_at_time(hz, t, 0.08);
        let _ = e.high.frequency().set_target_at_time(hz * 2.01, t, 0.08);
        let _ = e
            .filter
            .frequency()
            .set_target_at_time(300.0 + hz * 6.0 + gas * 500.0, t, 0.1);
        let _ = e.level.gain().set_target_at_time(loud, t, 0.15);
    }

    /// An explosion at `p`: a crack, a long deep roar and crackling after; heard far.
    pub fn boom(&mut self, p: [f32; 3]) {
        let t = self.ctx.current_time();
        let Some(to) = self.at(p, 25.0) else { return };
        let _ = self.burst(t, BiquadFilterType::Highpass, 1200.0, 0.7, 0.6, 0.12, &to);
        let _ = self.burst(t, BiquadFilterType::Lowpass, 300.0, 0.7, 1.0, 1.6, &to);
        let _ = self.knock(t, 75.0, 24.0, 0.9, 1.2, &to);
        for k in 0..8 {
            let at = t + 0.3 + f64::from(k) * 0.12 + f64::from(self.rand()) * 0.1;
            let f = 800.0 + self.rand() * 1500.0;
            let _ = self.burst(at, BiquadFilterType::Bandpass, f, 4.0, 0.12, 0.06, &to);
        }
    }

    /// A shot `after` seconds from now: a sharp crack and a low boom under it.
    pub fn bang(&mut self, after: f64) {
        let t = self.ctx.current_time() + after;
        let out: AudioNode = self.out.clone().into();
        let _ = self.burst(t, BiquadFilterType::Highpass, 1500.0, 0.7, 0.5, 0.09, &out);
        let _ = self.burst(t, BiquadFilterType::Lowpass, 400.0, 0.8, 0.45, 0.35, &out);
        let _ = self.knock(t, 90.0, 35.0, 0.3, 0.2, &out);
    }

    /// The sound of a player's action, by its name: a swing, a kick (a swing and a hit), a roll (a
    /// long swing and a landing), a shot; a greeting makes none.
    pub fn action(&mut self, name: &str) {
        let n = name.to_lowercase();
        if ["selam", "wave", "greet", "bekle"]
            .iter()
            .any(|w| n.contains(w))
        {
            return;
        }
        if ["ateş", "ates", "shoot", "fire", "tüfek", "tabanca", "silah"]
            .iter()
            .any(|w| n.contains(w))
        {
            self.bang(0.35);
        } else if !n.contains("savur")
            && ["tekme", "kick", "vur", "punch", "yumruk"]
                .iter()
                .any(|w| n.contains(w))
        {
            self.whoosh(0.2);
            self.thud(0.15, 0.6);
        } else if ["takla", "roll", "zıpla", "zipla", "jump", "atla"]
            .iter()
            .any(|w| n.contains(w))
        {
            self.whoosh(0.45);
            self.thud(0.6, 1.0);
        } else {
            self.whoosh(0.3);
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

/// The engine's pitch (Hz) and loudness at `speed` metres per second with `gas` (0 to 1): idling
/// low and quiet, higher and louder as it goes and as it is pushed; silent when not `on`.
pub fn engine_tone(on: bool, speed: f32, gas: f32) -> (f32, f32) {
    if !on {
        return (40.0, 0.0);
    }
    let gas = gas.clamp(0.0, 1.0);
    // Gears: the pitch climbs within each 8 m/s and drops back at the change.
    let s = speed.abs();
    let gear = (s / 8.0).floor();
    let within = s - gear * 8.0;
    let hz = 38.0 + within * 7.0 + gear * 9.0 + gas * 12.0;
    (hz, 0.035 + 0.03 * gas + (s / 25.0).min(1.0) * 0.03)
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

    #[test]
    fn the_engine_climbs_through_its_gears_and_is_silent_off() {
        let (idle, quiet) = engine_tone(true, 0.0, 0.0);
        let (pushed, loud) = engine_tone(true, 0.0, 1.0);
        assert!(pushed > idle && loud > quiet && quiet > 0.0);
        // Within a gear it climbs; at the change it drops back, then climbs on.
        let (a, _) = engine_tone(true, 7.5, 1.0);
        let (b, _) = engine_tone(true, 8.5, 1.0);
        let (c, _) = engine_tone(true, 15.5, 1.0);
        assert!(b < a && c > a, "{a} {b} {c}");
        assert!(engine_tone(true, 22.0, 1.0).1 > engine_tone(true, 5.0, 1.0).1);
        assert_eq!(engine_tone(false, 10.0, 1.0).1, 0.0);
    }

    #[test]
    fn walkers_near_chatter_now_and_then_each_with_its_own_voice() {
        let mut c = Chatter::default();
        let near = [(3usize, 5.0f32), (8, 12.0), (20, 40.0)];
        let mut said = Vec::new();
        for _ in 0..(60 * 60) {
            if let Some(s) = c.step(1.0 / 60.0, &near) {
                said.push(s);
            }
        }
        // About every 2.35 s: 17 to 50 times in a minute.
        assert!((17..=50).contains(&said.len()), "{}", said.len());
        // Only those near, and every kind of everyday thing in a minute.
        assert!(said.iter().all(|s| s.0 == 3 || s.0 == 8));
        for k in [Say::Hum, Say::Laugh, Say::Cough, Say::Whistle, Say::Call] {
            assert!(said.iter().any(|s| s.1 == k), "{k:?}");
        }
        assert!(!said.iter().any(|s| s.1 == Say::Ouch));
        // No one near: nothing.
        let mut quiet = Chatter::default();
        assert!((0..3600).all(|_| quiet.step(1.0 / 60.0, &[(1, 30.0)]).is_none()));
        // Voices differ, and stay the same for the same walker.
        let v: Vec<f32> = (0..50).map(voice_of).collect();
        assert!(v.iter().all(|x| (0.75..=1.5).contains(x)));
        assert!(
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)
                > 0.4
        );
        assert_eq!(voice_of(7), voice_of(7));
    }
}
