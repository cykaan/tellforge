//! Rustreal measurement player B: a thin player on wgpu, written for this one job.
//! The static map is merged into one vertex buffer and drawn in one call; every part of the
//! walking robot is drawn for all robots at once (instancing). Logs "rr-ready" and "rr-fps N".

use glam::{Mat4, Quat, Vec3};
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

/// One mesh of the walker, drawn for every robot with the robots' matrices.
struct Part {
    node: usize,
    vbuf: wgpu::Buffer,
    count: u32,
}

/// TRS keyframes for one node property.
enum Track {
    T(Vec<f32>, Vec<Vec3>),
    R(Vec<f32>, Vec<Quat>),
    S(Vec<f32>, Vec<Vec3>),
}

struct Channel {
    node: usize,
    track: Track,
}

struct Rig {
    parents: Vec<Option<usize>>,
    rest: Vec<(Vec3, Quat, Vec3)>,
    channels: Vec<Channel>,
    duration: f32,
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
    /// Falling boxes, from the recipe's `[physics]` part: (count, size, spread).
    boxes: Option<(usize, f32, f32)>,
    /// Where walkers may stand (x, z), chosen by the factory clear of buildings; empty: a grid.
    spots: Vec<[f32; 2]>,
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
            boxes: get(&c, "physics").map(|p| {
                let num = |k: &str, d: f64| get(&p, k).and_then(|v| v.as_f64()).unwrap_or(d);
                (
                    num("boxes", 0.0) as usize,
                    num("box_size", 1.5) as f32,
                    num("spread", 60.0) as f32,
                )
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
        boxes: None,
        spots: Vec::new(),
    }
}

/// The walker's rig from the factory's `.rra` model.
fn load_rig(m: &rr_format::Model) -> Rig {
    use rr_format::Path;
    let parents = m
        .nodes
        .iter()
        .map(|n| n.parent.map(|p| p as usize))
        .collect();
    let rest = m
        .nodes
        .iter()
        .map(|n| {
            (
                Vec3::from(n.translation),
                Quat::from_array(n.rotation),
                Vec3::from(n.scale),
            )
        })
        .collect();
    let mut duration = 0.0f32;
    let channels = m
        .channels
        .iter()
        .map(|c| {
            duration = duration.max(c.times.last().copied().unwrap_or(0.0));
            let t = c.times.clone();
            let v3 = || {
                c.values
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|v| Vec3::from(*v))
                    .collect()
            };
            let track = match c.path {
                Path::Translation => Track::T(t, v3()),
                Path::Rotation => Track::R(
                    t,
                    c.values
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|v| Quat::from_array(*v))
                        .collect(),
                ),
                Path::Scale => Track::S(t, v3()),
            };
            Channel {
                node: c.node as usize,
                track,
            }
        })
        .collect();
    Rig {
        parents,
        rest,
        channels,
        duration: duration.max(0.001),
    }
}

/// Index and blend factor of time `t` in sorted keyframe times.
fn key(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() < 2 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let i = times.partition_point(|&x| x <= t).min(times.len() - 1);
    let (a, b) = (times[i - 1], times[i]);
    (i - 1, i, ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
}

/// World matrices of every node of the rig at time `t`.
fn pose(rig: &Rig, t: f32, out: &mut Vec<Mat4>) {
    let mut trs = rig.rest.clone();
    for ch in &rig.channels {
        let e = &mut trs[ch.node];
        match &ch.track {
            Track::T(ts, v) => {
                let (a, b, f) = key(ts, t);
                e.0 = v[a].lerp(v[b], f);
            }
            Track::R(ts, v) => {
                let (a, b, f) = key(ts, t);
                e.1 = v[a].slerp(v[b], f);
            }
            Track::S(ts, v) => {
                let (a, b, f) = key(ts, t);
                e.2 = v[a].lerp(v[b], f);
            }
        }
    }
    out.clear();
    out.resize(trs.len(), Mat4::IDENTITY);
    // Parents come before children in kımıltı/Sculta files, but resolve in any order.
    let mut done = vec![false; trs.len()];
    fn world(
        i: usize,
        rig: &Rig,
        trs: &[(Vec3, Quat, Vec3)],
        out: &mut [Mat4],
        done: &mut [bool],
    ) -> Mat4 {
        if done[i] {
            return out[i];
        }
        let (t, r, s) = trs[i];
        let local = Mat4::from_scale_rotation_translation(s, r, t);
        let m = match rig.parents[i] {
            Some(p) => world(p, rig, trs, out, done) * local,
            None => local,
        };
        out[i] = m;
        done[i] = true;
        m
    }
    for i in 0..trs.len() {
        world(i, rig, &trs, out, &mut done);
    }
}

const SHADER: &str = r#"
struct Globals { view_proj: mat4x4<f32>, light: vec4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;

struct VIn {
    @location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec3<f32>,
    @location(3) m0: vec4<f32>, @location(4) m1: vec4<f32>, @location(5) m2: vec4<f32>, @location(6) m3: vec4<f32>,
};
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32>, @location(1) color: vec3<f32> };

@vertex fn vs(v: VIn) -> VOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var o: VOut;
    o.clip = g.view_proj * m * vec4<f32>(v.pos, 1.0);
    o.normal = normalize((m * vec4<f32>(v.normal, 0.0)).xyz);
    o.color = v.color;
    return o;
}
@fragment fn fs(i: VOut) -> @location(0) vec4<f32> {
    let d = max(dot(normalize(i.normal), normalize(g.light.xyz)), 0.0);
    return vec4<f32>(i.color * (0.35 + 0.65 * d), 1.0);
}
"#;

/// The falling boxes: the physics world and one mesh drawn for every box.
#[cfg(feature = "physics")]
struct Boxes {
    world: rr_physics::World,
    vbuf: wgpu::Buffer,
    inst: wgpu::Buffer,
    size: f32,
    poses: Vec<rr_physics::Pose>,
}

struct App {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    depth: wgpu::TextureView,
    map: (wgpu::Buffer, u32),
    identity: wgpu::Buffer,
    parts: Vec<Part>,
    rig: Rig,
    offsets: Vec<Vec3>,
    inst: Vec<wgpu::Buffer>,
    #[cfg(feature = "physics")]
    boxes: Option<Boxes>,
    last: f64,
    scratch: Vec<Mat4>,
    start: f64,
    frames: u32,
    since: f64,
    ready: bool,
    near: bool,
}

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

fn depth_view(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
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
        let (map_rrm, walker_rra) = (fetch("map.rrm").await?, fetch("walker.rra").await?);
        let map = rr_format::decode(&map_rrm).map_err(|e| JsValue::from_str(&e))?;
        let normals = rr_format::normals(&map);
        let mut colors = vec![[0.8f32; 3]; map.positions.len()];
        for g in &map.groups {
            colors[g.first as usize..(g.first + g.count) as usize].fill(g.color);
        }
        let verts: Vec<Vertex> = map
            .indices
            .iter()
            .map(|&i| Vertex {
                pos: map.positions[i as usize],
                normal: normals[i as usize],
                color: colors[i as usize],
            })
            .collect();
        let map_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("map"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        });

        // The walker: one buffer per mesh, in the node's own space.
        let walker = rr_format::decode_model(&walker_rra).map_err(|e| JsValue::from_str(&e))?;
        let rig = load_rig(&walker);
        let parts = walker
            .parts
            .iter()
            .map(|p| Part {
                node: p.node as usize,
                count: p.vertices.len() as u32,
                vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("part"),
                    contents: bytemuck::cast_slice(&p.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            })
            .collect::<Vec<_>>();
        let cfg = game_config();
        let n = cfg.walkers;
        let side = (n as f32).sqrt().ceil() as usize;
        let d = cfg.spacing;
        let offsets: Vec<Vec3> = if cfg.spots.is_empty() {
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
            // The factory's places: as many as asked, or all there are.
            cfg.spots
                .iter()
                .take(n)
                .map(|s| Vec3::new(s[0], 0.0, s[1]))
                .collect()
        };
        let inst = parts
            .iter()
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("instances"),
                    size: (n.max(1) * 64) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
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
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let vattrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3];
        let iattrs = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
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
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let depth = depth_view(&device, w, h);
        Ok(App {
            surface,
            device,
            queue,
            config,
            pipeline,
            globals,
            bind,
            depth,
            map: (map_buf, verts.len() as u32),
            identity,
            parts,
            rig,
            offsets,
            inst,
            #[cfg(feature = "physics")]
            boxes,
            last: now(),
            scratch: Vec::new(),
            start: now(),
            frames: 0,
            since: now(),
            ready: false,
            near: cfg.near,
        })
    }

    fn frame(&mut self) {
        let t = ((now() - self.start) / 1000.0) as f32 % self.rig.duration;
        pose(&self.rig, t, &mut self.scratch);
        for (part, buf) in self.parts.iter().zip(&self.inst) {
            let mats: Vec<[f32; 16]> = self
                .offsets
                .iter()
                .map(|o| (Mat4::from_translation(*o) * self.scratch[part.node]).to_cols_array())
                .collect();
            self.queue.write_buffer(buf, 0, bytemuck::cast_slice(&mats));
        }
        let now_ms = now();
        let dt = ((now_ms - self.last) / 1000.0) as f32;
        self.last = now_ms;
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
        let aspect = self.config.width as f32 / self.config.height as f32;
        #[allow(deprecated)]
        let vp = Mat4::perspective_rh(0.8, aspect, 1.0, 2000.0)
            * if self.near {
                Mat4::look_at_rh(
                    Vec3::new(-52.0, 10.0, -36.0),
                    Vec3::new(-54.0, 1.0, -58.0),
                    Vec3::Y,
                )
            } else {
                Mat4::look_at_rh(Vec3::new(0.0, 140.0, 220.0), Vec3::ZERO, Vec3::Y)
            };
        let mut g = vp.to_cols_array().to_vec();
        g.extend([0.4, 1.0, 0.6, 0.0]);
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&g));

        let out = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => return,
        };
        let view = out.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.62,
                            g: 0.75,
                            b: 0.88,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.map.0.slice(..));
            pass.set_vertex_buffer(1, self.identity.slice(..));
            pass.draw(0..self.map.1, 0..1);
            let n = self.offsets.len() as u32;
            for (part, buf) in self.parts.iter().zip(&self.inst) {
                pass.set_vertex_buffer(0, part.vbuf.slice(..));
                pass.set_vertex_buffer(1, buf.slice(..));
                pass.draw(0..part.count, 0..n);
            }
            #[cfg(feature = "physics")]
            if let Some(b) = &self.boxes {
                pass.set_vertex_buffer(0, b.vbuf.slice(..));
                pass.set_vertex_buffer(1, b.inst.slice(..));
                pass.draw(0..36, 0..b.poses.len() as u32);
            }
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(out);

        let ms = now();
        if !self.ready {
            self.ready = true;
            self.since = ms;
            log(&format!("rr-ready walkers={}", self.offsets.len()));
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
