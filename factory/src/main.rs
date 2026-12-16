//! `rr`: Rustreal's factory. Reads a recipe, runs Fl0wers (level), kımıltı and Sculta-TR
//! (moving models), and writes a folder that opens as the game in any browser.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const HELP: &str = "rr - Rustreal factory: build a game from a recipe

USAGE:
  rr check <recipe.toml>             check the recipe and say in plain words what it will build
  rr build <recipe.toml> -o <dir>    build the game into <dir> (open <dir>/index.html via any web server)

BUILD OPTIONS:
  --player <dir>     the built player (default: players/thin/pkg, made by scripts/build-player.sh);
                     games with [physics] use the same path with -physics added
  --fl0wers <path>   Fl0wers program   (else env RR_FL0WERS, else `fl0wers` on PATH)
  --kimilti <path>   kımıltı program   (else env RR_KIMILTI, else `kimilti` on PATH)
  --sculta <path>    Sculta-TR program (else env RR_SCULTA or SCULTA, else what kımıltı finds)

Exit codes: 0 ok, 1 recipe or tool error, 2 bad command line.";

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Recipe {
    name: String,
    map: Map,
    #[serde(default)]
    crowd: Vec<Crowd>,
    #[serde(default)]
    camera: Camera,
    /// Only games with this part get the player built with physics.
    physics: Option<Physics>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Physics {
    /// Boxes dropped over the map.
    #[serde(default)]
    boxes: usize,
    #[serde(default = "box_size")]
    box_size: f32,
    /// Half the side of the square they fall over, around the map's centre, metres.
    #[serde(default = "spread")]
    spread: f32,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Map {
    osm: Option<PathBuf>,
    place: Option<String>,
    radius: Option<u32>,
    season: Option<String>,
    ruin: Option<String>,
    ruin_level: Option<f32>,
    /// Any other Fl0wers build options, passed as they are.
    #[serde(default)]
    extra: Vec<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Crowd {
    model: PathBuf,
    #[serde(default = "one")]
    count: usize,
    #[serde(default = "sixteen")]
    spacing: f32,
    /// Clips to play one after another: "koş" or "koş 4" (seconds). None: the first, over and over.
    #[serde(default)]
    play: Vec<String>,
    /// After the last clip, from the top again; otherwise stay in it.
    #[serde(default = "yes")]
    again: bool,
    /// Seconds to ease from one clip into the next.
    #[serde(default = "blend")]
    blend: f32,
}

#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
struct Camera {
    #[serde(default)]
    view: View,
}

#[derive(Deserialize, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum View {
    #[default]
    Far,
    Near,
    Crowd,
}

fn one() -> usize {
    1
}
fn sixteen() -> f32 {
    16.0
}
fn yes() -> bool {
    true
}
fn blend() -> f32 {
    0.2
}
fn box_size() -> f32 {
    1.5
}
fn spread() -> f32 {
    60.0
}

/// Reads a recipe and checks what the current player can do with it.
fn load(path: &Path) -> Result<Recipe, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r: Recipe = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    match (&r.map.osm, &r.map.place) {
        (Some(_), Some(_)) => return Err("map: give either osm or place, not both".into()),
        (None, None) => return Err("map: needs osm = \"file.osm\" or place = \"name\"".into()),
        (Some(f), None) if !dir.join(f).is_file() => {
            return Err(format!("map: osm file {} not found", dir.join(f).display()));
        }
        _ => {}
    }
    if r.map.radius.is_some() && r.map.place.is_none() {
        return Err("map: radius only goes with place".into());
    }
    if let Some(s) = &r.map.season
        && !["summer", "autumn", "winter"].contains(&s.as_str())
    {
        return Err(format!(
            "map: season must be summer, autumn or winter, not {s:?}"
        ));
    }
    if r.crowd.len() > 1 {
        return Err("crowd: the player can show one kind of crowd for now".into());
    }
    for c in &r.crowd {
        if !dir.join(&c.model).is_file() {
            return Err(format!(
                "crowd: model {} not found",
                dir.join(&c.model).display()
            ));
        }
        if c.model.extension().and_then(|e| e.to_str()) != Some("kimilti") {
            return Err("crowd: model must be a .kimilti file (shape and motion together)".into());
        }
        if !(1..=10_000).contains(&c.count) {
            return Err("crowd: count must be between 1 and 10000".into());
        }
        if c.spacing.is_nan() || c.spacing <= 0.0 {
            return Err("crowd: spacing must be above 0".into());
        }
        if !(0.0..=5.0).contains(&c.blend) {
            return Err("crowd: blend must be between 0 and 5 seconds".into());
        }
        if let Some(p) = c.play.iter().find(|p| p.trim().is_empty()) {
            return Err(format!(
                "crowd: play has an empty clip name ({p:?}); write for example play = [\"koş 4\", \"vur\"]"
            ));
        }
    }
    if r.camera.view == View::Crowd && r.crowd.is_empty() {
        return Err("camera: view = \"crowd\" needs a [[crowd]]".into());
    }
    if let Some(p) = &r.physics {
        if p.boxes > 5_000 {
            return Err("physics: boxes must be 5000 or fewer".into());
        }
        if p.box_size.is_nan() || !(0.1..=20.0).contains(&p.box_size) {
            return Err("physics: box_size must be between 0.1 and 20 metres".into());
        }
        if p.spread.is_nan() || !(0.0..=2000.0).contains(&p.spread) {
            return Err("physics: spread must be between 0 and 2000 metres".into());
        }
    }
    Ok(r)
}

fn summary(r: &Recipe) -> String {
    let mut s = format!("Game: {}\n", r.name);
    match (&r.map.osm, &r.map.place) {
        (Some(f), _) => s += &format!("Map: from {} (Fl0wers)", f.display()),
        (_, Some(p)) => {
            s += &format!(
                "Map: {p}, {} m around (Fl0wers, downloaded)",
                r.map.radius.unwrap_or(250)
            )
        }
        _ => {}
    }
    if let Some(x) = &r.map.season {
        s += &format!(", {x}");
    }
    if let Some(x) = &r.map.ruin {
        s += &format!(", ruin: {x}");
    }
    s += "\n";
    for c in &r.crowd {
        s += &format!(
            "Crowd: {} x {} ({} m apart; kımıltı + Sculta-TR)\n",
            c.count,
            c.model.display(),
            c.spacing
        );
        if !c.play.is_empty() {
            let end = if c.again {
                "and again"
            } else {
                "and stays there"
            };
            s += &format!("  does: {}, {end}\n", c.play.join(", "));
        }
    }
    if let Some(p) = &r.physics {
        s += &format!(
            "Physics: {} boxes of {} m dropped within {} m of the centre (Rapier)\n",
            p.boxes, p.box_size, p.spread
        );
    }
    s += &format!(
        "Camera: {}\n",
        match r.camera.view {
            View::Near => "near (street level)",
            View::Crowd => "crowd (in front of the crowd)",
            View::Far => "far (whole map)",
        }
    );
    s
}

/// A tool's path: the flag, then the environment, then the name on PATH.
fn tool(flag: Option<&str>, vars: &[&str], name: &str) -> String {
    flag.map(str::to_string)
        .or_else(|| {
            vars.iter()
                .find_map(|v| env::var(v).ok().filter(|s| !s.is_empty()))
        })
        .unwrap_or_else(|| name.to_string())
}

fn run(what: &str, mut cmd: Command) -> Result<(), String> {
    eprintln!("  {what}...");
    let out = cmd
        .output()
        .map_err(|e| format!("{what}: could not start {:?}: {e}", cmd.get_program()))?;
    if !out.status.success() {
        return Err(format!(
            "{what} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

/// The level as one `.rrm` mesh: every mesh moved to its place, one colour group per primitive.
fn map_from_glb(glb: &[u8]) -> Result<rr_format::MapMesh, String> {
    use glam::{Mat4, Vec3};
    let g = gltf::Gltf::from_slice(glb).map_err(|e| format!("map .glb: {e}"))?;
    let blob = g.blob.as_deref().unwrap_or(&[]);
    let mut m = rr_format::MapMesh::default();
    for scene in g.scenes() {
        let mut stack: Vec<(gltf::Node, Mat4)> =
            scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let t = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            for p in node.mesh().iter().flat_map(|mesh| mesh.primitives()) {
                let r = p.reader(|_| Some(blob));
                let Some(pos) = r.read_positions() else {
                    continue;
                };
                let first = m.positions.len() as u32;
                m.positions
                    .extend(pos.map(|v| t.transform_point3(Vec3::from(v)).to_array()));
                let count = m.positions.len() as u32 - first;
                match r.read_indices() {
                    Some(i) => m.indices.extend(i.into_u32().map(|i| i + first)),
                    None => m.indices.extend(first..first + count),
                }
                let c = p.material().pbr_metallic_roughness().base_color_factor();
                m.groups.push(rr_format::Group {
                    first,
                    count,
                    color: [c[0], c[1], c[2]],
                });
            }
            stack.extend(node.children().map(|c| (c, t)));
        }
    }
    Ok(m)
}

/// A moving model as `.rra`: node tree, each node's triangles, and every clip. What it plays is
/// chosen afterwards ([`direct`]).
fn model_from_glb(glb: &[u8]) -> Result<rr_format::Model, String> {
    use gltf::animation::util::ReadOutputs as O;
    use rr_format::{Channel, Node, Part, Path};
    let g = gltf::Gltf::from_slice(glb).map_err(|e| format!("model .glb: {e}"))?;
    let blob = g.blob.as_deref().unwrap_or(&[]);
    let mut m = rr_format::Model::default();
    let mut parents = vec![None; g.nodes().count()];
    for node in g.nodes() {
        for c in node.children() {
            parents[c.index()] = Some(node.index() as u32);
        }
    }
    for node in g.nodes() {
        let (t, r, s) = node.transform().decomposed();
        m.nodes.push(Node {
            parent: parents[node.index()],
            translation: t,
            rotation: r,
            scale: s,
        });
        let Some(mesh) = node.mesh() else { continue };
        let mut vertices = Vec::new();
        for p in mesh.primitives() {
            let r = p.reader(|_| Some(blob));
            let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
            let nor: Vec<[f32; 3]> = r
                .read_normals()
                .map(|i| i.collect())
                .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; pos.len()]);
            let c = p.material().pbr_metallic_roughness().base_color_factor();
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            for i in idx {
                let (p, n) = (pos[i as usize], nor[i as usize]);
                vertices.push([p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2]]);
            }
        }
        m.parts.push(Part {
            node: node.index() as u32,
            vertices,
        });
    }
    for anim in g.animations() {
        let (mut channels, mut seconds) = (Vec::new(), 0.0f32);
        for ch in anim.channels() {
            let r = ch.reader(|_| Some(blob));
            let times: Vec<f32> = r.read_inputs().map(|i| i.collect()).unwrap_or_default();
            let (path, values): (Path, Vec<f32>) = match r.read_outputs() {
                Some(O::Translations(v)) => (Path::Translation, v.flatten().collect()),
                Some(O::Rotations(v)) => (Path::Rotation, v.into_f32().flatten().collect()),
                Some(O::Scales(v)) => (Path::Scale, v.flatten().collect()),
                _ => continue,
            };
            seconds = seconds.max(times.last().copied().unwrap_or(0.0));
            let node = ch.target().node().index() as u32;
            let mut c = Channel {
                node,
                path,
                times,
                values,
            };
            if still(&mut c, &m.nodes[node as usize]) {
                continue;
            }
            channels.push(c);
        }
        // kımıltı marks the clips that go round and round this way (`klip yürü, döngü`).
        let name = anim.name().unwrap_or("");
        let bare = name.strip_suffix("_loop");
        m.clips.push(rr_format::Clip {
            name: bare.unwrap_or(name).to_string(),
            looped: bare.is_some(),
            seconds,
            channels,
        });
    }
    Ok(m)
}

/// Makes one that never changes a single key; true when even that is just the node's rest pose.
fn still(c: &mut rr_format::Channel, rest: &rr_format::Node) -> bool {
    use rr_format::Path;
    let w = c.path.width();
    let Some((first, all)) = c.values.split_at_checked(w) else {
        return true;
    };
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    if !all.chunks(w).all(|v| near(v, first)) {
        return false;
    }
    let rest: &[f32] = match c.path {
        Path::Translation => &rest.translation,
        Path::Rotation => &rest.rotation,
        Path::Scale => &rest.scale,
    };
    if near(first, rest) {
        return true;
    }
    c.values.truncate(w);
    c.times.truncate(1);
    false
}

/// Gives the model its show from the recipe and drops the clips it does not use.
fn direct(m: &mut rr_format::Model, cr: &Crowd) -> Result<(), String> {
    let mut steps: Vec<(usize, f32)> = Vec::new();
    for p in &cr.play {
        let p = p.trim();
        let find = |n: &str| m.clips.iter().position(|c| c.name == n);
        // A clip's own name may end in a number too, so the whole is tried first.
        let (name, seconds) = match (find(p), p.rsplit_once(char::is_whitespace)) {
            (None, Some((name, s))) if s.parse::<f32>().is_ok() => {
                (name.trim_end(), s.parse::<f32>().ok())
            }
            _ => (p, None),
        };
        let Some(clip) = find(name) else {
            let names: Vec<&str> = m.clips.iter().map(|c| c.name.as_str()).collect();
            return Err(format!(
                "crowd: {} has no clip {name:?}; it has: {}",
                cr.model.display(),
                names.join(", ")
            ));
        };
        let seconds = seconds.unwrap_or(m.clips[clip].seconds);
        if !(0.05..=3600.0).contains(&seconds) {
            return Err(format!(
                "crowd: {p:?} should last between 0.05 and 3600 seconds"
            ));
        }
        steps.push((clip, seconds));
    }
    if steps.is_empty()
        && let Some(c) = m.clips.first_mut()
    {
        c.looped = true;
        steps.push((0, c.seconds));
    }
    let mut used: Vec<usize> = steps.iter().map(|s| s.0).collect();
    used.sort_unstable();
    used.dedup();
    let mut i = 0..;
    m.clips.retain(|_| used.contains(&i.next().unwrap_or(0)));
    m.show = rr_format::Show {
        steps: steps
            .iter()
            .map(|&(clip, seconds)| rr_format::Step {
                clip: used.partition_point(|&u| u < clip) as u32,
                seconds,
            })
            .collect(),
        again: cr.again,
        blend: cr.blend,
    };
    Ok(())
}

/// The walk of a model: where its root nodes go during its clips (their translation keys).
fn walk_path(m: &rr_format::Model) -> Vec<[f32; 3]> {
    let root = |n: usize| m.nodes[n].parent.is_none();
    let goes = (m.clips.iter().flat_map(|c| &c.channels))
        .filter(|c| root(c.node as usize) && c.path == rr_format::Path::Translation);
    let path: Vec<[f32; 3]> = goes
        .flat_map(|c| c.values.as_chunks::<3>().0.to_vec())
        .collect();
    if path.is_empty() {
        let first = m.nodes.iter().find(|n| n.parent.is_none());
        return vec![first.map_or([0.0; 3], |n| n.translation)];
    }
    path
}

/// Where the camera stands to see the crowd, and what it looks at: the side from which the most of
/// them are in plain sight.
fn crowd_view(map: &rr_format::MapMesh, people: &[[f32; 2]]) -> Result<[[f32; 3]; 2], String> {
    let o = rr_physics::Obstacles::new(map)?;
    let n = people.len().max(1) as f32;
    let mid: [f32; 2] = std::array::from_fn(|k| people.iter().map(|p| p[k]).sum::<f32>() / n);
    let far = |p: &[f32; 2]| (p[0] - mid[0]).hypot(p[1] - mid[1]);
    let back = people.iter().map(far).fold(0.0, f32::max) * 1.3 + 6.0;
    let mut best = (-1, [0.0; 3]);
    for i in 0..16 {
        let a = i as f32 * std::f32::consts::TAU / 16.0;
        let eye = [
            mid[0] + back * a.sin(),
            1.8 + back * 0.3,
            mid[1] + back * a.cos(),
        ];
        let seen = people.iter().filter(|p| o.sees(eye, [p[0], 1.2, p[1]]));
        let seen = seen.count() as i32;
        if seen > best.0 {
            best = (seen, eye);
        }
    }
    Ok([best.1, [mid[0], 0.9, mid[1]]])
}

/// Places for walkers, nearest the map's centre first, `spacing` apart, where the whole walk is
/// free of buildings, trees and anything overhead. Gives at most `max` places.
fn free_spots(
    map: &rr_format::MapMesh,
    path: &[[f32; 3]],
    spacing: f32,
    max: usize,
) -> Result<Vec<[f32; 2]>, String> {
    if map.positions.is_empty() {
        return Ok(Vec::new());
    }
    let obstacles = rr_physics::Obstacles::new(map)?;
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &map.positions {
        lo = [lo[0].min(p[0]), lo[1].min(p[2])];
        hi = [hi[0].max(p[0]), hi[1].max(p[2])];
    }
    // The walk's own middle goes on the grid point, so the walk stays around it.
    let (mut plo, mut phi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in path {
        plo = [plo[0].min(p[0]), plo[1].min(p[2])];
        phi = [phi[0].max(p[0]), phi[1].max(p[2])];
    }
    let mid = [(plo[0] + phi[0]) / 2.0, (plo[1] + phi[1]) / 2.0];
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let (nx, nz) = (
        ((hi[0] - lo[0]) / spacing) as i32,
        ((hi[1] - lo[1]) / spacing) as i32,
    );
    let mut grid: Vec<[f32; 2]> = (-nx..=nx)
        .flat_map(|i| {
            (-nz..=nz).map(move |k| {
                [
                    centre[0] + i as f32 * spacing,
                    centre[1] + k as f32 * spacing,
                ]
            })
        })
        .filter(|g| g[0] >= lo[0] && g[0] <= hi[0] && g[1] >= lo[1] && g[1] <= hi[1])
        .collect();
    grid.sort_by(|a, b| {
        let d = |g: &[f32; 2]| (g[0] - centre[0]).powi(2) + (g[1] - centre[1]).powi(2);
        d(a).total_cmp(&d(b))
    });
    Ok(grid
        .into_iter()
        .map(|g| [g[0] - mid[0], g[1] - mid[1]])
        .filter(|s| obstacles.path_is_free(path, [s[0], 0.0, s[1]], 0.45, 1.9))
        .take(max)
        .collect())
}

fn gzip(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(data).expect("writing to memory");
    e.finish().expect("writing to memory")
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            '<' => o += "\\u003c",
            c if (c as u32) < 0x20 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

struct Opts {
    out: PathBuf,
    player: PathBuf,
    fl0wers: String,
    kimilti: String,
    sculta: Option<String>,
}

fn build(recipe: &Path, r: &Recipe, o: &Opts) -> Result<(), String> {
    let dir = recipe.parent().unwrap_or(Path::new("."));
    let work = o.out.join(".work");
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;

    // 1. The level.
    let map_glb = work.join("map.glb");
    let mut c = Command::new(&o.fl0wers);
    c.arg("build");
    match (&r.map.osm, &r.map.place) {
        (Some(f), _) => {
            c.arg(dir.join(f));
        }
        (_, Some(p)) => {
            c.args([
                "--place",
                p,
                "--radius",
                &r.map.radius.unwrap_or(250).to_string(),
            ]);
        }
        _ => {}
    }
    c.arg("-o").arg(&map_glb);
    if let Some(s) = &r.map.season {
        c.args(["--season", s]);
    }
    if let Some(s) = &r.map.ruin {
        c.args(["--ruin", s]);
    }
    if let Some(l) = r.map.ruin_level {
        c.args(["--ruin-level", &l.to_string()]);
    }
    c.args(&r.map.extra);
    run("map (Fl0wers)", c)?;

    let glb = fs::read(&map_glb).map_err(|e| format!("{}: {e}", map_glb.display()))?;
    let map = map_from_glb(&glb)?;
    let mut spots = Vec::new();
    let mut eye = None;
    let mut files = vec![("map.rrm.gz", gzip(&rr_format::encode(&map)))];

    // 2. The crowd.
    if let Some(cr) = r.crowd.first() {
        let walker = work.join("walker.glb");
        let mut c = Command::new(&o.kimilti);
        c.arg("build")
            .arg(dir.join(&cr.model))
            .arg("-o")
            .arg(&walker)
            .arg("--quiet");
        if let Some(s) = &o.sculta {
            c.args(["--sculta", s]);
        }
        run("crowd (kımıltı + Sculta-TR)", c)?;
        let glb = fs::read(&walker).map_err(|e| format!("{}: {e}", walker.display()))?;
        let mut model = model_from_glb(&glb)?;
        direct(&mut model, cr)?;
        files.push(("walker.rra.gz", gzip(&rr_format::encode_model(&model))));

        // Only where the whole walk stays clear of buildings (room for more than asked, for the
        // page's robot-count buttons).
        spots = free_spots(&map, &walk_path(&model), cr.spacing, cr.count.max(1000))?;
        let placed = spots.len().min(cr.count);
        if r.camera.view == View::Crowd {
            let path = walk_path(&model);
            let n = path.len() as f32;
            let [x, z] = [0, 2].map(|k| path.iter().map(|p| p[k]).sum::<f32>() / n);
            let at: Vec<_> = (spots[..placed].iter().map(|s| [s[0] + x, s[1] + z])).collect();
            eye = Some(crowd_view(&map, &at)?);
        }
        if placed < cr.count {
            eprintln!(
                "  warning: room for only {placed} of {} walkers on this map",
                cr.count
            );
        } else {
            eprintln!("  {placed} walkers placed clear of buildings");
        }
    }

    // 3. The player, and game.js with the settings and the models.
    // Only a game that asks for physics gets the (much larger) player built with it.
    let player = match &r.physics {
        Some(_) => {
            let mut p = o.player.clone().into_os_string();
            p.push("-physics");
            PathBuf::from(p)
        }
        None => o.player.clone(),
    };
    for f in ["index.html", "rr.js", "rr_bg.wasm"] {
        fs::copy(player.join(f), o.out.join(f)).map_err(|e| {
            let how = match r.physics {
                Some(_) => " with physics: scripts/build-player.sh <player> physics",
                None => ": scripts/build-player.sh <player>",
            };
            format!(
                "player file {}: {e} (build the player first{how})",
                player.join(f).display()
            )
        })?;
    }
    let (walkers, spacing) = r.crowd.first().map_or((0, 16.0), |c| (c.count, c.spacing));
    let physics = r.physics.as_ref().map_or(String::new(), |p| {
        format!(
            ",\"physics\":{{\"boxes\":{},\"box_size\":{},\"spread\":{}}}",
            p.boxes, p.box_size, p.spread
        )
    });
    let spots = if spots.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = spots
            .iter()
            .map(|s| format!("[{:.2},{:.2}]", s[0], s[1]))
            .collect();
        format!(",\"spots\":[{}]", list.join(","))
    };
    let eye = eye.map_or(String::new(), |[[a, b, c], [x, y, z]]| {
        format!(",\"eye\":[{a:.2},{b:.2},{c:.2},{x:.2},{y:.2},{z:.2}]")
    });
    let mut js = format!(
        "export const config = {{\"name\":{},\"walkers\":{walkers},\"spacing\":{spacing},\"near\":{}{physics}{spots}{eye}}};\nexport const files = {{\n",
        json_str(&r.name),
        r.camera.view == View::Near
    );
    for (name, data) in &files {
        js += &format!("{}:\"{}\",\n", json_str(name), base64(data));
    }
    js += "};\n";
    fs::write(o.out.join("game.js"), js).map_err(|e| e.to_string())?;
    fs::remove_dir_all(&work).ok();

    let size = |f: &str| fs::metadata(o.out.join(f)).map_or(0, |m| m.len());
    let total: u64 = ["index.html", "rr.js", "rr_bg.wasm", "game.js"]
        .iter()
        .map(|f| size(f))
        .sum();
    println!(
        "Built {} -> {} ({:.1} MB: player {:.1} MB, models {:.1} MB)",
        r.name,
        o.out.display(),
        total as f64 / 1e6,
        (size("rr.js") + size("rr_bg.wasm")) as f64 / 1e6,
        size("game.js") as f64 / 1e6
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let usage = |m: &str| {
        eprintln!("{m}\n\n{HELP}");
        ExitCode::from(2)
    };
    let (cmd, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => return usage("missing command"),
    };
    if matches!(cmd, "-h" | "--help" | "help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if cmd == "--version" {
        println!("rr {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let mut recipe = None;
    let mut flags = std::collections::HashMap::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" | "--player" | "--fl0wers" | "--kimilti" | "--sculta" => match it.next()
            {
                Some(v) => {
                    flags.insert(if a == "-o" { "--out" } else { a.as_str() }, v.clone());
                }
                None => return usage(&format!("{a} needs a value")),
            },
            s if s.starts_with('-') => return usage(&format!("unknown option {s}")),
            s if recipe.is_none() => recipe = Some(PathBuf::from(s)),
            s => return usage(&format!("unexpected argument {s}")),
        }
    }
    let Some(recipe) = recipe else {
        return usage("missing recipe file");
    };
    let r = match load(&recipe) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("recipe error: {e}");
            return ExitCode::from(1);
        }
    };
    match cmd {
        "check" => {
            print!("{}", summary(&r));
            ExitCode::SUCCESS
        }
        "build" => {
            let Some(out) = flags.get("--out") else {
                return usage("build needs -o <dir>");
            };
            let o = Opts {
                out: out.into(),
                player: flags
                    .get("--player")
                    .map_or("players/thin/pkg".into(), PathBuf::from),
                fl0wers: tool(
                    flags.get("--fl0wers").map(String::as_str),
                    &["RR_FL0WERS"],
                    "fl0wers",
                ),
                kimilti: tool(
                    flags.get("--kimilti").map(String::as_str),
                    &["RR_KIMILTI"],
                    "kimilti",
                ),
                sculta: flags.get("--sculta").cloned().or_else(|| {
                    ["RR_SCULTA", "SCULTA"]
                        .iter()
                        .find_map(|v| env::var(v).ok())
                }),
            };
            eprint!("{}", summary(&r));
            match build(&recipe, &r, &o) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("build error: {e}");
                    ExitCode::from(1)
                }
            }
        }
        c => usage(&format!("unknown command {c}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn example_recipe_loads() {
        let r = load(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../games/mahalle/recipe.toml"
        )))
        .unwrap();
        assert_eq!(r.crowd[0].count, 100);
        assert!(summary(&r).contains("Mahalle"));
    }

    #[test]
    fn physics_recipe_loads_and_is_checked() {
        let r = load(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../games/kutu-yagmuru/recipe.toml"
        )))
        .unwrap();
        assert!(r.physics.as_ref().is_some_and(|p| p.boxes > 0));
        assert!(summary(&r).contains("Rapier"));
        let bad =
            toml::from_str::<Recipe>("name='x'\n[map]\nosm='a'\n[physics]\nbox_size=0").unwrap();
        assert!(bad.physics.unwrap().box_size == 0.0); // parses; load() refuses it
    }

    #[test]
    fn unknown_keys_are_refused() {
        let e = toml::from_str::<Recipe>("name='x'\n[map]\nosm='a'\nseasn='winter'").unwrap_err();
        assert!(e.to_string().contains("seasn"));
    }

    #[test]
    fn test_map_shrinks_and_reads_back() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let m = map_from_glb(&glb).unwrap();
        assert_eq!(m.indices.len(), 110_568);
        let packed = gzip(&rr_format::encode(&m));
        assert!(packed.len() * 10 < glb.len(), "{} bytes", packed.len());
        assert_eq!(
            rr_format::decode(&rr_format::encode(&m)).unwrap().indices,
            m.indices
        );
    }

    #[test]
    fn test_walker_converts_with_its_animation() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/walker.glb"
        ))
        .unwrap();
        let m = model_from_glb(&glb).unwrap();
        assert_eq!(m.nodes.len(), 12);
        assert_eq!(
            m.parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
            3204
        );
        assert_eq!(m.clips.len(), 1);
        assert!(!m.clips[0].channels.is_empty());
        assert_eq!(
            rr_format::decode_model(&rr_format::encode_model(&m)).unwrap(),
            m
        );
    }

    /// Physics on the real test town: 200 boxes, 15 seconds.
    #[test]
    fn boxes_land_in_the_test_town() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let map = map_from_glb(&glb).unwrap();
        let drop = rr_physics::Drop {
            count: 200,
            ..Default::default()
        };
        let t = std::time::Instant::now();
        let mut w = rr_physics::World::new(&map, &drop).unwrap();
        let built = t.elapsed();
        for _ in 0..15 * 60 {
            w.advance(1.0 / 60.0);
        }
        let mut poses = Vec::new();
        w.box_poses(&mut poses);
        let ground = map.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let lowest = poses.iter().map(|p| p.0[1]).fold(f32::MAX, f32::min);
        eprintln!(
            "built in {built:?}, 15 s simulated in {:?}, lowest box {lowest:.2} m, {} still moving",
            t.elapsed() - built,
            w.awake()
        );
        assert!(
            lowest > ground - 0.5,
            "a box fell through the map ({lowest} < {ground})"
        );
        assert!(
            poses.iter().all(|p| p.0[1] < 60.0),
            "every box has come down"
        );
    }

    /// On the test town every chosen place keeps the whole walk clear; the old fixed grid did not.
    #[test]
    fn walkers_are_placed_clear_of_buildings() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        let path = walk_path(&model);
        assert!(path.len() > 1, "the walker walks");
        let spots = free_spots(&map, &path, 16.0, 1000).unwrap();
        let o = rr_physics::Obstacles::new(&map).unwrap();
        assert!(spots.len() >= 100, "room for 100 walkers ({})", spots.len());
        assert!(
            spots
                .iter()
                .all(|s| o.path_is_free(&path, [s[0], 0.0, s[1]], 0.45, 1.9))
        );
        let old_grid_blocked = (0..100)
            .map(|i| [(i % 10) as f32 * 16.0 - 60.0, (i / 10) as f32 * 16.0 - 60.0])
            .filter(|s| !o.path_is_free(&path, [s[0], 0.0, s[1]], 0.45, 1.9))
            .count();
        eprintln!(
            "{} free places; the old grid had {old_grid_blocked} of 100 walking into something",
            spots.len()
        );
        assert!(old_grid_blocked > 0);
    }

    /// A model with three clips: one that loops, two that do not.
    fn actor() -> rr_format::Model {
        let clip = |name: &str, looped, seconds| rr_format::Clip {
            name: name.into(),
            looped,
            seconds,
            channels: vec![],
        };
        rr_format::Model {
            clips: vec![
                clip("bekle", true, 3.0),
                clip("vur", false, 0.6),
                clip("koş 2", true, 0.7),
            ],
            ..Default::default()
        }
    }

    fn crowd(more: &str) -> Crowd {
        toml::from_str(&format!("model='a.kimilti'\n{more}")).unwrap()
    }

    #[test]
    fn recipe_says_what_the_model_plays() {
        let mut m = actor();
        direct(
            &mut m,
            &crowd("play=['koş 2', 'vur', 'koş 2 1.5']\nagain=false"),
        )
        .unwrap();
        let names: Vec<_> = m.clips.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["vur", "koş 2"], "only what is played is packed");
        let steps: Vec<_> = m.show.steps.iter().map(|s| (s.clip, s.seconds)).collect();
        assert_eq!(steps, [(1, 0.7), (0, 0.6), (1, 1.5)]);
        assert!(!m.show.again && m.show.blend == 0.2);

        // Nothing said: the first clip, over and over.
        let mut m = actor();
        m.clips.remove(0);
        direct(&mut m, &crowd("")).unwrap();
        assert!(m.clips.len() == 1 && m.clips[0].looped && m.show.again);

        for (play, want) in [
            ("play=['uç']", "it has: bekle, vur"),
            ("play=['vur 0']", "0.05"),
            ("play=['vur nan']", "0.05"),
        ] {
            let e = direct(&mut actor(), &crowd(play)).unwrap_err();
            assert!(e.contains(want), "{play}: {e}");
        }
    }

    #[test]
    fn channels_that_never_change_are_left_out() {
        let rest = rr_format::Node {
            parent: None,
            translation: [1.0, 2.0, 3.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let ch = |values: Vec<f32>| rr_format::Channel {
            node: 0,
            path: rr_format::Path::Translation,
            times: vec![0.0, 1.0],
            values,
        };
        assert!(still(&mut ch(vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0]), &rest));
        let mut moved = ch(vec![4.0, 2.0, 3.0, 4.0, 2.0, 3.0]);
        assert!(!still(&mut moved, &rest) && moved.times.len() == 1);
        let mut moves = ch(vec![1.0, 2.0, 3.0, 1.0, 2.5, 3.0]);
        assert!(!still(&mut moves, &rest) && moves.times.len() == 2);
    }

    #[test]
    fn camera_finds_the_side_with_a_clear_view() {
        // A wall along x, 2 m in front of the crowd (towards +z).
        let wall = rr_format::MapMesh {
            positions: vec![
                [-50.0, 0.0, 2.0],
                [50.0, 0.0, 2.0],
                [50.0, 30.0, 2.0],
                [-50.0, 30.0, 2.0],
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            groups: vec![],
        };
        let [eye, target] = crowd_view(&wall, &[[-2.0, 0.0], [2.0, 0.0]]).unwrap();
        assert!(eye[2] < 2.0 && eye[1] > 1.8, "{eye:?}");
        assert_eq!(target, [0.0, 0.9, 0.0]);
    }

    #[test]
    fn names_are_escaped_for_the_page() {
        assert_eq!(json_str("a\"</script>"), "\"a\\\"\\u003c/script>\"");
    }
}
