//! `Rustreal`: opens a built game on this computer. It serves the folder `oyunlar` beside it (or
//! the folder given) to this computer only, on a free port, and opens it in the default browser.
//! A browser will not run a game's WebAssembly from a file opened by double-click, so this small
//! server is what a double-click needs. It stops when its window is closed.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};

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
    println!("Rustreal: {url}");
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
        }
        std::io::copy(&mut (&mut lines).take(body as u64), &mut std::io::sink())?;
        let mut parts = first.split_whitespace();
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
        let path = target.split(['?', '#']).next().unwrap_or("/");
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
}
