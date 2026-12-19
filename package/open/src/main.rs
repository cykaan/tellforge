// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! `Tellforge`: opens a built game on this computer. It serves the folder `oyunlar` beside it (or
//! the folder given) to this computer only, on a free port, and opens it in the default browser.
//! A browser will not run a game's WebAssembly from a file opened by double-click, so this small
//! server is what a double-click needs. It stops when its window is closed.
//!
//! It also builds games on real places for the "tell a game" page: `GET /rr/yer?ad=Messina`
//! (with the header `X-Tellforge: 1`, which other sites' pages cannot send to it) makes a recipe
//! from the town's (`kaynak/oyunlar/anlat/mahalle/recipe.toml`) with the place's map instead,
//! builds it with the factory beside it (`motor/rr`, which runs Fl0wers to fetch and build the
//! map, kımıltı and Sculta-TR) into the folder served, as `yer-<name>`, and answers
//! `{"base":"yer-<name>"}` (or `{"error":…}`). A place built once is not built again.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// One build at a time.
static BUILDING: Mutex<()> = Mutex::new(());

fn main() {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| beside("oyunlar"));
    if !root.join("index.html").is_file() {
        eprintln!(
            "Oyun bulunamadı: {} içinde index.html yok.\nGame not found: no index.html in {}",
            root.display(),
            root.display()
        );
        wait();
        return;
    }
    // This computer only; a port the system picks.
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Açılamadı / could not start: {e}");
            wait();
            return;
        }
    };
    let url = format!(
        "http://127.0.0.1:{}/",
        listener.local_addr().unwrap().port()
    );
    println!("Tellforge: {url}");
    println!("Oyun tarayıcıda açılıyor. Bitince bu pencereyi kapat.");
    println!("The game opens in your browser. Close this window when done.");
    open(&url);
    for stream in listener.incoming().flatten() {
        let root = root.clone();
        std::thread::spawn(move || {
            let _ = serve(stream, &root);
        });
    }
}

/// A path beside this program.
fn beside(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default()
        .join(name)
}

/// Waits for Enter, so a message stays on screen in a window opened by double-click.
fn wait() {
    println!("(Enter)");
    let _ = std::io::stdin().read_line(&mut String::new());
}

/// Opens the page in the default browser.
fn open(url: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if r.is_err() {
        println!("Tarayıcıda şunu aç / open this in your browser: {url}");
    }
}

/// Answers one connection: GET (and HEAD) of files under `root`, kept alive for more.
fn serve(stream: TcpStream, root: &Path) -> std::io::Result<()> {
    let mut out = stream.try_clone()?;
    let mut lines = BufReader::new(stream);
    loop {
        let mut first = String::new();
        if lines.read_line(&mut first)? == 0 {
            return Ok(());
        }
        // The headers: only how much body follows matters (it is read and dropped).
        let mut body = 0usize;
        // Asked by the page itself (a header another site's page cannot add without asking).
        let mut ours = false;
        loop {
            let mut h = String::new();
            if lines.read_line(&mut h)? == 0 {
                return Ok(());
            }
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                body = v.trim().parse().unwrap_or(0);
            }
            if let Some((k, v)) = h.split_once(':')
                && k.eq_ignore_ascii_case("x-tellforge")
                && v.trim() == "1"
            {
                ours = true;
            }
        }
        std::io::copy(&mut (&mut lines).take(body as u64), &mut std::io::sink())?;
        let mut parts = first.split_whitespace();
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
        let path = target.split(['?', '#']).next().unwrap_or("/");
        if path == "/rr/yer" || path == "/rr/yap" {
            let (code, json) = if ours {
                place(root, target)
            } else {
                (403, "{\"error\":\"not from this page\"}".to_string())
            };
            let head = format!(
                "HTTP/1.1 {code} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                if code == 200 { "OK" } else { "Error" },
                json.len()
            );
            out.write_all(head.as_bytes())?;
            out.write_all(json.as_bytes())?;
            out.flush()?;
            continue;
        }
        let file = local(root, path);
        let found = file.as_ref().and_then(|f| {
            let f = if f.is_dir() {
                f.join("index.html")
            } else {
                f.clone()
            };
            std::fs::read(&f).ok().map(|b| (f, b))
        });
        match (method, found) {
            ("GET" | "HEAD", Some((f, bytes))) => {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\n\r\n",
                    kind(&f),
                    bytes.len()
                );
                out.write_all(head.as_bytes())?;
                if method == "GET" {
                    out.write_all(&bytes)?;
                }
            }
            ("GET" | "HEAD", None) => {
                out.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")?
            }
            _ => out.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n")?,
        }
        out.flush()?;
    }
}

/// Builds (once) a game told on the page: `target` is `/rr/yap?temel=<map>&ad=<place>&
/// kilik=<character>&mevsim=<season>` (`/rr/yer` the same): on one of the page's maps, or on a
/// real place's (`ad`, fetched by Fl0wers), with a character told in words (`kilik`, made by
/// kımıltı). Gives the HTTP status and the JSON answer.
fn place(root: &Path, target: &str) -> (u16, String) {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let get = |key: &str| {
        query.split('&').find_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            (k == key).then(|| decode(&v.replace('+', " "))).flatten()
        })
    };
    let text = |key: &str| {
        get(key)
            .map(|n| {
                n.chars()
                    .filter(|c| !c.is_control() && !"\"\\".contains(*c))
                    .take(120)
                    .collect::<String>()
            })
            .filter(|n| !n.trim().is_empty())
    };
    let name = text("ad");
    let look = text("kilik");
    let base = match get("temel").as_deref() {
        Some(b @ ("tepe" | "harabe" | "alan")) => b.to_string(),
        _ => "mahalle".to_string(),
    };
    if name.is_none() && look.is_none() {
        return (400, err("no place or character given"));
    }
    let season = match get("mevsim").as_deref() {
        Some("winter") => "winter",
        Some("autumn") => "autumn",
        _ => "summer",
    };
    // The folder: by the place, and a number for the character and the map.
    let mut h: u32 = 5381;
    for c in look.iter().flat_map(|l| l.chars()).chain(base.chars()) {
        h = h.wrapping_mul(33) ^ c as u32;
    }
    let slug = match &name {
        Some(n) => format!(
            "yer-{}{}{}",
            slug(n),
            if season == "summer" { "" } else { "-kis" },
            if look.is_some() {
                format!("-k{h:08x}")
            } else {
                String::new()
            }
        ),
        None => format!("ozel-{base}-{h:08x}"),
    };
    let name = name.unwrap_or_default();
    let game = root.join(&slug);
    let _one = BUILDING.lock().unwrap_or_else(|e| e.into_inner());
    if game.join("index.html").is_file() {
        return (200, format!("{{\"base\":\"{slug}\"}}"));
    }
    // The factory and the examples, beside this program (or where RR_MOTOR, RR_KAYNAK say).
    let motor = std::env::var_os("RR_MOTOR")
        .map(PathBuf::from)
        .unwrap_or_else(|| beside("motor"));
    let kaynak = std::env::var_os("RR_KAYNAK")
        .map(PathBuf::from)
        .unwrap_or_else(|| beside("kaynak").join("oyunlar"));
    let rr = motor.join(format!("rr{}", std::env::consts::EXE_SUFFIX));
    let town = kaynak.join("anlat").join(&base).join("recipe.toml");
    let (Ok(recipe), true) = (std::fs::read_to_string(&town), rr.is_file()) else {
        return (
            501,
            err("the factory is not here (motor, kaynak beside Tellforge.exe)"),
        );
    };
    // The map's recipe: on the place's map, with the character told.
    let map = format!("[map]\nplace = \"{name}\"\nradius = 250\nseason = \"{season}\"\n");
    let mut out = String::new();
    let mut skip = false;
    for line in recipe.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            skip = t == "[map]" && !name.is_empty();
            if skip {
                out += &map;
                continue;
            }
        }
        if !skip {
            out += line;
            out.push('\n');
            if t == "[player]"
                && let Some(l) = &look
            {
                out += &format!("look = \"{l}\"\n");
            }
        }
    }
    let dir = kaynak.join("anlat").join(&slug);
    if let Err(e) =
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("recipe.toml"), out))
    {
        return (500, err(&e.to_string()));
    }
    let name = if name.is_empty() {
        look.clone().unwrap_or_default()
    } else {
        name
    };
    println!("{name}: kuruluyor / building (Fl0wers, kımıltı)...");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![motor.clone()];
    paths.extend(std::env::split_paths(&path));
    let mut c = std::process::Command::new(&rr);
    c.arg("build")
        .arg(dir.join("recipe.toml"))
        .arg("-o")
        .arg(&game)
        .arg("--player")
        .arg(motor.join("oynatici").join("webgl"))
        .env("PATH", std::env::join_paths(paths).unwrap_or(path));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No new window for the factory.
        c.creation_flags(0x0800_0000);
    }
    match c.output() {
        Ok(o) if o.status.success() && game.join("index.html").is_file() => {
            println!("{name}: hazır / ready");
            (200, format!("{{\"base\":\"{slug}\"}}"))
        }
        Ok(o) => {
            // The last lines it said, which tell what went wrong.
            let said = String::from_utf8_lossy(&o.stderr).to_string()
                + &String::from_utf8_lossy(&o.stdout);
            let tail: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
            let tail = tail[tail.len().saturating_sub(3)..].join(" / ");
            println!("{name}: olmadı / failed: {tail}");
            let _ = std::fs::remove_dir_all(&game);
            (502, err(&tail))
        }
        Err(e) => (500, err(&e.to_string())),
    }
}

/// A JSON error answer.
fn err(what: &str) -> String {
    let what: String = what
        .chars()
        .map(|c| {
            if c == '"' || c == '\\' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    format!("{{\"error\":\"{what}\"}}")
}

/// A place's name as a folder's: lower case letters (Turkish ones without their marks), digits
/// and dashes.
fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' | 'î' | 'ì' | 'í' => 'i',
            'ö' | 'ò' | 'ó' | 'ô' => 'o',
            'ş' => 's',
            'ü' | 'ù' | 'ú' | 'û' => 'u',
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'õ' => 'o',
            'ñ' => 'n',
            // The dot "İ" keeps when made lower case.
            '\u{307}' => continue,
            'è' | 'é' | 'ê' | 'ë' => 'e',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s: String = s.trim_end_matches('-').chars().take(40).collect();
    if s.is_empty() {
        // A name in other letters: by its letters' numbers.
        let mut h: u32 = 5381;
        for c in name.chars() {
            h = h.wrapping_mul(33) ^ c as u32;
        }
        format!("{h:x}")
    } else {
        s.trim_end_matches('-').to_string()
    }
}

/// The file a request names, under `root` only (no "..", no other drive).
fn local(root: &Path, path: &str) -> Option<PathBuf> {
    let decoded = decode(path)?;
    let mut p = root.to_path_buf();
    for c in Path::new(decoded.trim_start_matches('/')).components() {
        match c {
            Component::Normal(s) => p.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(p)
}

/// Undoes %xx in a request path (UTF-8, so names like "çıkış" work).
fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What a file is, by its name.
fn kind(f: &Path) -> &'static str {
    match f.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "webmanifest" => "application/json",
        "css" => "text/css; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "glb" => "model/gltf-binary",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_stay_inside_the_folder() {
        let r = Path::new("/oyun");
        assert_eq!(local(r, "/alan/rr.js"), Some(r.join("alan/rr.js")));
        assert_eq!(
            local(r, "/%C3%A7%C4%B1k%C4%B1%C5%9F.glb"),
            Some(r.join("çıkış.glb"))
        );
        assert_eq!(local(r, "/../gizli"), None);
        assert_eq!(local(r, "/a/%2E%2E/%2E%2E/gizli"), None);
        assert_eq!(local(r, "/%zz"), None);
        assert_eq!(kind(Path::new("a.wasm")), "application/wasm");
    }

    #[test]
    fn places_get_plain_folder_names() {
        assert_eq!(slug("Messina"), "messina");
        assert_eq!(slug("İstanbul Kadıköy"), "istanbul-kadikoy");
        assert_eq!(slug("Piazza Duomo, Messina"), "piazza-duomo-messina");
        assert_eq!(slug("São Paulo"), "sao-paulo");
        assert!(!slug("Київ").is_empty() && slug("Київ").chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(err("a \"b\"\n"), "{\"error\":\"a  b  \"}");
    }
}
