# Rustreal

A tiny, very fast Rust game engine that builds games from [Sculta-TR](https://github.com/cykaan/sculta-tr),
[Fl0wers](https://github.com/cykaan/fl0wers) and [kımıltı](https://github.com/cykaan/kimilti) files.

Early work. Plan: you describe a game in plain words, AI turns it into a recipe you approve, and the
factory runs the three tools, compresses their `.glb` files and builds a player with only the parts
the recipe asks for: as fast and as small as that game can be.

- `players/thin`: the player (wgpu, browser first)
- `players/bevy`: the Bevy player used for comparison
- `bench/measure.py`: size, load time and frame-rate measurement in headless Chrome
- [Measurement 1: Bevy vs the thin player](docs/measurements/2026-12-16-bevy-vs-thin.md)

## License

MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
