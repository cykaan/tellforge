// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge measurement player B: a thin player on wgpu, written for this one job.
//! The static map is merged into one vertex buffer and drawn in one call; every part of the
//! walking robot is drawn for all robots at once (instancing). Logs "rr-ready" and "rr-fps N".

#[cfg(feature = "physics")]
use glam::Quat;
use glam::{Mat4, Vec3};
use rr_play::prof::Stage;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
}

/// One kind of effect (rain or snow, dust), or a car: a mesh and where each copy is.
struct Effect {
    vbuf: wgpu::Buffer,
    inst: wgpu::Buffer,
}

/// The most walls, and the most houses, drawn.
const BUILT_MOST: usize = 400;
/// Room for the pits' lids (numbers: 64 pits).
const LIDS_MOST: usize = 64 * 40 * 27;

/// A mesh (`vertices`) with room for `most` copies.
/// How far the character's body may go down, or a leg bend up, to put its feet on sloping
/// ground, metres.
const HERO_FEET_MOST: f32 = 0.45;

/// Running into a wall built in the editor faster than this (metres per second), the car breaks
/// through it.
const WALL_BREAKS: f32 = 6.0;

fn effect_from(device: &wgpu::Device, vertices: &[f32], most: usize) -> Effect {
    Effect {
        vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh"),
            contents: bytemuck::cast_slice(vertices),
            // Sent again when it moves (looks that move).
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        }),
        inst: device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("copies"),
            size: (most.max(1) * 64) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
    }
}

/// One mesh of the walker, drawn for every robot with the robots' matrices.
struct Part {
    node: usize,
    vbuf: wgpu::Buffer,
    count: u32,
}

fn log(s: &str) {
    web_sys::console::log_1(&s.into());
}

async fn fetch(url: &str) -> Result<Vec<u8>, JsValue> {
    let window = web_sys::window().unwrap();
    let resp: web_sys::Response = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(url))
        .await?
        .dyn_into()?;
    let buf = wasm_bindgen_futures::JsFuture::from(resp.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&buf).to_vec())
}

/// Game settings. The page sets `window.RR_CONFIG = {walkers, spacing, near}` (the factory writes
/// these from the recipe); without it they come from the query (`?n=100&near=1`) or the hash
/// (`#n100-near`), which the benchmark uses.
struct Config {
    walkers: usize,
    spacing: f32,
    near: bool,
    /// Sun shadows (on unless the recipe or the page turns them off).
    shadows: bool,
    /// The sound of the place ("city", "wind", "none"); `None`: the game has no sound at all.
    sound: Option<String>,
    /// Where the camera stands and what it looks at, when the recipe asks to see the crowd.
    eye: Option<[Vec3; 2]>,
    /// The player's character: walking speed (x, z), running speed, where it starts, then how far
    /// each action carries it.
    player: Vec<f32>,
    /// Falling boxes, from the recipe's `[physics]` part: (count, size, spread).
    boxes: Option<(usize, f32, f32)>,
    /// Where walkers start (x, z), chosen by the factory on open ground; empty: a grid.
    spots: Vec<[f32; 2]>,
    /// Rules of the game's own (see `rr_play::script`), as the factory wrote them.
    script: Option<String>,
    /// Walls and houses built in the editor (see `rr_play::built`), seven numbers each.
    built: Vec<f32>,
    /// Names of things drawn as models of their own (`look-N.bin`, by number).
    looks: Vec<String>,
    /// Walking models for chasers by what they are (`body-N.rra`, N its place here).
    bodies: Vec<String>,
    /// Walking speed when the game has a ground file: walkers then find their own way.
    speed: Option<f32>,
    /// Rain or snow and how much of it (0 to 1); `None`: a clear sky.
    weather: Option<(rr_play::effects::Weather, f32)>,
    /// Night (street lamps lit), and where the lamps stand: x, ground height, z for each.
    night: bool,
    lamps: Vec<f32>,
    /// Edges smoothed (on unless the recipe or the page says otherwise).
    smooth: bool,
    /// Bright things glow (on unless the recipe or the page, `#...-noglow`, says otherwise).
    glow: bool,
    /// Corners shaded (on unless the recipe or the page, `#...-noao`, says otherwise).
    ao: bool,
    /// The game's own numbers carried on from the level before (a score), by name.
    carry: Vec<(String, f32)>,
    /// A moving camera blurs (on unless the recipe or the page, `#...-noblur`, says otherwise).
    blur: bool,
    /// Surface detail on the map (on unless the recipe or the page, `#...-plain`, says otherwise).
    detail: bool,
    /// The map paints its own road lines (see `markings`).
    painted: bool,
    /// How many cars drive on the roads.
    cars: usize,
    /// A helicopter parked near the character's start, to fly.
    heli: bool,
    /// The character's model file (another one when the page plays as someone else).
    hero_file: String,
    /// How many walkers chase the character once it is near (the first ones).
    chasers: usize,
    /// Where chasers start, when the page's editor put them (x, z each).
    chasers_at: Vec<[f32; 2]>,
    /// What the chasers are ("zombi", "polis"...), for how they look.
    chaser_look: Option<String>,
    /// How many walkers are animals (the last ones), and which (a body's name).
    animals: usize,
    animal: Option<String>,
    /// The names of the character's actions, and whether the game has music.
    actions: Vec<String>,
    music: bool,
    /// The game's rules, when it has some: gems (x, y, z each), seconds, lives.
    goal: Option<Goal>,
}

/// Whether the page's address has `word` in it (for trying things without a new build).
fn hash_has(word: &str) -> bool {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .is_some_and(|h| h.contains(word))
}

/// Smooth edges: the recipe's, unless the page's address says `rough`.
fn blur_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::blur_asked(&hash, recipe)
}

fn ao_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::ao_asked(&hash, recipe)
}

fn glow_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::glow_asked(&hash, recipe)
}

fn smooth_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::smooth_asked(&hash, recipe)
}

/// Night: the page's address over the recipe's.
fn night_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::night_asked(&hash, recipe)
}

/// The weather: the page's address over the recipe's.
fn weather_asked(
    recipe: Option<(rr_play::effects::Weather, f32)>,
) -> Option<(rr_play::effects::Weather, f32)> {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::effects::asked(&hash, recipe)
}

/// A game's rules: gems placed by the factory (x, y, z each), seconds, lives, and how many gems
/// to place here when the factory placed none (a game told on the spot), and whether the goal is
/// one place far away to get to, and whether it is a race (checkpoints in order).
type Goal = (Vec<f32>, Option<f32>, Option<u32>, usize, bool, bool);

/// How many pictures of models of one's own the page hands over in `textures.bin`
/// (`RR_CONFIG.textures`; see `rr_play::pictures`).
fn pictures_asked() -> u32 {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"RR_CONFIG".into()).ok())
        .and_then(|c| js_sys::Reflect::get(&c, &"textures".into()).ok())
        .and_then(|v| v.as_f64())
        .map_or(0, |n| {
            n.clamp(0.0, f64::from(rr_play::pictures::MOST)) as u32
        })
}

/// The keys held down, as the page keeps them (`RR_KEYS`), for the game's own code.
fn keys_down() -> Vec<String> {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"RR_KEYS".into()).ok())
        .filter(js_sys::Array::is_array)
        .map(|v| {
            js_sys::Array::from(&v)
                .iter()
                .filter_map(|k| k.as_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Which looks move (kımıltı's döndür, git, yol …), by number: `RR_CONFIG.moving`; each has a
/// `look-N.rra` with its clips.
fn moving_looks() -> Vec<usize> {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"RR_CONFIG".into()).ok())
        .and_then(|c| js_sys::Reflect::get(&c, &"moving".into()).ok())
        .filter(js_sys::Array::is_array)
        .map(|v| {
            js_sys::Array::from(&v)
                .iter()
                .filter_map(|k| k.as_f64())
                .map(|k| k as usize)
                .collect()
        })
        .unwrap_or_default()
}

/// Which of the character's moves it makes by itself (`RR_CONFIG.reacts`, by number among its
/// actions, from 1; 0 for none): shaken when caught, and falling when the game is lost.
fn reacts_asked() -> [usize; 2] {
    let v: Vec<usize> = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"RR_CONFIG".into()).ok())
        .and_then(|c| js_sys::Reflect::get(&c, &"reacts".into()).ok())
        .filter(js_sys::Array::is_array)
        .map(|v| {
            js_sys::Array::from(&v)
                .iter()
                .map(|k| k.as_f64().unwrap_or(0.0) as usize)
                .collect()
        })
        .unwrap_or_default();
    [
        v.first().copied().unwrap_or(0),
        v.get(1).copied().unwrap_or(0),
    ]
}

/// Whether the character is doing the move of this name just now (its actions' first words).
fn doing(hero: &rr_play::Hero, actions: &[String], name: &str) -> bool {
    hero.acting()
        .and_then(|k| actions.get(k))
        .is_some_and(|a| a.split_whitespace().next() == Some(name))
}

fn game_config() -> Config {
    let window = web_sys::window().unwrap();
    let get = |o: &JsValue, k: &str| {
        js_sys::Reflect::get(o, &k.into())
            .ok()
            .filter(|v| !v.is_undefined())
    };
    if let Some(c) = get(&window, "RR_CONFIG") {
        return Config {
            walkers: get(&c, "walkers").and_then(|v| v.as_f64()).unwrap_or(1.0) as usize,
            spacing: get(&c, "spacing").and_then(|v| v.as_f64()).unwrap_or(16.0) as f32,
            near: get(&c, "near").and_then(|v| v.as_bool()).unwrap_or(false),
            shadows: get(&c, "shadows").and_then(|v| v.as_bool()).unwrap_or(true),
            sound: match get(&c, "sound") {
                Some(v) if v.as_bool() == Some(false) => None,
                Some(v) => Some(v.as_string().unwrap_or_else(|| "city".into())),
                None => Some("city".into()),
            },
            eye: get(&c, "eye").map(|v| {
                let v = js_sys::Array::from(&v);
                let n = |i| v.get(i).as_f64().unwrap_or(0.0) as f32;
                [Vec3::new(n(0), n(1), n(2)), Vec3::new(n(3), n(4), n(5))]
            }),
            player: get(&c, "player").map_or(Vec::new(), |v| {
                let v = js_sys::Array::from(&v);
                v.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()
            }),
            boxes: get(&c, "physics").map(|p| {
                let num = |k: &str, d: f64| get(&p, k).and_then(|v| v.as_f64()).unwrap_or(d);
                (
                    num("boxes", 0.0) as usize,
                    num("box_size", 1.5) as f32,
                    num("spread", 60.0) as f32,
                )
            }),
            speed: get(&c, "speed").and_then(|v| v.as_f64()).map(|v| v as f32),
            weather: weather_asked(get(&c, "weather").and_then(|v| {
                let v = js_sys::Array::from(&v);
                let kind = rr_play::effects::Weather::named(&v.get(0).as_string()?)?;
                Some((kind, v.get(1).as_f64().unwrap_or(1.0) as f32))
            })),
            goal: get(&c, "goal").map(|g| {
                let num = |k: &str| get(&g, k).and_then(|v| v.as_f64());
                let gems = get(&g, "gems").map_or(Vec::new(), |v| {
                    js_sys::Array::from(&v)
                        .iter()
                        .map(|v| v.as_f64().unwrap_or(0.0) as f32)
                        .collect()
                });
                (
                    gems,
                    num("time").map(|t| t as f32),
                    num("lives").map(|l| l as u32),
                    num("collect").map_or(0, |c| c as usize),
                    get(&g, "reach").and_then(|v| v.as_bool()).unwrap_or(false),
                    get(&g, "ordered")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                )
            }),
            heli: get(&c, "heli").is_some_and(|v| v.is_truthy()),
            hero_file: get(&c, "hero_file")
                .and_then(|v| v.as_string())
                .filter(|f| f.starts_with("hero") && f.ends_with(".rra") && !f.contains('/'))
                .unwrap_or_else(|| "hero.rra".into()),
            cars: get(&c, "cars").and_then(|v| v.as_f64()).unwrap_or(0.0) as usize,
            chasers: get(&c, "chasers").and_then(|v| v.as_f64()).unwrap_or(0.0) as usize,
            chaser_look: get(&c, "chaser_look").and_then(|v| v.as_string()),
            animals: get(&c, "animals")
                .and_then(|v| v.as_f64())
                .map_or(0, |n| n as usize),
            animal: get(&c, "animal").and_then(|v| v.as_string()),
            chasers_at: get(&c, "chasers_at")
                .map(|v| {
                    js_sys::Array::from(&v)
                        .iter()
                        .map(|p| {
                            let p = js_sys::Array::from(&p);
                            [
                                p.get(0).as_f64().unwrap_or(0.0) as f32,
                                p.get(1).as_f64().unwrap_or(0.0) as f32,
                            ]
                        })
                        .collect()
                })
                .unwrap_or_default(),
            actions: get(&c, "actions").map_or(Vec::new(), |v| {
                js_sys::Array::from(&v)
                    .iter()
                    .filter_map(|v| v.as_string())
                    .collect()
            }),
            music: get(&c, "music").and_then(|v| v.as_bool()).unwrap_or(true) && !hash_has("quiet"),
            night: night_asked(get(&c, "night").and_then(|v| v.as_bool()).unwrap_or(false)),
            smooth: smooth_asked(get(&c, "smooth").and_then(|v| v.as_bool()).unwrap_or(true)),
            glow: glow_asked(get(&c, "glow").and_then(|v| v.as_bool()).unwrap_or(true)),
            ao: ao_asked(get(&c, "ao").and_then(|v| v.as_bool()).unwrap_or(true)),
            carry: get(&c, "carry")
                .filter(|v| v.is_object())
                .map(|o| {
                    js_sys::Object::entries(&o.into())
                        .iter()
                        .filter_map(|e| {
                            let e = js_sys::Array::from(&e);
                            Some((e.get(0).as_string()?, e.get(1).as_f64()? as f32))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            blur: blur_asked(get(&c, "blur").and_then(|v| v.as_bool()).unwrap_or(true)),
            detail: get(&c, "detail").and_then(|v| v.as_bool()).unwrap_or(true)
                && !hash_has("plain"),
            painted: get(&c, "painted")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            lamps: get(&c, "lamps").map_or(Vec::new(), |v| {
                js_sys::Array::from(&v)
                    .iter()
                    .map(|v| v.as_f64().unwrap_or(0.0) as f32)
                    .collect()
            }),
            script: get(&c, "script").and_then(|v| v.as_string()),
            built: get(&c, "built").map_or(Vec::new(), |v| {
                js_sys::Array::from(&v)
                    .iter()
                    .map(|v| v.as_f64().unwrap_or(f64::NAN) as f32)
                    .collect()
            }),
            bodies: get(&c, "bodies").map_or(Vec::new(), |v| {
                js_sys::Array::from(&v)
                    .iter()
                    .filter_map(|v| v.as_string())
                    .collect()
            }),
            looks: get(&c, "looks").map_or(Vec::new(), |v| {
                js_sys::Array::from(&v)
                    .iter()
                    .filter_map(|v| v.as_string())
                    .collect()
            }),
            spots: get(&c, "spots")
                .map(|v| {
                    js_sys::Array::from(&v)
                        .iter()
                        .map(|p| {
                            let p = js_sys::Array::from(&p);
                            let n = |i| p.get(i).as_f64().unwrap_or(0.0) as f32;
                            [n(0), n(1)]
                        })
                        .collect()
                })
                .unwrap_or_default(),
        };
    }
    let loc = window.location();
    let s = format!(
        "{}{}",
        loc.search().unwrap_or_default(),
        loc.hash().unwrap_or_default()
    );
    let i = match s.find('n') {
        Some(i) if s[i..].starts_with("near") => s[i + 4..].find('n').map(|j| i + 4 + j),
        other => other,
    };
    let walkers = i
        .map(|i| s[i + 1..].trim_start_matches('='))
        .map(|r| {
            r.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    Config {
        walkers,
        spacing: 16.0,
        near: s.contains("near"),
        shadows: !s.contains("flat"),
        sound: Some("city".into()),
        eye: None,
        player: Vec::new(),
        boxes: None,
        spots: Vec::new(),
        script: None,
        built: Vec::new(),
        looks: Vec::new(),
        bodies: Vec::new(),
        speed: None,
        weather: weather_asked(None),
        night: night_asked(false),
        cars: 0,
        heli: false,
        hero_file: String::new(),
        chasers: 0,
        chasers_at: Vec::new(),
        chaser_look: None,
        animals: 0,
        animal: None,
        actions: Vec::new(),
        music: false,
        smooth: smooth_asked(true),
        glow: glow_asked(true),
        ao: ao_asked(true),
        carry: Vec::new(),
        blur: blur_asked(true),
        detail: !hash_has("plain"),
        painted: false,
        lamps: Vec::new(),
        goal: None,
    }
}

/// The size of the shaders' `Globals`, bytes.
const GLOBALS: u64 = 592;

const SHADER: &str = r#"
// Same light as the WebGL player (see rr_play::light): one sun with soft shadows, light from the
// sky and the ground, haze in the distance, a sky that fades to the horizon.
struct Globals {
    view_proj: mat4x4<f32>, light_vp: mat4x4<f32>, inv_vp: mat4x4<f32>,
    sun: vec4<f32>,          // w: how bright the sun's glow in the sky is
    eye: vec4<f32>,          // w: how thick the haze is
    sky_top: vec4<f32>,      // w: one shadow-map texel
    sky_horizon: vec4<f32>,  // w: 1 with shadows, 0 without
    ground: vec4<f32>,
    sun_colour: vec4<f32>,
    lamp_colour: vec4<f32>,  // w: 1 at night
    extra: vec4<f32>,        // x: how wet the streets are (the rain's strength), y: how hard it snows
    lamps: array<vec4<f32>, 12>, // where the nearest lamps' light is, w: how strong
    light_near: mat4x4<f32>, // the sun's view of the finer shadow map near the camera
    near_on: vec4<f32>,      // x: 1 while that map is in use
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_cmp: sampler_comparison;
@group(0) @binding(3) var textures: texture_2d_array<f32>;
@group(0) @binding(4) var textures_s: sampler;
@group(0) @binding(5) var shadow_near: texture_depth_2d;

struct VIn {
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec3<f32>,
    @location(3) m0: vec4<f32>, @location(4) m1: vec4<f32>, @location(5) m2: vec4<f32>, @location(6) m3: vec4<f32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32>, @location(1) color: vec3<f32>,
    @location(2) world: vec3<f32>, @location(3) light: vec4<f32>,
    @location(4) map: f32, // 1 for the map itself (drawn unmoved), 0 for what moves
    // What the map is made of (`rr_format::material`), riding in its normals' length.
    @location(5) @interpolate(flat) mat: f32,
    // A picture of a model's own (`textures`): where on it, and which one (-1: none). A vertex
    // coloured (u, v, -1 - which) is drawn from that picture.
    @location(6) uv: vec2<f32>, @location(7) @interpolate(flat) tex: f32,
    // How far ahead of the camera, metres (for the shade in corners).
    @location(8) ahead: f32,
};

// A walker's own colours, carried in its matrix's bottom row (x: a turn of strong colours round
// the colour wheel, y: how much lighter dark ones are); 0 0 for anything else.
fn recolour(c0: vec3<f32>, look: vec2<f32>) -> vec3<f32> {
    if (all(look == vec2<f32>(0.0))) { return c0; }
    let hi = max(c0.r, max(c0.g, c0.b));
    let lo = min(c0.r, min(c0.g, c0.b));
    let strong = clamp((hi - lo) * 3.0 - 0.4, 0.0, 1.0);
    // Skin (`form::SKIN`) keeps its colour and gets a tone of its own, light to dark.
    if (c0.r > 0.3 && c0.g > c0.r * 0.38 && c0.g < c0.r * 0.64 && c0.b > c0.g * 0.42 && c0.b < c0.g * 0.8) {
        return c0 * mix(1.08, 0.3, pow(fract(look.x * 3.7 + look.y * 0.29 + 0.1), 1.6));
    }
    let a = look.x * 6.2831853;
    let k = vec3<f32>(0.57735027);
    let turned = c0 * cos(a) + cross(k, c0) * sin(a) + k * dot(k, c0) * (1.0 - cos(a));
    let c = mix(c0, max(turned, vec3<f32>(0.0)), strong);
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return c * mix(1.0 + look.y, 1.0, clamp(lum * 6.0, 0.0, 1.0));
}

// The instance matrix without the colours riding in its bottom row.
fn placed(v: VIn) -> mat4x4<f32> {
    return mat4x4<f32>(
        vec4<f32>(v.m0.xyz, 0.0), vec4<f32>(v.m1.xyz, 0.0), vec4<f32>(v.m2.xyz, 0.0), v.m3,
    );
}

@vertex fn vs(v: VIn) -> VOut {
    let m = placed(v);
    let w = m * vec4<f32>(v.pos, 1.0);
    var o: VOut;
    o.clip = g.view_proj * w;
    o.ahead = o.clip.w;
    o.world = w.xyz;
    o.light = g.light_vp * w;
    o.normal = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    o.tex = -1.0;
    var own = v.color;
    if (v.color.b < -0.5) { o.uv = v.color.rg; o.tex = -v.color.b - 1.0; own = vec3<f32>(1.0); }
    o.color = recolour(own, vec2<f32>(v.m0.w, v.m1.w));
    o.map = select(0.0, 1.0, all(m[0] == vec4<f32>(1.0, 0.0, 0.0, 0.0)) && all(v.m3 == vec4<f32>(0.0, 0.0, 0.0, 1.0)));
    o.mat = select(0.0, max(floor(length(v.normal) - 0.5), 0.0), o.map > 0.5);
    return o;
}

// How much of the sun reaches a point: four looks half a texel apart, each blended over four texels.
// Near the camera from the finer map (`world`: where the point is), blending into the other
// towards its edge.
fn sunlit(lp: vec4<f32>, world: vec3<f32>) -> f32 {
    let p = lp.xyz / lp.w;
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    var s = 0.0;
    let ln = g.light_near * vec4<f32>(world, 1.0);
    let q = ln.xyz / ln.w;
    let quv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
    var n = 0.0;
    // Sampled in step everywhere (as the shader language asks), used where it counts.
    for (var i = 0u; i < 4u; i++) {
        let o = (vec2<f32>(f32(i & 1u), f32(i >> 1u)) - 0.5) * g.sky_top.w;
        s += textureSampleCompare(shadow_map, shadow_cmp, uv + o, p.z - 0.0008);
        n += textureSampleCompare(shadow_near, shadow_cmp, quv + o, q.z - 0.0008);
    }
    s *= 0.25;
    let edge = max(abs(q.x), abs(q.y));
    if (g.near_on.x > 0.5 && edge < 0.95 && q.z < 1.0) {
        s = mix(n * 0.25, s, smoothstep(0.75, 0.95, edge));
    }
    let outside = p.z > 1.0 || uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0;
    return select(s, 1.0, outside || g.sky_horizon.w < 0.5);
}


fn hash3(q: vec3<f32>) -> f32 {
    let p = fract(q * 0.3183099 + 0.1) * 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
fn noise3(x: vec3<f32>) -> f32 {
    let i = floor(x);
    var f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), f.x),
                   mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), f.x), f.y),
               mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), f.x),
                   mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), f.x), f.y), f.z);
}
// Surface detail without textures (see the WebGL player's shader for the same).
fn surface(p: vec3<f32>, n: vec3<f32>, far: f32, col: vec3<f32>) -> f32 {
    let soil = clamp((col.g - col.b) * 8.0, 0.0, 1.0) * clamp(1.0 - (col.r - col.g) * 4.0, 0.0, 1.0);
    let broad = (noise3(p * vec3<f32>(0.12, 0.5, 0.12)) - 0.5) * 0.35 * soil * abs(n.y);
    let near = clamp(1.0 - far / 60.0, 0.0, 1.0);
    let fine = (noise3(p * 1.7) * 0.6 + noise3(p * 5.3) * 0.4 - 0.5) * 0.24 * near;
    return 1.0 + broad + fine;
}

// Patterns for what things are made of (see the WebGL player's shader for the same).
fn h21(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn groove(x: f32, w: f32) -> f32 { return 1.0 - smoothstep(w * 0.5, w, abs(fract(x + 0.5) - 0.5)); }
fn fade(size: f32, px: f32) -> f32 { return clamp(1.0 - px * 3.0 / size, 0.0, 1.0); }
fn near_colour(c: vec3<f32>, k: vec3<f32>) -> bool { return all(abs(c - k) < vec3<f32>(0.003)); }
fn along(p: vec3<f32>, n: vec3<f32>) -> f32 { let t = normalize(vec2<f32>(-n.z, n.x) + vec2<f32>(1e-5, 0.0)); return dot(p.xz, t); }
fn bricks(c: vec3<f32>, p: vec3<f32>, n: vec3<f32>, px: f32, h: f32, l: f32, mortar: f32, vary: f32) -> vec3<f32> {
    let row = floor(p.y / h);
    let u = along(p, n) / l + 0.5 * (row - 2.0 * floor(row / 2.0));
    let k = fade(h, px);
    let m = max(groove(p.y / h, 0.14), groove(u, 0.07));
    let own = (h21(vec2<f32>(floor(u), row)) - 0.5) * vary;
    return c * (1.0 + own * k) * mix(1.0, mortar, m * k);
}
fn asphalt(c: vec3<f32>, p: vec3<f32>, px: f32) -> vec3<f32> {
    let k = fade(0.15, px);
    let grain = (noise3(p * 13.0) - 0.5) * 0.22 * k;
    let patch_ = (noise3(p * vec3<f32>(0.09, 0.0, 0.09)) - 0.5) * 0.2;
    let crack = (1.0 - smoothstep(0.004, 0.009, abs(noise3(p * vec3<f32>(1.6, 0.0, 1.6) + 7.0) - 0.5)))
        * smoothstep(0.62, 0.7, noise3(p * vec3<f32>(0.35, 0.0, 0.35) + 3.0));
    return c * (1.0 + grain + patch_) * mix(1.0, 0.72, crack * fade(0.25, px));
}
fn paving(c: vec3<f32>, p: vec3<f32>, px: f32) -> vec3<f32> {
    let k = fade(0.6, px);
    let row = floor(p.z / 0.6);
    let u = p.x / 0.6 + 0.5 * (row - 2.0 * floor(row / 2.0));
    let own = (h21(vec2<f32>(floor(u), row)) - 0.5) * 0.14;
    let m = max(groove(p.z / 0.6, 0.06), groove(u, 0.06));
    return c * (1.0 + own * k + (noise3(p * 11.0) - 0.5) * 0.1 * fade(0.15, px)) * mix(1.0, 0.7, m * k);
}
fn planks(c: vec3<f32>, p: vec3<f32>, px: f32) -> vec3<f32> {
    let k = fade(0.15, px);
    let row = floor(p.z / 0.15);
    let u = p.x / 2.0 + h21(vec2<f32>(row, 3.0));
    let own = (h21(vec2<f32>(floor(u), row)) - 0.5) * 0.25;
    let grain = (noise3(vec3<f32>(p.x * 1.5, 0.0, p.z * 40.0)) - 0.5) * 0.18 * fade(0.05, px);
    let m = max(groove(p.z / 0.15, 0.12), groove(u, 0.01));
    return c * (1.0 + own * k + grain) * mix(1.0, 0.55, m * k);
}
fn materials(c: vec3<f32>, own: vec3<f32>, p: vec3<f32>, n: vec3<f32>, m0: f32, px: f32) -> vec3<f32> {
    var m = m0;
    let upright = abs(n.y) < 0.35;
    if (m < 0.5) {
        if (near_colour(own, vec3<f32>(0.56, 0.54, 0.5)) && upright) { return bricks(c, p, n, px, 0.12, 0.3, 0.72, 0.16); }
        if (near_colour(own, vec3<f32>(0.2, 0.2, 0.22)) && n.y > 0.5) { return asphalt(c, p, px); }
        if (n.y > 0.5 && near_colour(own, vec3<f32>(0.6, 0.58, 0.55))) { return paving(c, p, px); }
        if (n.y > 0.5 && near_colour(own, vec3<f32>(0.5, 0.33, 0.19))) { return planks(c, p, px); }
        if (near_colour(own, vec3<f32>(0.34, 0.53, 0.22)) || near_colour(own, vec3<f32>(0.42, 0.32, 0.21)) || near_colour(own, vec3<f32>(0.8, 0.72, 0.5))) { m = 1.0; }
        else if (near_colour(own, vec3<f32>(0.82, 0.66, 0.48))) { m = 3.0; } else { return c; }
    }
    if (m < 1.5) { return c * (1.0 + (noise3(p * 9.0) - 0.5) * 0.18 * fade(0.2, px)); }
    if (m < 2.5) { return asphalt(c, p, px); }
    if (m < 3.5) {
        let stain = (noise3(p * vec3<f32>(0.6, 0.22, 0.6)) - 0.5) * 0.16;
        return c * (1.0 + stain + (noise3(p * 7.0) - 0.5) * 0.08 * fade(0.2, px));
    }
    if (m < 4.5) {
        if (n.y > 0.97 || n.y < 0.15) { return c * (1.0 + (noise3(p * 11.0) - 0.5) * 0.2 * fade(0.15, px)); }
        let t = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n));
        let row = floor(p.y / 0.2);
        let u = dot(p, t) / 0.4 + 0.5 * (row - 2.0 * floor(row / 2.0));
        let k = fade(0.2, px);
        let own = (h21(vec2<f32>(floor(u), row)) - 0.5) * 0.22;
        let edge = groove(p.y / 0.2, 0.22);
        let side = groove(u, 0.08);
        return c * (1.0 + own * k) * mix(1.0, 0.62, edge * k) * mix(1.0, 0.8, side * k);
    }
    if (m < 5.5) { if (upright) { return bricks(c, p, n, px, 0.3, 0.6, 0.82, 0.08); } return c; }
    if (m < 6.5) { return c * (1.0 + (noise3(p * 2.4) - 0.5) * 0.45 + (noise3(p * 8.0) - 0.5) * 0.25 * fade(0.15, px)); }
    if (m < 7.5) { return c * (1.0 + (noise3(vec3<f32>(p.x * 7.0, p.y * 0.7, p.z * 7.0)) - 0.5) * 0.4 * fade(0.1, px)); }
    return c;
}

// Light from the nearest street lamps (none by day: their strengths are 0).
fn lamplight(n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    var sum = 0.0;
    for (var k = 0; k < 12; k++) {
        let L = g.lamps[k];
        if (L.w <= 0.0) { continue; }
        let l = L.xyz - world;
        let r2 = dot(l, l);
        let fall = L.w * max(1.0 - r2 / 400.0, 0.0) / (1.0 + r2 * 0.05);
        sum += fall * (0.35 + 0.65 * max(dot(n, l * inverseSqrt(r2)), 0.0));
    }
    return g.lamp_colour.xyz * sum * 2.2;
}

// Water (its own colour, set in rr_play::built::WATER): little waves that move and catch the sun
// and the sky. The clock rides in sun_colour.w.
fn is_water(c: vec3<f32>) -> bool { return all(abs(c - vec3<f32>(0.16, 0.36, 0.55)) < vec3<f32>(0.004)); }
fn waves(p: vec3<f32>) -> vec3<f32> {
    let t = g.sun_colour.w;
    let a = vec3<f32>(p.x * 0.35 + t * 0.6, t * 0.2, p.z * 0.35 - t * 0.4);
    let b = vec3<f32>(p.x * 1.1 - t * 0.9, t * 0.3, p.z * 1.3 + t * 0.7);
    let dx = (noise3(a) - noise3(a + vec3<f32>(0.5, 0.0, 0.0))) * 0.9 + (noise3(b) - noise3(b + vec3<f32>(0.3, 0.0, 0.0))) * 0.4;
    let dz = (noise3(a) - noise3(a + vec3<f32>(0.0, 0.0, 0.5))) * 0.9 + (noise3(b) - noise3(b + vec3<f32>(0.0, 0.0, 0.3))) * 0.4;
    return normalize(vec3<f32>(dx, 1.0, dz));
}

// The scene's colour, and in alpha how much it glows (for the glow pass).
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> { return shade(i); }
// Without glow: alpha 1, so the screen stays opaque.
@fragment fn fs_opaque(i: VOut) -> @location(0) vec4<f32> { return vec4<f32>(shade(i).rgb, 1.0); }
// With shade in corners: its depth too, in a picture of its own.
struct Deep { @location(0) c: vec4<f32>, @location(1) ahead: vec4<f32> };
@fragment fn fs_deep(i: VOut) -> Deep { return Deep(shade(i), vec4<f32>(i.ahead, 0.0, 0.0, 1.0)); }
fn shade(i: VOut) -> vec4<f32> {
    // How many metres a pixel covers here (worked out before anything branches).
    let fw = fwidth(i.world);
    let px = max(fw.x, max(fw.y, fw.z));
    // The colour here: the vertex's own, or from the model's picture (sampled before any branch).
    let pic = textureSample(textures, textures_s, i.uv, i32(max(i.tex, 0.0))).rgb;
    let col = select(i.color, pic, i.tex >= 0.0);
    let water = is_water(col);
    var n = normalize(i.normal);
    if (water) { n = waves(i.world); }
    let d = max(dot(n, g.sun.xyz), 0.0);
    let lit = sunlit(i.light, i.world) * step(0.0001, d);
    // In the shade the open sky lights a little more, bluer; and light bouncing off the sunlit
    // ground reaches what faces sideways or down.
    let around = mix(g.ground.xyz, g.sky_top.xyz, n.y * 0.5 + 0.5) * 0.55 * mix(1.18, 1.0, d * lit)
        + g.ground.xyz * g.sun_colour.xyz * max(g.sun.y, 0.0) * 0.32 * clamp(0.5 - n.y * 0.5, 0.0, 1.0);
    var base = col;
    if (i.map > 0.5 && g.ground.w > 0.5) {
        base = base * surface(i.world, n, length(i.world - g.eye.xyz), col);
    }
    if (g.ground.w > 0.5) { base = materials(base, col, i.world, n, i.mat, px); }
    // Snow lying on what faces up (see the WebGL player's shader).
    if (g.extra.y > 0.0 && !water && n.y > 0.45) {
        let on_road = i.mat == 2.0 || near_colour(col, vec3<f32>(0.2, 0.2, 0.22));
        let cover = g.extra.y * smoothstep(0.45, 0.85, n.y) * (0.7 + 0.3 * noise3(i.world * 0.7));
        base = mix(base, vec3<f32>(0.9, 0.92, 0.96), clamp(cover * select(0.95, 0.5, on_road), 0.0, 1.0));
    }
    var c = base * (around + d * lit * g.sun_colour.xyz + lamplight(n, i.world));
    let to_eye0 = normalize(g.eye.xyz - i.world);
    c = c + g.sun_colour.xyz * pow(max(dot(reflect(-g.sun.xyz, n), to_eye0), 0.0), 20.0) * 0.05 * lit;
    // Wet streets in the rain (see the WebGL player's shader).
    let wet = g.extra.x;
    let floor_like = n.y > 0.8 && (i.mat == 1.0 || i.mat == 2.0 || near_colour(col, vec3<f32>(0.2, 0.2, 0.22)));
    if (wet > 0.0 && floor_like && !water) {
        let puddle = smoothstep(0.56, 0.62, noise3(i.world * vec3<f32>(0.22, 0.0, 0.22)));
        let fres = pow(1.0 - max(dot(n, to_eye0), 0.0), 4.0);
        let w = wet * (0.55 + 0.45 * puddle);
        c = c * mix(1.0, 0.6, w);
        c = mix(c, g.sky_horizon.xyz * 0.75, w * (0.04 + 0.5 * fres) * (0.25 + 0.75 * puddle));
        c = c + g.sun_colour.xyz * pow(max(dot(reflect(-g.sun.xyz, n), to_eye0), 0.0), 60.0) * w * lit * 0.8;
    }
    // Glass: the sky in it, more at a low look, and the sun's glint.
    if (i.mat > 7.5 && g.ground.w > 0.5) {
        let to_eye = normalize(g.eye.xyz - i.world);
        let fres = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        c = mix(c, g.sky_horizon.xyz * 0.8, 0.12 + 0.45 * fres);
        c = c + g.sun_colour.xyz * pow(max(dot(reflect(-g.sun.xyz, n), to_eye), 0.0), 90.0) * lit * 1.5;
    }
    // Colours above 1 glow (a lamp's head): at night drawn as they are, by day as pale glass.
    if (max(col.r, max(col.g, col.b)) > 1.0) {
        if (g.lamp_colour.w > 0.5) {
            c = col * 0.5;
        } else {
            c = col * (0.35 * (around + d * lit * g.sun_colour.xyz) + 0.12);
        }
    }
    if (water) {
        // The sky in it (more at a low look), and the sun's glint.
        let to_eye = normalize(g.eye.xyz - i.world);
        let fres = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        c = mix(c, g.sky_horizon.xyz * 0.9, 0.15 + 0.5 * fres);
        let glint = pow(max(dot(reflect(-g.sun.xyz, n), to_eye), 0.0), 160.0);
        c = c + g.sun_colour.xyz * glint * lit * 1.2;
    }
    let dist = length(i.world - g.eye.xyz) * g.eye.w;
    let haze = 1.0 - exp(-dist * dist);
    c = mix(c, g.sky_horizon.xyz, haze);
    // How much it glows, kept in alpha for the glow pass (see the WebGL player's FS).
    var own = 0.0;
    if (max(col.r, max(col.g, col.b)) > 1.0) {
        own = select(0.3, 1.0, g.lamp_colour.w > 0.5);
    }
    let shine = clamp((max(c.r, max(c.g, c.b)) - 0.9) * 2.0, 0.0, 1.0);
    return vec4<f32>(c, max(own, shine) * (1.0 - haze));
}

// A pit's lid: drawn right after the map, no colour, its depth as far away as can be, so the pit
// drawn afterwards shows where the map's ground was.
@vertex fn vs_lid(v: VIn) -> @builtin(position) vec4<f32> {
    return g.view_proj * vec4<f32>(v.pos, 1.0);
}
@fragment fn fs_lid() -> @builtin(frag_depth) f32 { return 1.0; }
// The same in the sun's view, so the map's ground casts no shadow into a pit.
@vertex fn vs_lid_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    return g.light_vp * vec4<f32>(v.pos, 1.0);
}

// The sun's view: depth only, for the shadow map.
@vertex fn vs_shadow(v: VIn) -> @builtin(position) vec4<f32> {
    let m = placed(v);
    return g.light_vp * m * vec4<f32>(v.pos, 1.0);
}

struct SkyOut { @builtin(position) clip: vec4<f32>, @location(0) dir: vec3<f32> };

// The sky: one triangle over the whole screen.
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    let far = g.inv_vp * vec4<f32>(c, 1.0, 1.0);
    var o: SkyOut;
    o.clip = vec4<f32>(c, 1.0, 1.0);
    o.dir = far.xyz / far.w - g.eye.xyz;
    return o;
}

@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> { return sky(i); }
@fragment fn fs_sky_opaque(i: SkyOut) -> @location(0) vec4<f32> { return vec4<f32>(sky(i).rgb, 1.0); }
// The sky has no depth (0: nothing there).
@fragment fn fs_sky_deep(i: SkyOut) -> Deep { return Deep(sky(i), vec4<f32>(0.0, 0.0, 0.0, 1.0)); }
fn sky(i: SkyOut) -> vec4<f32> {
    let d = normalize(i.dir);
    var c = mix(g.sky_horizon.xyz, g.sky_top.xyz, pow(clamp(d.y, 0.0, 1.0), 0.6));
    let disc = pow(max(dot(d, g.sun.xyz), 0.0), 300.0) * g.sun.w;
    c += vec3<f32>(1.0, 0.9, 0.7) * disc;
    return vec4<f32>(c, clamp(disc * 1.5, 0.0, 1.0));
}
"#;

/// The passes after the picture is drawn (glow): one triangle over the whole screen.
const POST_SHADER: &str = r#"
// a: xy a texel or a blur's step, z how strong the glow is, w how dark corners get;
// b (shade in corners): pixels a metre covers a metre away, how far round it looks (two
// reaches); c: where it has faded out (two), the smallest dip that counts (a share of depth).
// m: the last frame's view times this one's inverse; d (motion blur): x how much of the movement
// smears (0: none), y at most how long, zw where it starts and is whole (metres ahead).
struct Post { a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, m: mat4x4<f32>, d: vec4<f32> };
@group(0) @binding(0) var pic: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> post: Post;
@group(0) @binding(3) var glow_pic: texture_2d<f32>;
@group(0) @binding(4) var ao_pic: texture_2d<f32>;
@group(0) @binding(5) var ahead_pic: texture_2d<f32>;
struct FOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> FOut {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: FOut;
    o.clip = vec4<f32>(c * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(c.x, 1.0 - c.y);
    return o;
}
// What glows (colour times its alpha), a quarter as wide and high.
@fragment fn fs_bright(i: FOut) -> @location(0) vec4<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let o = (vec2<f32>(f32(k & 1), f32(k >> 1u)) - 0.5) * 2.0 * post.a.xy;
        let s = textureSample(pic, smp, i.uv + o);
        sum += s.rgb * s.a;
    }
    return vec4<f32>(sum * 0.25, 1.0);
}
// Blurred one way: nine pixels in five looks (Gaussian).
@fragment fn fs_blur(i: FOut) -> @location(0) vec4<f32> {
    let d = post.a.xy;
    var c = textureSample(pic, smp, i.uv).rgb * 0.2270270270;
    c += (textureSample(pic, smp, i.uv + d * 1.3846153846).rgb + textureSample(pic, smp, i.uv - d * 1.3846153846).rgb) * 0.3162162162;
    c += (textureSample(pic, smp, i.uv + d * 3.2307692308).rgb + textureSample(pic, smp, i.uv - d * 3.2307692308).rgb) * 0.0702702703;
    return vec4<f32>(c, 1.0);
}
// How shut in a pixel is by two neighbours across it (as `rr_play::light::crease`).
fn crease(c: f32, a: f32, b: f32, r: f32) -> f32 {
    if (a <= 0.0 || b <= 0.0 || max(abs(a - c), abs(b - c)) > 2.0 * r) { return 0.0; }
    let dip = (0.5 * (1.0 / a + 1.0 / b) - 1.0 / c) * c * c - post.c.z * c;
    if (dip <= 0.0) { return 0.0; }
    let edge = clamp((dip - r) / r, 0.0, 1.0);
    return min(dip / (0.5 * r), 1.0) * (1.0 - edge * edge * (3.0 - 2.0 * edge));
}
// Read at whole pixels, so the two either side are exactly opposite (on a plane they then match).
fn ahead_at(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(pic));
    return textureLoad(pic, clamp(p, vec2<i32>(0), size - 1), 0).r;
}
// Shade in corners, half as wide and high: how open each pixel is (1 open, less in corners).
@fragment fn fs_ao(i: FOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.uv * vec2<f32>(textureDimensions(pic)));
    let c = ahead_at(p);
    if (c <= 0.0 || c > post.c.y) { return vec4<f32>(1.0); }
    var shut = 0.0;
    // Each pixel of a 4 × 4 block looks its own way round (blurred together afterwards).
    let b = (p.x & 3) * 4 + (p.y & 3);
    let turn = f32((b * 7) & 15) / 16.0;
    for (var k = 0; k < 2; k++) {
        let r = select(post.b.z, post.b.y, k == 0);
        let px = max(r * post.b.x / c, 1.0);
        for (var j = 0; j < 4; j++) {
            let t = (f32(j) + 0.5 * f32(k) + turn) * 0.7853982;
            let off = vec2<i32>(round(vec2<f32>(cos(t), sin(t)) * px));
            shut += crease(c, ahead_at(p + off), ahead_at(p - off), r);
        }
    }
    let near = 1.0 - smoothstep(post.c.x, post.c.y, c);
    return vec4<f32>(vec3<f32>(1.0 - shut / 8.0 * near), 1.0);
}
// The picture, its corners shaded (never what glows) and its glow over it (what is bright
// already gets less).
@fragment fn fs_compose(i: FOut) -> @location(0) vec4<f32> {
    var p = textureSample(pic, smp, i.uv);
    // Smeared as the camera moved (see `rr_play::light::smear`).
    if (post.d.x > 0.0) {
        let size = vec2<f32>(textureDimensions(ahead_pic));
        let at = clamp(vec2<i32>(i.uv * size), vec2<i32>(0), vec2<i32>(size) - 1);
        var w = textureLoad(ahead_pic, at, 0).r;
        if (w <= 0.0) { w = 2000.0; }
        // Back to where the camera's projection put it (depth 0 to 1, near 1 m, far 2000 m).
        let r = 2000.0 / (1.0 - 2000.0);
        let ndc = vec2<f32>(i.uv.x * 2.0 - 1.0, 1.0 - i.uv.y * 2.0);
        let was = post.m * vec4<f32>(ndc * w, -r * w + r, w);
        var v = (ndc - was.xy / was.w) * 0.5 * post.d.x * vec2<f32>(1.0, -1.0);
        v *= smoothstep(post.d.z, post.d.w, w);
        let l = length(v);
        if (l > post.d.y) { v *= post.d.y / l; }
        if (l * size.x > 0.5) {
            var sum = vec3<f32>(0.0);
            for (var k = 0; k < 8; k++) {
                sum += textureSample(pic, smp, i.uv + v * (f32(k) / 7.0 - 0.5)).rgb;
            }
            p = vec4<f32>(sum / 8.0, p.a);
        }
    }
    let a = textureSample(ao_pic, smp, i.uv).r;
    // Darkened as the WebGL2 player darkens the screen's sRGB colour (this is linear light).
    let c = p.rgb * pow(mix(1.0, a, post.a.w * (1.0 - p.a)), 2.2);
    let g = textureSample(glow_pic, smp, i.uv).rgb * post.a.z;
    return vec4<f32>(c + g * (1.0 - min(c, vec3<f32>(1.0)) * 0.5), 1.0);
}
"#;

/// The format of the picture of how far ahead each pixel is (for the shade in corners).
const DEEP: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// After the picture is drawn (glow, shade in corners): the picture is drawn off screen, with
/// how far ahead each pixel is; what glows in it is taken out small, blurred and laid back over
/// it, and its corners shaded, on the screen.
struct Glow {
    /// The scene's picture (drawn into, or the samples resolved into it).
    scene: wgpu::TextureView,
    /// Shade in corners: how far ahead each pixel is (and its samples, drawn into first, when
    /// there are several), how open each pixel is, the pass and what it reads.
    deep: Option<(wgpu::TextureView, Option<wgpu::TextureView>)>,
    ao: Option<(wgpu::TextureView, wgpu::RenderPipeline, wgpu::BindGroup)>,
    /// The shade blurred across into a second picture and down again: the pass, the picture and
    /// what each way reads.
    ao_blur: Option<(
        wgpu::RenderPipeline,
        wgpu::TextureView,
        [wgpu::BindGroup; 2],
    )>,
    /// The settings the passes read (the motion blur's change every frame), and whether the
    /// camera's moving blurs.
    strength: wgpu::Buffer,
    smear: bool,
    glow: bool,
    bright: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    compose: wgpu::RenderPipeline,
    /// The small pictures, and what each pass reads: bright, the four blurs, the last.
    small: [wgpu::TextureView; 2],
    bright_bind: wgpu::BindGroup,
    blur_binds: [wgpu::BindGroup; 4],
    compose_bind: wgpu::BindGroup,
}

impl Glow {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        [w, h]: [u32; 2],
        samples: u32,
        glow: bool,
        ao: bool,
        smear: bool,
    ) -> Glow {
        let tex = |label, w: u32, h: u32, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let scene = tex("scene", w, h, format);
        let (sw, sh) = ((w / 4).max(1), (h / 4).max(1));
        let small_format = wgpu::TextureFormat::Rgba16Float;
        let small = [
            tex("glow a", sw, sh, small_format),
            tex("glow b", sw, sh, small_format),
        ];
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let numbers = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let filter = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let one = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glow pass"),
            entries: &[entry(0, picture), entry(1, filter), entry(2, numbers)],
        });
        let two = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glow over"),
            entries: &[
                entry(0, picture),
                entry(1, filter),
                entry(2, numbers),
                entry(3, picture),
                entry(4, picture),
                entry(5, picture),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow"),
            source: wgpu::ShaderSource::Wgsl(POST_SHADER.into()),
        });
        let pipe = |layout: &wgpu::BindGroupLayout, fs: &str, target: wgpu::TextureFormat| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(target.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let numbers = |a: [f32; 4]| {
            let mut all = [0.0f32; 32];
            // The motion blur's last frame: as this one, until the first is drawn.
            all[12..28].copy_from_slice(&glam::Mat4::IDENTITY.to_cols_array());
            let [n0, n1] = rr_play::light::BLUR_NEAR;
            all[28..32].copy_from_slice(&[0.0, rr_play::light::BLUR_MOST, n0, n1]);
            all[..4].copy_from_slice(&a);
            let [r0, r1] = rr_play::light::AO_REACH;
            let [f0, f1] = rr_play::light::AO_FADE;
            // The camera sees 0.8 rad from top to bottom.
            all[4..8].copy_from_slice(&[h as f32 * 0.5 / 0.4f32.tan(), r0, r1, 0.0]);
            all[8..12].copy_from_slice(&[f0, f1, rr_play::light::AO_BIAS, 0.0]);
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&all),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let bind = |layout,
                    pic: &wgpu::TextureView,
                    n: &wgpu::Buffer,
                    over: Option<[&wgpu::TextureView; 3]>| {
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(pic),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: n.as_entire_binding(),
                },
            ];
            if let Some([g, a, d]) = over {
                entries.push(wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(d),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(g),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(a),
                });
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &entries,
            })
        };
        let texel = numbers([1.0 / w as f32, 1.0 / h as f32, 0.0, 0.0]);
        let step = |dx: f32, dy: f32| numbers([dx / sw as f32, dy / sh as f32, 0.0, 0.0]);
        let steps = [
            step(1.0, 0.0),
            step(0.0, 1.0),
            step(2.0, 0.0),
            step(0.0, 2.0),
        ];
        let strength = numbers([
            0.0,
            0.0,
            if glow {
                rr_play::light::GLOW_STRENGTH
            } else {
                0.0
            },
            if ao { rr_play::light::AO_STRENGTH } else { 0.0 },
        ]);
        // In place of how far ahead each pixel is, when nothing needs it.
        let none = tex("no depth", 1, 1, DEEP);
        // How open each pixel is, half as wide and high (all open when corners are not shaded).
        let open = tex("corners", w / 2, h / 2, wgpu::TextureFormat::Rgba8Unorm);
        let deep = (ao || smear).then(|| {
            let resolved = tex("ahead", w, h, DEEP);
            let many = (samples > 1).then(|| msaa_view(device, DEEP, w, h, samples));
            (resolved, many)
        });
        let ao_pass = deep.as_ref().map(|(d, _)| {
            (
                pipe(&one, "fs_ao", wgpu::TextureFormat::Rgba8Unorm),
                bind(&one, d, &strength, None),
            )
        });
        let ao_blur = ao.then(|| {
            let other = tex("corners b", w / 2, h / 2, wgpu::TextureFormat::Rgba8Unorm);
            let (aw, ah) = ((w / 2).max(1) as f32, (h / 2).max(1) as f32);
            let across = bind(&one, &open, &numbers([1.0 / aw, 0.0, 0.0, 0.0]), None);
            let down = bind(&one, &other, &numbers([0.0, 1.0 / ah, 0.0, 0.0]), None);
            (
                pipe(&one, "fs_blur", wgpu::TextureFormat::Rgba8Unorm),
                other,
                [across, down],
            )
        });
        Glow {
            bright: pipe(&one, "fs_bright", small_format),
            blur: pipe(&one, "fs_blur", small_format),
            compose: pipe(&two, "fs_compose", format),
            bright_bind: bind(&one, &scene, &texel, None),
            blur_binds: [
                bind(&one, &small[0], &steps[0], None),
                bind(&one, &small[1], &steps[1], None),
                bind(&one, &small[0], &steps[2], None),
                bind(&one, &small[1], &steps[3], None),
            ],
            compose_bind: bind(
                &two,
                &scene,
                &strength,
                Some([&small[0], &open, deep.as_ref().map_or(&none, |(d, _)| d)]),
            ),
            strength,
            smear,
            scene,
            small,
            deep,
            ao: ao_pass.map(|(p, b)| (open, p, b)),
            ao_blur,
            glow,
        }
    }

    /// The motion blur for this frame: `reproj`, the last frame's view times this one's inverse,
    /// and how much of the movement smears.
    fn smear_frame(&self, queue: &wgpu::Queue, reproj: glam::Mat4, k: f32) {
        let k = if self.smear { k } else { 0.0 };
        let mut d = reproj.to_cols_array().to_vec();
        d.push(k);
        queue.write_buffer(&self.strength, 48, bytemuck::cast_slice(&d));
    }

    /// After the scene is drawn into `scene`: the glow, and the picture with it onto `screen`.
    fn finish(&self, enc: &mut wgpu::CommandEncoder, screen: &wgpu::TextureView) {
        let pass = |enc: &mut wgpu::CommandEncoder,
                    to: &wgpu::TextureView,
                    pipe: &wgpu::RenderPipeline,
                    bind: &wgpu::BindGroup| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glow"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bind, &[]);
            p.draw(0..3, 0..1);
        };
        if let Some((open, pipe, bind)) = &self.ao {
            pass(enc, open, pipe, bind);
            // Blurred across and down, so the ways each pixel looked blend into one shade.
            if let Some((blur, other, [across, down])) = &self.ao_blur {
                pass(enc, other, blur, across);
                pass(enc, open, blur, down);
            }
        }
        // What glows, small, then blurred across and down, twice (wider the second time).
        // Without glow the small pictures stay as made (empty) and add nothing.
        if self.glow {
            pass(enc, &self.small[0], &self.bright, &self.bright_bind);
            for (k, b) in self.blur_binds.iter().enumerate() {
                pass(enc, &self.small[(k + 1) % 2], &self.blur, b);
            }
        }
        pass(enc, screen, &self.compose, &self.compose_bind);
    }
}

/// The falling boxes: the physics world and one mesh drawn for every box.
#[cfg(feature = "physics")]
struct Boxes {
    world: rr_physics::World,
    vbuf: wgpu::Buffer,
    inst: wgpu::Buffer,
    size: f32,
    poses: Vec<rr_physics::Pose>,
}

/// Meshes with the matrices each is drawn with.
type Meshes = Vec<(Part, wgpu::Buffer)>;

struct App {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    /// For the sun's pass: the settings only (the shadow map is being drawn, not read).
    shadow_bind: wgpu::BindGroup,
    /// The finer shadow map near the camera: its picture, settings and what its pass reads.
    shadow_near: wgpu::TextureView,
    near_globals: wgpu::Buffer,
    shadow_bind_near: wgpu::BindGroup,
    shadow: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// Where the picture is drawn when edges are smoothed (`None`: straight onto the screen).
    msaa: Option<wgpu::TextureView>,
    /// Glow and shade in corners: the scene drawn off screen first, then laid over the screen.
    glow: Option<Glow>,
    /// The last frame's view and projection (for motion blur).
    last_vp: Option<Mat4>,
    map: (wgpu::Buffer, u32),
    pieces: rr_play::pieces::Pieces,
    /// Runs of the map's corners to draw this frame: in the sun's view, in the camera's.
    runs: [Vec<(u32, u32)>; 2],
    identity: wgpu::Buffer,
    parts: Vec<Part>,
    /// Each walker part drawn plainly (corners, mesh), for walkers far from the camera.
    plain: Vec<(u32, wgpu::Buffer)>,
    walkers: rr_play::Walkers,
    hero: Option<(rr_play::Hero, rr_nav::NavGrid, Meshes)>,
    others: Vec<[f32; 2]>,
    map_lo: Vec3,
    map_hi: Vec3,
    inst: Vec<wgpu::Buffer>,
    #[cfg(feature = "physics")]
    boxes: Option<Boxes>,
    last: f64,
    start: f64,
    frames: u32,
    since: f64,
    /// Frames played (not counting paused ones), for the debugger.
    ticks: u64,
    ready: bool,
    near: bool,
    shadows: bool,
    /// The finer shadow map near the camera (off with `#...-farshadow`, for comparing).
    near_shadows: bool,
    eye: Option<[Vec3; 2]>,
    /// Sound: what the place sounds like, the sound itself once the page allows it, the player's
    /// feet, and this frame's footsteps and bumps.
    ambient: Option<rr_audio::Ambient>,
    audio: Option<rr_audio::Audio>,
    hero_feet: Option<rr_play::sound::Feet>,
    heard: Vec<Vec3>,
    /// Sounds started since the last frame-rate line (footsteps, bumps), for the log.
    played: [u32; 3],
    /// Footsteps heard on each kind of ground (`rr_audio::Ground`, in its order) this second.
    underfoot: [u32; 8],
    #[cfg(feature = "physics")]
    bumped: Vec<([f32; 3], f32)>,
    /// Rain or snow and dust (drawn in the picture only, not the sun's view).
    effects: rr_play::effects::Effects,
    flakes: Effect,
    dust: Effect,
    rain: f32,
    /// How hard it snows (snow lies on what faces up).
    snow: f32,
    /// Night, and the street lamps with their mesh (corners, where each one stands).
    night: bool,
    detail: bool,
    lamps: Option<(rr_play::lamps::Lamps, Effect, u32)>,
    /// Bits of things broken (a lamp's glass, a car's paint), with a box mesh for each kind.
    debris: (rr_play::debris::Debris, Vec<(Effect, u32)>),
    /// Which cells could be walked on before anything was built: the walkers' and the
    /// character's (to open again where a built wall is broken through).
    built_open: (Vec<bool>, Vec<bool>),
    /// Barrels lit (shot, run into, near a blast) and about to go up.
    fuses: rr_play::barrels::Fuses,
    /// Where the character was last frame, and seconds till its feet or engine are heard again.
    noise_at: (Option<[f32; 2]>, f32),
    /// How alert each chaser was last frame (to call out when that rises).
    alerted: Vec<u8>,
    /// The game's rules and the gems' mesh, and what happened in the last step.
    /// Cars on the roads, and their meshes (one for each paint).
    traffic: Option<(rr_play::traffic::Traffic, Vec<(Effect, u32)>)>,
    /// The helicopter, its body and its rotor (with their corners), and whether the character
    /// flies it.
    heli: Option<(rr_play::flight::Heli, Effect, u32, Effect, u32)>,
    flying: bool,
    /// The camera that follows a walker, and where it has open sky.
    follow: rr_play::Follow,
    sky_bits: Vec<u8>,
    /// When the walkers' chatter and the place's echo were last seen to (ms), who chatters next,
    /// and which walkers were down then (one going down cries out).
    talk_ms: f64,
    chatter: rr_audio::Chatter,
    down_was: Vec<bool>,
    /// Where the frame's time goes ("Ölçüm"), and the draws asked for in it so far.
    prof: rr_play::prof::Prof,
    tally: std::cell::Cell<[u64; 2]>,
    /// The character knocked down (or not), and how its body is drawn this frame.
    stumble: rr_play::stumble::Stumble,
    /// The character's action under way, until it lands on the walkers in front of it.
    swing: Option<rr_play::strike::Swing>,
    hero_draw: Mat4,
    /// The character's legs (to put its feet on sloping ground), how many nodes it has, and its
    /// node matrices as drawn this frame.
    hero_legs: (rr_play::feet::Legs, usize, Vec<Mat4>),
    /// The names of the character's actions (for their sounds), and whether there is music.
    actions: Vec<String>,
    music: bool,
    /// Where the character was last frame (to tell the crowd how it moves).
    hero_was: Option<[f32; 2]>,
    game: Option<(rr_play::rules::Game, Effect)>,
    /// Marks over the chasers' heads, and how many there are this frame.
    marks: Option<Effect>,
    mark_count: usize,
    /// Walls, houses and roads built in the editor: the pieces, a cube mesh for each kind (walls,
    /// houses, roads) with how many of each are drawn, how many pieces block the ground already, the
    /// page's count of changes last read, and the game's own at first.
    built: Vec<rr_play::built::Piece>,
    built_parts: [Effect; 3],
    built_counts: [usize; 3],
    built_blocked: usize,
    /// Walls broken through and barrels blown up in play, in order (kept in a save).
    breaks: Vec<rr_play::save::Break>,
    /// The built pieces before anything was broken (to mend them, loading a save).
    built_base: Vec<rr_play::built::Piece>,
    /// Where the grass is, the fire going on it, and the map's chimneys (see `rr_play::blaze`).
    land: rr_play::blaze::Land,
    blaze: rr_play::blaze::Blaze,
    chimneys: Vec<Vec3>,
    built_seen: f64,
    built_cfg: Vec<f32>,
    /// Hills: one mesh of all of them (with how many corners), and the ground they lift for the
    /// walkers and for the character.
    hills: (Effect, u32),
    /// The pits' lids: their pipeline, mesh and how many corners.
    lids: (
        wgpu::RenderPipeline,
        wgpu::Buffer,
        u32,
        wgpu::RenderPipeline,
    ),
    lifts: [rr_play::built::Lifts; 2],
    mark_cap: usize,
    /// Rules of the game's own, with the meshes of its things to take and places to reach, and
    /// how many of each are drawn.
    script: Option<(rr_play::script::Script, Effect, Effect, [usize; 2])>,
    /// Props the game's lines put down, not added yet (see `props_wait` where it is made).
    props_wait: Vec<rr_play::script::PropAsk>,
    /// Walkers knocked down since the rules last looked.
    knocked_now: u32,
    /// Seconds till the tyres squeal again, and whether the driven car was rolling and on its
    /// roof (to hear and tell when that starts).
    squeal: f32,
    /// The drift car was put on the road (see `Script::drift`).
    drifting: bool,
    rolled: (bool, bool),
    /// The bag and task list last told to the page (it is told again only on a change).
    board: String,
    /// A shot's streak (from, to) and how long it still shows, seconds.
    streak: Option<(Vec3, Vec3, f32)>,
    /// The car the character drives (one of the traffic's), if it is in one.
    driving: Option<usize>,
    /// Models of things by name, and which thing each draws this frame.
    looks: Vec<(String, (Effect, u32))>,
    /// Looks that move: which look, its model and clips, how far in (seconds), its corners now.
    /// Looks that move, and whether each is playing (a mill from the start; a door when the
    /// code opens it).
    moving: Vec<(usize, rr_play::Moving, f32, Vec<f32>, bool)>,
    /// A move the character makes by itself next (shaken, falling), and whether it then stays.
    react: Option<(usize, bool)>,
    look_draw: Vec<(usize, usize)>,
    /// Where each model is solid (as made: lowest x z, highest x z), and which things already
    /// took their ground.
    solid: Vec<Vec<[f32; 4]>>,
    blocked: Vec<bool>,
    events: rr_play::rules::Events,
}

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

/// The picture with `samples` samples a pixel, to draw into when edges are smoothed (it is resolved
/// into the screen's picture at the end of the pass).
fn msaa_view(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    w: u32,
    h: u32,
    samples: u32,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("smooth edges"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn depth_view(device: &wgpu::Device, w: u32, h: u32, samples: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl App {
    async fn new() -> Result<App, JsValue> {
        let canvas: web_sys::HtmlCanvasElement = web_sys::window()
            .unwrap()
            .document()
            .unwrap()
            .get_element_by_id("rr")
            .unwrap()
            .dyn_into()?;
        let dpr = web_sys::window()
            .unwrap()
            .device_pixel_ratio()
            .clamp(1.0, 2.0);
        let w = (canvas.client_width().max(1) as f64 * dpr) as u32;
        let h = (canvas.client_height().max(1) as f64 * dpr) as u32;
        canvas.set_width(w);
        canvas.set_height(h);

        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::GL;
        let instance = wgpu::Instance::new(desc);
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let format = surface.get_capabilities(&adapter).formats[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        // The map: already merged by the factory (.rrm); one buffer, one draw.
        let map_rrm = fetch("map.rrm").await?;
        let map = rr_format::decode(&map_rrm).map_err(|e| JsValue::from_str(&e))?;
        // Where grass can burn and where the houses' chimneys stand.
        let land = rr_play::blaze::Land::of(&map);
        let chimneys = rr_play::blaze::chimneys(&map);
        log(&format!(
            "rr-land grass={} chimneys={}",
            land.grass_count(),
            chimneys.len()
        ));
        let normals = rr_format::normals(&map);
        let mut colors = vec![[0.8f32; 3]; map.positions.len()];
        let mut stuff = vec![0u8; map.positions.len()];
        for g in &map.groups {
            colors[g.first as usize..(g.first + g.count) as usize].fill(g.color);
            stuff[g.first as usize..(g.first + g.count) as usize].fill(g.material);
        }
        // Triangles sorted into pieces, so a frame draws only the pieces in view.
        let (sorted, pieces) = rr_play::pieces::Pieces::sort(&map.positions, &map.indices);
        let verts: Vec<Vertex> = sorted
            .iter()
            .map(|&i| Vertex {
                pos: map.positions[i as usize],
                // What it is made of rides in the normal's length (the shader takes it out).
                normal: normals[i as usize].map(|x| x * (1.0 + f32::from(stuff[i as usize]))),
                color: colors[i as usize],
            })
            .collect();
        let map_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("map"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        // The walker and where each one goes.
        let cfg = game_config();
        // A game can have a player and nobody else.
        let walker = if cfg.walkers > 0 {
            let file = fetch("walker.rra").await?;
            rr_format::decode_model(&file).map_err(|e| JsValue::from_str(&e))?
        } else {
            rr_format::Model::default()
        };
        // Chasers with a body of their own, when the game has one for what they are.
        let chaser_body = match cfg
            .chaser_look
            .as_ref()
            .and_then(|l| cfg.bodies.iter().position(|b| b == l))
        {
            Some(k) if cfg.chasers > 0 || !cfg.chasers_at.is_empty() => {
                match fetch(&format!("body-{k}.rra")).await {
                    Ok(f) => rr_format::decode_model(&f).ok(),
                    Err(_) => None,
                }
            }
            _ => None,
        };
        // Animals walking about, when the game has a body for them.
        let animal_body = match cfg
            .bodies
            .iter()
            .position(|b| Some(b) == cfg.animal.as_ref())
        {
            Some(k) if cfg.animals > 0 => match fetch(&format!("body-{k}.rra")).await {
                Ok(f) => rr_format::decode_model(&f).ok(),
                Err(_) => None,
            },
            _ => None,
        };
        let n = cfg.walkers;
        let walkers = match cfg.speed {
            // The game has a ground file: walkers find their own way over it.
            Some(speed) if !cfg.spots.is_empty() && n > 0 => {
                let ground =
                    rr_nav::decode(&fetch("ground.rrn").await?, &map.positions, &map.indices)
                        .map_err(|e| JsValue::from_str(&e))?;
                let starts = &cfg.spots[..n.min(cfg.spots.len())];
                let mut w = rr_play::Walkers::own_way(&walker, ground, starts, speed);
                let start = match cfg.player[..] {
                    [_, _, _, _, x, z, ..] => Some([x, z]),
                    _ => None,
                };
                w.chasers(cfg.chasers, rr_play::rules::CHASE, start);
                w.chasers_at(&cfg.chasers_at);
                if let Some(what) = &cfg.chaser_look {
                    w.dress_chasers(what);
                }
                if let Some(b) = &chaser_body {
                    w.chaser_body(b);
                }
                if let Some(b) = &animal_body {
                    w.animal_body(b, cfg.animals);
                }
                w
            }
            _ => {
                let side = (n as f32).sqrt().ceil() as usize;
                let d = cfg.spacing;
                let places = if cfg.spots.is_empty() {
                    (0..n)
                        .map(|i| {
                            Vec3::new(
                                (i % side) as f32 * d - 60.0,
                                0.0,
                                (i / side) as f32 * d - 60.0,
                            )
                        })
                        .collect()
                } else {
                    // They stay where they are, on the ground there.
                    let ground =
                        rr_nav::decode(&fetch("ground.rrn").await?, &map.positions, &map.indices)
                            .map_err(|e| JsValue::from_str(&e))?;
                    let y = |s: &[f32; 2]| ground.height_at(*s).unwrap_or(0.0);
                    cfg.spots
                        .iter()
                        .take(n)
                        .map(|s| Vec3::new(s[0], y(s), s[1]))
                        .collect()
                };
                rr_play::Walkers::fixed(&walker, places)
            }
        };
        let n = walkers.count();
        // Where a camera has open sky (one bit per ground cell), for the one following a walker.
        // (Also for how the place echoes: under a roof it is a room.)
        let sky_bits = match walkers.ground() {
            Some(g) => fetch("sky.bits")
                .await
                .ok()
                .filter(|b| b.len() == (g.w * g.h).div_ceil(8))
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        // Cars, when the game has roads for them.
        // The roads: for cars, and for the white lines down the middle of the wide ones.
        let road_bits = match walkers.ground() {
            Some(g) => fetch("roads.bits")
                .await
                .ok()
                .filter(|b| b.len() == (g.w * g.h).div_ceil(8))
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let road_lines = match walkers.ground() {
            // Not over a map's own road paint.
            Some(g) if !road_bits.is_empty() && cfg.detail && !cfg.painted => {
                rr_play::markings::lines(g, &road_bits)
            }
            _ => Vec::new(),
        };
        let drifts = cfg.script.as_deref().is_some_and(rr_play::script::drifts);
        let traffic = match walkers.ground() {
            Some(g) if (cfg.cars > 0 || drifts) && !road_bits.is_empty() => Some(
                rr_play::traffic::Traffic::new(g, &road_bits, cfg.cars, 0xca75),
            ),
            _ => None,
        };
        // Where the first car starts (for tests that walk to it).
        if let Some(c) = traffic.as_ref().and_then(|t| t.cars.first()) {
            log(&format!("rr-car {:.1} {:.1}", c.pos[0], c.pos[1]));
        }
        let hero = match cfg.player[..] {
            [wx, wz, rx, rz, x, z, ref carry @ ..] => {
                let err = |e: String| JsValue::from_str(&e);
                let ground =
                    rr_nav::decode(&fetch("ground.rrn").await?, &map.positions, &map.indices)
                        .map_err(err)?;
                let m = rr_format::decode_model(&fetch(&cfg.hero_file).await?).map_err(err)?;
                let speeds = [[wx, wz], [rx, rz]];
                let sky = fetch("sky.bits").await?;
                let h = rr_play::Hero::new(&m, speeds, carry, [x, z], &ground, sky).map_err(err)?;
                Some((h, ground, m))
            }
            _ => None,
        };
        let hero_feet = hero.as_ref().map(|(_, _, m)| rr_play::sound::Feet::of(m));
        let hero_legs = hero.as_ref().map_or_else(
            || (rr_play::feet::Legs::default(), 0, Vec::new()),
            |(_, _, m)| {
                let legs = rr_play::feet::Legs::of(m, &mut rr_play::Rig::new(m));
                (legs, m.nodes.len(), Vec::new())
            },
        );
        // The map's extent, for the camera.
        let (mut map_lo, mut map_hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &map.positions {
            map_lo = map_lo.min(Vec3::from(*p));
            map_hi = map_hi.max(Vec3::from(*p));
        }
        // A helicopter to fly, parked on open ground near the character.
        let heli = match (&hero, cfg.heli) {
            (Some((h, ground, _)), true) => rr_play::flight::Heli::parked(h.pos, ground, map_hi.y),
            _ => None,
        };
        if let Some(h) = &heli {
            log(&format!("rr-heli {:.1} {:.1}", h.pos[0], h.pos[1]));
        }

        // The walker: one buffer per mesh, in the node's own space.
        let part = |p: &rr_format::Part| Part {
            node: p.node as usize,
            count: p.vertices.len() as u32,
            vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("part"),
                contents: bytemuck::cast_slice(&p.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        };
        let room_for = |n: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: (n.max(1) * 64) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // The chasers' own body is drawn after the walkers' parts.
        let walker = match &chaser_body {
            Some(b) => rr_play::join_parts(walker, b),
            None => walker,
        };
        let walker = match &animal_body {
            Some(b) => rr_play::join_parts(walker, b),
            None => walker,
        };
        let parts = walker.parts.iter().map(part).collect::<Vec<_>>();
        // The same parts drawn plainly, for walkers far from the camera.
        let plain = walker
            .parts
            .iter()
            .map(|p| {
                let v = rr_play::plain(&p.vertices);
                (
                    (v.len() / 9) as u32,
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("plain part"),
                        contents: bytemuck::cast_slice(&v),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                )
            })
            .collect::<Vec<_>>();
        let inst = parts.iter().map(|_| room_for(n)).collect();
        let hero = hero.map(|(h, ground, m)| {
            let parts = m.parts.iter().map(|p| (part(p), room_for(1)));
            (h, ground, parts.collect())
        });
        let identity = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("identity"),
            contents: bytemuck::cast_slice(&Mat4::IDENTITY.to_cols_array()),
            usage: wgpu::BufferUsages::VERTEX,
        });

        #[cfg(feature = "physics")]
        let boxes = match cfg.boxes {
            Some((count, size, spread)) if count > 0 => {
                let drop = rr_physics::Drop {
                    count,
                    size,
                    spread,
                    ..Default::default()
                };
                let world =
                    rr_physics::World::new(&map, &drop).map_err(|e| JsValue::from_str(&e))?;
                Some(Boxes {
                    world,
                    vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("box"),
                        contents: bytemuck::cast_slice(&rr_physics::box_vertices()),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                    inst: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("box instances"),
                        size: (count * 64) as u64,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }),
                    size,
                    poses: Vec::new(),
                })
            }
            _ => None,
        };
        #[cfg(not(feature = "physics"))]
        if cfg.boxes.is_some_and(|b| b.0 > 0) {
            log(
                "rr-warning this player has no physics; the factory should have picked the physics player",
            );
        }

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: GLOBALS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // The same for the finer shadow map near the camera: its sun's view where the other's is.
        let near_globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals, near shadow"),
            size: GLOBALS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let size = rr_play::light::SHADOW_SIZE;
        let shadow = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_near = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow map, near"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        // Pictures of models of one's own (`rr_play::pictures`), one layer each, with their
        // smaller copies; one empty pixel when there are none.
        let asked = pictures_asked();
        let pics = if asked > 0 {
            fetch("textures.bin").await.ok()
        } else {
            None
        };
        let layers = pics.as_deref().map_or(0, rr_play::pictures::count);
        let side = if layers > 0 {
            rr_play::pictures::SIZE
        } else {
            1
        };
        let mips = if layers > 0 { side.ilog2() + 1 } else { 1 };
        let pictures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pictures"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                // Two at least: with one, the GL backend makes it a plain picture, not a list of
                // them, and the shader then reads black.
                depth_or_array_layers: layers.max(2),
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        if let Some(bytes) = &pics {
            for k in 0..layers {
                for (level, px) in rr_play::pictures::levels(bytes, k).iter().enumerate() {
                    let w = side >> level;
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &pictures,
                            mip_level: level as u32,
                            origin: wgpu::Origin3d { x: 0, y: 0, z: k },
                            aspect: wgpu::TextureAspect::All,
                        },
                        px,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(4 * w),
                            rows_per_image: Some(w),
                        },
                        wgpu::Extent3d {
                            width: w,
                            height: w,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
        }
        let pictures = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let pictures_s = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[uniform(0, wgpu::ShaderStages::VERTEX)],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&cmp),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&pictures),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&pictures_s),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&shadow_near),
                },
            ],
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let shadow_bind_near = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: near_globals.as_entire_binding(),
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&shadow_layout)],
            immediate_size: 0,
        });
        let vattrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
        let iattrs = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 36,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &vattrs,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &iattrs,
            }),
        ];
        // Smooth edges: four samples a pixel, where the device can draw them.
        let samples = if cfg.smooth
            && adapter
                .get_texture_format_features(format)
                .flags
                .sample_count_supported(4)
            && adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float)
                .flags
                .sample_count_supported(4)
        {
            4
        } else {
            1
        };
        let many = wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        };
        // Shade in corners needs how far ahead each pixel is, in a picture the device can draw
        // (with as many samples as the scene).
        let deep_ok = adapter
            .get_texture_format_features(DEEP)
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
            && (samples == 1
                || adapter
                    .get_texture_format_features(DEEP)
                    .flags
                    .sample_count_supported(samples));
        let ao = cfg.ao && deep_ok;
        let smear = cfg.blur && deep_ok;
        if (cfg.ao || cfg.blur) && !deep_ok {
            log("rr-ao off: this device cannot keep the depth picture");
        }
        let post = cfg.glow || ao || smear;
        let deep_on = ao || smear;
        let depth_state = |write, compare, bias| {
            Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias,
            })
        };
        // With glow, the scene keeps how much each pixel glows in its alpha; without, the
        // shaders write alpha 1 (`fs_opaque`), so the screen stays opaque.
        let target = wgpu::ColorTargetState::from(format);
        let deep_target = wgpu::ColorTargetState::from(DEEP);
        let targets: Vec<Option<wgpu::ColorTargetState>> = if deep_on {
            vec![Some(target.clone()), Some(deep_target.clone())]
        } else {
            vec![Some(target.clone())]
        };
        let lid_targets: Vec<Option<wgpu::ColorTargetState>> = targets
            .iter()
            .map(|t| {
                t.clone().map(|t| wgpu::ColorTargetState {
                    write_mask: wgpu::ColorWrites::empty(),
                    ..t
                })
            })
            .collect();
        let (fs_main, fs_sky) = match (post, deep_on) {
            (_, true) => ("fs_deep", "fs_sky_deep"),
            (true, false) => ("fs", "fs_sky"),
            _ => ("fs_opaque", "fs_sky_opaque"),
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs_main),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_state(true, wgpu::CompareFunction::Less, Default::default()),
            multisample: many,
            multiview_mask: None,
            cache: None,
        });
        let lid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pit lids"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_lid"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_lid"),
                compilation_options: Default::default(),
                targets: &lid_targets,
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_state(true, wgpu::CompareFunction::Always, Default::default()),
            multisample: many,
            multiview_mask: None,
            cache: None,
        });
        let lid_shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pit lids, sun"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_lid_shadow"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_lid"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_state(true, wgpu::CompareFunction::Always, Default::default()),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sky = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs_sky),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            primitive: Default::default(),
            depth_stencil: depth_state(false, wgpu::CompareFunction::LessEqual, Default::default()),
            multisample: many,
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth_state(
                true,
                wgpu::CompareFunction::Less,
                wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            ),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let depth = depth_view(&device, w, h, samples);
        let msaa = (samples > 1).then(|| msaa_view(&device, format, w, h, samples));
        let glow = post.then(|| Glow::new(&device, format, [w, h], samples, cfg.glow, ao, smear));
        let effects = rr_play::effects::Effects::new(
            cfg.weather.map(|w| w.0),
            cfg.weather.map_or(0.0, |w| w.1),
        );
        let effect = |colour: [f32; 3], most: usize| Effect {
            vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("effect"),
                contents: bytemuck::cast_slice(&rr_play::effects::floating(colour)),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            inst: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("effect instances"),
                size: (most.max(1) * 64) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        let flakes = effect(
            effects.weather().map_or([1.0; 3], |w| w.colour()),
            effects.flake_count(),
        );
        let dust = effect(rr_play::effects::DUST, rr_play::effects::MOST_DUST);
        let lamps = (cfg.lamps.len() >= 3).then(|| {
            let lamps = rr_play::lamps::Lamps::from_flat(&cfg.lamps);
            let mut m = Vec::new();
            lamps.instances(&mut m);
            let post = rr_play::lamps::post();
            let mesh = Effect {
                vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("lamp"),
                    contents: bytemuck::cast_slice(&post),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                inst: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("lamps"),
                    contents: bytemuck::cast_slice(&m),
                    // (Written again as lamps knocked over fall.)
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                }),
            };
            (lamps, mesh, (post.len() / 9) as u32)
        });
        let rain = match cfg.weather {
            Some((rr_play::effects::Weather::Rain, amount)) => amount,
            _ => 0.0,
        };
        let snow = match cfg.weather {
            Some((rr_play::effects::Weather::Snow, amount)) => amount,
            _ => 0.0,
        };
        let heli = heli.map(|h| {
            let (b, r) = (rr_play::flight::body_mesh(), rr_play::flight::rotor_mesh());
            (
                h,
                effect_from(&device, &b, 1),
                (b.len() / 9) as u32,
                effect_from(&device, &r, 1),
                (r.len() / 9) as u32,
            )
        });
        let debris_parts: Vec<(Effect, u32)> = rr_play::debris::meshes()
            .iter()
            .map(|v| {
                (
                    effect_from(&device, v, rr_play::debris::ROOM),
                    (v.len() / 9) as u32,
                )
            })
            .collect();
        let traffic = traffic.map(|t| {
            let meshes = rr_play::traffic::meshes()
                .iter()
                .map(|v| (effect_from(&device, v, t.most()), (v.len() / 9) as u32))
                .collect();
            (t, meshes)
        });
        // Room for a mark over every walker when rules may send more chasers.
        let mark_cap = if cfg.script.is_some() {
            cfg.walkers.max(cfg.chasers)
        } else {
            cfg.chasers.max(cfg.chasers_at.len())
        };
        let shoots = cfg
            .actions
            .iter()
            .any(|a| rr_play::strike::blow(a).is_some_and(|b| b.shot));
        let marks = ((mark_cap > 0 || shoots) && hero.is_some())
            .then(|| effect(rr_play::MARK, mark_cap * rr_play::MARK_PARTS + 1));
        let game = match (&cfg.goal, &hero) {
            (Some((gems, time, lives, collect, reach, ordered)), Some(_)) => {
                let gems = rr_play::rules::gems_or_placed(
                    gems,
                    *collect,
                    time.or(ordered.then_some(rr_play::rules::RACE_FIT)),
                    walkers.ground(),
                    &cfg.player,
                    *reach,
                );
                // A race: the checkpoints in the order a good run takes them.
                let gems = match (*ordered, &cfg.player[..]) {
                    (true, [_, _, _, _, x, z, ..]) => rr_play::rules::tour([*x, *z], &gems),
                    _ => gems,
                };
                let mut game = rr_play::rules::Game::from_flat(&gems, *time, *lives);
                game.ordered = *ordered;
                game.scripted = cfg.script.is_some();
                let total = game.total();
                Some((game, effect(rr_play::rules::GEM, total)))
            }
            _ => None,
        };
        // Models of things, by name: loaded whole, drawn where the thing is.
        let mut looks = Vec::new();
        let mut reaches = Vec::new();
        let mut solid = Vec::new();
        for (k, name) in cfg.looks.iter().enumerate() {
            let Ok(b) = fetch(&format!("look-{k}.bin")).await else {
                continue;
            };
            let v: Vec<f32> = b
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            reaches.push((name.clone(), rr_play::reach_of(&v)));
            solid.push(rr_play::solid_of(&v));
            looks.push((
                name.clone(),
                (effect_from(&device, &v, 1), (v.len() / 9) as u32),
            ));
        }
        // Looks that move: their clips, played on the look's own corners each frame.
        let mut moving = Vec::new();
        for k in moving_looks() {
            let Some(at) = cfg
                .looks
                .get(k)
                .and_then(|name| looks.iter().position(|l| &l.0 == name))
            else {
                continue;
            };
            let Ok(b) = fetch(&format!("look-{k}.rra")).await else {
                continue;
            };
            if let Ok(m) = rr_format::decode_model(&b) {
                let m = rr_play::Moving::new(m);
                let on = m.looped();
                moving.push((at, m, 0.0f32, Vec::new(), on));
            }
        }
        // Rules of the game's own: only with someone to play and a game going.
        // Balls, crates, doors and chains the game's lines put down: added once the built pieces
        // are read (the first frame).
        let mut props_wait = Vec::new();
        let script = match (&cfg.script, &hero, &game) {
            (Some(text), Some(_), Some(_)) => match rr_play::script::Script::parse(text) {
                Ok(mut sc) => {
                    // Things told on the "anlat" page are placed here, on this map.
                    if let (Some(g), [_, _, _, _, x, z, ..]) = (walkers.ground(), &cfg.player[..]) {
                        sc.place(g, [*x, *z]);
                    }
                    props_wait = sc.take_props();
                    // A level after another: its numbers (a score) go on from there.
                    sc.carry_in(&cfg.carry);
                    for (name, radius) in &reaches {
                        sc.look(name, *radius);
                    }
                    // The character's moves, made in kımıltı, for the code's `hareket`.
                    sc.actions = cfg
                        .actions
                        .iter()
                        .filter_map(|a| a.split_whitespace().next().map(str::to_string))
                        .collect();
                    // Room for the things the code may make, too.
                    let count = |k| sc.room(k);
                    let (items, zones) = (
                        count(rr_play::script::Kind::Item),
                        count(rr_play::script::Kind::Zone),
                    );
                    Some((
                        sc,
                        effect(rr_play::rules::GEM, items),
                        effect(rr_play::script::ZONE, zones),
                        [0, 0],
                    ))
                }
                Err(e) => {
                    log(&format!("rr-script error: {e}"));
                    None
                }
            },
            _ => None,
        };
        // With no game going (no one to play, no goal), the lines' props are still put down.
        if script.is_none()
            && let Some(Ok(mut sc)) = cfg.script.as_deref().map(rr_play::script::Script::parse)
        {
            if let (Some(g), [_, _, _, _, x, z, ..]) = (walkers.ground(), &cfg.player[..]) {
                sc.place(g, [*x, *z]);
            }
            props_wait = sc.take_props();
        }
        // People of the game stand where they are met: their looks keep still (a body made in
        // kımıltı may walk a round of its own). Mills, doors and the like move.
        if let Some((sc, ..)) = &script {
            moving.retain(|(at, ..)| {
                !sc.things
                    .iter()
                    .any(|t| t.person && looks.get(*at).is_some_and(|l| l.0 == t.name))
            });
        }
        let lid_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pit lids"),
            size: (LIDS_MOST * 4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hills = Effect {
            vbuf: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("hills"),
                size: (rr_play::built::SHAPE_FLOATS * 4) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            inst: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("hills instance"),
                contents: bytemuck::cast_slice(&Mat4::IDENTITY.to_cols_array()),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        };
        let built_parts = [
            effect(rr_play::built::WALL, BUILT_MOST),
            effect(rr_play::built::HOUSE, BUILT_MOST),
            effect(rr_play::built::ROAD, BUILT_MOST),
        ];
        Ok(App {
            surface,
            device,
            queue,
            config,
            pipeline,
            sky,
            shadow_pipeline,
            globals,
            bind,
            shadow_bind,
            shadow_near,
            near_globals,
            shadow_bind_near,
            shadow,
            depth,
            msaa,
            glow,
            last_vp: None,
            map: (map_buf, verts.len() as u32),
            pieces,
            runs: [Vec::new(), Vec::new()],
            identity,
            parts,
            plain,
            walkers,
            hero,
            others: Vec::new(),
            map_lo,
            map_hi,
            inst,
            #[cfg(feature = "physics")]
            boxes,
            last: now(),
            start: now(),
            frames: 0,
            since: now(),
            ticks: 0,
            ready: false,
            near: cfg.near,
            shadows: cfg.shadows,
            near_shadows: !hash_has("farshadow"),
            eye: cfg.eye,
            ambient: cfg.sound.as_deref().map(rr_audio::Ambient::named),
            audio: None,
            hero_feet,
            heard: Vec::new(),
            played: [0; 3],
            underfoot: [0; 8],
            #[cfg(feature = "physics")]
            bumped: Vec::new(),
            effects,
            flakes,
            dust,
            rain,
            snow,
            night: cfg.night,
            detail: cfg.detail,
            lamps,
            debris: (
                rr_play::debris::Debris::with_lines(road_lines),
                debris_parts,
            ),
            built_open: (Vec::new(), Vec::new()),
            fuses: rr_play::barrels::Fuses::default(),
            noise_at: (None, 0.0),
            alerted: Vec::new(),
            game,
            marks,
            mark_count: 0,
            built: Vec::new(),
            built_parts,
            built_counts: [0; 3],
            built_blocked: 0,
            breaks: Vec::new(),
            built_base: Vec::new(),
            land,
            blaze: rr_play::blaze::Blaze::default(),
            chimneys,
            built_seen: -1.0,
            built_cfg: cfg.built.clone(),
            hills: (hills, 0),
            lids: (lid_pipeline, lid_buf, 0, lid_shadow),
            lifts: Default::default(),
            mark_cap,
            script,
            props_wait,
            knocked_now: 0,
            squeal: 0.0,
            drifting: false,
            rolled: (false, false),
            board: String::new(),
            streak: None,
            driving: None,
            looks,
            moving,
            react: None,
            look_draw: Vec::new(),
            solid,
            blocked: Vec::new(),
            hero_was: None,
            stumble: Default::default(),
            swing: None,
            prof: Default::default(),
            tally: Default::default(),
            hero_draw: Mat4::IDENTITY,
            hero_legs,
            actions: cfg.actions.clone(),
            music: cfg.music,
            follow: Default::default(),
            traffic,
            heli,
            flying: false,
            sky_bits,
            talk_ms: 0.0,
            chatter: rr_audio::Chatter::default(),
            down_was: Vec::new(),
            events: Default::default(),
        })
    }

    /// Draws everything (walkers far from the ears cast no `shadow`) with the pipeline set on `pass` (the sun's depth pass or the picture).
    fn draw_scene(&self, pass: &mut wgpu::RenderPass<'_>, shadow: bool) {
        pass.set_vertex_buffer(0, self.map.0.slice(..));
        pass.set_vertex_buffer(1, self.identity.slice(..));
        for &(first, count) in &self.runs[usize::from(!shadow)] {
            self.drew(u64::from(count) / 3);
            pass.draw(first..first + count, 0..1);
        }
        // Pits: the map's ground over them is marked far away, so they show through it.
        if self.lids.2 > 0 {
            pass.set_pipeline(if shadow { &self.lids.3 } else { &self.lids.0 });
            pass.set_vertex_buffer(0, self.lids.1.slice(..));
            pass.draw(0..self.lids.2, 0..1);
            pass.set_pipeline(if shadow {
                &self.shadow_pipeline
            } else {
                &self.pipeline
            });
        }
        // Walkers near the camera in full (they also cast shadows), the rest plainly.
        let (near, all) = (self.walkers.shaded() as u32, self.walkers.drawn() as u32);
        for ((part, buf), plain) in self.parts.iter().zip(&self.inst).zip(&self.plain) {
            if near > 0 {
                pass.set_vertex_buffer(0, part.vbuf.slice(..));
                pass.set_vertex_buffer(1, buf.slice(..));
                self.drew(u64::from(part.count) * u64::from(near) / 3);
                pass.draw(0..part.count, 0..near);
            }
            if !shadow && all > near {
                pass.set_vertex_buffer(0, plain.1.slice(..));
                pass.set_vertex_buffer(1, buf.slice(near as u64 * 64..));
                self.drew(u64::from(plain.0) * u64::from(all - near) / 3);
                pass.draw(0..plain.0, 0..all - near);
            }
        }
        // The character blinks while it cannot be caught again.
        let blink = !shadow
            && self.game.as_ref().is_some_and(|g| g.0.safe())
            && (now() / 100.0) as i64 % 2 == 0;
        for (part, buf) in self.hero.iter().filter(|_| !blink).flat_map(|h| &h.2) {
            pass.set_vertex_buffer(0, part.vbuf.slice(..));
            pass.set_vertex_buffer(1, buf.slice(..));
            self.drew(u64::from(part.count) / 3);
            pass.draw(0..part.count, 0..1);
        }
        if let Some((game, mesh)) = &self.game
            && game.left() > 0
        {
            pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
            pass.set_vertex_buffer(1, mesh.inst.slice(..));
            self.drew(12 * game.left() as u64);
            pass.draw(0..36, 0..game.left() as u32);
        }
        if let Some(m) = &self.marks
            && self.mark_count > 0
        {
            pass.set_vertex_buffer(0, m.vbuf.slice(..));
            pass.set_vertex_buffer(1, m.inst.slice(..));
            self.drew(12 * self.mark_count as u64);
            pass.draw(0..36, 0..self.mark_count as u32);
        }
        for &(k, _) in &self.look_draw {
            let (mesh, n) = &self.looks[k].1;
            pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
            pass.set_vertex_buffer(1, mesh.inst.slice(..));
            self.drew(u64::from(*n) / 3);
            pass.draw(0..*n, 0..1);
        }
        if let Some((_, items, zones, counts)) = &self.script {
            for (mesh, n) in [(items, counts[0]), (zones, counts[1])] {
                if n > 0 {
                    pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
                    pass.set_vertex_buffer(1, mesh.inst.slice(..));
                    self.drew(12 * n as u64);
                    pass.draw(0..36, 0..n as u32);
                }
            }
        }
        if self.hills.1 > 0 {
            pass.set_vertex_buffer(0, self.hills.0.vbuf.slice(..));
            pass.set_vertex_buffer(1, self.hills.0.inst.slice(..));
            self.drew(u64::from(self.hills.1) / 3);
            pass.draw(0..self.hills.1, 0..1);
        }
        for (part, &n) in self.built_parts.iter().zip(&self.built_counts) {
            if n > 0 {
                pass.set_vertex_buffer(0, part.vbuf.slice(..));
                pass.set_vertex_buffer(1, part.inst.slice(..));
                self.drew(12 * n as u64);
                pass.draw(0..36, 0..n as u32);
            }
        }
        #[cfg(feature = "physics")]
        if let Some(b) = &self.boxes {
            pass.set_vertex_buffer(0, b.vbuf.slice(..));
            pass.set_vertex_buffer(1, b.inst.slice(..));
            self.drew(12 * b.poses.len() as u64);
            pass.draw(0..36, 0..b.poses.len() as u32);
        }
        if let Some((_, body, nb, rotor, nr)) = &self.heli {
            for (e, n) in [(body, *nb), (rotor, *nr)] {
                pass.set_vertex_buffer(0, e.vbuf.slice(..));
                pass.set_vertex_buffer(1, e.inst.slice(..));
                self.drew(u64::from(n) / 3);
                pass.draw(0..n, 0..1);
            }
        }
        if let Some((t, meshes)) = &self.traffic {
            for (paint, (mesh, corners)) in meshes.iter().enumerate() {
                let (n, corners) = (t.count(paint) as u32, *corners);
                if n > 0 {
                    pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
                    pass.set_vertex_buffer(1, mesh.inst.slice(..));
                    self.drew(u64::from(corners) * u64::from(n) / 3);
                    pass.draw(0..corners, 0..n);
                }
            }
        }
        if let Some((lamps, mesh, corners)) = &self.lamps {
            pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
            pass.set_vertex_buffer(1, mesh.inst.slice(..));
            self.drew(u64::from(*corners) * lamps.places.len() as u64 / 3);
            pass.draw(0..*corners, 0..lamps.places.len() as u32);
        }
        for (kind, (mesh, corners)) in self.debris.1.iter().enumerate() {
            let n = self.debris.0.count(kind) as u32;
            if n > 0 {
                pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
                pass.set_vertex_buffer(1, mesh.inst.slice(..));
                self.drew(u64::from(*corners) * u64::from(n) / 3);
                pass.draw(0..*corners, 0..n);
            }
        }
        // Rain, snow and dust cast no shadow.
        if !shadow {
            for (e, n) in [
                (&self.flakes, self.effects.flake_count()),
                (&self.dust, self.effects.dust_count()),
            ] {
                if n > 0 {
                    pass.set_vertex_buffer(0, e.vbuf.slice(..));
                    pass.set_vertex_buffer(1, e.inst.slice(..));
                    self.drew(12 * n as u64);
                    pass.draw(0..36, 0..n as u32);
                }
            }
        }
    }

    /// The game's rules: gems taken, the clock, lives; their sounds; what the page shows.
    /// The page asked to save the game (`window.RR_SAVE_ASK`): the saved game goes to
    /// `window.RR_SAVED`. Or it gave a saved game to go on with (`window.RR_LOAD`): it is taken up
    /// and `window.RR_LOADED` says "ok" or why not (see `rr_play::save`).
    fn save_and_load(&mut self) {
        let Some(w) = web_sys::window() else { return };
        let take = |key: &str| -> Option<JsValue> {
            let v = js_sys::Reflect::get(&w, &key.into()).ok()?;
            if v.is_undefined() || v.is_null() || v.is_falsy() {
                return None;
            }
            let _ = js_sys::Reflect::set(&w, &key.into(), &JsValue::NULL);
            Some(v)
        };
        if take("RR_SAVE_ASK").is_some()
            && let Some((hero, ..)) = &self.hero
        {
            let text = rr_play::save::save(
                rr_play::save::Place {
                    pos: hero.pos,
                    yaw: hero.yaw,
                },
                self.game.as_ref().map(|g| &g.0),
                self.script.as_ref().map(|s| &s.0),
                self.walkers.chaser_count(),
                Some(&self.debris.0.props),
                &self.breaks,
            );
            log("rr-save");
            let _ = js_sys::Reflect::set(&w, &"RR_SAVED".into(), &text.as_str().into());
        }
        if let Some(text) = take("RR_LOAD").and_then(|v| v.as_string()) {
            let said = match rr_play::save::load(
                &text,
                self.game.as_mut().map(|g| &mut g.0),
                self.script.as_mut().map(|s| &mut s.0),
                Some(&mut self.debris.0.props),
            ) {
                Ok(got) => {
                    if let Some((hero, ground, _)) = &mut self.hero {
                        hero.pos = got.place.pos;
                        hero.yaw = got.place.yaw;
                        hero.y = ground.height_at(got.place.pos).unwrap_or(hero.y);
                    }
                    let now = self.walkers.chaser_count() as i32;
                    self.walkers.add_chasers(got.chasers as i32 - now);
                    // Broken since the save, in a game that went another way: mended first.
                    if !got.breaks.starts_with(&self.breaks) {
                        self.mend();
                    }
                    // What was broken by then, broken again.
                    let todo = rr_play::save::breaks_to_do(&got.breaks, &self.breaks).to_vec();
                    for b in todo {
                        self.break_again(b);
                    }
                    "ok".to_string()
                }
                Err(e) => e,
            };
            log(&format!("rr-load {said}"));
            let _ = js_sys::Reflect::set(&w, &"RR_LOADED".into(), &said.as_str().into());
        }
    }

    fn play_rules(&mut self, dt: f32) {
        let (Some((game, mesh)), Some((hero, ..))) = (&mut self.game, &self.hero) else {
            return;
        };
        // Walkers lying on the ground catch no one, nor anyone a car that is going.
        let in_car = matches!((self.driving, &self.traffic), (Some(i), Some((t, _))) if t.cars[i].speed.abs() > 1.0);
        let catchers: Vec<[f32; 2]> = self
            .others
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                !in_car && !self.flying && !self.walkers.is_down(*i) && !self.walkers.is_animal(*i)
            })
            .map(|(_, p)| *p)
            .collect();
        // Blocking (savun), it is not caught.
        let catchers = if doing(hero, &self.actions, "savun") {
            Vec::new()
        } else {
            catchers
        };
        game.play(dt, hero, &catchers, &mut self.events);
        // Shaken when caught, and falling when the game is lost, however (moves made in kımıltı).
        let reacts = reacts_asked();
        if self.events.caught && reacts[0] > 0 {
            self.react = Some((reacts[0] - 1, false));
        }
        if self.events.ended
            && matches!(
                game.state,
                rr_play::rules::State::Lost
                    | rr_play::rules::State::Caught
                    | rr_play::rules::State::OutOfTime
            )
            && reacts[1] > 0
        {
            self.react = Some((reacts[1] - 1, true));
        }
        if self.events.caught {
            self.walkers.calm(hero.pos);
        }
        if let Some(a) = &mut self.audio {
            for _ in &self.events.taken {
                a.chime();
            }
            if self.events.caught {
                a.hurt();
            }
            if self.events.ended {
                a.end(game.state == rr_play::rules::State::Won);
            }
        }
        let mut mats = Vec::new();
        game.instances(&mut mats);
        if !mats.is_empty() {
            self.queue
                .write_buffer(&mesh.inst, 0, bytemuck::cast_slice(&mats));
        }
        // Rules of the game's own: what the character took or reached, what the rules then do.
        let mut said = Vec::new();
        let mut jump = None;
        let mut animate: Vec<(String, bool)> = Vec::new();
        let mut sky: (
            Option<bool>,
            Option<Option<(rr_play::effects::Weather, f32)>>,
        ) = (None, None);
        let mut faster = 0.0f32;
        if let Some((sc, items, zones, counts)) = &mut self.script {
            use rr_play::script::Kind;
            if game.state == rr_play::rules::State::Playing {
                let me = Vec3::new(hero.pos[0], hero.y, hero.pos[1]);
                let before = sc.drawn(Kind::Item);
                let seen = rr_play::script::Seen {
                    caught: self.events.caught,
                    knocked: std::mem::take(&mut self.knocked_now),
                    gems: game.total(),
                    gems_taken: game.total() > 0 && game.taken() == game.total(),
                    gathered: game.taken(),
                    drift: match (self.driving, &mut self.traffic) {
                        (Some(i), Some((t, _))) => t.earned(i),
                        _ => 0.0,
                    },
                    keys: keys_down(),
                    debug: rr_play::debug::on(),
                    walkers: {
                        let mut w = Vec::new();
                        self.walkers.places3(&mut w);
                        w
                    },
                    props: self
                        .debris
                        .0
                        .props
                        .all
                        .iter()
                        .map(|p| p.pos.to_array())
                        .collect(),
                };
                let mut todo = Vec::new();
                sc.step(dt, me, &seen, &mut todo);
                // The code stopped the game at a line (`dur()`): paused, the page shows where.
                let stop = todo.iter().find_map(|d| match d {
                    rr_play::script::Do::Stop(line) => Some(*line),
                    _ => None,
                });
                if let (Some(line), Some(w)) = (stop, web_sys::window()) {
                    let _ = js_sys::Reflect::set(&w, &"RR_PAUSE".into(), &true.into());
                    let _ = js_sys::Reflect::set(&w, &"RR_STOP".into(), &(line as f64).into());
                }
                // What the debug panel shows of the code, when it changed.
                if let (Some(view), Some(w)) = (sc.code_view(), web_sys::window()) {
                    let _ = js_sys::Reflect::set(&w, &"RR_CODE".into(), &view.as_str().into());
                }
                // The code had the character do a move: as if its key were pressed.
                let act = todo.iter().find_map(|d| match d {
                    rr_play::script::Do::Act(n) => self
                        .actions
                        .iter()
                        .position(|a| a.split_whitespace().next() == Some(n.as_str())),
                    _ => None,
                });
                if let Some(k) = act {
                    // The page's own array (Array::from would make a copy).
                    let input = web_sys::window()
                        .and_then(|w| js_sys::Reflect::get(&w, &"RR_INPUT".into()).ok())
                        .and_then(|v| v.dyn_into::<js_sys::Array>().ok());
                    if let Some(i) = input {
                        i.set(3, ((k + 1) as f64).into());
                    }
                }
                // The code starts or stops a look's motion: done after the rules, below.
                animate.extend(todo.iter().filter_map(|d| match d {
                    rr_play::script::Do::Animate(n, on) => Some((n.clone(), *on)),
                    _ => None,
                }));
                // The code put the character somewhere: done after the rules, below.
                jump = todo.iter().rev().find_map(|d| match d {
                    rr_play::script::Do::Teleport(p) => Some(*p),
                    _ => None,
                });
                // Night or day, the weather and the character's speed, from the rules.
                for d in &todo {
                    match d {
                        rr_play::script::Do::Night(n) => sky.0 = Some(*n),
                        rr_play::script::Do::Weather(k, a) => {
                            sky.1 = Some(match k.as_str() {
                                "rain" => Some((rr_play::effects::Weather::Rain, *a)),
                                "snow" => Some((rr_play::effects::Weather::Snow, *a)),
                                _ => None,
                            });
                        }
                        rr_play::script::Do::Speed(p) => faster += p,
                        _ => {}
                    }
                }
                said = rr_play::script::apply(game, &mut self.walkers, &todo);
                // Balls, crates, doors and chains the lines or the code put down or push.
                let put = rr_play::script::apply_props(sc, &mut self.debris.0.props, &todo);
                if put > 0 {
                    log(&format!("rr-props +{put}"));
                }
                if let Some(a) = &mut self.audio {
                    if sc.drawn(Kind::Item) < before {
                        a.chime();
                    }
                    if game.state != rr_play::rules::State::Playing {
                        a.end(game.state == rr_play::rules::State::Won);
                    }
                }
            }
            let mut mats = Vec::new();
            for (k, kind, mesh) in [(0, Kind::Item, &*items), (1, Kind::Zone, &*zones)] {
                mats.clear();
                sc.instances(kind, &mut mats);
                counts[k] = mats.len() / 16;
                if !mats.is_empty() {
                    self.queue
                        .write_buffer(&mesh.inst, 0, bytemuck::cast_slice(&mats));
                }
            }
        }
        // Things drawn as models of their own.
        self.look_draw.clear();
        if let Some((sc, ..)) = &self.script {
            for i in 0..sc.things.len() {
                let Some(m) = sc.model_at(i) else {
                    continue;
                };
                let Some(k) = self.looks.iter().position(|l| l.0 == sc.things[i].name) else {
                    continue;
                };
                self.queue.write_buffer(
                    &self.looks[k].1.0.inst,
                    0,
                    bytemuck::cast_slice(&m.to_cols_array()),
                );
                self.look_draw.push((k, i));
            }
        }
        if let Some(w) = web_sys::window() {
            let mut r = game.report(hero);
            // The arrow points to the nearest of the rules' things too.
            if let Some((sc, ..)) = &self.script {
                let (eye, at) = hero.camera();
                let me = Vec3::new(hero.pos[0], hero.y, hero.pos[1]);
                if let Some((far, way)) = sc.nearest(me, at - eye)
                    && (r[5] < 0.0 || (far as f64) < r[5])
                {
                    r[5] = far as f64;
                    r[6] = way as f64;
                }
            }
            // Lines said wait in a queue on the page, so two said at once are both read.
            if !said.is_empty() {
                let queue = js_sys::Reflect::get(&w, &"RR_SAYS".into())
                    .ok()
                    .filter(js_sys::Array::is_array)
                    .map(wasm_bindgen::JsCast::unchecked_into::<js_sys::Array>)
                    .unwrap_or_default();
                for line in &said {
                    log(&format!("rr-say {line}"));
                    queue.push(&line.as_str().into());
                }
                let _ = js_sys::Reflect::set(&w, &"RR_SAYS".into(), &queue);
            }
            if let Some((sc, ..)) = &mut self.script {
                // An answer picked on the page, to the last question asked.
                if let Some(n) = js_sys::Reflect::get(&w, &"RR_ANSWER".into())
                    .ok()
                    .and_then(|v| v.as_f64())
                {
                    let _ = js_sys::Reflect::set(&w, &"RR_ANSWER".into(), &JsValue::NULL);
                    log(&format!("rr-answer {n}"));
                    sc.answer(n as u32);
                }
                let board = sc.board();
                if board != self.board {
                    let _ = js_sys::Reflect::set(&w, &"RR_BOARD".into(), &board.as_str().into());
                    // The numbers themselves, for the page to carry on to the next level.
                    let numbers = js_sys::Object::new();
                    for (k, v) in sc.carry_out() {
                        let _ = js_sys::Reflect::set(&numbers, &k.into(), &f64::from(v).into());
                    }
                    let _ = js_sys::Reflect::set(&w, &"RR_NUMBERS".into(), &numbers);
                    self.board = board;
                }
            }
            let _ =
                js_sys::Reflect::set(&w, &"RR_GAME".into(), &js_sys::Float64Array::from(&r[..]));
            // How many walkers are after the character just now (the page warns).
            let _ = js_sys::Reflect::set(
                &w,
                &"RR_HUNT".into(),
                &(self.walkers.hunting() as f64).into(),
            );
        }
        // Looks the code started or stopped: one that plays once starts from its beginning (and
        // is solid as it is there again).
        for (n, on) in animate {
            let mut again = Vec::new();
            for (k, m, t, buf, playing) in &mut self.moving {
                if self.looks.get(*k).is_none_or(|l| l.0 != n) {
                    continue;
                }
                if on && !m.looped() {
                    *t = 0.0;
                    m.at(0.0, buf);
                    again.push(*k);
                }
                *playing = on;
            }
            for k in again {
                self.resolid(k);
            }
        }
        // Put where the code said, on the ground there if there is ground.
        if let (Some(p), Some((hero, ground, _))) = (jump, &mut self.hero) {
            hero.pos = [p.x, p.z];
            hero.y = ground.height_at(hero.pos).unwrap_or(p.y);
        }
        if faster != 0.0
            && let Some((hero, ..)) = &mut self.hero
        {
            hero.faster(faster);
            log(&format!("rr-speed {faster:+}"));
        }
        if sky.0.is_some() || sky.1.is_some() {
            use rr_play::effects::Weather;
            let night = sky.0.unwrap_or(self.night);
            let weather = sky.1.unwrap_or_else(|| {
                self.effects.weather().map(|w| {
                    let a = if w == Weather::Rain {
                        self.rain
                    } else {
                        self.snow
                    };
                    (w, a)
                })
            });
            // Night or day and the weather, changed while playing: the light and the sky come
            // from these each frame; what falls gets its colour and room.
            let kind = weather.map(|w| w.0);
            let amount = weather.map_or(0.0, |w| w.1.clamp(0.0, 1.0));
            self.night = night;
            self.rain = if kind == Some(Weather::Rain) {
                amount
            } else {
                0.0
            };
            self.snow = if kind == Some(Weather::Snow) {
                amount
            } else {
                0.0
            };
            self.effects = rr_play::effects::Effects::new(kind, amount);
            let most = self.effects.flake_count().max(1);
            self.flakes = Effect {
                vbuf: self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("effect"),
                        contents: bytemuck::cast_slice(&rr_play::effects::cube(
                            kind.map_or([1.0; 3], |w| w.colour()),
                        )),
                        usage: wgpu::BufferUsages::VERTEX,
                    }),
                inst: self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("effect instances"),
                    size: (most * 64) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            };
            log(&format!(
                "rr-sky night={night} rain={:.2} snow={:.2}",
                self.rain, self.snow
            ));
        }
    }

    /// Places shown as models are solid: the ground under their walls is taken, for the walkers
    /// and the character (once each, when they first show).
    /// Walls and houses built in the editor: from the game's settings at first, then from the
    /// page's `RR_BUILT` whenever its count of changes (`RR_BUILT_V`) moves on. New pieces block
    /// the ground the character walks on (in a game, not while editing).
    fn read_built(&mut self) {
        let mut flat = None;
        if self.built_seen < 0.0 {
            self.built_seen = 0.0;
            flat = Some(self.built_cfg.clone());
        }
        if let Some(w) = web_sys::window() {
            let v = js_sys::Reflect::get(&w, &"RR_BUILT_V".into())
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            if v != self.built_seen {
                self.built_seen = v;
                flat = js_sys::Reflect::get(&w, &"RR_BUILT".into())
                    .ok()
                    .filter(js_sys::Array::is_array)
                    .map(|a| {
                        js_sys::Array::from(&a)
                            .iter()
                            .map(|v| v.as_f64().unwrap_or(f64::NAN) as f32)
                            .collect()
                    });
            }
        }
        let Some(flat) = flat else {
            return;
        };
        self.built = rr_play::built::parse(&flat);
        // Built afresh (by the page's editor): nothing broken in it yet.
        self.breaks.clear();
        self.built_base = self.built.clone();
        // Balls and crates are knocked about from where they are built (see `props`).
        self.debris.0.props = rr_play::props::Props::from_built(&self.built);
        self.built_blocked = self.built_blocked.min(self.built.len());
        self.apply_built();
    }

    /// Draws `built` and puts its new pieces in the way (all after `built_blocked`).
    fn apply_built(&mut self) {
        // Ground laid in the editor: how it sounds underfoot, and whether fire creeps over it.
        self.land.paint(&self.built);
        // The chimneys: the map's houses' and those of the houses built.
        self.debris.0.chimneys = self
            .chimneys
            .iter()
            .copied()
            .chain(self.built.iter().filter_map(rr_play::blaze::house_chimney))
            .collect();
        // Hills lift the ground: the walkers' (the editor picks on it too) and the character's.
        if let Some(g) = self.walkers.ground_mut() {
            self.lifts[0].apply(g, &self.built, false);
        }
        // The character wades into water (down to its chest) where walkers may not go.
        if let Some((_, ground, _)) = &mut self.hero {
            self.lifts[1].apply(ground, &self.built, true);
        }
        // Ground laid in the editor follows the ground (the walkers', with the hills on it).
        let mesh = {
            let g = self.walkers.ground();
            rr_play::built::shape_mesh_on(&self.built, rr_play::built::SHAPE_FLOATS, &|p| {
                g.and_then(|g| g.height_at(p))
            })
        };
        let mesh = &mesh[..];
        self.hills.1 = (mesh.len() / 9) as u32;
        if !mesh.is_empty() {
            self.queue
                .write_buffer(&self.hills.0.vbuf, 0, bytemuck::cast_slice(mesh));
        }
        let lid = rr_play::built::pit_lids(&self.built);
        let lid = &lid[..lid.len().min(LIDS_MOST) / 27 * 27];
        self.lids.2 = (lid.len() / 9) as u32;
        if !lid.is_empty() {
            self.queue
                .write_buffer(&self.lids.1, 0, bytemuck::cast_slice(lid));
        }
        for (k, (kind, _)) in rr_play::built::KINDS.into_iter().enumerate() {
            let mats: Vec<f32> = self
                .built
                .iter()
                .filter(|p| p.kind == kind)
                .take(BUILT_MOST)
                .flat_map(|p| p.matrix().to_cols_array())
                .collect();
            self.built_counts[k] = mats.len() / 16;
            if !mats.is_empty() {
                self.queue
                    .write_buffer(&self.built_parts[k].inst, 0, bytemuck::cast_slice(&mats));
            }
        }
        if let Some((_, ground, _)) = &mut self.hero {
            let new = &self.built[self.built_blocked..];
            let rects: Vec<[f32; 4]> = new
                .iter()
                .flat_map(|p| p.rects_among(&self.built))
                .collect();
            // Water is in the walkers' way, not the character's: it swims.
            let dry: Vec<[f32; 4]> = new
                .iter()
                .filter(|p| !rr_play::built::is_water(p))
                .flat_map(|p| p.rects_among(&self.built))
                .collect();
            self.built_blocked = self.built.len();
            if !rects.is_empty() {
                // What could be walked on before anything was built, to open again where a
                // wall is broken through.
                if self.built_open.1.is_empty() {
                    self.built_open.1 = ground.open_cells();
                    self.built_open.0 = self
                        .walkers
                        .ground()
                        .map_or(Vec::new(), rr_nav::NavGrid::open_cells);
                }
                self.walkers.block(&rects);
                let cells: usize = dry
                    .iter()
                    .map(|r| ground.block([r[0], r[1]], [r[2], r[3]]))
                    .sum();
                log(&format!(
                    "rr-built pieces={} cells={cells}",
                    self.built.len()
                ));
            }
        }
    }

    /// An explosion at `at`: drawn (`size` as `Debris::explode` takes it; 0 when it already
    /// is), throwing the people near it, knocking the character down, heard far, setting off the
    /// barrels near it and setting cars near it on fire.
    fn blast(&mut self, at: Vec3, size: f32) {
        if size > 0.0 {
            self.debris.0.explode(at, size);
        }
        self.debris.0.props.blast(at, rr_play::BLAST_REACH);
        // The grass round it catches fire.
        let lit = self
            .blaze
            .ignite(&self.land, [at.x, at.z], rr_play::blaze::BLAST_FIRE);
        log(&format!("rr-boom {:.1} {:.1} fire={lit}", at.x, at.z));
        let c = [at.x, at.z];
        for (i, p) in self.others.clone().iter().enumerate() {
            let d = (p[0] - c[0]).hypot(p[1] - c[1]);
            if d < rr_play::BLAST_REACH {
                let way = if d > 1e-3 {
                    [(p[0] - c[0]) / d, (p[1] - c[1]) / d]
                } else {
                    [1.0, 0.0]
                };
                self.walkers
                    .throw(i, way, 6.0 + 14.0 * (1.0 - d / rr_play::BLAST_REACH));
            }
        }
        if let Some((hero, ..)) = &self.hero {
            let d = (hero.pos[0] - c[0]).hypot(hero.pos[1] - c[1]);
            if d < rr_play::BLAST_REACH * 0.7 && self.driving.is_none() {
                let way = if d > 1e-3 {
                    [(hero.pos[0] - c[0]) / d, (hero.pos[1] - c[1]) / d]
                } else {
                    [1.0, 0.0]
                };
                self.stumble.fall(way);
            }
        }
        self.walkers.noise(c, rr_play::BLAST_HEARD);
        if let Some(a) = &mut self.audio {
            a.boom(at.to_array());
        }
        rr_play::barrels::blast_reaches(
            &self.built,
            self.traffic.as_mut().map(|t| &mut t.0),
            at,
            &mut self.fuses,
        );
    }

    /// The barrel at `at` goes up: gone from the map (its ground open again), its bits flying,
    /// and an explosion where it stood.
    fn barrel_up(&mut self, at: Vec3) {
        if !self.barrel_gone(at) {
            return;
        }
        log(&format!("rr-barrel {:.1} {:.1}", at.x, at.z));
        let mid = at + Vec3::Y * 0.6;
        self.debris
            .0
            .burst(mid, Vec3::Y * 2.0, 18, rr_play::debris::METAL, 0.16, 6.0);
        self.blast(mid, rr_play::barrels::SIZE);
    }

    /// The barrel at `at` gone from the map, its ground open again, kept to be gone again on
    /// loading a save. Whether there was one.
    fn barrel_gone(&mut self, at: Vec3) -> bool {
        if !rr_play::barrels::remove(&mut self.built, at) {
            return false;
        }
        self.built_blocked = self.built.len();
        self.reopen_near([at.x, at.z], 1.2);
        self.apply_built();
        self.breaks.push(rr_play::save::Break::Barrel([at.x, at.z]));
        true
    }

    /// The ground within `half` metres (each way) of `mid` walked on again where nothing built
    /// stands any more. How many cells opened.
    fn reopen_near(&mut self, mid: [f32; 2], half: f32) -> usize {
        let still = |water: bool, all: &[rr_play::built::Piece]| -> Vec<[f32; 4]> {
            all.iter()
                .filter(|p| water || !rr_play::built::is_water(p))
                .flat_map(|p| p.rects_among(all))
                .collect()
        };
        let (lo, hi) = (
            [mid[0] - half, mid[1] - half],
            [mid[0] + half, mid[1] + half],
        );
        let mut opened = 0;
        if let Some(g) = self.walkers.ground_mut() {
            opened += g.reopen(lo, hi, &self.built_open.0, &still(true, &self.built));
        }
        if let Some((_, ground, _)) = &mut self.hero {
            opened += ground.reopen(lo, hi, &self.built_open.1, &still(false, &self.built));
        }
        opened
    }

    /// Built wall `k` is broken through near `at` by the car: a hole a car wide, its bits flying
    /// along `vel`, the way through it open to the walkers and the character.
    fn break_wall(&mut self, k: usize, at: [f32; 2], vel: [f32; 2]) {
        let Some(wall) = self.built.get(k).copied() else {
            return;
        };
        let (mid, opened) = self.wall_broken(k, at);
        let at3 = Vec3::new(mid[0], wall.a.y + wall.height * 0.4, mid[1]);
        let v = Vec3::new(vel[0], 0.0, vel[1]) * 0.6;
        self.debris
            .0
            .burst(at3, v, 26, rr_play::debris::WALL, 0.22, 3.5);
        log(&format!("rr-wall opened={opened}"));
    }

    /// Built wall `k` with a hole through it near `at`, the way through open, kept to be broken
    /// again on loading a save: where the hole is, and how many cells opened.
    fn wall_broken(&mut self, k: usize, at: [f32; 2]) -> ([f32; 2], usize) {
        let Some(wall) = self.built.get(k).copied() else {
            return (at, 0);
        };
        let (left, mid) = wall.broken(at, 3.4);
        self.built.remove(k);
        self.built.extend(left);
        self.built_blocked = self.built.len();
        let opened = self.reopen_near(mid, 2.6);
        self.apply_built();
        self.breaks.push(rr_play::save::Break::Wall(at));
        (mid, opened)
    }

    /// The wooden thing whose middle was at `m` burnt away: gone from the map, its ground open
    /// again, kept to be gone again on loading a save. Whether it was there.
    fn burnt_away(&mut self, m: [f32; 2]) -> bool {
        let Some(k) = rr_play::blaze::burnt_piece(&self.built, m) else {
            return false;
        };
        self.built.remove(k);
        self.built_blocked = self.built.len();
        self.reopen_near(m, 2.0);
        self.apply_built();
        self.breaks.push(rr_play::save::Break::Burnt(m));
        true
    }

    /// Fire spreading on the grass and into wooden things, and the chimneys smoking, `dt`
    /// seconds on, round `at` (what the camera looks at).
    fn burn(&mut self, dt: f32, at: Vec3) {
        use rr_play::blaze;
        let gone = self.blaze.step(&self.land, &self.built, dt, self.rain);
        for m in gone {
            if self.burnt_away(m) {
                log(&format!("rr-burnt {:.1} {:.1}", m[0], m[1]));
            }
        }
        let height = |p: [f32; 2]| {
            self.walkers
                .ground()
                .and_then(|g| g.height_at(p))
                .unwrap_or(at.y - 1.0)
        };
        // The flames nearest the camera (there is room for only so many puffs).
        let near = |p: [f32; 2]| (p[0] - at.x).hypot(p[1] - at.z);
        let mut flames: Vec<([f32; 2], f32)> = self.blaze.flames(&self.land).collect();
        flames.sort_by(|a, b| near(a.0).total_cmp(&near(b.0)));
        let fires: Vec<(Vec3, f32)> = flames
            .iter()
            .take(10)
            .map(|(p, k)| (Vec3::new(p[0], height(*p) + 0.1, p[1]), 0.15 + 0.25 * k))
            .collect();
        for (p, k) in fires {
            self.debris.0.fire(p, k, dt);
        }
        // Built things on fire: flames on them while they burn, a burnt-out house smoking.
        let pieces = self.blaze.pieces.clone();
        for (m, left, house) in pieces {
            let top = self
                .built
                .iter()
                .find(|p| blaze::middle(p) == m)
                .map_or(1.0, |p| p.a.y + if house { p.height } else { 0.8 });
            let p = Vec3::new(m[0], top, m[1]);
            if left > 0.0 {
                self.debris.0.fire(p, if house { 1.0 } else { 0.6 }, dt);
            } else if house {
                self.debris.0.smoke(p, 1.0, dt);
            }
        }
        // Chimneys smoke a little: the nearest few to the camera, of the map's houses and those
        // built in the editor.
        let mut tops: Vec<Vec3> = self
            .chimneys
            .iter()
            .copied()
            .chain(self.built.iter().filter_map(blaze::house_chimney))
            .filter(|c| (c.x - at.x).hypot(c.z - at.z) < 90.0)
            .collect();
        tops.sort_by(|a, b| near([a.x, a.z]).total_cmp(&near([b.x, b.z])));
        for c in tops.into_iter().take(6) {
            self.debris.0.smoke(c, 0.0, dt);
        }
    }

    /// Everything built as it was before anything broke: walls whole and barrels back, in the way
    /// again.
    fn mend(&mut self) {
        let broke = self.breaks.len();
        self.built = self.built_base.clone();
        self.breaks.clear();
        // All of it in the way once more (what still stands already was: no harm).
        self.built_blocked = 0;
        self.apply_built();
        log(&format!("rr-mend {broke}"));
    }

    /// What a loaded save had broken, broken again here, quietly (no bits, no blasts): a barrel
    /// that is gone, a wall with its hole.
    fn break_again(&mut self, b: rr_play::save::Break) {
        match b {
            rr_play::save::Break::Barrel([x, z]) => {
                let gone = self.barrel_gone(Vec3::new(x, 0.0, z));
                log(&format!("rr-again barrel {gone}"));
            }
            rr_play::save::Break::Wall(at) => {
                let opened = rr_play::built::Piece::wall_at(&self.built, at)
                    .map(|k| self.wall_broken(k, at).1);
                log(&format!("rr-again wall opened={opened:?}"));
            }
            rr_play::save::Break::Burnt(m) => {
                let gone = self.burnt_away(m);
                log(&format!("rr-again burnt {gone}"));
            }
        }
    }

    fn block_solids(&mut self) {
        let Some((sc, ..)) = &self.script else {
            return;
        };
        self.blocked.resize(sc.things.len(), false);
        let mut rects = Vec::new();
        for (i, t) in sc.things.iter().enumerate() {
            if t.kind != rr_play::script::Kind::Zone || !t.shown || !t.looked || self.blocked[i] {
                continue;
            }
            self.blocked[i] = true;
            if let Some(k) = self.looks.iter().position(|l| l.0 == t.name) {
                rects.extend(
                    self.solid[k]
                        .iter()
                        .map(|r| [r[0] + t.at.x, r[1] + t.at.z, r[2] + t.at.x, r[3] + t.at.z]),
                );
            }
        }
        if rects.is_empty() {
            return;
        }
        // What could be walked on before anything stood there, to open again where something
        // moves away (a door opening) or is broken through.
        if self.built_open.1.is_empty() {
            if let Some((_, ground, _)) = &self.hero {
                self.built_open.1 = ground.open_cells();
            }
            self.built_open.0 = self
                .walkers
                .ground()
                .map_or(Vec::new(), rr_nav::NavGrid::open_cells);
        }
        self.walkers.block(&rects);
        if let Some((_, ground, _)) = &mut self.hero {
            let cells: usize = rects
                .iter()
                .map(|r| ground.block([r[0], r[1]], [r[2], r[3]]))
                .sum();
            log(&format!("rr-solid cells={cells}"));
        }
    }

    /// Rain or snow around what the camera looks at, and dust where boxes landed.
    fn move_effects(&mut self, dt: f32, at: Vec3, eye: Vec3) {
        #[cfg(feature = "physics")]
        if let Some(b) = &self.boxes {
            for (p, hard) in &self.bumped {
                self.effects.puff(Vec3::from(*p), *hard, b.size);
            }
        }
        self.effects.update(dt, at, eye);
        let mut mats = Vec::new();
        self.effects.flakes(&mut mats);
        if !mats.is_empty() {
            self.queue
                .write_buffer(&self.flakes.inst, 0, bytemuck::cast_slice(&mats));
        }
        mats.clear();
        self.effects.dust(&mut mats);
        if !mats.is_empty() {
            self.queue
                .write_buffer(&self.dust.inst, 0, bytemuck::cast_slice(&mats));
        }
    }

    /// This frame's sounds: footsteps and bumps near the camera, heard from where the camera is.
    fn hear(&mut self, eye: Vec3, at: Vec3) {
        #[cfg(feature = "physics")]
        {
            self.bumped.clear();
            if let Some(b) = &mut self.boxes {
                b.world.bumps(&mut self.bumped);
            }
        }
        if self.audio.is_none()
            && let Some(kind) = self.ambient
        {
            self.audio = rr_audio::Audio::attach(kind);
            if let Some(a) = &mut self.audio
                && self.rain > 0.0
            {
                a.rain(self.rain);
            }
            if let Some(a) = &mut self.audio
                && self.music
            {
                a.music(if self.night {
                    rr_audio::Mood::Night
                } else {
                    rr_audio::Mood::Day
                });
            }
        }
        let Some(audio) = &mut self.audio else {
            return;
        };
        // Faster music while the clock is running out.
        let urgent = self.game.as_ref().is_some_and(|g| {
            g.0.state == rr_play::rules::State::Playing && g.0.time.is_some_and(|t| t < 30.0)
        });
        audio.tick_music(urgent);
        let ear = rr_play::sound::ear(eye, at);
        audio.listen(ear.to_array(), at.to_array());
        // Four times a second: how the place round the ears echoes, and the walkers near them
        // chattering (and crying out when knocked down).
        let ms = now();
        let dt = ((ms - self.talk_ms) / 1000.0) as f32;
        if dt >= 0.25 {
            self.talk_ms = ms;
            // The character's ground where there is one: water is no wall to it (the walkers'
            // ground has water in the way).
            let ground = match &self.hero {
                Some((_, g, _)) => Some(g),
                None => self.walkers.ground(),
            };
            if let Some(g) = ground {
                let e = rr_play::sound::echo_at(g, &self.sky_bits, [ear.x, ear.z]);
                audio.echo(e.reverb, e.slap, e.delay);
                if let Some(w) = web_sys::window() {
                    let v = js_sys::Float64Array::from(
                        &[e.reverb as f64, e.slap as f64, e.delay as f64][..],
                    );
                    let _ = js_sys::Reflect::set(&w, &"RR_ECHO".into(), &v);
                }
            }
            let mut places = Vec::new();
            self.walkers.places3(&mut places);
            let near: Vec<(usize, f32)> = places
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.walkers.is_down(*i))
                .map(|(i, p)| (i, Vec3::from(*p).distance(ear)))
                .collect();
            if let Some((i, say)) = self.chatter.step(dt.min(1.0), &near) {
                audio.say(places[i], say, rr_audio::voice_of(i), false);
                self.played[2] += 1;
            }
            self.down_was.resize(places.len(), false);
            for (i, p) in places.iter().enumerate() {
                let down = self.walkers.is_down(i);
                if down && !self.down_was[i] && Vec3::from(*p).distance(ear) < 40.0 {
                    audio.say(*p, rr_audio::Say::Ouch, rr_audio::voice_of(i), false);
                    self.played[2] += 1;
                }
                self.down_was[i] = down;
            }
        }
        let ear = ear.to_array();
        self.heard.clear();
        self.walkers.footsteps(&mut self.heard);
        let steps: Vec<[f32; 3]> = self.heard.iter().map(|p| p.to_array()).collect();
        for (p, _) in rr_audio::nearest(&steps, ear, 25.0, 3) {
            audio.step_on(
                p,
                0.7,
                underfoot(&self.land, &self.built, self.rain, self.snow, p),
            );
            self.played[0] += 1;
        }
        if let (Some(feet), Some((hero, ..))) = (&mut self.hero_feet, &self.hero) {
            self.heard.clear();
            feet.watch(0, |n| hero.node(n), &mut self.heard);
            for p in &self.heard {
                let g = underfoot(&self.land, &self.built, self.rain, self.snow, p.to_array());
                self.underfoot[g as usize] += 1;
                audio.step_on(p.to_array(), 1.0, g);
                self.played[0] += 1;
            }
        }
        #[cfg(feature = "physics")]
        {
            let points: Vec<[f32; 3]> = self.bumped.iter().map(|b| b.0).collect();
            for (p, _) in rr_audio::nearest(&points, ear, 150.0, 6) {
                let hard = self.bumped.iter().find(|b| b.0 == p).map_or(3.0, |b| b.1);
                audio.bump(p, hard);
                self.played[1] += 1;
            }
        }
    }

    /// A draw of `triangles` triangles was asked for (counted for "Ölçüm").
    fn drew(&self, triangles: u64) {
        let [d, t] = self.tally.get();
        self.tally.set([d + 1, t + triangles]);
    }

    /// The debugger's look inside (`rr_play::debug`), while the page has it on: marks over the
    /// picture round the character, and the numbers in `window.RR_DEBUG`.
    fn debug_view(&mut self) {
        let marks = &mut self.debris.0.marks;
        let Some((hero, ground, _)) = &self.hero else {
            marks.clear();
            return;
        };
        if !rr_play::debug::on() {
            marks.clear();
            return;
        }
        let chasers = self.walkers.chaser_views();
        rr_play::debug::marks(ground, hero.pos, hero.y, &chasers, marks);
        let n = rr_play::debug::numbers(self.ticks, hero.pos, hero.y, &chasers);
        if let Some(w) = web_sys::window() {
            let _ =
                js_sys::Reflect::set(&w, &"RR_DEBUG".into(), &js_sys::Float64Array::from(&n[..]));
        }
    }

    /// Once a second: where the time went, in the log (`rr-prof`) and for the page's panel
    /// (`window.RR_PROF`: fps; milliseconds a frame for each stage of `prof::STAGES`; draws and
    /// triangles a frame; walkers drawn, near, posed; the slowest frame and its stages;
    /// stutters; walkers, chasers, cars, broken bits, puffs, built pieces. `window.RR_PROF_HIST`:
    /// the times between the last frames).
    fn report(&mut self, fps: f64) {
        let r = self.prof.take();
        let names = [
            "walkers", "hero", "effects", "cars", "physics", "rules", "sound", "upload", "draw",
        ];
        let stages = |ms: &[f64]| {
            names
                .iter()
                .zip(ms)
                .map(|(n, m)| format!("{n}={m:.2}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let (most, most_ms) = rr_play::prof::biggest(&r.worst_ms);
        log(&format!(
            "rr-prof {} draws={:.0} triangles={:.0} worst={:.1} worst_by={most:?}:{most_ms:.1} stutters={}",
            stages(&r.ms),
            r.draws,
            r.triangles,
            r.worst,
            r.stutters
        ));
        let (bits, puffs) = self.debris.0.sizes();
        let cars = self.traffic.as_ref().map_or(0, |t| t.0.cars.len());
        let mut out = vec![fps];
        out.extend(r.ms);
        out.extend([
            r.draws,
            r.triangles,
            self.walkers.drawn() as f64,
            self.walkers.shaded() as f64,
            self.walkers.posed() as f64,
            r.worst,
        ]);
        out.extend(r.worst_ms);
        out.extend([
            f64::from(r.stutters),
            self.walkers.count() as f64,
            self.walkers.chaser_count() as f64,
            cars as f64,
            bits as f64,
            puffs as f64,
            self.built.len() as f64,
        ]);
        if let Some(w) = web_sys::window() {
            let _ =
                js_sys::Reflect::set(&w, &"RR_PROF".into(), &js_sys::Float64Array::from(&out[..]));
            let _ = js_sys::Reflect::set(
                &w,
                &"RR_PROF_HIST".into(),
                &js_sys::Float32Array::from(&self.prof.history()[..]),
            );
        }
    }

    /// Looks that move, each frame: their clips go on, and their corners are sent again.
    fn move_looks(&mut self, dt: f32) {
        let mut ended = Vec::new();
        for (k, m, t, buf, on) in &mut self.moving {
            // Not playing (a door not opened yet, or stopped): it stays as it is.
            if !*on && !buf.is_empty() {
                continue;
            }
            let before = *t;
            if *on {
                *t += dt;
            }
            m.at(*t, buf);
            if let Some((_, (e, _))) = self.looks.get(*k) {
                self.queue
                    .write_buffer(&e.vbuf, 0, bytemuck::cast_slice(&buf[..]));
            }
            // Played once to its end (a door now open): where it is solid has changed.
            if *on && !m.looped() && before < m.length() && *t >= m.length() {
                ended.push(*k);
            }
        }
        for k in ended {
            self.resolid(k);
        }
    }

    /// A look that moved (a door opened or shut): where it is solid now, for every thing it is
    /// drawn as; the ground it no longer stands on opens again (unless something built stands
    /// there), and the ground it stands on now is taken.
    fn resolid(&mut self, k: usize) {
        let Some(buf) = self.moving.iter().find(|m| m.0 == k).map(|m| &m.3) else {
            return;
        };
        let new = rr_play::solid_of(buf);
        let Some(old) = self
            .solid
            .get_mut(k)
            .map(|s| std::mem::replace(s, new.clone()))
        else {
            return;
        };
        let Some((sc, ..)) = &self.script else {
            return;
        };
        let name = &self.looks[k].0;
        let at = |rs: &[[f32; 4]], p: Vec3| -> Vec<[f32; 4]> {
            rs.iter()
                .map(|r| [r[0] + p.x, r[1] + p.z, r[2] + p.x, r[3] + p.z])
                .collect()
        };
        let (mut was, mut now) = (Vec::new(), Vec::new());
        for t in &sc.things {
            if &t.name == name && t.looked && t.shown {
                was.extend(at(&old, t.at));
                now.extend(at(&new, t.at));
            }
        }
        let built = |water: bool| -> Vec<[f32; 4]> {
            self.built
                .iter()
                .filter(|p| water || !rr_play::built::is_water(p))
                .flat_map(|p| p.rects_among(&self.built))
                .chain(now.iter().copied())
                .collect()
        };
        let (still_w, still_h) = (built(true), built(false));
        let mut opened = 0;
        for r in &was {
            if let Some(g) = self.walkers.ground_mut() {
                opened += g.reopen([r[0], r[1]], [r[2], r[3]], &self.built_open.0, &still_w);
            }
            if let Some((_, ground, _)) = &mut self.hero {
                opened += ground.reopen([r[0], r[1]], [r[2], r[3]], &self.built_open.1, &still_h);
            }
        }
        if !now.is_empty() {
            self.walkers.block(&now);
            if let Some((_, ground, _)) = &mut self.hero {
                for r in &now {
                    ground.block([r[0], r[1]], [r[2], r[3]]);
                }
            }
        }
        log(&format!("rr-resolid {name} opened={opened}"));
    }

    /// One frame. `shown` is the time the browser gives the frame (when the screen shows it): it
    /// goes on evenly from picture to picture, where the clock read here is early or late by
    /// however busy the page was, and things moved by it shake.
    fn frame(&mut self, shown: f64) {
        let now_ms = shown.max(self.last);
        let paused = rr_play::paused();
        // Paused, time stands still (the picture is still drawn), unless the page asks for one
        // frame (the debugger's "one frame"): then a sixtieth of a second goes by.
        let stepping = paused && rr_play::debug::step_asked();
        let paused = paused && !stepping;
        let dt = if stepping {
            1.0 / 60.0
        } else if paused {
            0.0
        } else {
            ((now_ms - self.last) / 1000.0) as f32
        };
        if !paused {
            self.ticks += 1;
        }
        self.last = now_ms;
        self.prof.start(now());
        self.move_looks(dt);
        self.walkers
            .update((((now_ms - self.start) / 1000.0) as f32).max(0.0), dt);
        self.prof.lap(Stage::Walkers, now());
        let mut hero_guest = None;
        // A built wall the car broke: which, where, how fast the car went.
        let mut broke = None;
        if let Some(s) = &mut self.streak {
            s.2 -= dt;
            if s.2 <= 0.0 {
                self.streak = None;
            }
        }
        if let Some((hero, ground, _)) = &mut self.hero {
            self.walkers.places(&mut self.others);
            // While knocked down it takes no orders (they are read all the same, so none wait).
            let input = rr_play::Input::read();
            let input = if self.stumble.down() || paused {
                rr_play::Input::default()
            } else {
                input
            };
            // Into a car or the helicopter, or out of it (E); in one, it goes as the character
            // is told.
            let near_car = self
                .traffic
                .as_ref()
                .and_then(|(t, _)| t.nearest(hero.pos, rr_play::traffic::REACH));
            let near_heli = !self.flying
                && self
                    .heli
                    .as_ref()
                    .is_some_and(|(h, ..)| h.near(hero.pos, ground));
            // A drift game: the character starts in its drift car.
            if !self.drifting
                && self.script.as_ref().is_some_and(|s| s.0.drift)
                && let Some((t, _)) = &mut self.traffic
            {
                self.drifting = true;
                if let Some(i) = t.drift_car(hero.pos) {
                    t.take(i);
                    self.driving = Some(i);
                    log(&format!("rr-drift {:.1?}", t.cars[i].pos));
                }
            }
            let up = !self.stumble.down();
            let state = match (self.driving, self.flying, near_heli, near_car) {
                (Some(_), ..) => 2,
                (_, true, ..) => 4,
                (None, false, true, _) if up => 3,
                (None, false, false, Some(_)) if up => 1,
                _ => 0,
            };
            if rr_play::car_asked(state) && !paused {
                match state {
                    4 => {
                        if let Some((h, ..)) = &mut self.heli
                            && let Some(p) = h.get_out(ground)
                        {
                            hero.pos = p;
                            h.manned = false;
                            self.flying = false;
                            self.hero_was = None;
                            log("rr-fly out");
                        }
                    }
                    3 => {
                        if let Some((h, ..)) = &mut self.heli {
                            h.manned = true;
                            self.flying = true;
                            self.swing = None;
                            log("rr-fly in");
                        }
                    }
                    _ => {
                        if let Some((t, _)) = &mut self.traffic {
                            match self.driving {
                                Some(i) => {
                                    if let Some(p) = t.get_out(i, ground) {
                                        hero.pos = p;
                                        self.driving = None;
                                        self.hero_was = None;
                                        log("rr-drive out");
                                    }
                                }
                                None => {
                                    if let (1, Some(i)) = (state, near_car) {
                                        t.take(i);
                                        self.driving = Some(i);
                                        self.swing = None;
                                        log("rr-drive in");
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // The helicopter: its rotor turns down when left; flown, it carries the character.
            if let Some((h, ..)) = &mut self.heli {
                let bumped = if self.flying {
                    h.step(
                        dt,
                        input.ahead,
                        input.right,
                        rr_play::lift(),
                        input.run,
                        ground,
                    )
                } else {
                    h.step(dt, 0.0, 0.0, 0.0, false, ground)
                };
                if self.flying {
                    (hero.pos, hero.y, hero.yaw) = (h.pos, h.y, h.yaw);
                    if bumped > 3.0
                        && let Some(a) = &mut self.audio
                    {
                        a.thud(0.0, (bumped / 10.0).min(1.0));
                    }
                }
            }
            if self.flying {
                // Up there the crowd does not make way, nor do chasers come after it.
                self.hero_draw = Mat4::IDENTITY;
                self.hero_was = Some(hero.pos);
            } else if let (Some(i), Some((t, _))) = (self.driving, &mut self.traffic) {
                let (gas, steer) = rr_play::traffic::whole(input.ahead, input.right);
                let before = t.cars[i].ride.vel;
                if let Some(d) = &mut t.cars[i].ride.drift {
                    d.handbrake = rr_play::lift() > 0.0;
                }
                let bumped = t.drive(i, dt, gas, steer, input.run, ground);
                if t.cars[i].ride.drift.is_some() {
                    self.debris.0.tyres(&t.cars[i], dt);
                }
                // Into a barrel, hard enough: it goes up.
                if bumped.max(t.cars[i].speed.abs()) >= rr_play::barrels::CAR_SETS_OFF {
                    for b in rr_play::barrels::by_car(&self.built, &t.cars[i]) {
                        self.fuses.light(b, rr_play::barrels::CAR_FUSE);
                    }
                }
                // Hard into a wall built in the editor: it breaks through.
                if bumped > WALL_BREAKS {
                    let c = &t.cars[i];
                    let (s, co) = c.yaw.sin_cos();
                    let reach = rr_play::traffic::LENGTH / 2.0 + 0.5;
                    let front = [c.pos[0] + s * reach, c.pos[1] + co * reach];
                    if let Some(k) = self
                        .built
                        .iter()
                        .position(|p| p.wall_gap(front).is_some_and(|g| g < 0.6))
                    {
                        t.cars[i].ride.vel = [before[0] * 0.55, before[1] * 0.55];
                        broke = Some((k, front, before));
                    }
                }
                // What it breaks: lamps in its way, its own paint and lights in a crash.
                let began = t.cars[i].ride.rolling() && !self.rolled.0;
                let (knocked, crashed) = rr_play::debris::car_breaks(
                    &mut t.cars[i],
                    self.lamps.as_mut().map(|l| &mut l.0),
                    &mut self.debris.0,
                    bumped,
                    began,
                );
                if knocked > 0 || crashed {
                    log(&format!("rr-smash {knocked} {}", u8::from(crashed)));
                    self.walkers.noise(t.cars[i].pos, rr_play::CRASH_HEARD);
                    if let Some(a) = &mut self.audio {
                        let c = &t.cars[i];
                        a.smash(
                            [c.pos[0], c.y + 0.7, c.pos[1]],
                            if crashed { 1.0 } else { 0.6 },
                            false,
                        );
                    }
                }
                let c = &t.cars[i];
                // Tyres squeal in a slide; rolling over and landing on the roof are heard (and
                // told, for tests).
                let r = c.ride;
                if let Some(a) = &mut self.audio {
                    a.engine(!r.wrecked, c.speed, gas.max(0.0));
                }
                self.squeal -= dt;
                if self.squeal <= 0.0 && !r.air && !r.wrecked && (r.slide > 2.5 || r.rolling()) {
                    self.squeal = 0.18;
                    if let Some(a) = &mut self.audio {
                        a.screech(
                            [c.pos[0], c.y + 0.3, c.pos[1]],
                            (r.slide / 8.0).clamp(0.3, 1.0),
                        );
                    }
                }
                if r.rolling() != self.rolled.0 {
                    self.rolled.0 = r.rolling();
                    if r.rolling() {
                        log("rr-roll");
                        if let Some(a) = &mut self.audio {
                            a.thud(0.0, 1.0);
                        }
                    }
                }
                // Where it is and how it goes, for tests: x, y, z, speed, slide, roll, on its roof.
                if let Some(w) = web_sys::window() {
                    let at = [c.pos[0], c.y, c.pos[1], c.speed, r.slide, r.roll];
                    let mut v: Vec<f64> = at.iter().map(|&x| f64::from(x)).collect();
                    v.push(f64::from(u8::from(r.wrecked)));
                    // A drift car: this slide's points, its multiplier, slides lost (for the page).
                    if let Some(d) = r.drift {
                        v.extend([d.points, d.times(), d.lost as f32].map(f64::from));
                    }
                    let _ = js_sys::Reflect::set(
                        &w,
                        &"RR_RIDE".into(),
                        &js_sys::Float64Array::from(&v[..]),
                    );
                }
                if r.wrecked != self.rolled.1 {
                    self.rolled.1 = r.wrecked;
                    if r.wrecked {
                        log("rr-wreck");
                    }
                }
                let vel = [c.yaw.sin() * c.speed, c.yaw.cos() * c.speed];
                (hero.pos, hero.y, hero.yaw) = (c.pos, c.y, c.yaw);
                // Whoever it runs into goes down, the harder the faster.
                let mut hits = 0;
                for (k, w) in self.others.iter().enumerate() {
                    if !self.walkers.is_down(k)
                        && !self.walkers.is_animal(k)
                        && let Some(way) = t.runs_over(i, *w)
                    {
                        self.walkers.throw(k, way, c.speed.abs());
                        hits += 1;
                        if let Some(a) = &mut self.audio {
                            a.bump([w[0], hero.y, w[1]], 1.0);
                        }
                    }
                }
                if hits > 0 {
                    log(&format!("rr-hit {hits}"));
                }
                self.knocked_now += hits;
                if bumped > 3.0
                    && let Some(a) = &mut self.audio
                {
                    a.thud(0.0, (bumped / 10.0).min(1.0));
                }
                self.hero_draw = Mat4::IDENTITY;
                self.hero_was = Some(hero.pos);
                hero_guest = Some((hero.pos, vel));
            } else {
                if input.act > 0
                    && let Some(name) = self.actions.get(input.act - 1)
                {
                    if let Some(a) = &mut self.audio {
                        a.action(name);
                    }
                    self.swing = rr_play::strike::blow(name).map(rr_play::strike::Swing::new);
                }
                if let Some((k, stay)) = self.react.take() {
                    hero.react(k, stay);
                }
                hero.update(dt, &input, ground, &self.others);
                // An action lands: the walkers in front of the character, within reach, go down.
                if let Some(s) = &mut self.swing
                    && s.lands(dt)
                {
                    let blow = s.blow;
                    // Animals are never struck: they keep out of the way.
                    let targets: Vec<[f32; 2]> = self
                        .others
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            // Nor are those behind a house or a wall from a shot.
                            if self.walkers.is_animal(i)
                                || (blow.shot && !ground.sees(hero.pos, *p))
                            {
                                [f32::MAX; 2]
                            } else {
                                *p
                            }
                        })
                        .collect();
                    let hits = rr_play::strike::struck(hero.pos, hero.yaw, &blow, &targets);
                    // Balls and crates in front fly off (a kick sends a ball far).
                    if !blow.shot {
                        let kicked = self.debris.0.props.kick(
                            Vec3::new(hero.pos[0], hero.y, hero.pos[1]),
                            [hero.yaw.sin(), hero.yaw.cos()],
                            blow.reach,
                            blow.push * 3.5,
                        );
                        if kicked > 0 {
                            log(&format!("rr-kick props={kicked}"));
                        }
                    }
                    // A shot shows its streak, to whoever it hit or as far as it goes.
                    if blow.shot {
                        let from = Vec3::new(hero.pos[0], hero.y + 1.3, hero.pos[1]);
                        let to = match hits.first() {
                            Some(&(i, _)) => {
                                let w = self.others[i];
                                Vec3::new(w[0], hero.y + 1.2, w[1])
                            }
                            None => {
                                // As far as it goes: to the first wall in the way.
                                let far = [
                                    hero.pos[0] + hero.yaw.sin() * rr_play::strike::SHOT_REACH,
                                    hero.pos[1] + hero.yaw.cos() * rr_play::strike::SHOT_REACH,
                                ];
                                let end = ground.sight_to(hero.pos, far);
                                Vec3::new(end[0], from.y, end[1])
                            }
                        };
                        self.streak = Some((from, to, 0.18));
                        // A barrel in its way goes up (a little past where it stops: the barrel
                        // itself stops it).
                        let past = to + (to - from).with_y(0.0).normalize_or_zero() * 0.9;
                        if let Some(b) =
                            rr_play::barrels::shot(&self.built, [from.x, from.z], [past.x, past.z])
                        {
                            self.fuses.light(b, rr_play::barrels::SHOT_FUSE);
                        }
                        log(&format!("rr-shot {}", hits.len()));
                        // Heard far off: chasers come to look.
                        self.walkers.noise(hero.pos, rr_play::SHOT_HEARD);
                    }
                    for &(i, way) in &hits {
                        self.walkers.knock(i, way, blow.push);
                        if let Some(a) = &mut self.audio {
                            let w = self.others[i];
                            a.bump([w[0], hero.y, w[1]], 0.8);
                        }
                    }
                    if !hits.is_empty() {
                        log(&format!("rr-hit {}", hits.len()));
                    }
                    self.knocked_now += hits.len() as u32;
                    self.swing = None;
                }
                // It cannot pass through a walker; running into one knocks it down.
                let drawn_at = hero.pos;
                let hit = rr_play::stumble::keep_out(&mut hero.pos, &self.others, ground);
                let vel = match self.hero_was {
                    Some(p) if dt > 1e-4 => [(drawn_at[0] - p[0]) / dt, (drawn_at[1] - p[1]) / dt],
                    _ => [0.0; 2],
                };
                self.stumble.going(vel[0].hypot(vel[1]), dt);
                if hit.is_some() && self.stumble.knocked() {
                    self.stumble.fall(vel);
                    log(&format!("rr-fall speed={:.1}", vel[0].hypot(vel[1])));
                    if let Some(a) = &mut self.audio {
                        a.thud(0.0, 1.0);
                        a.thud(0.35, 0.8);
                    }
                }
                self.stumble.step(dt);
                // The body is drawn where it ended up, tipped over if it is down.
                let feet = Vec3::new(drawn_at[0], hero.y, drawn_at[1]);
                let moved = Vec3::new(hero.pos[0] - drawn_at[0], 0.0, hero.pos[1] - drawn_at[1]);
                // In deep water it swims: lying forward in the water.
                let swim = rr_play::built::swim_tilt(
                    feet,
                    hero.yaw,
                    rr_play::built::water_depth(&self.built, hero.pos[0], hero.pos[1]),
                );
                self.hero_draw = Mat4::from_translation(moved) * swim * self.stumble.tilt(feet);
                // Cars: not through them, and one that cannot stop in time knocks it down.
                if let Some((t, _)) = &self.traffic {
                    t.push_out(&mut hero.pos);
                    if let Some(way) = t.hits(drawn_at)
                        && !self.stumble.down()
                    {
                        self.stumble.fall(way);
                        if let Some(a) = &mut self.audio {
                            a.thud(0.0, 1.0);
                            a.thud(0.3, 0.9);
                        }
                    }
                }
                // The crowd makes way for the character (from the next step on).
                self.hero_was = Some(hero.pos);
                hero_guest = Some((hero.pos, vel));
            }
        }
        if let Some((k, at, vel)) = broke {
            let y = self.built.get(k).map_or(0.0, |p| p.a.y + 1.0);
            self.break_wall(k, at, vel);
            self.walkers.noise(at, rr_play::CRASH_HEARD);
            if let Some(a) = &mut self.audio {
                a.smash([at[0], y, at[1]], 1.0, false);
            }
        }
        // Out of a car its engine dies away.
        if self.driving.is_none()
            && let Some(a) = &mut self.audio
        {
            a.engine(false, 0.0, 0.0);
        }
        // Chasers call out when they see the character ("hey!") or come to look ("hm?"), from
        // where they are, muffled through a wall.
        let alerts = self.walkers.alerts();
        if let (Some(a), Some((hero, ground, _))) = (&mut self.audio, &self.hero) {
            for (i, &(now, at)) in alerts.iter().enumerate() {
                let was = self.alerted.get(i).copied().unwrap_or(0);
                if now > was {
                    let muffled = !ground.sees(hero.pos, [at[0], at[2]]);
                    a.cry(at, now == 2, muffled);
                    log(&format!("rr-cry {now} {}", u8::from(muffled)));
                }
            }
        }
        self.alerted = alerts.iter().map(|a| a.0).collect();
        // Running feet and a car's engine are heard by chasers near (now and then).
        if let Some((hero, ..)) = &self.hero {
            let (last, wait) = &mut self.noise_at;
            let speed = last.map_or(0.0, |p: [f32; 2]| {
                (hero.pos[0] - p[0]).hypot(hero.pos[1] - p[1]) / dt.max(1e-3)
            });
            *last = Some(hero.pos);
            *wait -= dt;
            if *wait <= 0.0 {
                *wait = 0.4;
                let reach = match (self.driving, self.flying) {
                    (_, true) => 0.0,
                    (Some(_), _) if speed > 3.0 => rr_play::ENGINE_HEARD,
                    (None, _) if speed > rr_play::RUN_HEARD => rr_play::STEPS_HEARD,
                    _ => 0.0,
                };
                if reach > 0.0 {
                    self.walkers.noise(hero.pos, reach);
                }
            }
        }
        self.prof.lap(Stage::Hero, now());
        // Hurt cars smoke, burn and blow up: an explosion throws people near it, knocks the
        // character down, and is heard far.
        let blew = match &mut self.traffic {
            Some((t, _)) => rr_play::debris::burning(t, &mut self.debris.0, self.driving, dt),
            None => Vec::new(),
        };
        let mut blew: Vec<(Vec3, f32)> = blew.into_iter().map(|at| (at, 0.0)).collect();
        // What the rules blow up, and the cars running into barrels.
        if let Some((sc, ..)) = &mut self.script {
            blew.extend(sc.blasts().into_iter().map(|at| (at + Vec3::Y * 0.6, 2.5)));
        }
        if let Some((t, _)) = &self.traffic {
            for b in rr_play::barrels::run_into(&self.built, t) {
                self.fuses.light(b, rr_play::barrels::CAR_FUSE);
            }
        }
        for (at, size) in blew {
            self.blast(at, size);
        }
        // Barrels whose fuse has burnt down go up, perhaps lighting more.
        for at in self.fuses.step(dt) {
            self.barrel_up(at);
        }
        // Broken bits fly and settle; lamps knocked over fall.
        self.debris.0.step(dt, self.walkers.ground());
        if let Some((l, ..)) = &mut self.lamps {
            l.step(dt);
        }
        self.prof.lap(Stage::Effects, now());
        // The cars drive, stopping for the people (and the character) in their way; the walkers
        // make way for the character and the cars.
        if let Some((t, _)) = &mut self.traffic {
            if self.hero.is_none() {
                self.walkers.places(&mut self.others);
            }
            let mut people = self.others.clone();
            people.extend(hero_guest.map(|g| g.0));
            t.step(dt, &people);
        }
        let cars: Vec<([f32; 2], [f32; 2])> =
            self.traffic.iter().flat_map(|(t, _)| t.moving()).collect();
        // Balls and crates: shoved by the character and the cars, knocking walkers over.
        let props = &self.debris.0.props;
        if !(props.all.is_empty() && props.doors.is_empty() && props.chains.is_empty()) {
            let y = self.hero.as_ref().map_or(0.0, |(h, ..)| h.y);
            let wide = if self.driving.is_some() { 1.5 } else { 0.35 };
            let mut pushers: Vec<rr_play::props::Pusher> = hero_guest
                .iter()
                .map(|(p, v)| rr_play::props::Pusher {
                    at: Vec3::new(p[0], y, p[1]),
                    vel: Vec3::new(v[0], 0.0, v[1]),
                    radius: wide,
                })
                .collect();
            pushers.extend(cars.iter().map(|(p, v)| {
                let g = self
                    .walkers
                    .ground()
                    .and_then(|g| g.height_at(*p))
                    .unwrap_or(y);
                rr_play::props::Pusher {
                    at: Vec3::new(p[0], g, p[1]),
                    vel: Vec3::new(v[0], 0.0, v[1]),
                    radius: 1.5,
                }
            }));
            let mut hits = Vec::new();
            let walkers: Vec<[f32; 2]> = self
                .others
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if self.walkers.is_down(i) || self.walkers.is_animal(i) {
                        [f32::MAX; 2]
                    } else {
                        *p
                    }
                })
                .collect();
            self.debris
                .0
                .props
                .step(dt, self.walkers.ground(), &pushers, &walkers, &mut hits);
            for (k, way, speed) in hits {
                self.walkers.throw(k, way, speed);
                self.knocked_now += 1;
            }
            // Where they are (x, y, z each), for tests and the debug panel.
            if let Some(w) = web_sys::window() {
                let at: Vec<f32> = self
                    .debris
                    .0
                    .props
                    .all
                    .iter()
                    .flat_map(|p| p.pos.to_array())
                    .collect();
                let _ = js_sys::Reflect::set(
                    &w,
                    &"RR_PROPS".into(),
                    &js_sys::Float32Array::from(&at[..]),
                );
                // And how far each door is open, then where each chain's weight is.
                let props = &self.debris.0.props;
                let joints: Vec<f32> = props
                    .doors
                    .iter()
                    .map(|d| d.open)
                    .chain(props.chains.iter().flat_map(|c| c.end().to_array()))
                    .collect();
                let _ = js_sys::Reflect::set(
                    &w,
                    &"RR_JOINTS".into(),
                    &js_sys::Float32Array::from(&joints[..]),
                );
            }
        }
        // Chasers come after the character while the game is on.
        let on = self
            .game
            .as_ref()
            .is_none_or(|g| g.0.state == rr_play::rules::State::Playing);
        // Crouching (çömel), it is hidden from the chasers.
        let hiding = self
            .hero
            .as_ref()
            .is_some_and(|(h, ..)| doing(h, &self.actions, "çömel"));
        self.walkers
            .prey(hero_guest.map(|g| g.0).filter(|_| on && !hiding));
        self.walkers.guests(hero_guest.into_iter().chain(cars));
        self.prof.lap(Stage::Cars, now());
        // Built pieces first: they set the balls and crates afresh, before the rules add theirs.
        self.read_built();
        for a in std::mem::take(&mut self.props_wait) {
            self.debris.0.props.add(&a.piece());
        }
        self.save_and_load();
        self.play_rules(dt);
        self.block_solids();
        self.debug_view();
        self.prof.lap(Stage::Rules, now());
        if let Some((hero, ground, parts)) = &self.hero {
            // On foot (not down, not swimming) its feet go onto sloping ground.
            let on_foot = !self.stumble.down()
                && rr_play::built::water_depth(&self.built, hero.pos[0], hero.pos[1]) < 0.3;
            let ahead = Vec3::new(hero.yaw.sin(), 0.0, hero.yaw.cos());
            let (legs, nodes, drawn) = &mut self.hero_legs;
            rr_play::feet::character(
                legs,
                *nodes,
                |n| hero.node(n),
                self.hero_draw,
                on_foot.then_some((hero.y, ahead, ground)),
                HERO_FEET_MOST,
                drawn,
            );
            for (part, buf) in parts {
                // In a car it is not seen.
                let m = match (self.driving, self.flying) {
                    (None, false) => drawn
                        .get(part.node)
                        .copied()
                        .unwrap_or_else(|| self.hero_draw * hero.node(part.node)),
                    _ => Mat4::from_scale(Vec3::ZERO),
                }
                .to_cols_array();
                self.queue.write_buffer(buf, 0, bytemuck::cast_slice(&m));
            }
        }
        let mut mats = Vec::new();
        // Marks over the chasers' heads, where they stand now.
        if let Some(m) = &self.marks {
            self.walkers.marks((now() / 1000.0) as f32, &mut mats);
            mats.truncate(self.mark_cap * rr_play::MARK_PARTS * 16);
            // A shot's streak, as long as it shows.
            if let Some((from, to, _)) = self.streak {
                mats.extend(rr_play::strike::streak(from, to));
            }
            self.mark_count = mats.len() / 16;
            if !mats.is_empty() {
                self.queue
                    .write_buffer(&m.inst, 0, bytemuck::cast_slice(&mats));
            }
        }
        for (part, buf) in self.parts.iter().zip(&self.inst) {
            mats.clear();
            self.walkers.instances(part.node, &mut mats);
            self.queue.write_buffer(buf, 0, bytemuck::cast_slice(&mats));
        }
        if let Some((h, body, _, rotor, _)) = &self.heli {
            for (e, m) in [(body, h.body()), (rotor, h.rotor())] {
                self.queue
                    .write_buffer(&e.inst, 0, bytemuck::cast_slice(&m));
            }
        }
        if let Some((t, meshes)) = &self.traffic {
            for (paint, (mesh, _)) in meshes.iter().enumerate() {
                mats.clear();
                t.instances(paint, &mut mats);
                if !mats.is_empty() {
                    self.queue
                        .write_buffer(&mesh.inst, 0, bytemuck::cast_slice(&mats));
                }
            }
        }
        for (kind, (mesh, _)) in self.debris.1.iter().enumerate() {
            mats.clear();
            self.debris.0.instances(kind, &mut mats);
            if !mats.is_empty() {
                self.queue
                    .write_buffer(&mesh.inst, 0, bytemuck::cast_slice(&mats));
            }
        }
        // Lamps knocked over move as they fall.
        if let Some((lamps, mesh, _)) = &self.lamps
            && lamps.any_down()
        {
            mats.clear();
            lamps.instances(&mut mats);
            self.queue
                .write_buffer(&mesh.inst, 0, bytemuck::cast_slice(&mats));
        }
        self.prof.lap(Stage::Upload, now());
        #[cfg(feature = "physics")]
        if let Some(b) = &mut self.boxes {
            b.world.advance(dt);
            b.world.box_poses(&mut b.poses);
            let mats: Vec<[f32; 16]> = b
                .poses
                .iter()
                .map(|(t, r)| {
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(b.size),
                        Quat::from_array(*r),
                        Vec3::from(*t),
                    )
                    .to_cols_array()
                })
                .collect();
            self.queue
                .write_buffer(&b.inst, 0, bytemuck::cast_slice(&mats));
        }
        #[cfg(not(feature = "physics"))]
        let _ = dt;
        use rr_play::light;
        let aspect = self.config.width as f32 / self.config.height as f32;
        let page = rr_play::edit::page_camera();
        let ((eye, at), close) = match (self.eye, &self.hero) {
            (_, Some((hero, ..))) => (
                match (&self.heli, self.flying) {
                    (Some((h, ..)), true) => h.camera(),
                    _ => self
                        .driving
                        .and_then(|i| self.traffic.as_ref()?.0.camera(i))
                        .unwrap_or_else(|| hero.camera()),
                },
                true,
            ),
            // The editor moves and zooms the view.
            _ if page.is_some() => (page.unwrap_or_default(), false),
            (Some([eye, at]), _) if !self.near => ((eye, at), false),
            _ => match (self.near, self.walkers.first()) {
                // Following a walker: as near as it must be to keep trees and walls out of the way.
                (true, Some(f)) => (
                    self.follow
                        .camera(dt, f, self.walkers.ground(), &self.sky_bits),
                    true,
                ),
                (near, f) => (rr_play::camera(self.map_lo, self.map_hi, f, near), near),
            },
        };
        #[allow(deprecated)]
        let vp =
            Mat4::perspective_rh(0.8, aspect, 1.0, 2000.0) * Mat4::look_at_rh(eye, at, Vec3::Y);
        let (centre, half) = light::shadow_area(self.map_lo, self.map_hi, close.then_some(at));
        let reach = self.map_hi.y - self.map_lo.y + 20.0;
        let light_vp = light::shadow_matrix(centre, half, reach, false);
        // Following the character: a finer shadow map near the camera too.
        let near_vp = (close && self.shadows && self.near_shadows).then(|| {
            let (c, h) = light::near_shadow_area(eye, at);
            light::shadow_matrix(c, h, reach, false)
        });
        self.prof.lap(Stage::Physics, now());
        self.hear(eye, at);
        self.prof.lap(Stage::Sound, now());
        let [sun_runs, eye_runs] = &mut self.runs;
        self.pieces
            .seen(Some(&rr_play::View::of(light_vp)), sun_runs);
        self.pieces.seen(Some(&rr_play::View::of(vp)), eye_runs);
        // What is out of view is left undrawn (and unposed, if also out of earshot) next frame.
        self.walkers.look(vp, eye, rr_play::sound::ear(eye, at));
        // The page's editor: where the camera looks, and the ground under a tap.
        rr_play::edit::serve_page(vp, eye, self.walkers.ground(), (self.map_lo, self.map_hi));
        self.burn(dt, at);
        self.move_effects(dt, at, eye);
        self.prof.lap(Stage::Rules, now());
        let mut g = Vec::with_capacity(72);
        g.extend(vp.to_cols_array());
        g.extend(light_vp.to_cols_array());
        g.extend(vp.inverse().to_cols_array());
        let sun = light::sun();
        let look = light::Sky::of(self.effects.weather(), self.night);
        g.extend([sun.x, sun.y, sun.z, look.glow]);
        g.extend([
            eye.x,
            eye.y,
            eye.z,
            light::fog_density(self.map_lo, self.map_hi) + look.mist,
        ]);
        let v4 = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        g.extend(v4(look.top, 1.0 / light::SHADOW_SIZE as f32));
        g.extend(v4(look.horizon, if self.shadows { 1.0 } else { 0.0 }));
        g.extend(v4(look.ground, if self.detail { 1.0 } else { 0.0 }));
        // The clock (seconds) rides along, for water that moves.
        g.extend(v4(look.sun, ((now() / 1000.0) % 3600.0) as f32));
        g.extend(v4(
            rr_play::lamps::LIGHT,
            if self.night { 1.0 } else { 0.0 },
        ));
        g.extend([
            self.rain.clamp(0.0, 1.0),
            self.snow.clamp(0.0, 1.0),
            0.0,
            0.0,
        ]);
        match (&self.lamps, self.night) {
            (Some((lamps, ..)), true) => g.extend(lamps.nearest(at).as_flattened()),
            _ => g.extend([0.0; 48]),
        }
        g.extend(near_vp.unwrap_or(Mat4::IDENTITY).to_cols_array());
        g.extend([if near_vp.is_some() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&g));
        // The near shadow pass reads the same, with its own sun's view.
        if let Some(nv) = near_vp {
            g[16..32].copy_from_slice(&nv.to_cols_array());
            self.queue
                .write_buffer(&self.near_globals, 0, bytemuck::cast_slice(&g));
        }

        let out = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => return,
        };
        let view = out.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        // 1. The sun's view: depth only, into the shadow map (unless shadows are off).
        if self.shadows {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind, &[]);
            self.draw_scene(&mut pass, true);
        }
        // The finer map near the camera: the same, in the sun's nearer view.
        if near_vp.is_some() {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow, near"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_near,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind_near, &[]);
            self.draw_scene(&mut pass, true);
        }
        // 2. The picture: the scene, lit, shadowed and hazy; then the sky where nothing else is.
        //    With glow it goes off screen first.
        let picture = self.glow.as_ref().map_or(&view, |g| &g.scene);
        let mut attached = vec![Some(wgpu::RenderPassColorAttachment {
            view: self.msaa.as_ref().unwrap_or(picture),
            depth_slice: None,
            resolve_target: self.msaa.as_ref().map(|_| picture),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })];
        // How far ahead each pixel is, for the shade in corners (0 where nothing is drawn).
        if let Some((deep, many)) = self.glow.as_ref().and_then(|g| g.deep.as_ref()) {
            attached.push(Some(wgpu::RenderPassColorAttachment {
                view: many.as_ref().unwrap_or(deep),
                depth_slice: None,
                resolve_target: many.as_ref().map(|_| deep),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            }));
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &attached,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_pipeline(&self.pipeline);
            self.draw_scene(&mut pass, false);
            // The sky last, at the far end of the depth range: only where nothing else is.
            pass.set_pipeline(&self.sky);
            self.drew(1);
            pass.draw(0..3, 0..1);
        }
        // 3. After the picture: the glow over it, onto the screen.
        if let Some(g) = &self.glow {
            // How the camera moved since the last frame (nothing on the first).
            let reproj = self.last_vp.unwrap_or(vp) * vp.inverse();
            g.smear_frame(&self.queue, reproj, rr_play::light::BLUR_SHUTTER);
            g.finish(&mut enc, &view);
        }
        self.last_vp = Some(vp);
        self.queue.submit([enc.finish()]);
        self.queue.present(out);

        let ms = now();
        self.prof.lap(Stage::Draw, ms);
        let [d, t] = self.tally.take();
        self.prof.drew_all(d, t);
        if !self.ready {
            self.ready = true;
            self.since = ms;
            log(&format!("rr-ready walkers={}", self.walkers.count()));
            #[cfg(feature = "physics")]
            if let Some(b) = &self.boxes {
                log(&format!("rr-physics boxes={}", b.world.box_count()));
            }
            return;
        }
        self.frames += 1;
        if ms - self.since >= 1000.0 {
            log(&format!(
                "rr-fps {:.1}",
                self.frames as f64 * 1000.0 / (ms - self.since)
            ));
            self.report(self.frames as f64 * 1000.0 / (ms - self.since));
            if let Some(audio) = &mut self.audio {
                log(&format!(
                    "rr-sound steps={} bumps={} said={} playing={} clock={:.2}",
                    self.played[0],
                    self.played[1],
                    self.played[2],
                    audio.playing(),
                    audio.clock()
                ));
                self.played = [0; 3];
                let names = [
                    "hard", "stone", "grass", "earth", "snow", "wet", "water", "wood",
                ];
                let on: Vec<String> = names
                    .iter()
                    .zip(self.underfoot)
                    .filter(|(_, n)| *n > 0)
                    .map(|(k, n)| format!("{k}:{n}"))
                    .collect();
                log(&format!("rr-steps {}", on.join(" ")));
                self.underfoot = [0; 8];
            }
            #[cfg(feature = "physics")]
            if let Some(b) = &self.boxes {
                let ys = b.poses.iter().map(|p| p.0[1]);
                let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
                log(&format!(
                    "rr-boxes moving={} lowest={lo:.1} highest={hi:.1}",
                    b.world.awake()
                ));
            }
            self.frames = 0;
            self.since = ms;
        }
    }
}

/// What a footstep at `p` sounds of: the ground there (`land`, built water), and the weather on
/// it.
fn underfoot(
    land: &rr_play::blaze::Land,
    built: &[rr_play::built::Piece],
    rain: f32,
    snow: f32,
    p: [f32; 3],
) -> rr_audio::Ground {
    use rr_play::sound::Underfoot as U;
    match rr_play::sound::underfoot(land, built, [p[0], p[2]], rain, snow) {
        U::Hard => rr_audio::Ground::Hard,
        U::Stone => rr_audio::Ground::Stone,
        U::Grass => rr_audio::Ground::Grass,
        U::Earth => rr_audio::Ground::Earth,
        U::Snow => rr_audio::Ground::Snow,
        U::Wet => rr_audio::Ground::Wet,
        U::Water => rr_audio::Ground::Water,
        U::Wood => rr_audio::Ground::Wood,
    }
}

/// The requestAnimationFrame callback, kept alive by itself.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

#[wasm_bindgen(start)]
pub fn start() {
    // A crash says where and why in the console (rr-panic), not just "unreachable".
    std::panic::set_hook(Box::new(|p| log(&format!("rr-panic {p}"))));
    wasm_bindgen_futures::spawn_local(async {
        let app = match App::new().await {
            Ok(a) => Rc::new(RefCell::new(a)),
            Err(e) => {
                web_sys::console::error_1(&e);
                return;
            }
        };
        let f: FrameLoop = Rc::new(RefCell::new(None));
        let g = f.clone();
        *g.borrow_mut() = Some(Closure::new(move |shown: f64| {
            app.borrow_mut().frame(shown);
            request_frame(f.borrow().as_ref().unwrap());
        }));
        request_frame(g.borrow().as_ref().unwrap());
    });
}

fn request_frame(f: &Closure<dyn FnMut(f64)>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .unwrap();
}

/// Rules written by hand in the editor, checked as the game will read them: nothing when they
/// read, else what is wrong (the page shows it).
#[wasm_bindgen]
pub fn check_rules(text: &str) -> String {
    rr_play::script::Script::parse(text)
        .err()
        .unwrap_or_default()
}
