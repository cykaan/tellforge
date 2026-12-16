//! Rustreal trial player (measurement 3): the thin player drawing with WebGL2 directly instead of
//! through wgpu. Same files, same scene, same logs ("rr-ready", "rr-fps N"); only the drawing
//! layer differs, to measure what wgpu costs in the browser.

#[cfg(feature = "physics")]
use glam::Quat;
use glam::{Mat4, Vec3};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{WebGl2RenderingContext as GL, WebGlBuffer, WebGlProgram, WebGlUniformLocation};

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
    /// Where the camera stands and what it looks at, when the recipe asks to see the crowd.
    eye: Option<[Vec3; 2]>,
    /// The player's character: walking speed (x, z), running speed, where it starts, then how far
    /// each action carries it.
    player: Vec<f32>,
    /// Falling boxes, from the recipe's `[physics]` part: (count, size, spread).
    boxes: Option<(usize, f32, f32)>,
    /// Where walkers start (x, z), chosen by the factory on open ground; empty: a grid.
    spots: Vec<[f32; 2]>,
    /// Walking speed when the game has a ground file: walkers then find their own way.
    speed: Option<f32>,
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
        eye: None,
        player: Vec::new(),
        boxes: None,
        spots: Vec::new(),
        speed: None,
    }
}

const VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos; layout(location=1) in vec3 normal; layout(location=2) in vec3 color;
layout(location=3) in mat4 model;
uniform mat4 view_proj;
out vec3 v_normal; out vec3 v_color;
void main() {
    gl_Position = view_proj * model * vec4(pos, 1.0);
    v_normal = normalize((model * vec4(normal, 0.0)).xyz);
    v_color = color;
}"#;

const FS: &str = r#"#version 300 es
precision mediump float;
uniform vec3 light;
in vec3 v_normal; in vec3 v_color;
out vec4 o;
void main() {
    float d = max(dot(normalize(v_normal), normalize(light)), 0.0);
    vec3 c = v_color * (0.35 + 0.65 * d);
    // Model colours are linear; the screen wants sRGB (wgpu does this step by itself).
    o = vec4(mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)), 1.0);
}"#;

/// One mesh of the walker, drawn for every robot with the robots' matrices.
struct Part {
    node: usize,
    vbuf: WebGlBuffer,
    inst: WebGlBuffer,
    count: i32,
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
    view_proj: WebGlUniformLocation,
    map: (WebGlBuffer, i32),
    parts: Vec<Part>,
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
    ready: bool,
    near: bool,
    eye: Option<[Vec3; 2]>,
}

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

fn program(gl: &GL) -> Result<WebGlProgram, JsValue> {
    let p = gl.create_program().ok_or("no program")?;
    for (kind, src) in [(GL::VERTEX_SHADER, VS), (GL::FRAGMENT_SHADER, FS)] {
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

fn upload(gl: &GL, target: u32, data: &[f32], usage: u32) -> Result<WebGlBuffer, JsValue> {
    let b = gl.create_buffer().ok_or("no buffer")?;
    gl.bind_buffer(target, Some(&b));
    gl.buffer_data_with_array_buffer_view(target, &js_sys::Float32Array::from(data), usage);
    Ok(b)
}

/// Vertex layout: position, normal, colour (9 floats) from `vbuf`, model matrix per robot from
/// `inst` (or one fixed identity matrix for the map).
fn bind(gl: &GL, vbuf: &WebGlBuffer, inst: Option<&WebGlBuffer>) {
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
                gl.vertex_attrib_pointer_with_i32(3 + c, 4, GL::FLOAT, false, 64, c as i32 * 16);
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
        // Same as wgpu's WebGL context: no edge smoothing (antialias), so the measurement is fair.
        let opts = js_sys::Object::new();
        js_sys::Reflect::set(&opts, &"antialias".into(), &false.into())?;
        let gl: GL = canvas
            .get_context_with_context_options("webgl2", &opts)?
            .ok_or("WebGL2 is not available")?
            .dyn_into()?;

        let map_rrm = fetch("map.rrm").await?;
        let map = rr_format::decode(&map_rrm).map_err(|e| JsValue::from_str(&e))?;
        let normals = rr_format::normals(&map);
        let mut colors = vec![[0.8f32; 3]; map.positions.len()];
        for g in &map.groups {
            colors[g.first as usize..(g.first + g.count) as usize].fill(g.color);
        }
        let mut verts = Vec::with_capacity(map.indices.len() * 9);
        for &i in &map.indices {
            let i = i as usize;
            verts.extend(map.positions[i]);
            verts.extend(normals[i]);
            verts.extend(colors[i]);
        }
        let map_buf = upload(&gl, GL::ARRAY_BUFFER, &verts, GL::STATIC_DRAW)?;

        let cfg = game_config();
        // A game can have a player and nobody else.
        let walker = if cfg.walkers > 0 {
            let file = fetch("walker.rra").await?;
            rr_format::decode_model(&file).map_err(|e| JsValue::from_str(&e))?
        } else {
            rr_format::Model::default()
        };
        let n = cfg.walkers;
        let walkers = match cfg.speed {
            // The game has a ground file: walkers find their own way over it.
            Some(speed) if !cfg.spots.is_empty() => {
                let ground =
                    rr_nav::decode(&fetch("ground.rrn").await?, &map.positions, &map.indices)
                        .map_err(|e| JsValue::from_str(&e))?;
                let starts = &cfg.spots[..n.min(cfg.spots.len())];
                rr_play::Walkers::own_way(&walker, ground, starts, speed)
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
        let hero = match cfg.player[..] {
            [wx, wz, rx, rz, x, z, ref carry @ ..] => {
                let err = |e: String| JsValue::from_str(&e);
                let ground =
                    rr_nav::decode(&fetch("ground.rrn").await?, &map.positions, &map.indices)
                        .map_err(err)?;
                let m = rr_format::decode_model(&fetch("hero.rra").await?).map_err(err)?;
                let speeds = [[wx, wz], [rx, rz]];
                let sky = fetch("sky.bits").await?;
                let h = rr_play::Hero::new(&m, speeds, carry, [x, z], &ground, sky).map_err(err)?;
                Some((h, ground, m))
            }
            _ => None,
        };
        // The map's extent, for the camera.
        let (mut map_lo, mut map_hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &map.positions {
            map_lo = map_lo.min(Vec3::from(*p));
            map_hi = map_hi.max(Vec3::from(*p));
        }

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
                })
            };
            model.parts.iter().map(part).collect()
        };
        let parts = parts_of(&walker, n)?;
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

        let prog = program(&gl)?;
        gl.use_program(Some(&prog));
        let view_proj = gl
            .get_uniform_location(&prog, "view_proj")
            .ok_or("no view_proj")?;
        gl.uniform3f(
            gl.get_uniform_location(&prog, "light").as_ref(),
            0.4,
            1.0,
            0.6,
        );
        gl.enable(GL::DEPTH_TEST);
        gl.viewport(0, 0, width as i32, height as i32);
        // The wgpu player's sky (0.62, 0.75, 0.88 linear) in sRGB.
        let srgb = |c: f32| {
            if c <= 0.0031308 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        };
        gl.clear_color(srgb(0.62), srgb(0.75), srgb(0.88), 1.0);
        Ok(App {
            gl,
            width,
            height,
            view_proj,
            map: (map_buf, (verts.len() / 9) as i32),
            parts,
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
            ready: false,
            near: cfg.near,
            eye: cfg.eye,
        })
    }

    fn frame(&mut self) {
        let gl = &self.gl;
        let now_ms = now();
        let dt = ((now_ms - self.last) / 1000.0) as f32;
        self.last = now_ms;
        self.walkers
            .update(((now_ms - self.start) / 1000.0) as f32, dt);
        if let Some((hero, ground, _)) = &mut self.hero {
            self.walkers.places(&mut self.others);
            hero.update(dt, &rr_play::Input::read(), ground, &self.others);
        }
        let aspect = self.width as f32 / self.height as f32;
        #[allow(deprecated)]
        let vp = Mat4::perspective_rh_gl(0.8, aspect, 1.0, 2000.0) * {
            let (eye, at) = match (self.eye, &self.hero) {
                (_, Some((hero, ..))) => hero.camera(),
                (Some([eye, at]), _) if !self.near => (eye, at),
                _ => rr_play::camera(self.map_lo, self.map_hi, self.walkers.first(), self.near),
            };
            Mat4::look_at_rh(eye, at, Vec3::Y)
        };
        gl.uniform_matrix4fv_with_f32_array(Some(&self.view_proj), false, &vp.to_cols_array());
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        bind(gl, &self.map.0, None);
        gl.draw_arrays(GL::TRIANGLES, 0, self.map.1);
        let n = self.walkers.count() as i32;
        for part in &self.parts {
            self.mats.clear();
            self.walkers.instances(part.node, &mut self.mats);
            gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
            gl.buffer_sub_data_with_i32_and_array_buffer_view(
                GL::ARRAY_BUFFER,
                0,
                &js_sys::Float32Array::from(self.mats.as_slice()),
            );
            bind(gl, &part.vbuf, Some(&part.inst));
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, n);
        }
        if let Some((hero, _, parts)) = &self.hero {
            for part in parts {
                let m = hero.node(part.node).to_cols_array();
                gl.bind_buffer(GL::ARRAY_BUFFER, Some(&part.inst));
                gl.buffer_sub_data_with_i32_and_array_buffer_view(
                    GL::ARRAY_BUFFER,
                    0,
                    &js_sys::Float32Array::from(&m[..]),
                );
                bind(gl, &part.vbuf, Some(&part.inst));
                gl.draw_arrays_instanced(GL::TRIANGLES, 0, part.count, 1);
            }
        }
        #[cfg(feature = "physics")]
        if let Some(b) = &mut self.boxes {
            b.world.advance(dt);
            b.world.box_poses(&mut b.poses);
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
            gl.buffer_sub_data_with_i32_and_array_buffer_view(
                GL::ARRAY_BUFFER,
                0,
                &js_sys::Float32Array::from(self.mats.as_slice()),
            );
            bind(gl, &b.mesh.vbuf, Some(&b.mesh.inst));
            gl.draw_arrays_instanced(GL::TRIANGLES, 0, 36, b.poses.len() as i32);
        }
        #[cfg(not(feature = "physics"))]
        let _ = dt;

        let ms = now();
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

/// The requestAnimationFrame callback, kept alive by itself.
type FrameLoop = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

#[wasm_bindgen(start)]
pub fn start() {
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
        *g.borrow_mut() = Some(Closure::new(move || {
            app.borrow_mut().frame();
            request_frame(f.borrow().as_ref().unwrap());
        }));
        request_frame(g.borrow().as_ref().unwrap());
    });
}

fn request_frame(f: &Closure<dyn FnMut()>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .unwrap();
}
