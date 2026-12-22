// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Tellforge trial player (measurement 3): the thin player drawing with WebGL2 directly instead of
//! through wgpu. Same files, same scene, same logs ("rr-ready", "rr-fps N"); only the drawing
//! layer differs, to measure what wgpu costs in the browser.

#[cfg(feature = "physics")]
use glam::Quat;
use glam::{Mat4, Vec3};
use rr_play::prof::Stage;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture,
    WebGlUniformLocation,
};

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
    /// Neon signs on the buildings (`rr_play::neon`).
    neon: bool,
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
fn smooth_asked(recipe: bool) -> bool {
    let hash = web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default();
    rr_play::light::smooth_asked(&hash, recipe)
}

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
            neon: get(&c, "neon").is_some_and(|v| v.is_truthy()),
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
        neon: false,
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

const VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos; layout(location=1) in vec3 normal; layout(location=2) in vec3 color;
layout(location=3) in mat4 model;
uniform mat4 view_proj, light_vp;
out vec3 v_normal; out vec3 v_color; out vec3 v_world; out vec4 v_light;
out float v_map; // 1 for the map itself (drawn unmoved), 0 for what moves
// What the map is made of (`rr_format::material`), riding in its normals' length (1 + material).
flat out float v_mat;
// A picture of a model's own (`textures`): where on it (u v) and which one (-1: none). A vertex
// coloured (u, v, -1 - which) is drawn from that picture.
out vec2 v_uv; flat out float v_tex;
// A walker's own colours, carried in its matrix's bottom row (x: a turn of strong colours round
// the colour wheel, y: how much lighter dark ones are); 0 0 for anything else.
vec3 recolour(vec3 c, vec2 look) {
    if (look == vec2(0.0)) return c;
    float hi = max(c.r, max(c.g, c.b)), lo = min(c.r, min(c.g, c.b));
    float strong = clamp((hi - lo) * 3.0 - 0.4, 0.0, 1.0);
    // Skin (`form::SKIN`) keeps its colour and gets a tone of its own, light to dark.
    if (c.r > 0.3 && c.g > c.r * 0.38 && c.g < c.r * 0.64 && c.b > c.g * 0.42 && c.b < c.g * 0.8)
        return c * mix(1.08, 0.3, pow(fract(look.x * 3.7 + look.y * 0.29 + 0.1), 1.6));
    float a = look.x * 6.2831853;
    vec3 k = vec3(0.57735027);
    vec3 turned = c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a));
    c = mix(c, max(turned, vec3(0.0)), strong);
    float lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
    return c * mix(1.0 + look.y, 1.0, clamp(lum * 6.0, 0.0, 1.0));
}
void main() {
    mat4 m = model;
    vec2 look = vec2(m[0][3], m[1][3]);
    m[0][3] = 0.0; m[1][3] = 0.0; m[2][3] = 0.0;
    v_map = (m[0] == vec4(1.0, 0.0, 0.0, 0.0) && m[3] == vec4(0.0, 0.0, 0.0, 1.0)) ? 1.0 : 0.0;
    vec4 w = m * vec4(pos, 1.0);
    gl_Position = view_proj * w;
    v_world = w.xyz;
    v_light = light_vp * w;
    v_normal = normalize((m * vec4(normal, 0.0)).xyz);
    v_mat = v_map > 0.5 ? max(floor(length(normal) - 0.5), 0.0) : 0.0;
    v_tex = -1.0; v_uv = vec2(0.0);
    vec3 own = color;
    if (color.b < -0.5) { v_uv = color.rg; v_tex = -color.b - 1.0; own = vec3(1.0); }
    v_color = recolour(own, look);
}"#;

const FS: &str = r#"#version 300 es
precision highp float;
precision highp sampler2DShadow;
uniform vec3 sun, sun_colour, eye, sky_top, sky_horizon, ground;
uniform float fog, texel, shadows;
uniform sampler2DShadow shadow_map, shadow_near;
// The finer shadow map near the camera: the sun's view of it, and whether it is in use.
uniform mat4 light_near;
uniform float near_on;
uniform highp sampler2DArray textures;
in vec3 v_normal; in vec3 v_color; in vec3 v_world; in vec4 v_light;
in vec2 v_uv; flat in float v_tex;
out vec4 o;

uniform float detail;
in float v_map;
// Surface detail without textures: value noise from where the point is in the world.
float hash3(vec3 p) {
    p = fract(p * 0.3183099 + 0.1) * 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float noise3(vec3 x) {
    vec3 i = floor(x), f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash3(i), hash3(i + vec3(1, 0, 0)), f.x),
                   mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x), f.y),
               mix(mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x),
                   mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}
// How much lighter or darker the map is here: broad patches on grass and earth, and a fine grain
// everywhere near the camera (fading out with distance, where it would only shimmer).
float surface(vec3 p, vec3 n, float far, vec3 col) {
    // Patches only on grass and earth (greener than blue, not red like a roof).
    float soil = clamp((col.g - col.b) * 8.0, 0.0, 1.0) * clamp(1.0 - (col.r - col.g) * 4.0, 0.0, 1.0);
    float broad = (noise3(p * vec3(0.12, 0.5, 0.12)) - 0.5) * 0.35 * soil * abs(n.y);
    float near = clamp(1.0 - far / 60.0, 0.0, 1.0);
    float fine = (noise3(p * 1.7) * 0.6 + noise3(p * 5.3) * 0.4 - 0.5) * 0.24 * near;
    return 1.0 + broad + fine;
}
flat in float v_mat;
// Patterns for what things are made of (`rr_format::material` on the map, or a built piece known
// by its own colour), in the world's own metres. `px` is how many metres one pixel covers here:
// a pattern finer than a few pixels fades out rather than shimmer.
float h21(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
// 1 on the lines at whole numbers of `x`, `w` wide (a share of the gap), 0 between them.
float groove(float x, float w) { return 1.0 - smoothstep(w * 0.5, w, abs(fract(x + 0.5) - 0.5)); }
float fade(float size, float px) { return clamp(1.0 - px * 3.0 / size, 0.0, 1.0); }
bool near_colour(vec3 c, vec3 k) { return all(lessThan(abs(c - k), vec3(0.003))); }
// The way along a wall (level, across its face) at `p`, for a face looking along `n`.
float along(vec3 p, vec3 n) { vec2 t = normalize(vec2(-n.z, n.x) + vec2(1e-5, 0.0)); return dot(p.xz, t); }
vec3 bricks(vec3 c, vec3 p, vec3 n, float px, float h, float l, float mortar, float vary) {
    float row = floor(p.y / h);
    float u = along(p, n) / l + 0.5 * mod(row, 2.0);
    float k = fade(h, px);
    float m = max(groove(p.y / h, 0.14), groove(u, 0.07));
    float own = (h21(vec2(floor(u), row)) - 0.5) * vary;
    return c * (1.0 + own * k) * mix(1.0, mortar, m * k);
}
vec3 asphalt(vec3 c, vec3 p, float px) {
    float k = fade(0.15, px);
    float grain = (noise3(p * 13.0) - 0.5) * 0.22 * k;
    float blot = (noise3(p * vec3(0.09, 0.0, 0.09)) - 0.5) * 0.2;
    // Short thin cracks, only here and there.
    float crack = (1.0 - smoothstep(0.004, 0.009, abs(noise3(p * vec3(1.6, 0.0, 1.6) + 7.0) - 0.5)))
        * smoothstep(0.62, 0.7, noise3(p * vec3(0.35, 0.0, 0.35) + 3.0));
    return c * (1.0 + grain + blot) * mix(1.0, 0.72, crack * fade(0.25, px));
}
// Paving laid in the editor: square slabs in rows, each its own shade, with darker joints.
vec3 paving(vec3 c, vec3 p, float px) {
    float k = fade(0.6, px);
    float row = floor(p.z / 0.6);
    float u = p.x / 0.6 + 0.5 * mod(row, 2.0);
    float own = (h21(vec2(floor(u), row)) - 0.5) * 0.14;
    float m = max(groove(p.z / 0.6, 0.06), groove(u, 0.06));
    return c * (1.0 + own * k + (noise3(p * 11.0) - 0.5) * 0.1 * fade(0.15, px)) * mix(1.0, 0.7, m * k);
}
// A wooden deck: boards 15 cm wide, ends here and there, each board its own shade, with grain.
vec3 planks(vec3 c, vec3 p, float px) {
    float k = fade(0.15, px);
    float row = floor(p.z / 0.15);
    float u = p.x / 2.0 + h21(vec2(row, 3.0));
    float own = (h21(vec2(floor(u), row)) - 0.5) * 0.25;
    float grain = (noise3(vec3(p.x * 1.5, 0.0, p.z * 40.0)) - 0.5) * 0.18 * fade(0.05, px);
    float m = max(groove(p.z / 0.15, 0.12), groove(u, 0.01));
    return c * (1.0 + own * k + grain) * mix(1.0, 0.55, m * k);
}
vec3 materials(vec3 c, vec3 own, vec3 p, vec3 n, float m, float px) {
    bool upright = abs(n.y) < 0.35;
    // Built pieces, by their colours (`rr_play::built`).
    if (m < 0.5) {
        if (near_colour(own, vec3(0.56, 0.54, 0.5)) && upright) return bricks(c, p, n, px, 0.12, 0.3, 0.72, 0.16);
        if (near_colour(own, vec3(0.2, 0.2, 0.22)) && n.y > 0.5) return asphalt(c, p, px);
        // Ground laid in the editor (`rr_play::built::COVERS`).
        if (n.y > 0.5 && near_colour(own, vec3(0.6, 0.58, 0.55))) return paving(c, p, px);
        if (n.y > 0.5 && near_colour(own, vec3(0.5, 0.33, 0.19))) return planks(c, p, px);
        if (near_colour(own, vec3(0.34, 0.53, 0.22)) || near_colour(own, vec3(0.42, 0.32, 0.21)) || near_colour(own, vec3(0.8, 0.72, 0.5))) m = 1.0;
        else if (near_colour(own, vec3(0.82, 0.66, 0.48))) m = 3.0;
        else return c;
    }
    if (m < 1.5) { // ground: grass blades or earth grains
        return c * (1.0 + (noise3(p * 9.0) - 0.5) * 0.18 * fade(0.2, px));
    }
    if (m < 2.5) return asphalt(c, p, px);
    if (m < 3.5) { // plaster: broad stains and a fine grain
        float stain = (noise3(p * vec3(0.6, 0.22, 0.6)) - 0.5) * 0.16;
        return c * (1.0 + stain + (noise3(p * 7.0) - 0.5) * 0.08 * fade(0.2, px));
    }
    if (m < 4.5) { // roof tiles in rows down the slope; gravel on a flat roof
        if (n.y > 0.97 || n.y < 0.15) return c * (1.0 + (noise3(p * 11.0) - 0.5) * 0.2 * fade(0.15, px));
        vec3 t = normalize(cross(vec3(0.0, 1.0, 0.0), n));
        float row = floor(p.y / 0.2);
        float u = dot(p, t) / 0.4 + 0.5 * mod(row, 2.0);
        float k = fade(0.2, px);
        float own = (h21(vec2(floor(u), row)) - 0.5) * 0.22;
        float edge = groove(p.y / 0.2, 0.22), side = groove(u, 0.08);
        return c * (1.0 + own * k) * mix(1.0, 0.62, edge * k) * mix(1.0, 0.8, side * k);
    }
    if (m < 5.5) return upright ? bricks(c, p, n, px, 0.3, 0.6, 0.82, 0.08) : c;
    if (m < 6.5) { // leaves: clumps of light and dark
        return c * (1.0 + (noise3(p * 2.4) - 0.5) * 0.45 + (noise3(p * 8.0) - 0.5) * 0.25 * fade(0.15, px));
    }
    if (m < 7.5) { // bark: streaks up the trunk
        return c * (1.0 + (noise3(vec3(p.x * 7.0, p.y * 0.7, p.z * 7.0)) - 0.5) * 0.4 * fade(0.1, px));
    }
    return c;
}
uniform vec4 lamps[12];
uniform vec3 lamp_colour;
// Neon signs near the camera (where, how strong) and their colours; and a driven car's headlights
// (between them, on or off; the way they point).
uniform vec4 neon[12];
uniform vec3 neon_colour[12];
uniform vec4 beam;
uniform vec3 beam_way;
uniform float clock; // seconds, for water that moves
// Water (its own colour, set in rr_play::built::WATER): little waves that move and catch the sun
// and the sky.
bool is_water(vec3 col) { return all(lessThan(abs(col - vec3(0.16, 0.36, 0.55)), vec3(0.004))); }
vec3 waves(vec3 p) {
    vec3 a = vec3(p.x * 0.35 + clock * 0.6, clock * 0.2, p.z * 0.35 - clock * 0.4);
    vec3 b = vec3(p.x * 1.1 - clock * 0.9, clock * 0.3, p.z * 1.3 + clock * 0.7);
    float dx = (noise3(a) - noise3(a + vec3(0.5, 0.0, 0.0))) * 0.9 + (noise3(b) - noise3(b + vec3(0.3, 0.0, 0.0))) * 0.4;
    float dz = (noise3(a) - noise3(a + vec3(0.0, 0.0, 0.5))) * 0.9 + (noise3(b) - noise3(b + vec3(0.0, 0.0, 0.3))) * 0.4;
    return normalize(vec3(dx, 1.0, dz));
}
uniform float night;
// How wet the streets are (the rain's strength, 0 without rain).
uniform float wet;
// How hard it snows (0 without snow): snow lies on what faces up.
uniform float snowy;
// Light from the nearest street lamps (none by day: their strengths are 0).
vec3 lamplight(vec3 n) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        vec4 L = lamps[i];
        if (L.w <= 0.0) continue;
        vec3 l = L.xyz - v_world;
        float r2 = dot(l, l);
        float fall = L.w * max(1.0 - r2 / 400.0, 0.0) / (1.0 + r2 * 0.05);
        sum += fall * (0.35 + 0.65 * max(dot(n, l * inversesqrt(r2)), 0.0));
    }
    return lamp_colour * sum * 2.2;
}
vec3 neonlight(vec3 n) {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        vec4 L = neon[i];
        if (L.w <= 0.0) continue;
        vec3 l = L.xyz - v_world;
        float r2 = dot(l, l);
        float fall = L.w * max(1.0 - r2 / 500.0, 0.0) / (1.0 + r2 * 0.09);
        sum += neon_colour[i] * fall * (0.4 + 0.6 * max(dot(n, l * inversesqrt(r2)), 0.0));
    }
    // (Right by a sign it stays a colour, not white.)
    sum *= 0.55;
    return sum / (1.0 + 1.1 * max(sum.r, max(sum.g, sum.b)));
}
// The headlights: two cones side by side, dipped to the road.
vec3 headlight(vec3 n) {
    if (beam.w <= 0.0) return vec3(0.0);
    vec3 right = normalize(vec3(-beam_way.z, 0.0, beam_way.x));
    float sum = 0.0;
    for (int i = 0; i < 2; i++) {
        vec3 l = beam.xyz + right * (i == 0 ? 0.57 : -0.57) - v_world;
        float r = max(length(l), 0.001);
        vec3 w = l / r;
        float cone = smoothstep(0.9, 0.985, dot(-w, beam_way));
        sum += cone * clamp(1.0 - r / 48.0, 0.0, 1.0) / (1.0 + r * r * 0.006) * (0.35 + 0.65 * max(dot(n, w), 0.0));
    }
    // (Bright on the road at a low look, not blinding on a wall.)
    return vec3(1.0, 0.93, 0.78) * 6.0 * sum / (1.0 + 5.5 * sum);
}
// All the lights of the night together, held below what turns a pale wall white.
vec3 nightlight(vec3 n) {
    vec3 c = lamplight(n) + neonlight(n) + headlight(n);
    float most = max(c.r, max(c.g, c.b));
    return most > 0.7 ? c * (0.7 + (most - 0.7) / (1.0 + 1.6 * (most - 0.7))) / most : c;
}
// A light seen in the wet road: a long streak under it, towards the eye.
vec3 streaks(vec3 to_eye, vec3 n, float rough) {
    vec3 r = reflect(-to_eye, n);
    vec2 flat_ = normalize(r.xz + vec2(1e-5));
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 24; i++) {
        vec4 L = i < 12 ? neon[i] : lamps[i - 12];
        if (L.w <= 0.0) continue;
        vec3 l = L.xyz - v_world;
        float far = max(length(l.xz), 0.1);
        float across = l.x * flat_.y - l.z * flat_.x;
        float ahead = dot(l.xz, flat_);
        if (ahead <= 0.0) continue;
        float up = (r.y / max(length(r.xz), 0.01)) * far - l.y;
        float wide = 0.5 + far * 0.035 * rough;
        float tall = 2.0 + far * 0.22 * rough;
        float k = L.w * exp(-across * across / (wide * wide) - up * up / (tall * tall));
        sum += (i < 12 ? neon_colour[i] : lamp_colour * 0.8) * k;
    }
    return sum;
}
// How much of the sun reaches this point: 0 in shadow, 1 in the light, soft at the edges. Near
// the camera from the finer map, blending into the other towards its edge.
float sunlit() {
    vec3 p = v_light.xyz / v_light.w * 0.5 + 0.5;
    if (shadows < 0.5 || p.z > 1.0 || p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0) return 1.0;
    // Four looks half a texel apart; each one is itself blended over four texels.
    float s = 0.0;
    for (int i = 0; i < 4; i++) {
        vec2 o = (vec2(i & 1, i >> 1) - 0.5) * texel;
        s += texture(shadow_map, vec3(p.xy + o, p.z - 0.0008));
    }
    s *= 0.25;
    vec4 ln = light_near * vec4(v_world, 1.0);
    vec3 q = ln.xyz / ln.w;
    float edge = max(abs(q.x), abs(q.y));
    if (near_on > 0.5 && edge < 0.95 && q.z < 1.0) {
        q = q * 0.5 + 0.5;
        float n = 0.0;
        for (int i = 0; i < 4; i++) {
            vec2 o = (vec2(i & 1, i >> 1) - 0.5) * texel;
            n += texture(shadow_near, vec3(q.xy + o, q.z - 0.0008));
        }
        s = mix(n * 0.25, s, smoothstep(0.75, 0.95, edge));
    }
    return s;
}
void main() {
    // How many metres a pixel covers here (worked out before anything branches).
    vec3 fw = fwidth(v_world);
    float px = max(fw.x, max(fw.y, fw.z));
    // The colour here: the vertex's own, or from the model's picture (sampled before any branch).
    vec3 pic = texture(textures, vec3(v_uv, max(v_tex, 0.0))).rgb;
    vec3 col = v_tex >= 0.0 ? pic : v_color;
    vec3 n = normalize(v_normal);
    bool water = is_water(col);
    if (water) n = waves(v_world);
    float d = max(dot(n, sun), 0.0);
    float lit = d > 0.0 ? sunlit() : 0.0;
    vec3 around = mix(ground, sky_top, n.y * 0.5 + 0.5) * 0.55;
    // In the shade the open sky lights a little more, bluer; and light bouncing off the sunlit
    // ground reaches what faces sideways or down.
    around *= mix(1.18, 1.0, d * lit);
    around += ground * sun_colour * max(sun.y, 0.0) * 0.32 * clamp(0.5 - n.y * 0.5, 0.0, 1.0);
    vec3 base = col;
    if (v_map > 0.5 && detail > 0.5) base *= surface(v_world, n, length(v_world - eye), col);
    if (detail > 0.5) base = materials(base, col, v_world, n, v_mat, px);
    // Snow lying on what faces up, by how hard it snows: patchy, and thinner on roads (cars).
    if (snowy > 0.0 && !water && n.y > 0.45) {
        bool on_road = v_mat == 2.0 || near_colour(col, vec3(0.2, 0.2, 0.22));
        float cover = snowy * smoothstep(0.45, 0.85, n.y) * (0.7 + 0.3 * noise3(v_world * 0.7));
        base = mix(base, vec3(0.9, 0.92, 0.96), clamp(cover * (on_road ? 0.5 : 0.95), 0.0, 1.0));
    }

    vec3 c = base * (around + 1.0 * d * lit * sun_colour + (night > 0.5 ? nightlight(n) : vec3(0.0)));
    vec3 to_eye = normalize(eye - v_world);
    // A soft sheen of the sun on everything.
    c += sun_colour * pow(max(dot(reflect(-sun, n), to_eye), 0.0), 20.0) * 0.05 * lit;
    // Wet streets in the rain: the ground and roads darker, with the sky and the sun in them, and
    // puddles that are almost mirrors.
    bool floor_like = n.y > 0.8 && (v_mat == 1.0 || v_mat == 2.0 || near_colour(col, vec3(0.2, 0.2, 0.22)));
    if (wet > 0.0 && floor_like && !water) {
        float puddle = smoothstep(0.56, 0.62, noise3(v_world * vec3(0.22, 0.0, 0.22)));
        float fres = pow(1.0 - max(dot(n, to_eye), 0.0), 4.0);
        float w = wet * (0.55 + 0.45 * puddle);
        c *= mix(1.0, 0.6, w);
        c = mix(c, sky_horizon * 0.75, w * (0.04 + 0.5 * fres) * (0.25 + 0.75 * puddle));
        c += sun_colour * pow(max(dot(reflect(-sun, n), to_eye), 0.0), 60.0) * w * lit * 0.8;
        if (night > 0.5) {
            // The road's grain breaks the streaks up a little; puddles hold them still.
            float grain = 0.6 + 0.8 * noise3(v_world * vec3(3.1, 0.0, 3.1));
            c += streaks(to_eye, n, mix(1.0, 0.5, puddle)) * w * (0.12 + 0.5 * fres) * mix(grain, 1.3, puddle);
        }
    }
    // Glass: the sky in it, more at a low look, and the sun's glint.
    if (v_mat > 7.5 && detail > 0.5) {
        vec3 to_eye = normalize(eye - v_world);
        float fres = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        c = mix(c, sky_horizon * 0.8, 0.12 + 0.45 * fres);
        c += sun_colour * pow(max(dot(reflect(-sun, n), to_eye), 0.0), 90.0) * lit * 1.5;
    }
    // Lit windows at night: some of them, each room its own light.
    float window = 0.0;
    if (v_mat > 7.5 && night > 0.5 && abs(n.y) < 0.35) {
        vec2 room = vec2(floor(along(v_world, n) / 3.2) + floor(dot(v_world, n) * 0.5) * 17.0, floor(v_world.y / 3.0));
        float who = h21(room);
        if (who < 0.42) {
            float tone = h21(room + 9.0);
            vec3 light = tone < 0.6 ? vec3(1.0, 0.74, 0.42) : tone < 0.88 ? vec3(0.85, 0.92, 1.0) : vec3(0.55, 0.75, 1.0);
            window = 0.35 + 0.65 * h21(room + 5.0);
            c += light * window * 0.75;
        }
    }
    // Colours above 1 glow (a lamp's head): at night drawn as they are, by day as pale glass.
    if (max(col.r, max(col.g, col.b)) > 1.0)
        c = night > 0.5 ? col * 0.5 : col * (0.35 * (around + d * lit * sun_colour) + 0.12);
    if (water) {
        // The sky in it (more at a low look), and the sun's glint.
        vec3 to_eye = normalize(eye - v_world);
        float fres = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        c = mix(c, sky_horizon * 0.9, 0.15 + 0.5 * fres);
        float glint = pow(max(dot(reflect(-sun, n), to_eye), 0.0), 160.0);
        c += sun_colour * glint * lit * 1.2;
    }
    float dist = length(v_world - eye) * fog;
    float haze = 1.0 - exp(-dist * dist);
    c = mix(c, sky_horizon, haze);
    // How much it glows (kept in alpha for the glow pass; the screen's own alpha is never
    // written): what is lit from within (a lamp at night, fire, a blast), a little by day, and
    // glints brighter than white. Less through the haze.
    float own = max(col.r, max(col.g, col.b)) > 1.0 ? (night > 0.5 ? 1.0 : 0.3) : 0.0;
    float shine = clamp((max(c.r, max(c.g, c.b)) - 0.9) * 2.0, 0.0, 1.0);
    float glows = max(max(own, shine), window * 0.35) * (1.0 - haze);
    // Model colours are linear; the screen wants sRGB (wgpu does this step by itself).
    o = vec4(mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)), glows);
}"#;

/// The sun's view, for the shadow map: depth only.
const SHADOW_VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos;
layout(location=3) in mat4 model;
uniform mat4 light_vp;
void main() {
    mat4 m = model;
    m[0][3] = 0.0; m[1][3] = 0.0; m[2][3] = 0.0;
    gl_Position = light_vp * m * vec4(pos, 1.0);
}"#;

const SHADOW_FS: &str = r#"#version 300 es
precision mediump float;
void main() {}"#;

/// A pit's lid: drawn right after the map with no colour, it marks the depth over the pit as far
/// away, so the pit drawn afterwards shows where the map's ground was.
const LID_VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos;
uniform mat4 view_proj;
void main() { gl_Position = view_proj * vec4(pos, 1.0); }"#;

const LID_FS: &str = r#"#version 300 es
precision mediump float;
void main() { gl_FragDepth = 1.0; }"#;

/// The sky: one triangle over the whole screen, from the horizon colour up to the top colour, with
/// a soft glow round the sun.
const SKY_VS: &str = r#"#version 300 es
uniform mat4 inv_vp;
uniform vec3 eye;
out vec3 v_dir;
void main() {
    vec2 c = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)) * 2.0 - 1.0;
    vec4 far = inv_vp * vec4(c, 1.0, 1.0);
    v_dir = far.xyz / far.w - eye;
    gl_Position = vec4(c, 1.0, 1.0);
}"#;

const SKY_FS: &str = r#"#version 300 es
precision highp float;
uniform vec3 sun, sky_top, sky_horizon;
uniform float glow;
in vec3 v_dir;
out vec4 o;
void main() {
    vec3 d = normalize(v_dir);
    vec3 c = mix(sky_horizon, sky_top, pow(clamp(d.y, 0.0, 1.0), 0.6));
    float disc = pow(max(dot(d, sun), 0.0), 300.0) * glow;
    c += vec3(1.0, 0.9, 0.7) * disc;
    // The sun itself glows (alpha, for the glow pass).
    o = vec4(mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)), clamp(disc * 1.5, 0.0, 1.0));
}"#;

/// Soft puffs of smoke: squares that face the camera, round and ragged, blended over the picture.
const PUFF_VS: &str = r#"#version 300 es
layout(location=0) in vec4 at; layout(location=1) in vec4 colour;
uniform mat4 view_proj;
uniform vec3 right, up;
out vec2 v_at; flat out vec4 v_colour; flat out float v_own;
void main() {
    vec2 c = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)) * 2.0 - 1.0;
    v_at = c; v_colour = colour; v_own = fract(at.x * 7.31 + at.z * 3.17);
    gl_Position = view_proj * vec4(at.xyz + (right * c.x + up * c.y) * at.w, 1.0);
}"#;

const PUFF_FS: &str = r#"#version 300 es
precision mediump float;
in vec2 v_at; flat in vec4 v_colour; flat in float v_own;
out vec4 o;
void main() {
    float a = atan(v_at.y, v_at.x);
    float edge = 0.86 + 0.08 * sin(a * 3.0 + v_own * 40.0) + 0.06 * sin(a * 7.0 - v_own * 60.0);
    float r = length(v_at) / edge;
    float k = 1.0 - smoothstep(0.15, 1.0, r);
    if (k <= 0.0) discard;
    // Lighter towards the top, so it is round.
    vec3 c = v_colour.rgb * (0.86 + 0.22 * v_at.y);
    o = vec4(mix(c * 12.92, 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)), k * v_colour.a);
}"#;

/// The passes after the picture is drawn: one triangle over the whole screen.
const FULL_VS: &str = r#"#version 300 es
out vec2 uv;
void main() {
    vec2 c = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    uv = c;
    gl_Position = vec4(c * 2.0 - 1.0, 0.0, 1.0);
}"#;

/// Glow, 1: what glows (colour times its alpha), a quarter as wide and high (16 pixels each,
/// four looks of four pixels blended).
const BRIGHT_FS: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D pic;
uniform vec2 texel;
in vec2 uv;
out vec4 o;
void main() {
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        vec4 s = texture(pic, uv + (vec2(i & 1, i >> 1) - 0.5) * 2.0 * texel);
        sum += s.rgb * s.a;
    }
    o = vec4(sum * 0.25, 1.0);
}"#;

/// Glow, 2: blurred one way (nine pixels in five looks, Gaussian), then the other.
const BLUR_FS: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D pic;
uniform vec2 step_;
in vec2 uv;
out vec4 o;
void main() {
    vec3 c = texture(pic, uv).rgb * 0.2270270270;
    c += (texture(pic, uv + step_ * 1.3846153846).rgb + texture(pic, uv - step_ * 1.3846153846).rgb) * 0.3162162162;
    c += (texture(pic, uv + step_ * 3.2307692308).rgb + texture(pic, uv - step_ * 3.2307692308).rgb) * 0.0702702703;
    o = vec4(c, 1.0);
}"#;

/// Shade in corners (ambient occlusion), half as wide and high: how shut in each pixel is by
/// what is round it, from the scene's depth (see `rr_play::light::crease`, which this follows).
const AO_FS: &str = r#"#version 300 es
precision highp float;
uniform highp sampler2D depth;
// Pixels a metre covers one metre from the camera; how far round it looks, metres; how far out
// it fades.
uniform float focal;
uniform vec2 reach, fade;
in vec2 uv;
out vec4 o;
const float NEAR = 1.0, FAR = 2000.0;
uniform float bias;
// Read at whole pixels, so the two either side are exactly opposite (on a plane they then match).
float lin(ivec2 at) {
    float d = texelFetch(depth, clamp(at, ivec2(0), textureSize(depth, 0) - 1), 0).r;
    if (d >= 1.0) return -1.0;
    float z = d * 2.0 - 1.0;
    return 2.0 * NEAR * FAR / (FAR + NEAR - z * (FAR - NEAR));
}
float crease(float c, float a, float b, float r) {
    if (a <= 0.0 || b <= 0.0 || max(abs(a - c), abs(b - c)) > 2.0 * r) return 0.0;
    float dip = (0.5 * (1.0 / a + 1.0 / b) - 1.0 / c) * c * c - bias * c;
    if (dip <= 0.0) return 0.0;
    float edge = clamp((dip - r) / r, 0.0, 1.0);
    return min(dip / (0.5 * r), 1.0) * (1.0 - edge * edge * (3.0 - 2.0 * edge));
}
void main() {
    ivec2 p = ivec2(uv * vec2(textureSize(depth, 0)));
    float c = lin(p);
    if (c <= 0.0 || c > fade.y) { o = vec4(1.0); return; }
    float shut = 0.0;
    // Each pixel of a 4 × 4 block looks its own way round (blurred together afterwards).
    int b = (p.x & 3) * 4 + (p.y & 3);
    float turn = float((b * 7) & 15) / 16.0;
    for (int k = 0; k < 2; k++) {
        float r = k == 0 ? reach.x : reach.y;
        float px = r * focal / c;
        for (int i = 0; i < 4; i++) {
            float t = (float(i) + 0.5 * float(k) + turn) * 0.7853982;
            ivec2 off = ivec2(round(vec2(cos(t), sin(t)) * max(px, 1.0)));
            shut += crease(c, lin(p + off), lin(p - off), r);
        }
    }
    float near = 1.0 - smoothstep(fade.x, fade.y, c);
    o = vec4(vec3(1.0 - shut / 8.0 * near), 1.0);
}"#;

/// After the picture: its corners shaded, the glow over it, onto the screen.
const COMPOSE_FS: &str = r#"#version 300 es
precision mediump float;
uniform sampler2D pic, glow, ao;
uniform highp sampler2D depth;
uniform float strength, shade;
// Motion blur (see `rr_play::light::smear`): the last frame's view times this one's inverse,
// how much of the movement smears (0: none), where it starts and is whole, how long at most.
uniform highp mat4 reproj;
uniform float smear_k, most;
uniform vec2 near_blur;
in vec2 uv;
out vec4 o;
void main() {
    vec4 p = texture(pic, uv);
    if (smear_k > 0.0) {
        float d = texture(depth, uv).r;
        vec3 ndc = vec3(uv * 2.0 - 1.0, d * 2.0 - 1.0);
        vec4 was = reproj * vec4(ndc, 1.0);
        vec2 v = (ndc.xy - was.xy / was.w) * 0.5 * smear_k;
        float ahead = d >= 1.0 ? 2000.0 : 2.0 * 2000.0 / (2001.0 - ndc.z * 1999.0);
        v *= smoothstep(near_blur.x, near_blur.y, ahead);
        float l = length(v);
        if (l > most) v *= most / l;
        if (l * float(textureSize(pic, 0).x) > 0.5) {
            vec3 sum = vec3(0.0);
            for (int i = 0; i < 8; i++) sum += texture(pic, uv + v * (float(i) / 7.0 - 0.5)).rgb;
            p.rgb = sum / 8.0;
        }
    }
    // Shade in corners, never on what glows (alpha), a little blurred (four looks).
    vec2 t = vec2(textureSize(ao, 0));
    float a = 0.0;
    for (int i = 0; i < 4; i++) a += texture(ao, uv + (vec2(i & 1, i >> 1) - 0.5) / t).r;
    vec3 c = p.rgb * mix(1.0, a * 0.25, shade * (1.0 - p.a));
    vec3 g = texture(glow, uv).rgb * strength;
    // Added, but kept from burning out: what is bright already gets less.
    o = vec4(c + g * (1.0 - c * 0.5), 1.0);
}"#;

/// Where a program's setting is.
fn uniform(gl: &GL, p: &WebGlProgram, name: &str) -> Result<WebGlUniformLocation, JsValue> {
    gl.get_uniform_location(p, name)
        .ok_or_else(|| JsValue::from_str(&format!("no {name}")))
}

/// A picture to draw into and read from: RGBA, 8 bits, blended when read.
fn picture(gl: &GL, w: i32, h: i32) -> Result<(WebGlFramebuffer, WebGlTexture), JsValue> {
    let tex = gl.create_texture().ok_or("no texture")?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::RGBA8, w, h);
    for (k, v) in [
        (GL::TEXTURE_MIN_FILTER, GL::LINEAR),
        (GL::TEXTURE_MAG_FILTER, GL::LINEAR),
        (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE),
        (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
    }
    let fbo = gl.create_framebuffer().ok_or("no framebuffer")?;
    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fbo));
    gl.framebuffer_texture_2d(
        GL::FRAMEBUFFER,
        GL::COLOR_ATTACHMENT0,
        GL::TEXTURE_2D,
        Some(&tex),
        0,
    );
    Ok((fbo, tex))
}

/// The pictures the scene goes through, as large as it is drawn: made anew when that changes.
struct Pictures {
    /// Where the scene is drawn (several samples a pixel when edges are smoothed).
    scene: WebGlFramebuffer,
    /// The scene's picture and depth (the samples blended into them first, when there are
    /// several).
    resolve: Option<WebGlFramebuffer>,
    pic: WebGlTexture,
    size: [i32; 2],
    /// Glow: two small pictures (a quarter as wide and high), blurred from one to the other.
    small: [(WebGlFramebuffer, WebGlTexture); 2],
    small_size: [i32; 2],
    /// Shade in corners: how shut in each pixel is, half as wide and high (blurred into the
    /// second picture and back, across and down).
    ao: [(WebGlFramebuffer, WebGlTexture); 2],
    ao_size: [i32; 2],
    depth: WebGlTexture,
    /// The samples' own storage.
    samples: Vec<web_sys::WebGlRenderbuffer>,
}

impl Pictures {
    fn new(gl: &GL, [w, h]: [i32; 2], samples: i32) -> Result<Pictures, JsValue> {
        let (resolve, pic) = picture(gl, w, h)?;
        // The depth, as a texture the shade in corners reads.
        let depth = gl.create_texture().ok_or("no texture")?;
        gl.bind_texture(GL::TEXTURE_2D, Some(&depth));
        gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::DEPTH_COMPONENT24, w, h);
        for (k, v) in [
            (GL::TEXTURE_MIN_FILTER, GL::NEAREST),
            (GL::TEXTURE_MAG_FILTER, GL::NEAREST),
            (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE),
            (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
        }
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&resolve));
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::TEXTURE_2D,
            Some(&depth),
            0,
        );
        let mut kept = Vec::new();
        let (scene, resolve) = if samples > 1 {
            let scene = gl.create_framebuffer().ok_or("no framebuffer")?;
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&scene));
            for (format, at) in [
                (GL::RGBA8, GL::COLOR_ATTACHMENT0),
                (GL::DEPTH_COMPONENT24, GL::DEPTH_ATTACHMENT),
            ] {
                let rb = gl.create_renderbuffer().ok_or("no renderbuffer")?;
                gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&rb));
                gl.renderbuffer_storage_multisample(GL::RENDERBUFFER, samples, format, w, h);
                gl.framebuffer_renderbuffer(GL::FRAMEBUFFER, at, GL::RENDERBUFFER, Some(&rb));
                kept.push(rb);
            }
            (scene, Some(resolve))
        } else {
            (resolve, None)
        };
        if gl.check_framebuffer_status(GL::FRAMEBUFFER) != GL::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(GL::FRAMEBUFFER, None);
            return Err("the picture cannot be drawn off screen".into());
        }
        let small_size = [(w / 4).max(1), (h / 4).max(1)];
        let small = [
            picture(gl, small_size[0], small_size[1])?,
            picture(gl, small_size[0], small_size[1])?,
        ];
        let ao_size = [(w / 2).max(1), (h / 2).max(1)];
        let ao = [
            picture(gl, ao_size[0], ao_size[1])?,
            picture(gl, ao_size[0], ao_size[1])?,
        ];
        // Until something is drawn into them, they add no glow and shade nothing.
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        for f in [&small[0].0, &small[1].0] {
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(f));
            gl.clear(GL::COLOR_BUFFER_BIT);
        }
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&ao[0].0));
        gl.clear_color(1.0, 1.0, 1.0, 1.0);
        gl.clear(GL::COLOR_BUFFER_BIT);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.bind_texture(GL::TEXTURE_2D, None);
        Ok(Pictures {
            scene,
            resolve,
            pic,
            size: [w, h],
            small,
            small_size,
            ao,
            ao_size,
            depth,
            samples: kept,
        })
    }

    fn free(self, gl: &GL) {
        gl.delete_framebuffer(Some(&self.scene));
        gl.delete_framebuffer(self.resolve.as_ref());
        gl.delete_texture(Some(&self.pic));
        gl.delete_texture(Some(&self.depth));
        for (f, t) in self.small.iter().chain(&self.ao) {
            gl.delete_framebuffer(Some(f));
            gl.delete_texture(Some(t));
        }
        for r in &self.samples {
            gl.delete_renderbuffer(Some(r));
        }
    }
}

/// After the picture is drawn (glow, shade in corners): the picture is drawn off screen, with its
/// depth; what glows in it is taken out small, blurred and laid back over it, and its corners
/// shaded, on the screen.
struct Post {
    at: Pictures,
    /// The most samples a pixel (0: edges are not smoothed).
    most: i32,
    glow: bool,
    bright: WebGlProgram,
    bright_texel: WebGlUniformLocation,
    blur: WebGlProgram,
    blur_step: WebGlUniformLocation,
    /// Shade in corners: its program, and how large a metre is in the picture.
    ao: Option<(WebGlProgram, WebGlUniformLocation)>,
    /// Whether corners are shaded just now (see `rr_play::pace`).
    corners: bool,
    compose: WebGlProgram,
    shade: WebGlUniformLocation,
    /// Motion blur: whether, and where its per-frame settings go.
    smear: bool,
    reproj: WebGlUniformLocation,
    smear_k: WebGlUniformLocation,
}

impl Post {
    fn new(
        gl: &GL,
        size: [i32; 2],
        smooth: bool,
        glow: bool,
        ao: bool,
        smear: bool,
    ) -> Result<Post, JsValue> {
        let most = if smooth {
            gl.get_parameter(GL::MAX_SAMPLES)?
                .as_f64()
                .unwrap_or(0.0)
                .min(4.0) as i32
        } else {
            0
        };
        let at = Pictures::new(gl, size, most)?;
        let bright = program(gl, FULL_VS, BRIGHT_FS)?;
        let blur = program(gl, FULL_VS, BLUR_FS)?;
        let compose = program(gl, FULL_VS, COMPOSE_FS)?;
        gl.use_program(Some(&compose));
        gl.uniform1i(Some(&uniform(gl, &compose, "pic")?), 0);
        gl.uniform1i(Some(&uniform(gl, &compose, "glow")?), 1);
        gl.uniform1i(Some(&uniform(gl, &compose, "ao")?), 2);
        gl.uniform1i(Some(&uniform(gl, &compose, "depth")?), 3);
        gl.uniform1f(
            Some(&uniform(gl, &compose, "most")?),
            rr_play::light::BLUR_MOST,
        );
        let [n0, n1] = rr_play::light::BLUR_NEAR;
        gl.uniform2f(Some(&uniform(gl, &compose, "near_blur")?), n0, n1);
        let reproj = uniform(gl, &compose, "reproj")?;
        let smear_k = uniform(gl, &compose, "smear_k")?;
        gl.uniform1f(Some(&smear_k), 0.0);
        let strength = if glow {
            rr_play::light::GLOW_STRENGTH
        } else {
            0.0
        };
        gl.uniform1f(Some(&uniform(gl, &compose, "strength")?), strength);
        let shade = uniform(gl, &compose, "shade")?;
        let ao = if ao {
            let prog = program(gl, FULL_VS, AO_FS)?;
            gl.use_program(Some(&prog));
            gl.uniform1f(Some(&uniform(gl, &prog, "bias")?), rr_play::light::AO_BIAS);
            let focal = uniform(gl, &prog, "focal")?;
            let [r0, r1] = rr_play::light::AO_REACH;
            gl.uniform2f(Some(&uniform(gl, &prog, "reach")?), r0, r1);
            let [f0, f1] = rr_play::light::AO_FADE;
            gl.uniform2f(Some(&uniform(gl, &prog, "fade")?), f0, f1);
            Some((prog, focal))
        } else {
            None
        };
        let p = Post {
            at,
            most,
            glow,
            bright_texel: uniform(gl, &bright, "texel")?,
            bright,
            blur_step: uniform(gl, &blur, "step_")?,
            blur,
            corners: ao.is_some(),
            ao,
            compose,
            shade,
            smear,
            reproj,
            smear_k,
        };
        p.tell_size(gl);
        Ok(p)
    }

    /// Tells the programs what depends on the picture's size.
    fn tell_size(&self, gl: &GL) {
        if let Some((prog, focal)) = &self.ao {
            gl.use_program(Some(prog));
            // The camera sees 0.8 rad from top to bottom.
            gl.uniform1f(Some(focal), self.at.size[1] as f32 * 0.5 / 0.4f32.tan());
        }
        gl.use_program(Some(&self.compose));
        let k = if self.corners {
            rr_play::light::AO_STRENGTH
        } else {
            0.0
        };
        gl.uniform1f(Some(&self.shade), k);
    }

    /// Draws at another size from now on, more or less plainly. The old pictures stay if the new
    /// ones cannot be made.
    fn refit(&mut self, gl: &GL, size: [i32; 2], level: rr_play::pace::Level) {
        let Ok(new) = Pictures::new(gl, size, level.samples.min(self.most)) else {
            return;
        };
        std::mem::replace(&mut self.at, new).free(gl);
        self.corners = self.ao.is_some() && level.corners;
        self.tell_size(gl);
    }

    /// After the scene is drawn into `scene`: its corners shaded, its glow, and smeared as the
    /// camera moved (`reproj`, the share of it `smear_k`), onto the screen.
    fn finish(&self, gl: &GL, reproj: Mat4, smear_k: f32) {
        let [w, h] = self.at.size;
        let [sw, sh] = self.at.small_size;
        if let Some(r) = &self.at.resolve {
            gl.bind_framebuffer(GL::READ_FRAMEBUFFER, Some(&self.at.scene));
            gl.bind_framebuffer(GL::DRAW_FRAMEBUFFER, Some(r));
            let what = GL::COLOR_BUFFER_BIT
                | if self.corners || self.smear {
                    GL::DEPTH_BUFFER_BIT
                } else {
                    0
                };
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, what, GL::NEAREST);
        }
        gl.disable(GL::DEPTH_TEST);
        gl.depth_mask(false);
        gl.active_texture(GL::TEXTURE0);
        // How shut in each pixel is.
        if let (Some((prog, _)), true) = (&self.ao, self.corners) {
            let [aw, ah] = self.at.ao_size;
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.at.ao[0].0));
            gl.viewport(0, 0, aw, ah);
            gl.use_program(Some(prog));
            gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.depth));
            gl.draw_arrays(GL::TRIANGLES, 0, 3);
            // Blurred across and down, so the ways each pixel looked blend into one shade.
            gl.use_program(Some(&self.blur));
            let pics = &self.at.ao;
            for (from, to, d) in [(0, 1, [1.0f32, 0.0]), (1, 0, [0.0, 1.0])] {
                gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&pics[to].0));
                gl.bind_texture(GL::TEXTURE_2D, Some(&pics[from].1));
                gl.uniform2f(Some(&self.blur_step), d[0] / aw as f32, d[1] / ah as f32);
                gl.draw_arrays(GL::TRIANGLES, 0, 3);
            }
        }
        if self.glow {
            // What glows, small.
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.at.small[0].0));
            gl.viewport(0, 0, sw, sh);
            gl.use_program(Some(&self.bright));
            gl.uniform2f(Some(&self.bright_texel), 1.0 / w as f32, 1.0 / h as f32);
            gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.pic));
            gl.draw_arrays(GL::TRIANGLES, 0, 3);
            // Blurred across and down, twice (wider each time).
            gl.use_program(Some(&self.blur));
            for spread in [1.0f32, 2.0] {
                for (from, to, d) in [(0, 1, [1.0f32, 0.0]), (1, 0, [0.0, 1.0])] {
                    gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.at.small[to].0));
                    gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.small[from].1));
                    gl.uniform2f(
                        Some(&self.blur_step),
                        d[0] * spread / sw as f32,
                        d[1] * spread / sh as f32,
                    );
                    gl.draw_arrays(GL::TRIANGLES, 0, 3);
                }
            }
        }
        // The picture, shaded and glowing, onto the screen.
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, w, h);
        gl.use_program(Some(&self.compose));
        gl.uniform_matrix4fv_with_f32_array(Some(&self.reproj), false, &reproj.to_cols_array());
        gl.uniform1f(Some(&self.smear_k), if self.smear { smear_k } else { 0.0 });
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.pic));
        gl.active_texture(GL::TEXTURE3);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.depth));
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.small[0].1));
        gl.active_texture(GL::TEXTURE2);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.at.ao[0].1));
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        gl.bind_texture(GL::TEXTURE_2D, None);
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, None);
        gl.active_texture(GL::TEXTURE3);
        gl.bind_texture(GL::TEXTURE_2D, None);
        gl.active_texture(GL::TEXTURE0);
        gl.depth_mask(true);
        gl.enable(GL::DEPTH_TEST);
    }
}

/// The scene's program and the places of its per-frame settings.
struct Shading {
    prog: WebGlProgram,
    clock: WebGlUniformLocation,
    view_proj: WebGlUniformLocation,
    light_vp: WebGlUniformLocation,
    light_near: WebGlUniformLocation,
    near_on: WebGlUniformLocation,
    eye: WebGlUniformLocation,
    lamps: WebGlUniformLocation,
    neon: [WebGlUniformLocation; 2],
    beam: [WebGlUniformLocation; 2],
}

/// The sun's depth picture of the scene, and the program that draws it.
struct Shadow {
    fbo: web_sys::WebGlFramebuffer,
    tex: web_sys::WebGlTexture,
    /// The finer map near the camera, the same size.
    near: (web_sys::WebGlFramebuffer, web_sys::WebGlTexture),
    prog: WebGlProgram,
    light_vp: WebGlUniformLocation,
}

/// Draws the soft puffs: the program, its camera's settings, its layout and the puffs' buffer.
struct Puffs {
    prog: WebGlProgram,
    view_proj: WebGlUniformLocation,
    way: [WebGlUniformLocation; 2],
    vao: web_sys::WebGlVertexArrayObject,
    buf: WebGlBuffer,
}

impl Puffs {
    fn new(gl: &GL) -> Result<Puffs, JsValue> {
        let prog = program(gl, PUFF_VS, PUFF_FS)?;
        let at = |n: &str| gl.get_uniform_location(&prog, n).ok_or("puffs: no setting");
        let (view_proj, way) = (at("view_proj")?, [at("right")?, at("up")?]);
        let room = vec![0.0; rr_play::debris::PUFFS * 8];
        let buf = upload(gl, GL::ARRAY_BUFFER, &room, GL::DYNAMIC_DRAW)?;
        let vao = gl.create_vertex_array().ok_or("no vertex array")?;
        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&buf));
        for k in 0..2 {
            gl.enable_vertex_attrib_array(k);
            gl.vertex_attrib_pointer_with_i32(k, 4, GL::FLOAT, false, 32, 16 * k as i32);
            gl.vertex_attrib_divisor(k, 1);
        }
        gl.bind_vertex_array(None);
        Ok(Puffs {
            prog,
            view_proj,
            way,
            vao,
            buf,
        })
    }

    /// Over the finished picture, hidden by what is before them. (The glow kept in the picture's
    /// alpha is dimmed behind them.)
    fn draw(&self, gl: &GL, puffs: &[f32], vp: Mat4, eye: Vec3, at: Vec3) {
        let ahead = (at - eye).normalize_or_zero();
        let right = ahead.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(ahead);
        gl.use_program(Some(&self.prog));
        gl.uniform_matrix4fv_with_f32_array(Some(&self.view_proj), false, &vp.to_cols_array());
        for (l, v) in self.way.iter().zip([right, up]) {
            gl.uniform3f(Some(l), v.x, v.y, v.z);
        }
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.buf));
        refill(gl, puffs);
        gl.bind_vertex_array(Some(&self.vao));
        gl.enable(GL::BLEND);
        gl.blend_func_separate(
            GL::SRC_ALPHA,
            GL::ONE_MINUS_SRC_ALPHA,
            GL::ZERO,
            GL::ONE_MINUS_SRC_ALPHA,
        );
        gl.draw_arrays_instanced(GL::TRIANGLE_STRIP, 0, 4, (puffs.len() / 8) as i32);
        gl.disable(GL::BLEND);
        gl.bind_vertex_array(None);
    }
}

struct Sky {
    prog: WebGlProgram,
    inv_vp: WebGlUniformLocation,
    eye: WebGlUniformLocation,
}

/// One mesh of the walker, drawn for every robot with the robots' matrices.
struct Part {
    node: usize,
    vbuf: WebGlBuffer,
    inst: WebGlBuffer,
    count: i32,
    /// Its layout for drawing, made at its first draw (see `bind_part`).
    vao: std::cell::OnceCell<web_sys::WebGlVertexArrayObject>,
}

/// The falling boxes: the physics world and one mesh drawn for every box.
#[cfg(feature = "physics")]
struct Boxes {
    world: rr_physics::World,
    mesh: Part,
    size: f32,
    poses: Vec<rr_physics::Pose>,
}

struct App {
    gl: GL,
    width: u32,
    height: u32,
    canvas: web_sys::HtmlCanvasElement,
    /// How finely this machine draws smoothly, the level drawn at, frames so far, and how long
    /// the last one took the processor (ms).
    pace: rr_play::pace::Pace,
    level: usize,
    fitted: u32,
    /// The sun's far view its shadow map was last drawn in.
    far_sun: Option<Mat4>,
    worked: f64,
    main: Shading,
    shadow: Shadow,
    /// Glow and shade in corners: the picture drawn off screen first (none when both are off,
    /// or it cannot be).
    post: Option<Post>,
    /// The last frame's view and projection (for motion blur).
    last_vp: Option<Mat4>,
    sky: Sky,
    map: (WebGlBuffer, i32),
    pieces: rr_play::pieces::Pieces,
    /// Runs of the map's corners to draw this frame: in the sun's view, in the camera's.
    runs: [Vec<(u32, u32)>; 2],
    parts: Vec<Part>,
    /// Each walker part drawn plainly (corners, mesh), for walkers far from the camera.
    plain: Vec<(i32, WebGlBuffer)>,
    walkers: rr_play::Walkers,
    hero: Option<(rr_play::Hero, rr_nav::NavGrid, Vec<Part>)>,
    others: Vec<[f32; 2]>,
    map_lo: Vec3,
    map_hi: Vec3,
    #[cfg(feature = "physics")]
    boxes: Option<Boxes>,
    last: f64,
    mats: Vec<f32>,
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
    /// Rain or snow and dust, and their meshes (drawn in the picture only, not the sun's view).
    effects: rr_play::effects::Effects,
    flake_mesh: Part,
    dust_mesh: Part,
    rain: f32,
    /// How hard it snows (0 to 1): snow lies underfoot.
    snow: f32,
    /// Night, and the street lamps with their mesh.
    night: bool,
    lamps: Option<(rr_play::lamps::Lamps, Part)>,
    /// Smoke, drawn soft.
    puffs: Puffs,
    /// Neon signs on the buildings, one mesh.
    neon: Option<(rr_play::neon::Neon, Part)>,
    /// Bits of things broken (a lamp's glass, a car's paint), with a box mesh for each kind.
    debris: (rr_play::debris::Debris, Vec<Part>),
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
    traffic: Option<(rr_play::traffic::Traffic, Vec<Part>)>,
    /// The helicopter, its body and its rotor, and whether the character flies it.
    heli: Option<(rr_play::flight::Heli, Part, Part)>,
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
    game: Option<(rr_play::rules::Game, Part)>,
    /// Marks over the chasers' heads, and how many there are this frame.
    marks: Option<Part>,
    mark_count: usize,
    /// Walls, houses and roads built in the editor: the pieces, a cube mesh for each kind (walls,
    /// houses, roads) with how many of each are drawn, how many pieces block the ground already, and the
    /// page's count of changes last read.
    built: Vec<rr_play::built::Piece>,
    built_parts: [Part; 3],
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
    hills: (Part, u32),
    /// The pits' lids (see `LID_VS`): their program and where its view goes, the mesh and how
    /// many corners.
    lids: (WebGlProgram, WebGlUniformLocation, WebGlBuffer, i32),
    /// The views the lids are drawn in this frame: the sun's, the camera's.
    lid_view: [Mat4; 2],
    lifts: [rr_play::built::Lifts; 2],
    mark_cap: usize,
    /// Rules of the game's own, with the meshes of its things to take and places to reach, and
    /// how many of each are drawn.
    script: Option<(rr_play::script::Script, Part, Part, [usize; 2])>,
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
    looks: Vec<(String, Part)>,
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

fn program(gl: &GL, vs: &str, fs: &str) -> Result<WebGlProgram, JsValue> {
    let p = gl.create_program().ok_or("no program")?;
    for (kind, src) in [(GL::VERTEX_SHADER, vs), (GL::FRAGMENT_SHADER, fs)] {
        let s = gl.create_shader(kind).ok_or("no shader")?;
        gl.shader_source(&s, src);
        gl.compile_shader(&s);
        if !gl
            .get_shader_parameter(&s, GL::COMPILE_STATUS)
            .as_bool()
            .unwrap_or(false)
        {
            return Err(gl.get_shader_info_log(&s).unwrap_or_default().into());
        }
        gl.attach_shader(&p, &s);
    }
    gl.link_program(&p);
    if !gl
        .get_program_parameter(&p, GL::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        return Err(gl.get_program_info_log(&p).unwrap_or_default().into());
    }
    Ok(p)
}

/// The most walls, and the most houses, drawn.
const BUILT_MOST: usize = 400;
/// Room for the pits' lids (numbers: 64 pits).
const LIDS_MOST: usize = 64 * 40 * 27;

/// How far the character's body may go down, or a leg bend up, to put its feet on sloping
/// ground, metres.
const HERO_FEET_MOST: f32 = 0.45;

/// Running into a wall built in the editor faster than this (metres per second), the car breaks
/// through it.
const WALL_BREAKS: f32 = 6.0;

fn upload(gl: &GL, target: u32, data: &[f32], usage: u32) -> Result<WebGlBuffer, JsValue> {
    let b = gl.create_buffer().ok_or("no buffer")?;
    gl.bind_buffer(target, Some(&b));
    gl.buffer_data_with_array_buffer_view(target, &js_sys::Float32Array::from(data), usage);
    Ok(b)
}

/// New contents for the start of the bound buffer, straight from memory (no copy left behind for
/// the browser to clear away).
fn refill(gl: &GL, data: &[f32]) {
    gl.buffer_sub_data_with_i32_and_u8_array(GL::ARRAY_BUFFER, 0, bytemuck::cast_slice(data));
}

/// A part's vertices and its copies' matrices, ready to draw: how they are laid out is told once
/// and kept (a vertex array), not sixteen calls each time.
fn bind_part(gl: &GL, part: &Part) {
    if let Some(v) = part.vao.get() {
        gl.bind_vertex_array(Some(v));
        return;
    }
    let v = gl.create_vertex_array();
    gl.bind_vertex_array(v.as_ref());
    lay_out(gl, &part.vbuf, Some(&part.inst), 0);
    if let Some(v) = v {
        let _ = part.vao.set(v);
    }
}

/// Vertex layout: position, normal, colour (9 floats) from `vbuf`, model matrix per robot from
/// `inst` (or one fixed identity matrix for the map).
fn bind(gl: &GL, vbuf: &WebGlBuffer, inst: Option<&WebGlBuffer>) {
    bind_from(gl, vbuf, inst, 0);
}

/// As `bind`, with the matrices starting at the `first`-th one.
fn bind_from(gl: &GL, vbuf: &WebGlBuffer, inst: Option<&WebGlBuffer>, first: usize) {
    gl.bind_vertex_array(None);
    lay_out(gl, vbuf, inst, first);
}

fn lay_out(gl: &GL, vbuf: &WebGlBuffer, inst: Option<&WebGlBuffer>, first: usize) {
    gl.bind_buffer(GL::ARRAY_BUFFER, Some(vbuf));
    for (loc, off) in [(0, 0), (1, 12), (2, 24)] {
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_with_i32(loc, 3, GL::FLOAT, false, 36, off);
    }
    match inst {
        Some(b) => {
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(b));
            for c in 0..4 {
                gl.enable_vertex_attrib_array(3 + c);
                gl.vertex_attrib_pointer_with_i32(
                    3 + c,
                    4,
                    GL::FLOAT,
                    false,
                    64,
                    first as i32 * 64 + c as i32 * 16,
                );
                gl.vertex_attrib_divisor(3 + c, 1);
            }
        }
        None => {
            let id = Mat4::IDENTITY.to_cols_array();
            for c in 0..4 {
                gl.disable_vertex_attrib_array(3 + c);
                gl.vertex_attrib4fv_with_f32_array(3 + c, &id[c as usize * 4..c as usize * 4 + 4]);
            }
        }
    }
}

impl App {
    async fn new() -> Result<App, JsValue> {
        let window = web_sys::window().unwrap();
        let canvas: web_sys::HtmlCanvasElement = window
            .document()
            .unwrap()
            .get_element_by_id("rr")
            .unwrap()
            .dyn_into()?;
        let dpr = window.device_pixel_ratio().clamp(1.0, 2.0);
        let width = (canvas.client_width().max(1) as f64 * dpr) as u32;
        let height = (canvas.client_height().max(1) as f64 * dpr) as u32;
        canvas.set_width(width);
        canvas.set_height(height);
        let cfg = game_config();
        // Smooth edges: the browser's own multisampling of the page's picture.
        let opts = js_sys::Object::new();
        // With effects after the picture it is drawn off screen, smoothed there: the screen's own
        // is not needed.
        let post = cfg.glow || cfg.ao || cfg.blur;
        js_sys::Reflect::set(&opts, &"antialias".into(), &(cfg.smooth && !post).into())?;
        // The strong graphics card, where there are two; and a picture nothing shows through.
        js_sys::Reflect::set(&opts, &"powerPreference".into(), &"high-performance".into())?;
        js_sys::Reflect::set(&opts, &"alpha".into(), &false.into())?;
        let gl: GL = canvas
            .get_context_with_context_options("webgl2", &opts)?
            .ok_or("WebGL2 is not available")?
            .dyn_into()?;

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
        let mut verts = Vec::with_capacity(sorted.len() * 9);
        for &i in &sorted {
            let i = i as usize;
            verts.extend(map.positions[i]);
            // What it is made of rides in the normal's length (the shader takes it out).
            verts.extend(normals[i].map(|x| x * (1.0 + f32::from(stuff[i]))));
            verts.extend(colors[i]);
        }
        let map_buf = upload(&gl, GL::ARRAY_BUFFER, &verts, GL::STATIC_DRAW)?;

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
        let traffic = match traffic {
            Some(t) => {
                // Where the first car starts (for tests that walk to it).
                if let Some(c) = t.cars.first() {
                    log(&format!("rr-car {:.1} {:.1}", c.pos[0], c.pos[1]));
                }
                let mut meshes = Vec::new();
                for v in rr_play::traffic::meshes() {
                    meshes.push(Part {
                        node: 0,
                        count: (v.len() / 9) as i32,
                        vbuf: upload(&gl, GL::ARRAY_BUFFER, &v, GL::STATIC_DRAW)?,
                        inst: upload(
                            &gl,
                            GL::ARRAY_BUFFER,
                            &vec![0.0; t.most().max(1) * 16],
                            GL::DYNAMIC_DRAW,
                        )?,
                        vao: Default::default(),
                    });
                }
                Some((t, meshes))
            }
            None => None,
        };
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
            (Some((h, ground, _)), true) => {
                match rr_play::flight::Heli::parked(h.pos, ground, map_hi.y) {
                    Some(heli) => {
                        log(&format!("rr-heli {:.1} {:.1}", heli.pos[0], heli.pos[1]));
                        let mesh = |v: Vec<f32>| -> Result<Part, JsValue> {
                            Ok(Part {
                                node: 0,
                                count: (v.len() / 9) as i32,
                                vbuf: upload(&gl, GL::ARRAY_BUFFER, &v, GL::STATIC_DRAW)?,
                                inst: upload(&gl, GL::ARRAY_BUFFER, &[0.0; 16], GL::DYNAMIC_DRAW)?,
                                vao: Default::default(),
                            })
                        };
                        Some((
                            heli,
                            mesh(rr_play::flight::body_mesh())?,
                            mesh(rr_play::flight::rotor_mesh())?,
                        ))
                    }
                    None => None,
                }
            }
            _ => None,
        };

        // One buffer per mesh, with room for the matrices of `n` copies.
        let parts_of = |model: &rr_format::Model, n: usize| -> Result<Vec<Part>, JsValue> {
            let part = |p: &rr_format::Part| {
                Ok(Part {
                    node: p.node as usize,
                    count: p.vertices.len() as i32,
                    vbuf: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        p.vertices.as_flattened(),
                        GL::STATIC_DRAW,
                    )?,
                    inst: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &vec![0.0; n.max(1) * 16],
                        GL::DYNAMIC_DRAW,
                    )?,
                    vao: Default::default(),
                })
            };
            model.parts.iter().map(part).collect()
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
        let parts = parts_of(&walker, n)?;
        // The same parts drawn plainly, for walkers far from the camera.
        let plain = walker
            .parts
            .iter()
            .map(|p| {
                let v = rr_play::plain(&p.vertices);
                Ok((
                    (v.len() / 9) as i32,
                    upload(&gl, GL::ARRAY_BUFFER, &v, GL::STATIC_DRAW)?,
                ))
            })
            .collect::<Result<Vec<_>, JsValue>>()?;
        let hero = match hero {
            Some((h, ground, m)) => Some((h, ground, parts_of(&m, 1)?)),
            None => None,
        };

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
                let mesh = Part {
                    node: 0,
                    count: 36,
                    vbuf: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &rr_physics::box_vertices(),
                        GL::STATIC_DRAW,
                    )?,
                    inst: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &vec![0.0; count * 16],
                        GL::DYNAMIC_DRAW,
                    )?,
                    vao: Default::default(),
                };
                Some(Boxes {
                    world,
                    mesh,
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

        use rr_play::light;
        let place = |p: &WebGlProgram, name: &str| -> Result<WebGlUniformLocation, JsValue> {
            gl.get_uniform_location(p, name)
                .ok_or_else(|| JsValue::from_str(&format!("no {name}")))
        };
        let prog = program(&gl, VS, FS)?;
        gl.use_program(Some(&prog));
        let sun = light::sun();
        gl.uniform3f(Some(&place(&prog, "sun")?), sun.x, sun.y, sun.z);
        let look = light::Sky::of(cfg.weather.map(|w| w.0), cfg.night);
        for (name, v) in [
            ("sun_colour", look.sun),
            ("sky_top", look.top),
            ("sky_horizon", look.horizon),
            ("ground", look.ground),
        ] {
            gl.uniform3f(Some(&place(&prog, name)?), v[0], v[1], v[2]);
        }
        gl.uniform1f(
            Some(&place(&prog, "fog")?),
            light::fog_density(map_lo, map_hi) + look.mist,
        );
        gl.uniform1f(
            Some(&place(&prog, "texel")?),
            1.0 / light::SHADOW_SIZE as f32,
        );
        gl.uniform1i(Some(&place(&prog, "shadow_map")?), 0);
        gl.uniform1i(Some(&place(&prog, "shadow_near")?), 4);
        gl.uniform1i(Some(&place(&prog, "textures")?), 1);
        let lc = rr_play::lamps::LIGHT;
        gl.uniform3f(Some(&place(&prog, "lamp_colour")?), lc[0], lc[1], lc[2]);
        gl.uniform1f(
            Some(&place(&prog, "night")?),
            if cfg.night { 1.0 } else { 0.0 },
        );
        gl.uniform1f(
            Some(&place(&prog, "snowy")?),
            match cfg.weather {
                Some((rr_play::effects::Weather::Snow, amount)) => amount.clamp(0.0, 1.0),
                _ => 0.0,
            },
        );
        gl.uniform1f(
            Some(&place(&prog, "wet")?),
            match cfg.weather {
                Some((rr_play::effects::Weather::Rain, amount)) => amount.clamp(0.0, 1.0),
                _ => 0.0,
            },
        );
        gl.uniform1f(
            Some(&place(&prog, "detail")?),
            if cfg.detail { 1.0 } else { 0.0 },
        );
        gl.uniform1f(
            Some(&place(&prog, "shadows")?),
            if cfg.shadows { 1.0 } else { 0.0 },
        );
        let main = Shading {
            clock: place(&prog, "clock")?,
            view_proj: place(&prog, "view_proj")?,
            light_vp: place(&prog, "light_vp")?,
            light_near: place(&prog, "light_near")?,
            near_on: place(&prog, "near_on")?,
            eye: place(&prog, "eye")?,
            lamps: place(&prog, "lamps")?,
            neon: [place(&prog, "neon")?, place(&prog, "neon_colour")?],
            beam: [place(&prog, "beam")?, place(&prog, "beam_way")?],
            prog,
        };

        // The shadow map: a depth picture of the scene from the sun, read back with comparison
        // (each look says "in light" or "in shadow", blended at the edges).
        let depth_map =
            || -> Result<(web_sys::WebGlFramebuffer, web_sys::WebGlTexture), JsValue> {
                let tex = gl.create_texture().ok_or("no texture")?;
                gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
                let size = light::SHADOW_SIZE as i32;
                gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::DEPTH_COMPONENT24, size, size);
                for (k, v) in [
                    (GL::TEXTURE_MIN_FILTER, GL::LINEAR),
                    (GL::TEXTURE_MAG_FILTER, GL::LINEAR),
                    (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE),
                    (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE),
                    (GL::TEXTURE_COMPARE_MODE, GL::COMPARE_REF_TO_TEXTURE),
                    (GL::TEXTURE_COMPARE_FUNC, GL::LEQUAL),
                ] {
                    gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
                }
                let fbo = gl.create_framebuffer().ok_or("no framebuffer")?;
                gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&fbo));
                gl.framebuffer_texture_2d(
                    GL::FRAMEBUFFER,
                    GL::DEPTH_ATTACHMENT,
                    GL::TEXTURE_2D,
                    Some(&tex),
                    0,
                );
                gl.draw_buffers(&js_sys::Array::of1(&GL::NONE.into()));
                gl.read_buffer(GL::NONE);
                gl.bind_framebuffer(GL::FRAMEBUFFER, None);
                Ok((fbo, tex))
            };
        let (fbo, tex) = depth_map()?;
        // The finer one near the camera (only drawn into while following the character).
        let near = depth_map()?;
        let sprog = program(&gl, SHADOW_VS, SHADOW_FS)?;
        let shadow = Shadow {
            light_vp: place(&sprog, "light_vp")?,
            prog: sprog,
            fbo,
            tex,
            near,
        };
        // Glow, shade in corners and motion blur, if asked for and the picture can be drawn off
        // screen here.
        let post = if cfg.glow || cfg.ao || cfg.blur {
            let size = [width as i32, height as i32];
            match Post::new(&gl, size, cfg.smooth, cfg.glow, cfg.ao, cfg.blur) {
                Ok(p) => Some(p),
                Err(e) => {
                    log(&format!(
                        "rr-post off: {}",
                        e.as_string().unwrap_or_default()
                    ));
                    None
                }
            }
        } else {
            None
        };
        // The screen stays opaque: its alpha is cleared to 1 and never written (the scene keeps
        // how much it glows there, see FS).
        gl.clear_color(0.0, 0.0, 0.0, 1.0);

        let kprog = program(&gl, SKY_VS, SKY_FS)?;
        gl.use_program(Some(&kprog));
        gl.uniform3f(Some(&place(&kprog, "sun")?), sun.x, sun.y, sun.z);
        for (name, v) in [("sky_top", look.top), ("sky_horizon", look.horizon)] {
            gl.uniform3f(Some(&place(&kprog, name)?), v[0], v[1], v[2]);
        }
        gl.uniform1f(Some(&place(&kprog, "glow")?), look.glow);
        let sky = Sky {
            inv_vp: place(&kprog, "inv_vp")?,
            eye: place(&kprog, "eye")?,
            prog: kprog,
        };
        let effects = rr_play::effects::Effects::new(
            cfg.weather.map(|w| w.0),
            cfg.weather.map_or(0.0, |w| w.1),
        );
        let mesh = |colour: [f32; 3], most: usize| -> Result<Part, JsValue> {
            Ok(Part {
                node: 0,
                count: 36,
                vbuf: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &rr_play::effects::floating(colour),
                    GL::STATIC_DRAW,
                )?,
                inst: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &vec![0.0; most.max(1) * 16],
                    GL::DYNAMIC_DRAW,
                )?,
                vao: Default::default(),
            })
        };
        let flake_mesh = mesh(
            effects.weather().map_or([1.0; 3], |w| w.colour()),
            effects.flake_count(),
        )?;
        let dust_mesh = mesh(rr_play::effects::DUST, rr_play::effects::MOST_DUST)?;
        let lamps = if cfg.lamps.len() >= 3 {
            let lamps = rr_play::lamps::Lamps::from_flat(&cfg.lamps);
            let mut m = Vec::new();
            lamps.instances(&mut m);
            let post = rr_play::lamps::post();
            let part = Part {
                node: 0,
                count: (post.len() / 9) as i32,
                vbuf: upload(&gl, GL::ARRAY_BUFFER, &post, GL::STATIC_DRAW)?,
                inst: upload(&gl, GL::ARRAY_BUFFER, &m, GL::STATIC_DRAW)?,
                vao: Default::default(),
            };
            Some((lamps, part))
        } else {
            None
        };
        let neon = match (cfg.neon, walkers.ground()) {
            (true, Some(g)) => {
                let signs = rr_play::neon::Neon::of(&map, g);
                log(&format!("rr-neon {}", signs.lights.len()));
                let part = Part {
                    node: 0,
                    count: (signs.mesh.len() / 9) as i32,
                    vbuf: upload(&gl, GL::ARRAY_BUFFER, &signs.mesh, GL::STATIC_DRAW)?,
                    inst: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &Mat4::IDENTITY.to_cols_array(),
                        GL::STATIC_DRAW,
                    )?,
                    vao: Default::default(),
                };
                (part.count > 0).then_some((signs, part))
            }
            _ => None,
        };
        let puffs = Puffs::new(&gl)?;
        let mut debris_parts = Vec::new();
        for v in rr_play::debris::meshes() {
            debris_parts.push(Part {
                node: 0,
                count: (v.len() / 9) as i32,
                vbuf: upload(&gl, GL::ARRAY_BUFFER, &v, GL::STATIC_DRAW)?,
                inst: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &vec![0.0; rr_play::debris::ROOM * 16],
                    GL::DYNAMIC_DRAW,
                )?,
                vao: Default::default(),
            });
        }
        let rain = match cfg.weather {
            Some((rr_play::effects::Weather::Rain, amount)) => amount,
            _ => 0.0,
        };
        let snow = match cfg.weather {
            Some((rr_play::effects::Weather::Snow, amount)) => amount,
            _ => 0.0,
        };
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
        let marks = if (mark_cap > 0 || shoots) && hero.is_some() {
            Some(Part {
                node: 0,
                count: 36,
                vbuf: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &rr_play::effects::cube(rr_play::MARK),
                    GL::STATIC_DRAW,
                )?,
                inst: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &vec![0.0; (mark_cap * rr_play::MARK_PARTS + 1) * 16],
                    GL::DYNAMIC_DRAW,
                )?,
                vao: Default::default(),
            })
        } else {
            None
        };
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
                let part = Part {
                    node: 0,
                    count: 36,
                    vbuf: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &rr_play::effects::jewel(rr_play::rules::GEM),
                        GL::STATIC_DRAW,
                    )?,
                    inst: upload(
                        &gl,
                        GL::ARRAY_BUFFER,
                        &vec![0.0; game.total().max(1) * 16],
                        GL::DYNAMIC_DRAW,
                    )?,
                    vao: Default::default(),
                };
                Some((game, part))
            }
            _ => None,
        };
        gl.enable(GL::DEPTH_TEST);
        // Pictures of models of one's own (`rr_play::pictures`), kept on texture unit 1 with their
        // smaller copies; one empty pixel when there are none.
        let asked = pictures_asked();
        let pics = if asked > 0 {
            fetch("textures.bin").await.ok()
        } else {
            None
        };
        let layers = pics.as_deref().map_or(0, rr_play::pictures::count);
        let pictures = gl.create_texture().ok_or("no texture")?;
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D_ARRAY, Some(&pictures));
        match &pics {
            Some(bytes) if layers > 0 => {
                let side = rr_play::pictures::SIZE as i32;
                gl.tex_storage_3d(
                    GL::TEXTURE_2D_ARRAY,
                    side.ilog2() as i32 + 1,
                    GL::SRGB8_ALPHA8,
                    side,
                    side,
                    layers as i32,
                );
                for k in 0..layers {
                    for (level, px) in rr_play::pictures::levels(bytes, k).iter().enumerate() {
                        let w = side >> level;
                        gl.tex_sub_image_3d_with_opt_u8_array(
                            GL::TEXTURE_2D_ARRAY,
                            level as i32,
                            0,
                            0,
                            k as i32,
                            w,
                            w,
                            1,
                            GL::RGBA,
                            GL::UNSIGNED_BYTE,
                            Some(px),
                        )?;
                    }
                }
                gl.tex_parameteri(
                    GL::TEXTURE_2D_ARRAY,
                    GL::TEXTURE_MIN_FILTER,
                    GL::LINEAR_MIPMAP_LINEAR as i32,
                );
            }
            _ => {
                gl.tex_image_3d_with_opt_u8_array(
                    GL::TEXTURE_2D_ARRAY,
                    0,
                    GL::RGBA8 as i32,
                    1,
                    1,
                    1,
                    0,
                    GL::RGBA,
                    GL::UNSIGNED_BYTE,
                    Some(&[255, 255, 255, 255]),
                )?;
                gl.tex_parameteri(
                    GL::TEXTURE_2D_ARRAY,
                    GL::TEXTURE_MIN_FILTER,
                    GL::LINEAR as i32,
                );
            }
        }
        gl.tex_parameteri(
            GL::TEXTURE_2D_ARRAY,
            GL::TEXTURE_MAG_FILTER,
            GL::LINEAR as i32,
        );
        gl.tex_parameteri(GL::TEXTURE_2D_ARRAY, GL::TEXTURE_WRAP_S, GL::REPEAT as i32);
        gl.tex_parameteri(GL::TEXTURE_2D_ARRAY, GL::TEXTURE_WRAP_T, GL::REPEAT as i32);
        gl.active_texture(GL::TEXTURE0);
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
                Part {
                    node: 0,
                    count: (v.len() / 9) as i32,
                    vbuf: upload(&gl, GL::ARRAY_BUFFER, &v, GL::STATIC_DRAW)?,
                    inst: upload(&gl, GL::ARRAY_BUFFER, &[0.0f32; 16], GL::DYNAMIC_DRAW)?,
                    vao: Default::default(),
                },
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
                    let mesh = |colour: [f32; 3], most: usize| -> Result<Part, JsValue> {
                        Ok(Part {
                            node: 0,
                            count: 36,
                            vbuf: upload(
                                &gl,
                                GL::ARRAY_BUFFER,
                                &rr_play::effects::floating(colour),
                                GL::STATIC_DRAW,
                            )?,
                            inst: upload(
                                &gl,
                                GL::ARRAY_BUFFER,
                                &vec![0.0; most.max(1) * 16],
                                GL::DYNAMIC_DRAW,
                            )?,
                            vao: Default::default(),
                        })
                    };
                    Some((
                        sc,
                        mesh(rr_play::rules::GEM, items)?,
                        mesh(rr_play::script::ZONE, zones)?,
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
        let built_part = |colour: [f32; 3]| -> Result<Part, JsValue> {
            Ok(Part {
                node: 0,
                count: 36,
                vbuf: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &rr_play::effects::floating(colour),
                    GL::STATIC_DRAW,
                )?,
                inst: upload(
                    &gl,
                    GL::ARRAY_BUFFER,
                    &vec![0.0; BUILT_MOST * 16],
                    GL::DYNAMIC_DRAW,
                )?,
                vao: Default::default(),
            })
        };
        let lprog = program(&gl, LID_VS, LID_FS)?;
        let lids = (
            place(&lprog, "view_proj")?,
            upload(
                &gl,
                GL::ARRAY_BUFFER,
                &vec![0.0; LIDS_MOST],
                GL::DYNAMIC_DRAW,
            )?,
        );
        let lids = (lprog, lids.0, lids.1, 0);
        let hills = Part {
            node: 0,
            count: 0,
            vbuf: upload(
                &gl,
                GL::ARRAY_BUFFER,
                &vec![0.0; rr_play::built::SHAPE_FLOATS],
                GL::DYNAMIC_DRAW,
            )?,
            inst: upload(
                &gl,
                GL::ARRAY_BUFFER,
                &Mat4::IDENTITY.to_cols_array(),
                GL::STATIC_DRAW,
            )?,
            vao: Default::default(),
        };
        let built_parts = [
            built_part(rr_play::built::WALL)?,
            built_part(rr_play::built::HOUSE)?,
            built_part(rr_play::built::ROAD)?,
        ];
        Ok(App {
            gl,
            width,
            height,
            canvas,
            pace: rr_play::pace::Pace::default(),
            fitted: 0,
            far_sun: None,
            worked: 0.0,
            level: 0,
            main,
            shadow,
            post,
            last_vp: None,
            sky,
            map: (map_buf, (verts.len() / 9) as i32),
            pieces,
            runs: [Vec::new(), Vec::new()],
            parts,
            plain,
            walkers,
            hero,
            others: Vec::new(),
            map_lo,
            map_hi,
            #[cfg(feature = "physics")]
            boxes,
            last: now(),
            mats: Vec::new(),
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
            flake_mesh,
            dust_mesh,
            rain,
            snow,
            night: cfg.night,
            lamps,
            puffs,
            neon,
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
            lids,
            lid_view: [Mat4::IDENTITY; 2],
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

    /// Puts every moving thing's matrices into its buffer for this frame.
    fn upload_instances(&mut self) {
        let gl = &self.gl;
        if let Some((h, body, rotor)) = &self.heli {
            for (part, m) in [(body, h.body()), (rotor, h.rotor())] {
                gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
                refill(gl, &m[..]);
            }
        }
        for (kind, part) in self.debris.1.iter().enumerate() {
            self.mats.clear();
            self.debris.0.instances(kind, &mut self.mats);
            if !self.mats.is_empty() {
                gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
                refill(gl, self.mats.as_slice());
            }
        }
        // Lamps knocked over move as they fall.
        if let Some((lamps, part)) = &self.lamps
            && lamps.any_down()
        {
            self.mats.clear();
            lamps.instances(&mut self.mats);
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
            refill(gl, self.mats.as_slice());
        }
        if let Some((t, meshes)) = &self.traffic {
            for (paint, mesh) in meshes.iter().enumerate() {
                self.mats.clear();
                t.instances(paint, &mut self.mats);
                if !self.mats.is_empty() {
                    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&mesh.inst));
                    refill(gl, self.mats.as_slice());
                }
            }
        }
        // Marks over the chasers' heads, where they stand now.
        if let Some(part) = &self.marks {
            self.mats.clear();
            self.walkers.marks((now() / 1000.0) as f32, &mut self.mats);
            self.mats.truncate(self.mark_cap * rr_play::MARK_PARTS * 16);
            // A shot's streak, as long as it shows.
            if let Some((from, to, _)) = self.streak {
                self.mats.extend(rr_play::strike::streak(from, to));
            }
            self.mark_count = self.mats.len() / 16;
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
            refill(gl, self.mats.as_slice());
        }
        for part in &self.parts {
            self.mats.clear();
            self.walkers.instances(part.node, &mut self.mats);
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
            refill(gl, self.mats.as_slice());
        }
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
            for part in parts {
                // In a car it is not seen.
                let m = match (self.driving, self.flying) {
                    (None, false) => drawn
                        .get(part.node)
                        .copied()
                        .unwrap_or_else(|| self.hero_draw * hero.node(part.node)),
                    _ => Mat4::from_scale(Vec3::ZERO),
                }
                .to_cols_array();
                gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
                refill(gl, &m[..]);
            }
        }
        #[cfg(feature = "physics")]
        if let Some(b) = &self.boxes {
            self.mats.clear();
            for (t, r) in &b.poses {
                let m = Mat4::from_scale_rotation_translation(
                    Vec3::splat(b.size),
                    Quat::from_array(*r),
                    Vec3::from(*t),
                );
                self.mats.extend(m.to_cols_array());
            }
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&b.mesh.inst));
            refill(gl, self.mats.as_slice());
        }
    }

    /// Draws everything (walkers far from the ears cast no `shadow`) with the program in use (the sun's depth pass or the picture itself).
    fn draw_scene(&self, shadow: bool) {
        let gl = &self.gl;
        bind(gl, &self.map.0, None);
        for &(first, count) in &self.runs[usize::from(!shadow)] {
            self.drew(u64::from(count) / 3);
            gl.draw_arrays(GL::TRIANGLES, first as i32, count as i32);
        }
        // Pits: the map's ground over them is marked far away, so they show through it (and, in
        // the sun's view, so it casts no shadow into them).
        if self.lids.3 > 0 {
            gl.use_program(Some(&self.lids.0));
            gl.uniform_matrix4fv_with_f32_array(
                Some(&self.lids.1),
                false,
                &self.lid_view[usize::from(!shadow)].to_cols_array(),
            );
            gl.color_mask(false, false, false, false);
            gl.depth_func(GL::ALWAYS);
            bind(gl, &self.lids.2, None);
            gl.draw_arrays(GL::TRIANGLES, 0, self.lids.3);
            gl.depth_func(GL::LESS);
            gl.color_mask(true, true, true, true);
            gl.use_program(Some(if shadow {
                &self.shadow.prog
            } else {
                &self.main.prog
            }));
        }
        // Walkers near the camera in full (they also cast shadows), the rest plainly.
        let (near, all) = (self.walkers.shaded(), self.walkers.drawn());
        for (part, plain) in self.parts.iter().zip(&self.plain) {
            if near > 0 {
                bind_part(gl, part);
                self.drew(part.count as u64 * near as u64 / 3);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, near as i32);
            }
            if !shadow && all > near {
                bind_from(gl, &plain.1, Some(&part.inst), near);
                self.drew(plain.0 as u64 * (all - near) as u64 / 3);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, plain.0, (all - near) as i32);
            }
        }
        // The character blinks while it cannot be caught again.
        let blink = !shadow
            && self.game.as_ref().is_some_and(|g| g.0.safe())
            && (now() / 100.0) as i64 % 2 == 0;
        if let (Some((_, _, parts)), false) = (&self.hero, blink) {
            for part in parts {
                bind_part(gl, part);
                self.drew(part.count as u64 / 3);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, 1);
            }
        }
        if let Some((game, part)) = &self.game
            && game.left() > 0
        {
            bind_part(gl, part);
            self.drew(12 * game.left() as u64);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, game.left() as i32);
        }
        if let Some(part) = &self.marks
            && self.mark_count > 0
        {
            bind_part(gl, part);
            self.drew(12 * self.mark_count as u64);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, self.mark_count as i32);
        }
        for &(k, _) in &self.look_draw {
            let part = &self.looks[k].1;
            bind_part(gl, part);
            self.drew(part.count as u64 / 3);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, 1);
        }
        if let Some((_, items, zones, counts)) = &self.script {
            for (mesh, n) in [(items, counts[0]), (zones, counts[1])] {
                if n > 0 {
                    bind_part(gl, mesh);
                    self.drew(12 * n as u64);
                    gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, n as i32);
                }
            }
        }
        if self.hills.1 > 0 {
            bind_part(gl, &self.hills.0);
            self.drew(u64::from(self.hills.1) / 3);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, self.hills.1 as i32, 1);
        }
        for (part, &n) in self.built_parts.iter().zip(&self.built_counts) {
            if n > 0 {
                bind_part(gl, part);
                self.drew(12 * n as u64);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, n as i32);
            }
        }
        #[cfg(feature = "physics")]
        if let Some(b) = &self.boxes {
            bind_part(gl, &b.mesh);
            self.drew(12 * b.poses.len() as u64);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, b.poses.len() as i32);
        }
        if let Some((_, body, rotor)) = &self.heli {
            for part in [body, rotor] {
                bind_part(gl, part);
                self.drew(part.count as u64 / 3);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, 1);
            }
        }
        if let Some((t, meshes)) = &self.traffic {
            for (paint, mesh) in meshes.iter().enumerate() {
                let n = t.count(paint);
                if n > 0 {
                    bind_part(gl, mesh);
                    self.drew(mesh.count as u64 * n as u64 / 3);
                    gl.draw_arrays_instanced(GL::TRIANGLES, 0, mesh.count, n as i32);
                }
            }
        }
        if let Some((lamps, part)) = &self.lamps {
            bind_part(gl, part);
            self.drew(part.count as u64 * lamps.places.len() as u64 / 3);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, lamps.places.len() as i32);
        }
        if let Some((_, part)) = &self.neon {
            bind_part(gl, part);
            self.drew(part.count as u64 / 3);
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, 1);
        }
        for (kind, part) in self.debris.1.iter().enumerate() {
            let n = self.debris.0.count(kind);
            // (Smoke is drawn soft, last of all.)
            if n > 0 && !rr_play::debris::Debris::is_soft(kind) {
                bind_part(gl, part);
                self.drew(part.count as u64 * n as u64 / 3);
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, n as i32);
            }
        }
        // Rain, snow and dust cast no shadow.
        if !shadow {
            for (mesh, n) in [
                (&self.flake_mesh, self.effects.flake_count()),
                (&self.dust_mesh, self.effects.dust_count()),
            ] {
                if n > 0 {
                    bind_part(gl, mesh);
                    self.drew(12 * n as u64);
                    gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, n as i32);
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
        self.mats.clear();
        game.instances(&mut self.mats);
        if !self.mats.is_empty() {
            self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&mesh.inst));
            refill(&self.gl, self.mats.as_slice());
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
            for (k, kind, mesh) in [(0, Kind::Item, &*items), (1, Kind::Zone, &*zones)] {
                self.mats.clear();
                sc.instances(kind, &mut self.mats);
                counts[k] = self.mats.len() / 16;
                if self.mats.is_empty() {
                    continue;
                }
                self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&mesh.inst));
                refill(&self.gl, self.mats.as_slice());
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
                let part = &self.looks[k].1;
                self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
                refill(&self.gl, &m.to_cols_array()[..]);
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
            log(&format!("rr-jump {:.0} {:.0}", p.x, p.z));
        }
        if faster != 0.0
            && let Some((hero, ..)) = &mut self.hero
        {
            hero.faster(faster);
            log(&format!("rr-speed {faster:+}"));
        }
        if sky.0.is_some() || sky.1.is_some() {
            let night = sky.0.unwrap_or(self.night);
            let weather = sky.1.unwrap_or_else(|| {
                self.effects.weather().map(|w| {
                    let a = if w == rr_play::effects::Weather::Rain {
                        self.rain
                    } else {
                        self.snow
                    };
                    (w, a)
                })
            });
            self.sky_now(weather, night);
        }
    }

    /// Night or day and the weather, changed while playing (by the rules): what falls, the light
    /// and the sky, what lies underfoot.
    fn sky_now(&mut self, weather: Option<(rr_play::effects::Weather, f32)>, night: bool) {
        use rr_play::effects::Weather;
        let gl = &self.gl;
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
        // What falls: its colour, and room for as many as fall now.
        let cube = rr_play::effects::cube(kind.map_or([1.0; 3], |w| w.colour()));
        let room = vec![0.0f32; self.effects.flake_count().max(1) * 16];
        if let (Ok(v), Ok(i)) = (
            upload(gl, GL::ARRAY_BUFFER, &cube, GL::STATIC_DRAW),
            upload(gl, GL::ARRAY_BUFFER, &room, GL::DYNAMIC_DRAW),
        ) {
            self.flake_mesh.vbuf = v;
            self.flake_mesh.inst = i;
            self.flake_mesh.vao = Default::default();
        }
        let look = rr_play::light::Sky::of(kind, night);
        let fog = rr_play::light::fog_density(self.map_lo, self.map_hi) + look.mist;
        let prog = &self.main.prog;
        gl.use_program(Some(prog));
        let set3 = |name: &str, v: [f32; 3]| {
            gl.uniform3f(
                gl.get_uniform_location(prog, name).as_ref(),
                v[0],
                v[1],
                v[2],
            );
        };
        set3("sun_colour", look.sun);
        set3("sky_top", look.top);
        set3("sky_horizon", look.horizon);
        set3("ground", look.ground);
        let set1 =
            |name: &str, v: f32| gl.uniform1f(gl.get_uniform_location(prog, name).as_ref(), v);
        set1("fog", fog);
        set1("night", if night { 1.0 } else { 0.0 });
        set1("snowy", self.snow);
        set1("wet", self.rain);
        let k = &self.sky.prog;
        gl.use_program(Some(k));
        for (name, v) in [("sky_top", look.top), ("sky_horizon", look.horizon)] {
            gl.uniform3f(gl.get_uniform_location(k, name).as_ref(), v[0], v[1], v[2]);
        }
        gl.uniform1f(gl.get_uniform_location(k, "glow").as_ref(), look.glow);
        log(&format!(
            "rr-sky night={night} rain={:.2} snow={:.2}",
            self.rain, self.snow
        ));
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
            self.gl
                .bind_buffer(GL::ARRAY_BUFFER, Some(&self.hills.0.vbuf));
            refill(&self.gl, mesh);
        }
        let lid = rr_play::built::pit_lids(&self.built);
        let lid = &lid[..lid.len().min(LIDS_MOST) / 27 * 27];
        self.lids.3 = (lid.len() / 9) as i32;
        if !lid.is_empty() {
            self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.lids.2));
            refill(&self.gl, lid);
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
                self.gl
                    .bind_buffer(GL::ARRAY_BUFFER, Some(&self.built_parts[k].inst));
                refill(&self.gl, &mats[..]);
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
        let gl = &self.gl;
        for (mesh, flakes) in [(&self.flake_mesh, true), (&self.dust_mesh, false)] {
            self.mats.clear();
            if flakes {
                self.effects.flakes(&mut self.mats);
            } else {
                self.effects.dust(&mut self.mats);
            }
            if self.mats.is_empty() {
                continue;
            }
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&mesh.inst));
            refill(gl, self.mats.as_slice());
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
            let Some((_, part)) = self.looks.get(*k) else {
                continue;
            };
            self.gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.vbuf));
            refill(&self.gl, &buf[..]);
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
    /// Before a frame, `gap` ms after the last: the picture as large and as fine as this machine
    /// draws smoothly (`rr_play::pace`; the page's `window.RR_QUALITY` "high" or "low" settles it
    /// instead), and as large as the window is now.
    fn fit(&mut self, gap: f64) {
        self.fitted += 1;
        let changed = self.pace.frame(gap, self.worked);
        // How large the page is, is looked at now and then only: asking makes it lay itself out.
        if !changed && self.fitted % 20 != 1 {
            return;
        }
        let Some(w) = web_sys::window() else { return };
        let asked = js_sys::Reflect::get(&w, &"RR_QUALITY".into())
            .ok()
            .and_then(|v| v.as_string());
        let levels = rr_play::pace::LEVELS;
        let (at, level) = match asked.as_deref() {
            Some("high") => (0, levels[0]),
            Some("low") => (3, levels[3]),
            _ => (self.pace.at(), self.pace.level()),
        };
        let dpr = w.device_pixel_ratio().clamp(1.0, 2.0) * f64::from(level.scale);
        let size = |n: i32| ((f64::from(n.max(1)) * dpr) as u32).max(1);
        let (width, height) = (
            size(self.canvas.client_width()),
            size(self.canvas.client_height()),
        );
        if (width, height, at) == (self.width, self.height, self.level) {
            return;
        }
        (self.width, self.height, self.level) = (width, height, at);
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        if let Some(p) = &mut self.post {
            p.refit(&self.gl, [width as i32, height as i32], level);
        }
        let _ = js_sys::Reflect::set(&w, &"RR_LEVEL".into(), &(at as u32).into());
        log(&format!("rr-fit level={at} {width}x{height}"));
    }

    fn frame(&mut self, shown: f64) {
        use rr_play::light;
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
        let gap = now_ms - self.last;
        self.last = now_ms;
        let began = now();
        self.fit(gap);
        self.prof.start(began);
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
        if let Some((l, _)) = &mut self.lamps {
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
        #[cfg(feature = "physics")]
        if let Some(b) = &mut self.boxes {
            b.world.advance(dt);
            b.world.box_poses(&mut b.poses);
        }
        self.prof.lap(Stage::Physics, now());
        self.upload_instances();

        let aspect = self.width as f32 / self.height as f32;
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
        // The page may put the camera where it likes, for filming a game.
        let car = self
            .driving
            .and_then(|i| self.traffic.as_ref()?.0.cars.get(i));
        let (eye, at) = rr_play::edit::film_camera(car).unwrap_or((eye, at));
        #[allow(deprecated)]
        let vp =
            Mat4::perspective_rh_gl(0.8, aspect, 1.0, 2000.0) * Mat4::look_at_rh(eye, at, Vec3::Y);
        let (centre, half) = light::shadow_area(self.map_lo, self.map_hi, close.then_some(at));
        let reach = self.map_hi.y - self.map_lo.y + 20.0;
        let mut light_vp = light::shadow_matrix(centre, half, reach, true);
        // Following the character: a finer shadow map near the camera too.
        let near_vp = (close && self.shadows && self.near_shadows).then(|| {
            let (c, h) = light::near_shadow_area(eye, at);
            light::shadow_matrix(c, h, reach, true)
        });
        // Drawn plainly for want of speed, the far shadows are drawn anew every third frame only
        // (the near ones, where a lag would show, every frame).
        let old = self
            .far_sun
            .filter(|_| self.level >= 2 && near_vp.is_some() && !self.fitted.is_multiple_of(3));
        light_vp = old.unwrap_or(light_vp);
        self.far_sun = Some(light_vp);
        self.prof.lap(Stage::Upload, now());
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
        self.lid_view = [light_vp, vp];
        let gl = &self.gl;

        // 1. The sun's view: depth only, into the shadow map (unless shadows are off).
        if self.shadows {
            let size = light::SHADOW_SIZE as i32;
            gl.viewport(0, 0, size, size);
            gl.use_program(Some(&self.shadow.prog));
            gl.uniform_matrix4fv_with_f32_array(
                Some(&self.shadow.light_vp),
                false,
                &light_vp.to_cols_array(),
            );
            gl.enable(GL::POLYGON_OFFSET_FILL);
            gl.polygon_offset(2.0, 4.0);
            if old.is_none() {
                gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.shadow.fbo));
                gl.clear(GL::DEPTH_BUFFER_BIT);
                self.draw_scene(true);
            }
            // The finer map near the camera: the same, in the sun's nearer view.
            if let Some(nv) = near_vp {
                gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.shadow.near.0));
                gl.clear(GL::DEPTH_BUFFER_BIT);
                gl.use_program(Some(&self.shadow.prog));
                gl.uniform_matrix4fv_with_f32_array(
                    Some(&self.shadow.light_vp),
                    false,
                    &nv.to_cols_array(),
                );
                self.lid_view[0] = nv;
                self.draw_scene(true);
                self.lid_view[0] = light_vp;
            }
            gl.disable(GL::POLYGON_OFFSET_FILL);
        }

        // 2. The picture: the scene, lit, shadowed and hazy; then the sky, only where nothing else
        //    is (drawn last at the far end of the depth range, so covered pixels cost nothing).
        gl.bind_framebuffer(GL::FRAMEBUFFER, self.post.as_ref().map(|b| &b.at.scene));
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        gl.color_mask(true, true, true, true);
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);
        // On the screen itself, alpha is not written (it says how much things glow).
        gl.color_mask(true, true, true, self.post.is_some());
        gl.use_program(Some(&self.main.prog));
        gl.uniform_matrix4fv_with_f32_array(Some(&self.main.view_proj), false, &vp.to_cols_array());
        gl.uniform1f(Some(&self.main.clock), ((now() / 1000.0) % 3600.0) as f32);
        gl.uniform_matrix4fv_with_f32_array(
            Some(&self.main.light_vp),
            false,
            &light_vp.to_cols_array(),
        );
        gl.uniform3f(Some(&self.main.eye), eye.x, eye.y, eye.z);
        gl.uniform1f(
            Some(&self.main.near_on),
            if near_vp.is_some() { 1.0 } else { 0.0 },
        );
        if let Some(nv) = near_vp {
            gl.uniform_matrix4fv_with_f32_array(
                Some(&self.main.light_near),
                false,
                &nv.to_cols_array(),
            );
            gl.active_texture(GL::TEXTURE4);
            gl.bind_texture(GL::TEXTURE_2D, Some(&self.shadow.near.1));
        }
        if let (true, Some((lamps, _))) = (self.night, &self.lamps) {
            let lit = lamps.nearest(at);
            gl.uniform4fv_with_f32_array(Some(&self.main.lamps), lit.as_flattened());
        }
        if let (true, Some((signs, _))) = (self.night, &self.neon) {
            let (lit, colours) = signs.nearest(at + (at - eye).normalize_or_zero() * 12.0);
            gl.uniform4fv_with_f32_array(Some(&self.main.neon[0]), lit.as_flattened());
            gl.uniform3fv_with_f32_array(Some(&self.main.neon[1]), colours.as_flattened());
        }
        // The driven car's headlights, on at night.
        let beam = match (self.night, self.driving, &self.traffic) {
            (true, Some(i), Some((t, _))) => t.beam(i),
            _ => None,
        };
        let (b, way) = beam.unwrap_or_default();
        gl.uniform4f(
            Some(&self.main.beam[0]),
            b.x,
            b.y,
            b.z,
            if beam.is_some() { 1.0 } else { 0.0 },
        );
        gl.uniform3f(Some(&self.main.beam[1]), way.x, way.y, way.z);
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.shadow.tex));
        self.draw_scene(false);
        gl.use_program(Some(&self.sky.prog));
        gl.uniform_matrix4fv_with_f32_array(
            Some(&self.sky.inv_vp),
            false,
            &vp.inverse().to_cols_array(),
        );
        gl.uniform3f(Some(&self.sky.eye), eye.x, eye.y, eye.z);
        gl.bind_vertex_array(None);
        for loc in 0..7 {
            gl.disable_vertex_attrib_array(loc);
        }
        gl.depth_func(GL::LEQUAL);
        gl.depth_mask(false);
        self.drew(1);
        gl.draw_arrays(GL::TRIANGLES, 0, 3);
        let mut soft = std::mem::take(&mut self.mats);
        soft.clear();
        let air = if self.night { 0.26 } else { 0.8 };
        self.debris.0.soft(
            eye,
            |p| match (self.night, &self.neon) {
                (true, Some((signs, _))) => signs.light_at(p).map(|x| (x + air).min(1.0)),
                _ => [air; 3],
            },
            &mut soft,
        );
        if !soft.is_empty() {
            self.drew(2 * (soft.len() / 8) as u64);
            self.puffs.draw(gl, &soft, vp, eye, at);
        }
        self.mats = soft;
        gl.depth_mask(true);
        gl.depth_func(GL::LESS);
        // 3. After the picture: the glow over it, onto the screen.
        if let Some(p) = &self.post {
            // How the camera moved since the last frame (nothing on the first).
            let reproj = self.last_vp.unwrap_or(vp) * vp.inverse();
            p.finish(gl, reproj, light::BLUR_SHUTTER);
        }
        self.last_vp = Some(vp);
        #[cfg(not(feature = "physics"))]
        let _ = dt;

        let ms = now();
        self.worked = ms - began;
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
            let share = |r: &Vec<(u32, u32)>| {
                r.iter().map(|x| x.1).sum::<u32>() as f32 * 100.0 / (self.map.1 as f32).max(1.0)
            };
            log(&format!(
                "rr-map eye={:.0}% sun={:.0}% flakes={} dust={}",
                share(&self.runs[1]),
                share(&self.runs[0]),
                self.effects.flake_count(),
                self.effects.dust_count()
            ));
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
