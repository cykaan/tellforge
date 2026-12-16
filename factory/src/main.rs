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
  --player <dir>     the built player (default: players/thin/pkg, made by scripts/build-player.sh)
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

    // 2. The crowd.
    let mut files = vec![("map.glb", map_glb)];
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
        files.push(("walker.glb", walker));
    }

    // 3. The player, and game.js with the settings and the models.
    for f in ["index.html", "rr.js", "rr_bg.wasm"] {
        fs::copy(o.player.join(f), o.out.join(f)).map_err(|e| {
            format!(
                "player file {}: {e} (run scripts/build-player.sh first)",
                o.player.join(f).display()
            )
        })?;
    }
    let (walkers, spacing) = r.crowd.first().map_or((0, 16.0), |c| (c.count, c.spacing));
    let mut js = format!(
        "export const config = {{\"name\":{},\"walkers\":{walkers},\"spacing\":{spacing},\"near\":{}}};\nexport const files = {{\n",
        json_str(&r.name),
        r.camera.view == View::Near
    );
    for (name, path) in &files {
        let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        js += &format!("{}:\"{}\",\n", json_str(name), base64(&data));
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
    fn unknown_keys_are_refused() {
        let e = toml::from_str::<Recipe>("name='x'\n[map]\nosm='a'\nseasn='winter'").unwrap_err();
        assert!(e.to_string().contains("seasn"));
    }

    #[test]
    fn names_are_escaped_for_the_page() {
        assert_eq!(json_str("a\"</script>"), "\"a\\\"\\u003c/script>\"");
    }
}
