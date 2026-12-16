# Rustreal

A tiny, very fast Rust game engine that builds games from [Sculta-TR](https://github.com/cykaan/sculta-tr),
[Fl0wers](https://github.com/cykaan/fl0wers) and [kımıltı](https://github.com/cykaan/kimilti) files.

Early work. Plan: you describe a game in plain words, AI turns it into a recipe you approve, and the
factory runs the three tools, packs their `.glb` files into small formats of its own and builds a player with only the parts
the recipe asks for: as fast and as small as that game can be.

## Make a game

A game is a short recipe ([example](games/mahalle/recipe.toml)):

```toml
name = "Mahalle yürüyüşü"

[map]                        # Fl0wers
osm = "ornek_mahalle.osm"
season = "summer"
# terrain = "heights.asc"    # real ground heights, for hills

[[crowd]]                    # kımıltı + Sculta-TR
model = "walker.kimilti"
count = 100

[camera]
view = "far"

[physics]                    # optional: Rapier, only in games that ask for it
boxes = 300
```

```sh
scripts/build-player.sh                          # once: the player, into players/thin/pkg
cargo run --release -p rr-factory -- check games/mahalle/recipe.toml
cargo run --release -p rr-factory -- build games/mahalle/recipe.toml -o out/mahalle
```

`out/mahalle` is the whole game: open its `index.html` through any web server. `fl0wers`, `kimilti`
and `sculta` must be on PATH (or pass `--fl0wers`, `--kimilti`, `--sculta`).

## Parts

- `factory`: `rr`, reads a recipe and builds the game
- `format`: Rustreal's two small file formats, `.rrm` (a level) and `.rra` (a moving model)
- `physics`: Rapier, built into the player only when the recipe has `[physics]`; the factory also
  uses it to find the ground walkers can use
- `nav`: the ground as a grid, the way from here to there, and a crowd that keeps going places
- `players/common`: what both players share (the walk animation, walkers on their own ways)
- `players/thin`: the player (wgpu, browser first)
- `players/webgl`: trial player drawing with WebGL2 directly (measurement 3)
- `players/bevy`: the Bevy player used for comparison
- `bench/measure.py`: size, load time and frame-rate measurement in headless Chrome
- [Measurement 1: Bevy vs the thin player](docs/measurements/2026-12-16-bevy-vs-thin.md)
- [Measurement 2: smaller models](docs/measurements/2026-12-16-small-models.md)
- [Measurement 3: WebGL2 directly vs wgpu](docs/measurements/2026-12-16-webgl-vs-wgpu.md)
- [Measurement 4: physics only where the recipe asks](docs/measurements/2026-12-16-physics.md)
- [Measurement 5: walkers kept clear of buildings](docs/measurements/2026-12-16-walk-clear.md)
- [Measurement 6: walkers find their own way, also on hills](docs/measurements/2026-12-16-own-way.md)

## License

MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
