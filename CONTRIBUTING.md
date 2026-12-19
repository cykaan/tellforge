# Contributing to Tellforge

Tellforge builds small, fast games from words, recipes and three tools' files ([Sculta-TR](https://github.com/cykaan/sculta-tr),
[Fl0wers](https://github.com/cykaan/fl0wers), [kımıltı](https://github.com/cykaan/kimilti)). Its first
author has finished his part. What is left is listed below, and anyone is welcome to take it on.

## Getting started

You need Rust (stable), the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` and `wasm-opt`
(binaryen). Fl0wers, kımıltı and Sculta-TR must be on `PATH` to build games from recipes.

```sh
# Tests (about 250) and lints
cargo test -p rr-play -p rr-nav -p rr-factory -p rr-physics -p rr-format -p rr-anim -p rr-describe -p rr-audio -p rr-open
cargo clippy --release --all-targets -p rr-play -p rr-factory -- -D warnings
cargo clippy --target wasm32-unknown-unknown -p rr-webgl -p rr-thin --features physics -- -D warnings

# The "tell a game" page with its four example games, in out/anlat
sh scripts/build-anlat.sh

# A game from a recipe (see games/GUIDE.md, games/KILAVUZ.md)
cargo run --release -p rr-factory -- build games/mahalle/recipe.toml -o out/mahalle

# What the describe page reads from a sentence
cargo run -p rr-play --example anlat -- "kuleye varınca gece olsun"
```

## How the work is done here

- **Every change is measured.** Each step has a note in `docs/measurements/` (what was done, how
  it was checked, numbers, a picture), and `docs/ROADMAP.md` gets a dated line.
- **Three languages.** Everything a player reads is in Turkish, English and Ukrainian (`pick3`
  in the page, `Lang` in Rust). A sentence form the describe page reads gets a test in all three.
- **Both players.** The WebGL2 player (`players/webgl`) and the wgpu player (`players/thin`)
  share `players/common` and one page (`players/thin/web/index.html`). A change to what is drawn
  goes into both.
- **The tools stay apart.** Tellforge talks to Fl0wers, kımıltı and Sculta-TR only through their
  files and command lines, never through their code.
- **No AI needed.** The describe page reads words with rules and tables. An AI may rewrite a
  description for it, but never decides what is built.
- **No secrets.** `python3 scripts/check_secrets.py` must print `no secrets`.
- Commits are signed off (`git commit -s`), and nothing is committed with a personal email.

## What is open

The biggest one:

- **Playing together** (Unity's Netcode, Unreal's replication). Several players in one game: a
  small relay server (or WebRTC with a signalling server) that passes each player's position,
  actions and what the rules changed. A start: `players/common/src/script.rs` already keeps all
  of a game's state in one place, so one player can be the authority and send it to the others,
  who mirror it.

Smaller ones, from the roadmap and the measurement notes:

- **Editor:** characters, gems and chasers in a selection; prefabs that carry rules.
- **Content:** vehicles to place, animals to ride, furniture told in words ("pazar yeri olsun");
  a car or helicopter of a game's own model; weapons picked up as things.
- **Enemies:** chasers taking cover behind things.
- **Effects:** burnt ground drawn darker; fire hurting the character and frightening walkers;
  fog as fog (not light rain); wind and storms.
- **Rules:** making new things in the middle of a game; giving a thing to someone; which rule
  fired when, in the debugger.
- **Describe page:** more ways of saying each thing (a missing word is one line in
  `players/common/src/lang.rs` or `describe.rs`); Ukrainian adjectives agreeing in summaries.
- **Beings:** fish that swim, snakes that slither and birds that fly
  (`players/common/src/varliklar.txt` has 95 beings; a new one is one line).
- **Packages:** macOS and Linux packages like the Windows one (`scripts/package-windows.sh`);
  phone stores and Steam.
- **Players:** pick one of the two after measuring on phones.

## License

By contributing you agree that your work is licensed as the project is: Apache License 2.0.
