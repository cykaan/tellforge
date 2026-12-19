# Tellforge

A tiny, very fast Rust game engine that builds games from [Sculta-TR](https://github.com/cykaan/sculta-tr),
[Fl0wers](https://github.com/cykaan/fl0wers) and [kımıltı](https://github.com/cykaan/kimilti) files.

You describe a game in plain words (Turkish, English or Ukrainian), a rule-based translator turns
it into a recipe you see and approve, and the factory runs the three tools, packs their `.glb`
files into small formats of its own and builds a player with only the parts the recipe asks for:
as fast and as small as that game can be. An editor in the page lets you build and change the
game by hand.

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
# chasers = 10               # optional, needs [player]: that many come after the character
# chaser_look = "zombi"     # optional: dress the chasers (zombi, polis, asker, hayalet, haydut)
# [bodies]                  # optional: a walking model per kind, e.g. zombi = "zombi.kimilti"
# animals = 6               # optional: the last walkers are animals; animal = "köpek" or "kedi" (a [bodies] entry)

[camera]
view = "far"

[physics]                    # optional: Rapier, only in games that ask for it
boxes = 300

[light]                      # optional
shadows = false              # sun shadows are on unless turned off
time = "night"               # "day" (the default) or "night" (gece): street lamps lit
lamps = false                # street lamps are on maps with walkers unless turned off
smooth = false               # smooth edges are on unless turned off
detail = false               # surface grain and patches (no texture files) are on unless turned off

[sound]                      # optional; made on the spot, no sound files
ambient = "wind"             # "city" (the default), "wind" or "none"; on = false: no sound
music = false                # quiet music made on the spot is on unless turned off

[goal]                       # optional, needs [player]: gems to collect
collect = 12                 # taking them all wins
time = 180                   # optional clock, seconds
lives = 3                    # optional: walkers who touch the character take one
# collect = 0 with a time: hold out till it runs out; reach = true: get to one place far away
# ordered = true: a race, the gems are checkpoints taken in order (the page keeps the best time)

[[thing]]                    # optional, needs [player]: things of the game's own
name = "anahtar"
kind = "eşya"                # eşya/item: taken when near; bölge/zone: a place reached
at = "uzak"                  # yakın/near 30 m, orta/middle 80 m, uzak/far 200 m, or metres
# hidden = true              # shown by a rule
# model = "anahtar.sculta"   # drawn as a Sculta-TR, kımıltı or .glb model

[[rule]]                     # when this happens, do that (once); see players/common/src/script.rs
when = "aldı anahtar"        # aldı X, ulaştı X, hepsi, yakalandı, süre N, devirdi N
then = ["göster kapı", "söyle Kapı açıldı!", "kovalayan +8"]  # kazan, kaybet, can ±N, süre ±N, göster/gizle X, söyle ..., kovalayan ±N

[traffic]                    # optional: cars on the map's roads
cars = 14

[weather]                    # optional
kind = "rain"                # "clear" (the default), "rain" or "snow"; also yağmur, kar
amount = 0.7                 # 0 to 1
```

```sh
scripts/build-player.sh                          # once: the player, into players/thin/pkg
cargo run --release -p rr-factory -- check games/mahalle/recipe.toml
cargo run --release -p rr-factory -- build games/mahalle/recipe.toml -o out/mahalle
```

Every built game is also an installable web app (a manifest, an icon and a service worker that
keeps its files): served from an `https://` address of its own, "Add to Home Screen" on a phone or
"Install" in a desktop browser puts it there, full screen, and it starts without the internet.

`out/mahalle` is the whole game: open its `index.html` through any web server. `fl0wers`, `kimilti`
and `sculta` must be on PATH (or pass `--fl0wers`, `--kimilti`, `--sculta`).

A model can have many moves; the recipe says which ones it plays, in what order and for how long,
and each eases into the next ([example](games/nobetciler/recipe.toml)):

```toml
[[crowd]]
model = "nobetci.kimilti"    # clips: klip bekle, döngü / klip savur / klip öl ...
play = ["bekle 2", "yürü 3", "savur", "öl 3"]   # a clip's name and seconds (none: once through)
again = true                 # false: stay in the last one

[camera]
view = "crowd"               # in front of them, from the side with the clearest view
```

Clips written `klip ad, döngü` go round and round; the others play once and stay at their end.
With `play` the crowd stays where it stands; without it, walkers go about their own way playing the
first clip.

### Someone to play as

```toml
[player]
model = "kahraman.kimilti"
actions = ["savur", "tekme", "takla 2.5"]   # keys 1 2 3; "takla 2.5" goes 2.5 m ahead meanwhile
# heli = true                # optional: a helicopter parked near the start, to fly
# stand = "bekle", walk = "yürü", run = "koş"   the clips it uses, if they have other names

# [characters."tavşan"]     # optional: others to play as, each like [player] (model, stand, walk,
#                           # run, actions; walk_speed and run_speed when its feet cannot tell)
```

W A S D or the arrows walk, Shift runs, the number keys (Space for the first) do the actions and
dragging turns the camera; on a phone there is a stick and buttons. How fast it walks and runs comes
from the clips themselves, so its feet do not slide. Full example:
[games/kahraman](games/kahraman/recipe.toml).

What comes next: [ROADMAP](docs/ROADMAP.md).

## Parts

- `factory`: `rr`, reads a recipe and builds the game
- `format`: Tellforge's two small file formats, `.rrm` (a level) and `.rra` (a moving model)
- `anim`: plays a model's clips and eases from one into the next; shared by the players
- `physics`: Rapier, built into the player only when the recipe has `[physics]`; the factory also
  uses it to find the ground walkers can use
- `players/common/src/light.rs`: the sun, its shadows, the sky and the haze, for both players
- `players/common/src/effects.rs`: rain and snow around the camera, dust where things land
- `players/common/src/traffic.rs`: cars on the roads, stopping for people and each other
- `players/common/src/prof.rs`: where a frame's time goes (the "Ölçüm" panel)
- `players/common/src/edit.rs`: what the page's editor needs: the camera, the ground under a tap
- `players/common/src/script.rs`: rules of a game's own, "when this happens, do that"
- `players/common/src/strike.rs`: the character's kicks and swings knock walkers down
- `players/common/src/stumble.rs`: the character cannot pass through walkers, and falls when it runs
  into one
- `players/audio/src/music.rs`: the music, made on the spot
- `players/common/src/rules.rs`: game rules (gems, clock, lives, winning and losing), apart
  from the character itself
- `players/common/src/lamps.rs`: street lamps and the light of the nearest ones at night
- `players/common/src/pieces.rs`: the map in squares, so only the squares in view are drawn
- `players/audio`: sound made on the spot in the browser (footsteps, bumps, the sound of the
  place); `players/common/src/sound.rs` finds when feet touch the ground
- `nav`: the ground as a grid, the way from here to there, and a crowd that keeps going places
- `players/common`: what both players share (walkers on their own ways, the character someone
  plays, the cameras)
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
- [Measurement 7: many moves per model](docs/measurements/2026-12-16-clips.md)
- [Measurement 8: someone to play as](docs/measurements/2026-12-16-player.md)
- [Measurement 9: sun shadows, sky and haze](docs/measurements/2026-12-16-light.md)
- [Measurement 10: sound](docs/measurements/2026-12-17-sound.md)
- [Measurement 11: leaving out what is not seen](docs/measurements/2026-12-17-unseen.md)
- [Measurement 12: rain, snow and dust](docs/measurements/2026-12-17-weather.md)
- [Measurement 13: night and street lamps](docs/measurements/2026-12-17-night.md)
- [Measurement 14: game rules](docs/measurements/2026-12-17-rules.md)
- [Measurement 15: walkers walk the way they face](docs/measurements/2026-12-17-walk-right.md)
- [Measurement 16: smooth edges](docs/measurements/2026-12-17-edges.md)
- [Measurement 17: surfaces without textures](docs/measurements/2026-12-17-surfaces.md)
- [Measurement 18: far walkers drawn plainly](docs/measurements/2026-12-17-far-walkers.md)
- [Measurement 19: bumping into people, music and action sounds](docs/measurements/2026-12-17-bumps-and-music.md)
- [Measurement 20: where a frame's time goes](docs/measurements/2026-12-17-prof.md)
- [Measurement 21: cars](docs/measurements/2026-12-17-traffic.md)
- [Measurement 22: games as apps](docs/measurements/2026-12-17-app.md)
- [Measurement 23: tell a game](docs/measurements/2026-12-17-describe.md)
- [Measurement 24: chasers, holding out, getting there](docs/measurements/2026-12-17-chasers.md)
- [Measurement 25: chasers stand out, walkers drawn where they are](docs/measurements/2026-12-17-marks.md)
- [Measurement 26: races](docs/measurements/2026-12-17-race.md)
- [Measurement 27: the character's actions land](docs/measurements/2026-12-17-hits.md)
- [Measurement 28: crowds that differ, game controllers, pausing](docs/measurements/2026-12-17-variety-pad-pause.md)
- [Measurement 29: rules of the game's own](docs/measurements/2026-12-17-rule-blocks.md)
- [Measurement 30: rules told in plain Turkish](docs/measurements/2026-12-17-told-rules.md)
- [Measurement 31: an editor, placing by tapping](docs/measurements/2026-12-17-editor.md)
- [Measurement 32: things drawn as models](docs/measurements/2026-12-17-looks.md)
- [Measurement 33: solid places, dressed chasers, models chosen in the editor](docs/measurements/2026-12-17-solid.md)
- [Measurement 34: chasers with a body of their own](docs/measurements/2026-12-17-bodies.md)
- [Measurement 35: driving](docs/measurements/2026-12-17-drive.md)
- [Measurement 36: weapons, a pistol](docs/measurements/2026-12-17-weapons.md)
- [Measurement 37: animals, dogs and cats](docs/measurements/2026-12-17-animals.md)
- [Measurement 38: flying, a helicopter](docs/measurements/2026-12-17-fly.md)
- [Measurement 39: playing as an animal](docs/measurements/2026-12-17-play-as.md)
- [Measurement 40: a package to share](docs/measurements/2026-12-17-package.md)
- [Measurement 41: three languages](docs/measurements/2026-12-17-languages.md)

## Data in the example games

- `games/tepe/malatya_pilot.osm`: map data © OpenStreetMap contributors, available under the
  Open Database License (ODbL), <https://www.openstreetmap.org/copyright>.
- `games/tepe/malatya_pilot_dem.asc`: Copernicus DEM GLO-30 © DLR e.V. 2010-2014 and © Airbus
  Defence and Space GmbH 2014-2018, provided under COPERNICUS by the European Union and ESA.
- `games/mahalle/ornek_mahalle.osm`: a made-up sample town from Fl0wers.
- The walkers and characters (`.kimilti`) and everything else here were made for this project.

Games built from OpenStreetMap data (by `osm` file or `place`) show the credit on screen by
themselves, and so do games with a terrain file that has a `.source.txt` next to it.

## Contributing

What is open, and how the work is done here: [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Apache License 2.0 ([LICENSE](LICENSE)).

Games made with Tellforge must keep its [NOTICE](NOTICE): the factory puts a copy next to every
game it builds, and the game shows "Tellforge ile yapıldı" (Made with Tellforge) on its start screen.
Keep the NOTICE file with the game wherever you share it.
