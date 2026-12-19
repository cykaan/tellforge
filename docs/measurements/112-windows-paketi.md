# 112. A Windows package (2026-12-19)

Roadmap item 8, step 1. This is a package to hand to one person, not a store release. Rustreal
stays private.

## What is in it (`scripts/package-windows.sh` → `out/Rustreal-Windows.zip`, 17.5 MB)

- **`Rustreal.exe`** (new crate `package/open`, 0.4 MB).
  - A double-click opens the "tell a game" page and its four maps in the default browser.
  - A browser will not run a game's WebAssembly from a file opened by double-click, so the
    program serves the `oyunlar` folder itself. It serves it to this computer only (127.0.0.1),
    on a free port.
  - It answers only for files inside that folder. `..` and encoded `..` are refused.
  - It stops when its window is closed.
- **`motor\`**:
  - the factory `rr.exe`;
  - Fl0wers 0.11.0 (`fl0wers.exe`, maps);
  - kımıltı (`kimilti.exe`, motion);
  - Sculta-TR (`sculta.exe`, things);
  - the players the factory puts in a game: wgpu, wgpu with physics, and WebGL2.
- **`kaynak\oyunlar\`**: the example recipes and the guides.
- **`oyun-derle.bat`** builds a recipe with these tools into `kendi-oyunlarim\` and opens it.
  `tarifi-kontrol-et.bat` checks a recipe without building it.
- **`BENIOKU.txt`**: how to use it, in Turkish, and the licences.
  - Sculta-TR is GPL-3.0, so its licence and source link (its public repo, at the commit used)
    are included.
  - It runs as a separate program, so the rest is not affected.

## Checks

- **Fl0wers and kımıltı are what make the maps and the motion.** Each build says so:
  "Harita: … (Fl0wers)" and "Kalabalık: … (kımıltı + Sculta-TR)".
- **The copies were brought up to date first.** The ones here were 259 (Fl0wers) and 170
  (kımıltı) commits behind their main branches. They were fast-forwarded, read only, with no
  change to those repos.
  - With them, all four "anlat" maps built again.
  - The factory's 34 tests passed.
- **All five programs are built for Windows** (x86_64-pc-windows-gnu, MinGW). They use only
  libraries every Windows 10/11 has, so nothing needs installing:
  - KERNEL32, ntdll, msvcrt, WS2_32, bcryptprimitives, crypt32;
  - api-ms-win-core-synch.
- **The opener works** (same code, run here):
  - it served the package's `oyunlar` folder;
  - Chromium opened the "anlat" page through it;
  - "mahalle" started (`rr-ready walkers=10`), with the map rebuilt by Fl0wers 0.11, crossings
    and all;
  - no console errors.
- **Its test:** requests stay inside the folder; Turkish names (`çıkış.glb`) are found; the
  `.wasm` type is right.

## Not checked

The programs were not run on Windows itself:

- Wine fails in this sandbox before it starts any program.
- GitHub Actions jobs have not started since the account's payment failed. The latest runs
  failed with "recent account payments have failed or your spending limit needs to be
  increased". This affects the ordinary CI too.

The programs are unsigned, so Windows SmartScreen will warn once. `BENIOKU.txt` says to choose
"Ek bilgi" → "Yine de çalıştır".
