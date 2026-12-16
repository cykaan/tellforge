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
    /// Real ground heights (ESRI ASCII grid, as Fl0wers takes them), for hills.
    terrain: Option<PathBuf>,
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
}

fn one() -> usize {
    1
}
fn sixteen() -> f32 {
    16.0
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
    if let Some(t) = &r.map.terrain
        && !dir.join(t).is_file()
    {
        return Err(format!(
            "map: terrain file {} not found",
            dir.join(t).display()
        ));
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
    if let Some(t) = &r.map.terrain {
        s += &format!(", hills from {}", t.display());
    }
    s += "\n";
    for c in &r.crowd {
        s += &format!(
            "Crowd: {} x {} ({} m apart; kımıltı + Sculta-TR)\n",
            c.count,
            c.model.display(),
            c.spacing
        );
    }
    if let Some(p) = &r.physics {
        s += &format!(
            "Physics: {} boxes of {} m dropped within {} m of the centre (Rapier)\n",
            p.boxes, p.box_size, p.spread
        );
    }
    s += &format!(
        "Camera: {}\n",
        if r.camera.view == View::Near {
            "near (street level)"
        } else {
            "far (whole map)"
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

/// A moving model as `.rra`: node tree, each node's triangles, and the first animation.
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
    if let Some(anim) = g.animations().next() {
        for ch in anim.channels() {
            let r = ch.reader(|_| Some(blob));
            let times: Vec<f32> = r.read_inputs().map(|i| i.collect()).unwrap_or_default();
            let (path, values): (Path, Vec<f32>) = match r.read_outputs() {
                Some(O::Translations(v)) => (Path::Translation, v.flatten().collect()),
                Some(O::Rotations(v)) => (Path::Rotation, v.into_f32().flatten().collect()),
                Some(O::Scales(v)) => (Path::Scale, v.flatten().collect()),
                _ => continue,
            };
            m.channels.push(Channel {
                node: ch.target().node().index() as u32,
                path,
                times,
                values,
            });
        }
    }
    Ok(m)
}

/// The walk of a model: where its root node goes during the animation (its translation keys).
fn walk_path(m: &rr_format::Model) -> Vec<[f32; 3]> {
    let root = m.nodes.iter().position(|n| n.parent.is_none());
    let keys = root.and_then(|r| {
        m.channels
            .iter()
            .find(|c| c.node as usize == r && c.path == rr_format::Path::Translation)
    });
    match (root, keys) {
        (_, Some(c)) => c.values.as_chunks::<3>().0.to_vec(),
        (Some(r), None) => vec![m.nodes[r].translation],
        (None, None) => vec![[0.0; 3]],
    }
}

/// Walking speed that matches the walk animation: the length of its walk over its duration.
fn walk_speed(m: &rr_format::Model) -> f32 {
    let path = walk_path(m);
    let len: f32 = path
        .windows(2)
        .map(|p| ((p[1][0] - p[0][0]).powi(2) + (p[1][2] - p[0][2]).powi(2)).sqrt())
        .sum();
    let duration = m
        .channels
        .iter()
        .filter_map(|c| c.times.last())
        .fold(0.0f32, |a, b| a.max(*b));
    if duration > 0.0 && len > 0.0 {
        len / duration
    } else {
        1.4
    }
}

/// Cell size and highest step of the ground grid, metres.
const CELL: f32 = 1.0;
const STEP: f32 = 0.4;

/// The ground walkers can use: for each 1 m cell the first thing straight below (ground, road,
/// roof or tree top), kept only where all eight neighbours are within a step of it (so a metre
/// clear of walls, kerbs too high and edges) and only in the largest connected piece (roofs,
/// closed yards and tree tops drop out). Works on hills: nothing assumes the ground is flat.
fn ground_grid(map: &rr_format::MapMesh) -> Result<rr_nav::NavGrid, String> {
    if map.positions.is_empty() {
        return Ok(rr_nav::NavGrid {
            origin: [0.0; 2],
            cell: CELL,
            w: 0,
            h: 0,
            max_step: STEP,
            heights: Vec::new(),
        });
    }
    let obstacles = rr_physics::Obstacles::new(map)?;
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in &map.positions {
        lo = [lo[0].min(p[0]), lo[1].min(p[2])];
        hi = [hi[0].max(p[0]), hi[1].max(p[2])];
    }
    let (w, h) = (
        ((hi[0] - lo[0]) / CELL) as usize + 1,
        ((hi[1] - lo[1]) / CELL) as usize + 1,
    );
    let origin = [lo[0] + CELL / 2.0, lo[1] + CELL / 2.0];
    let first: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, z) = (
                origin[0] + (i % w) as f32 * CELL,
                origin[1] + (i / w) as f32 * CELL,
            );
            obstacles.first_below(x, z).unwrap_or(f32::NAN)
        })
        .collect();
    // A metre clear of every edge: all eight neighbours there and within a step.
    let mut heights: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, z) = ((i % w) as i64, (i / w) as i64);
            let here = first[i];
            let clear = (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    let (a, b) = (x + dx, z + dz);
                    a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h && {
                        let n = first[b as usize * w + a as usize];
                        !n.is_nan() && (n - here).abs() <= STEP
                    }
                })
            });
            if clear { here } else { f32::NAN }
        })
        .collect();
    // Keep the largest piece you can walk around in.
    let mut piece = vec![u32::MAX; w * h];
    let (mut best, mut best_size, mut id) = (u32::MAX, 0usize, 0u32);
    for s in 0..w * h {
        if heights[s].is_nan() || piece[s] != u32::MAX {
            continue;
        }
        let (mut size, mut todo) = (0usize, vec![s]);
        piece[s] = id;
        while let Some(i) = todo.pop() {
            size += 1;
            let (x, z) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (z > 0).then(|| i - w),
                (z + 1 < h).then(|| i + w),
            ];
            for j in near.into_iter().flatten() {
                if piece[j] == u32::MAX
                    && !heights[j].is_nan()
                    && (heights[j] - heights[i]).abs() <= STEP
                {
                    piece[j] = id;
                    todo.push(j);
                }
            }
        }
        if size > best_size {
            (best, best_size) = (id, size);
        }
        id += 1;
    }
    for (hgt, p) in heights.iter_mut().zip(&piece) {
        if *p != best {
            *hgt = f32::NAN;
        }
    }
    Ok(rr_nav::NavGrid {
        origin,
        cell: CELL,
        w,
        h,
        max_step: STEP,
        heights,
    })
}

/// Starting places, `spacing` apart, nearest the map's centre first, on ground walkers can use.
fn start_places(g: &rr_nav::NavGrid, spacing: f32, max: usize) -> Vec<[f32; 2]> {
    let every = ((spacing / g.cell).round() as usize).max(1);
    let (cx, cz) = (g.w as f32 / 2.0, g.h as f32 / 2.0);
    let mut cells: Vec<usize> = (0..g.w * g.h)
        .filter(|i| {
            (i % g.w).is_multiple_of(every) && (i / g.w).is_multiple_of(every) && g.walkable(*i)
        })
        .collect();
    cells.sort_by(|a, b| {
        let d = |i: &usize| ((i % g.w) as f32 - cx).powi(2) + ((i / g.w) as f32 - cz).powi(2);
        d(a).total_cmp(&d(b))
    });
    cells.into_iter().take(max).map(|i| g.centre(i)).collect()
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
    if let Some(t) = &r.map.terrain {
        c.arg("--terrain").arg(dir.join(t));
    }
    if let Some(l) = r.map.ruin_level {
        c.args(["--ruin-level", &l.to_string()]);
    }
    c.args(&r.map.extra);
    run("map (Fl0wers)", c)?;

    let glb = fs::read(&map_glb).map_err(|e| format!("{}: {e}", map_glb.display()))?;
    let map = map_from_glb(&glb)?;
    let mut spots = Vec::new();
    let mut speed = 0.0f32;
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
        let model = model_from_glb(&glb)?;
        files.push(("walker.rra.gz", gzip(&rr_format::encode_model(&model))));

        // The ground they can walk on; they find their own ways over it in the game.
        let t = std::time::Instant::now();
        let ground = ground_grid(&map)?;
        let walkable = ground.heights.iter().filter(|h| !h.is_nan()).count();
        files.push(("ground.rrn.gz", gzip(&rr_nav::encode(&ground))));
        speed = walk_speed(&model);
        // Room for more than asked, for the page's robot-count buttons.
        spots = start_places(&ground, cr.spacing, cr.count.max(1000));
        let placed = spots.len().min(cr.count);
        eprintln!(
            "  ground: {walkable} of {} m² walkable, found in {:.1} s; walking speed {speed:.2} m/s",
            ground.w * ground.h,
            t.elapsed().as_secs_f32()
        );
        if placed < cr.count {
            eprintln!(
                "  warning: room for only {placed} of {} walkers on this map",
                cr.count
            );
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
    let walk = if speed > 0.0 {
        format!(",\"speed\":{speed:.3}")
    } else {
        String::new()
    };
    let spots = if spots.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = spots
            .iter()
            .map(|s| format!("[{:.2},{:.2}]", s[0], s[1]))
            .collect();
        format!(",\"spots\":[{}]", list.join(","))
    };
    let mut js = format!(
        "export const config = {{\"name\":{},\"walkers\":{walkers},\"spacing\":{spacing},\"near\":{}{physics}{spots}{walk}}};\nexport const files = {{\n",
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
        assert!(!m.channels.is_empty());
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

    /// The test town's ground: streets walkable, roofs and the park under the trees not, all in
    /// one piece, and the walkers' starts on it.
    #[test]
    fn ground_of_the_test_town() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        let t = std::time::Instant::now();
        let g = ground_grid(&map).unwrap();
        let walkable = g.heights.iter().filter(|h| !h.is_nan()).count();
        eprintln!(
            "{} x {} cells, {walkable} walkable, in {:?}",
            g.w,
            g.h,
            t.elapsed()
        );
        assert!(walkable * 2 > g.w * g.h, "most of the town is open ground");
        assert!(
            g.heights.iter().all(|h| h.is_nan() || h.abs() < 1.0),
            "nothing walkable up high (roofs)"
        );
        let o = rr_physics::Obstacles::new(&map).unwrap();
        let roof = (0..g.w * g.h).find(|&i| {
            let c = g.centre(i);
            o.first_below(c[0], c[1]).is_some_and(|y| y > 5.0)
        });
        assert!(roof.is_some_and(|i| !g.walkable(i)));
        let starts = start_places(&g, 16.0, 1000);
        assert!(starts.len() >= 400, "{} starts", starts.len());
        let packed = gzip(&rr_nav::encode(&g));
        eprintln!("ground file {} bytes gzipped", packed.len());
        assert!(packed.len() < 200_000);
        let v = walk_speed(&model);
        assert!((1.0..4.0).contains(&v), "walking speed {v}");
    }

    /// What walkers finding their own way cost per frame, on the test town (native, release).
    #[test]
    fn own_way_cost_per_frame() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        let g = ground_grid(&map).unwrap();
        let starts = start_places(&g, 16.0, 400);
        let mut ws = rr_play::Walkers::own_way(&model, g, &starts, walk_speed(&model));
        let t = std::time::Instant::now();
        let frames = 600;
        for f in 0..frames {
            ws.update(f as f32 / 60.0, 1.0 / 60.0);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        eprintln!("400 walkers: {ms:.2} ms per frame");
        assert!(ms < 8.0);
    }

    #[test]
    fn names_are_escaped_for_the_page() {
        assert_eq!(json_str("a\"</script>"), "\"a\\\"\\u003c/script>\"");
    }
}
