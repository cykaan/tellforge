// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Makes a built game installable as an app (a web app: "Add to Home Screen" on a phone, "Install"
//! in a desktop browser): a manifest with its name and colours, its icon, and a service worker that
//! keeps its files so it also starts without the internet.

use std::io::Write;

/// The files a game is made of, which the service worker keeps.
pub const FILES: [&str; 7] = [
    "./",
    "index.html",
    "rr.js",
    "rr_bg.wasm",
    "game.js",
    "icon-192.png",
    "icon-512.png",
];

/// The web app manifest for a game called `name`.
pub fn manifest(name: &str, json_str: impl Fn(&str) -> String) -> String {
    format!(
        r##"{{
  "name": {name},
  "short_name": {short},
  "start_url": "./",
  "scope": "./",
  "display": "fullscreen",
  "orientation": "any",
  "background_color": "#9fc0e0",
  "theme_color": "#0a101c",
  "icons": [
    {{"src": "icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any maskable"}},
    {{"src": "icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any maskable"}}
  ]
}}
"##,
        name = json_str(name),
        short = json_str(&name.chars().take(12).collect::<String>()),
    )
}

/// The service worker: on install it keeps every file of the game under a name that changes with
/// the game (`version`), so a new build replaces the old one; then it answers from what it kept,
/// asking the network only for what it does not have.
pub fn service_worker(version: &str) -> String {
    let files: Vec<String> = FILES.iter().map(|f| format!("'{f}'")).collect();
    format!(
        r#"// Made by the Tellforge factory: keeps this game's files so it starts without the internet.
const KEEP = 'tellforge-{version}';
self.addEventListener('install', e => {{
  e.waitUntil(caches.open(KEEP).then(c => c.addAll([{files}])).then(() => self.skipWaiting()));
}});
self.addEventListener('activate', e => {{
  e.waitUntil(caches.keys()
    .then(keys => Promise.all(keys.filter(k => k.startsWith('tellforge-') && k !== KEEP).map(k => caches.delete(k))))
    .then(() => self.clients.claim()));
}});
self.addEventListener('fetch', e => {{
  if (e.request.method !== 'GET') return;
  e.respondWith(caches.match(e.request, {{ignoreSearch: true}}).then(hit => hit || fetch(e.request)));
}});
"#,
        files = files.join(", ")
    )
}

/// A name for this build of the game, from its files: changes when any of them does.
pub fn version(parts: &[&[u8]]) -> String {
    // FNV-1a over everything: not for safety, only to tell builds apart.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for b in *p {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// The game's icon, `size` pixels square: a walker of the crowd standing on the ground under the
/// sky (RGBA, row by row).
pub fn icon(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
    };
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / s, y as f32 / s);
            // Sky, darker at the top; ground below 70%.
            let mut c = if v < 0.7 {
                mix([0.18, 0.36, 0.7], [0.62, 0.75, 0.88], v / 0.7)
            } else {
                mix([0.36, 0.31, 0.25], [0.24, 0.2, 0.16], (v - 0.7) / 0.3)
            };
            // The walker: legs, body, arms, head, and its shadow.
            let rect =
                |x0: f32, x1: f32, y0: f32, y1: f32| u >= x0 && u <= x1 && v >= y0 && v <= y1;
            let shadow = ((u - 0.55) / 0.2).powi(2) + ((v - 0.745) / 0.03).powi(2) < 1.0;
            if shadow && v > 0.7 {
                c = mix(c, [0.08, 0.07, 0.06], 0.55);
            }
            if rect(0.41, 0.48, 0.55, 0.74) || rect(0.52, 0.59, 0.55, 0.74) {
                c = [0.025, 0.03, 0.045];
            }
            let orange = [0.9, 0.22, 0.015];
            if rect(0.38, 0.62, 0.32, 0.57) {
                c = orange;
            }
            if rect(0.31, 0.37, 0.34, 0.52) || rect(0.63, 0.69, 0.34, 0.52) {
                c = orange;
            }
            let head = ((u - 0.5) / 0.09).powi(2) + ((v - 0.22) / 0.09).powi(2);
            if head < 1.0 {
                // A little light from the upper left.
                let shade = 1.0 - 0.25 * ((u - 0.47) * 6.0 + (v - 0.19) * 6.0).max(0.0);
                c = [0.3 * shade, 0.32 * shade, 0.36 * shade];
            }
            let i = ((y * size + x) * 4) as usize;
            for k in 0..3 {
                // The colours above are linear; the picture is sRGB.
                let l = c[k].clamp(0.0, 1.0);
                let srgb = if l <= 0.003_130_8 {
                    l * 12.92
                } else {
                    1.055 * l.powf(1.0 / 2.4) - 0.055
                };
                px[i + k] = (srgb * 255.0).round() as u8;
            }
            px[i + 3] = 255;
        }
    }
    px
}

/// A PNG file of an RGBA picture `w` × `h`.
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let crc = crc32(&out[start..]);
        out.extend(crc.to_be_bytes());
    }
    let mut raw = Vec::with_capacity(((w * 4 + 1) * h) as usize);
    for row in rgba.chunks(w as usize * 4) {
        raw.push(0); // no filter
        raw.extend(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).expect("writing to memory");
    let data = z.finish().expect("writing to memory");
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend(w.to_be_bytes());
    head.extend(h.to_be_bytes());
    head.extend([8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, no filter, no interlace
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &data);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn the_icon_is_a_good_png() {
        let px = icon(64);
        let file = png(64, 64, &px);
        assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
        // Every chunk's checksum is right, and the pixels read back.
        let mut at = 8;
        let mut data = Vec::new();
        while at < file.len() {
            let len = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
            let body = &file[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(file[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc32(body), crc);
            if &body[..4] == b"IDAT" {
                data.extend(&body[4..]);
            }
            at += 12 + len;
        }
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&data[..])
            .read_to_end(&mut raw)
            .unwrap();
        assert_eq!(raw.len(), (64 * 4 + 1) * 64);
        assert_eq!(&raw[1..5], &px[..4]);
        // Sky at the top, the walker's orange body in the middle.
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..(y * 64 + x) * 4 + 3];
        assert!(at(5, 5)[2] > at(5, 5)[0]);
        assert!(at(32, 28)[0] > 200 && at(32, 28)[2] < 80);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn the_manifest_and_worker_name_the_game_and_its_files() {
        let m = manifest("Taş avı", |s| format!("\"{s}\""));
        assert!(m.contains("\"name\": \"Taş avı\"") && m.contains("icon-512.png"));
        let w = service_worker("abc");
        assert!(
            w.contains("tellforge-abc") && w.contains("'rr_bg.wasm'") && w.contains("'game.js'")
        );
        assert_ne!(version(&[b"a"]), version(&[b"b"]));
    }
}
