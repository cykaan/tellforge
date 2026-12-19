# Contributing to Tellforge

Tellforge is finished by its first author: every gap on its list against Unity and Unreal has a
working first version, except playing together. **From here on, Tellforge grows through its
contributors.** Everything below is open, and every kind of help is welcome.

Issues and pull requests can be written in English, Turkish or Ukrainian. / *Türkçe de
yazabilirsiniz.* / *Можна писати українською.*

## The most wanted

- **Playing together.** Several players in one game: the biggest open item (see below).
- **Words.** A way of saying something the page does not understand yet, in any of the three
  languages, is one line in `players/common/src/lang.rs` or `describe.rs`, with a test.
- **Beings.** A new animal, monster or person is one line in
  `players/common/src/varliklar.txt`, with its names in the three languages.
- **A new language.** Pages and the translator already work in three; a fourth is welcome.
- **Places that look wrong.** A town where the game looks wrong, with its name and a picture.
- **Packages.** macOS and Linux packages like the Windows one; phone stores and Steam.

## What is open

From the [roadmap](docs/ROADMAP.md#open-to-contributors), roughly from largest to smallest:

1. **Playing together** (Unity's Netcode, Unreal's replication). A small relay server, or
   WebRTC with a signalling server, that passes each player's position, actions and what the
   rules changed. A start: `players/common/src/script.rs` keeps all of a game's state in one
   place, so one player can be the authority and send it to the others, who mirror it.
2. **Packages:** macOS and Linux like `scripts/package-windows.sh`; phone stores; Steam.
3. **Editor:** characters, gems and chasers in a selection; prefabs that carry rules.
4. **Content:** vehicles to place, animals to ride, furniture told in words ("pazar yeri
   olsun"), a car or helicopter of a game's own model, weapons picked up as things.
5. **Enemies:** chasers taking cover behind things.
6. **Effects:** burnt ground drawn darker; fire hurting the character and frightening walkers;
   fog as fog (not light rain); wind and storms.
7. **Rules:** making new things in the middle of a game; giving a thing to someone; which rule
   fired when, in the debugger.
8. **Beings:** fish that swim, snakes that slither, birds that fly.
9. **Words:** Ukrainian adjectives agreeing in summaries ("золота корона").
10. **Players:** pick one of the two (WebGL2, wgpu) after measuring on phones.

## Build & Test

You need Rust (stable), the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` and `wasm-opt`
(binaryen). [Fl0wers](https://github.com/cykaan/fl0wers), [kımıltı](https://github.com/cykaan/kimilti)
and [Sculta-TR](https://github.com/cykaan/sculta-tr) on `PATH` build games from recipes.

```bash
cargo fmt --all                                                # format
cargo clippy --release --all-targets -p rr-play -p rr-factory -- -D warnings
cargo clippy --target wasm32-unknown-unknown -p rr-webgl -p rr-thin --features physics -- -D warnings
cargo test -p rr-play -p rr-nav -p rr-factory -p rr-physics -p rr-format -p rr-anim -p rr-describe -p rr-audio -p rr-open
sh scripts/build-anlat.sh                                      # the page and four games, in out/anlat
cargo run --release -p rr-factory -- build games/mahalle/recipe.toml -o out/mahalle
cargo run -p rr-play --example anlat -- "kuleye varınca gece olsun"   # what a sentence makes
python3 scripts/check_secrets.py                               # no keys or tokens
python3 scripts/check_local_paths.py                           # no paths from your own computer
```

## Repo Layout

- `factory`: `rr`, reads a recipe, runs the sister tools and builds the game
- `format`: the two small file formats, `.rrm` (a level) and `.rra` (a moving model)
- `players/common`: what both players share: walkers, the character, rules (`script.rs`,
  `rules.rs`), the translator (`describe.rs`, `lang.rs`), characters from words (`kilik.rs`,
  `varlik.rs`), light, weather, fire, sound events
- `players/webgl`, `players/thin`: the two players (WebGL2 and wgpu), and their one page
  (`players/thin/web/index.html`: menus, editor, settings)
- `players/describe`: the "tell a game" page
- `players/audio`: sound and music made on the spot
- `physics`, `nav`, `anim`: Rapier physics, finding the way, playing and blending clips
- `package`: the packaged app (`package/open`, `Tellforge.exe`) and the Windows package files
- `games`: example recipes; the [guide](docs/GUIDE.md) and `games/KILAVUZ.md` say what a recipe
  can say
- `docs/measurements`: a note for every step, with what was measured

## Rules to Keep in Mind

1. **Measure it.** Each change comes with a note in `docs/measurements/` (what was done, how it
   was checked, the numbers, a picture) and a line in the roadmap.
2. **Three languages.** Everything a player reads is in Turkish, English and Ukrainian (`pick3`
   in the page, `Lang` in Rust). A sentence form the page reads gets a test in all three.
3. **Both players.** A change to what is drawn goes into both the WebGL2 and the wgpu player.
4. **The sister tools stay apart.** Tellforge talks to Fl0wers, kımıltı and Sculta-TR only
   through their files and command lines, never through their code. Sculta-TR is GPL;
   Tellforge stays Apache-2.0.
5. **No AI needed.** The translator is rules and tables. An AI may rewrite a description for
   it, but never decides what is built.
6. **Keep the credit.** Every source file starts with the copyright line and
   `SPDX-License-Identifier: Apache-2.0` (a test checks the Rust files); a new file gets them too.
   Never take out the NOTICE or the "Made with Tellforge" line.
7. **Small and fast.** Only what a game asks for goes into it. If your change makes games
   noticeably bigger or slower, say so in the PR with the numbers.

## Sending Changes

- **Bug fix or small improvement?** Just open a PR with a test, or a sentence that shows it.
- **Big new feature?** Open an issue first, so we agree on the shape before you spend time on it.
- **Sign off every commit** with `git commit -s` (the
  [Developer Certificate of Origin](https://developercertificate.org/)): it says you have the
  right to send the change under the project's licence. No other agreement is needed, and the
  copyright of your contribution stays with you.
- **AI-assisted work is welcome.** You sign off the commits in your own name, so read what you
  send.
- **Never commit access tokens or keys.** A key committed once stays in the history even after
  it is removed, so revoke it.
- **Third-party code:** say where it comes from and under which licence. It must be permissive
  (MIT, Apache-2.0, BSD, ISC, Zlib and the like); no GPL or AGPL code in the engine.

## License

Apache License 2.0 ([`LICENSE`](LICENSE)). Contributions are licensed the same way. The
Tellforge name is not licensed with the code ([`TRADEMARKS.md`](TRADEMARKS.md)).
