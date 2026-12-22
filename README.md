<p align="center">
  <img src="docs/logo.svg" alt="Tellforge: a speech bubble above an anvil, with a little game world forged on it" width="260">
</p>

<h1 align="center">Tellforge</h1>

<p align="center"><strong>Tell it the game. It forges it.</strong><br>
A tiny, fast game engine in Rust. Write the game you want in plain words, in Turkish, English
or Ukrainian, and Tellforge builds it on a real map, with its own characters, rules and sounds,
as a small game that runs in any browser. No AI model needed, no editor to learn, nothing to
install.</p>

<p align="center">
  <a href="#license"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-blue"></a>
  <a href="#made-in-türkiye"><img alt="Made in Türkiye" src="https://img.shields.io/badge/made%20in-T%C3%BCrkiye-e30a17"></a>
  <a href="CONTRIBUTING.md"><img alt="Contributions welcome" src="https://img.shields.io/badge/contributions-welcome-ff6a1a"></a>
</p>

> *Messina'da gece 5 taş topla, zombiler kovalasın, kuleye varınca kar yağsın.*
>
> *Play as a tiny pink elephant with a gold crown in Messina.*
>
> *Грати за дракона, збери 3 камені.*

Tellforge reads the sentence, shows you what it understood, and when you say yes it builds the
game. It uses three sister tools: [Fl0wers](https://github.com/cykaan/fl0wers) for the real map,
[kımıltı](https://github.com/cykaan/kimilti) for motion and
[Sculta-TR](https://github.com/cykaan/sculta-tr) for things.

![Tellforge in use: a sentence is typed and the page shows what it understood; on Messina's real map gems, a tower, zombies and trees are placed; then the game is played, and it starts to snow at the tower](docs/tellforge-demo.gif)

*From one sentence to a game: what it understood, the real map built, things placed in the editor, then played.*

![Messina at night, built from the sentence "Messina'da gece 5 taş topla, 10 araba olsun": the real streets from OpenStreetMap, walkers, lamps, and the character](docs/measurements/113-gercek-yer.png)

*Messina at night, from one sentence: the real streets, walkers, street lamps and you.*

![Three characters made from words alone: a dinosaur, a tiny pink elephant with a gold crown, and a dragon](docs/measurements/115-varliklar-oyunda.png)

*"Dinozor olarak oyna", "a tiny pink elephant with a gold crown", "дракон": characters made
from words, moved by kımıltı.*

## A real run

Measured on 19 December 2026 in a cloud workspace, release build, nothing tuned:

| Written | What came out | Time |
| --- | --- | --- |
| "Messina'da gece 5 taş topla, 10 araba olsun" | Messina's real streets fetched by Fl0wers, the game built and opened at night | **3.1 s** (0.1 s the second time) |
| "Dinozor olarak oyna, gece 5 taş topla" | a dinosaur made, moved by kımıltı, played at night | **1.6 s** |
| "3 saniye sonra gece olsun ve kar yağsın ve hızlı koş, 6 saniye sonra kuleye ışınlan" | four rules: night, snow, running faster, then put at the tower | ran as told |
| The four example games | the whole game, player and models, ready to put on any web server | **2.8–3.3 MB** (the player is 1.1 MB) |

## What it makes

- **Real places.** A town name in the sentence is a real map: Fl0wers builds it from
  OpenStreetMap, with its buildings, roads, trees and ground.
- **Characters from words.** 95 beings (dinosaur, dragon, robot, king, penguin…) and people of
  any size, colour and dress: "dev bir şövalye", "a giant knight with a red hat". Made by a
  table and a generator, not an AI model.
- **Rules from words.** "Anahtarı alınca kapı açılsın", "when I reach the tower, night falls",
  "через 3 секунди настане ніч": goals, lives, clocks, chasers, weather, night, teleports,
  speed, numbers of your own. Or write code in the game's own small language.
- **An editor.** Walls, houses, roads, hills, water, trees, street things; turn, size, select,
  copy and paste them, and keep groups as prefabs.
- **A world that answers back.** Physics (cars that skid and roll, things that break), walkers
  who find their way, chasers who see and hear, fire that spreads, rain and snow, day and night,
  sound that comes from where it happens, music made on the spot.
- **Your own things.** Your `.glb` models, pictures and sounds.
- **Games to share.** Every game is a small web page that installs as an app and runs offline:
  phone, tablet or computer. Save, levels one after another, a start screen and settings in three
  languages, game controllers.
- **Tools to look inside.** A profiler (where a frame's time goes) and a debugger.

## Commands

```text
rr check games/mahalle/recipe.toml               is the recipe right? what will it make?
rr build games/mahalle/recipe.toml -o out/game   build the game
sh scripts/build-anlat.sh                        the "tell a game" page and four examples
Tellforge(.exe)                                  the packaged app: opens the page, builds games
cargo run -p rr-play --example anlat -- "…"      what the page understands from a sentence
```

A recipe is a short file the page writes for you, or you write by hand. Everything it can say:
the [full guide](docs/GUIDE.md).

## What it won't do

- **It won't invent what it can't read.** A word it does not know is shown under the summary,
  not guessed. Adding a way of saying something is one line.
- **It won't depend on an AI.** The translator is rules and tables. An AI may rewrite a free
  description for it, but the translator decides what is built.
- **It isn't a modelling tool or a map maker.** Those are its sister tools, run as separate
  programs; Tellforge reads their files.
- **It doesn't do playing together yet.** Several players in one game is the biggest open item
  ([CONTRIBUTING](CONTRIBUTING.md)).
- **It won't hide where things came from.** Map and ground credits, and its own, are shown in
  every game.

## Install

Build it with Rust (stable) and the `wasm32-unknown-unknown` target; Fl0wers, kımıltı and
Sculta-TR on `PATH` build games from recipes:

```sh
git clone https://github.com/cykaan/tellforge && cd tellforge
sh scripts/build-anlat.sh          # the page and four example games, in out/anlat
```

`scripts/package-windows.sh` makes a Windows package with everything in it: double-click
`Tellforge.exe`.

## Data credits

- `games/tepe/malatya_pilot.osm`: map data © OpenStreetMap contributors, available under the
  Open Database License (ODbL), <https://www.openstreetmap.org/copyright>.
- `games/tepe/malatya_pilot_dem.asc`: Copernicus DEM GLO-30 © DLR e.V. 2010-2014 and © Airbus
  Defence and Space GmbH 2014-2018, provided under COPERNICUS by the European Union and ESA.
- `games/mahalle/ornek_mahalle.osm`: a made-up sample town from Fl0wers.
- The walkers and characters (`.kimilti`) and everything else here were made for this project.

Games built from OpenStreetMap data (by `osm` file or `place`) show the credit on screen by
themselves, and so do games with a terrain file that has a `.source.txt` next to it. Pictures
and data in this repository: [docs/CREDITS.md](docs/CREDITS.md).

## Standing on

[OpenStreetMap](https://www.openstreetmap.org), mapped street by street by people who never met.
[Copernicus](https://dataspace.copernicus.eu) for the ground. [Rapier](https://rapier.rs) for
physics, [wgpu](https://wgpu.rs) for drawing, and the Rust community's crates under them all.
And [Forma](https://github.com/wrong-nebula/sculta) (now sculta) by
[wrong-nebula](https://github.com/wrong-nebula), which showed that a heavy tool can be a tiny
program.

## Made in Türkiye

Made in Türkiye 🇹🇷 by [Kaan](https://github.com/cykaan) ([@themightybok](https://x.com/themightybok)),
who also makes [Fl0wers](https://github.com/cykaan/fl0wers) (real places as game levels),
[kımıltı](https://github.com/cykaan/kimilti) (motion for `.glb` scenes) and
[Sculta-TR](https://github.com/cykaan/sculta-tr) (3D modelling for agents, Turkish first).

Tellforge is finished by its first author; what comes next is yours. See
[CONTRIBUTING](CONTRIBUTING.md) and the [roadmap](docs/ROADMAP.md).

The games you make are yours. Each one carries Tellforge's NOTICE and says "Made with
Tellforge", and this badge is welcome wherever you write about it:

[![Made with Tellforge](assets/made-with-tellforge.svg)](https://github.com/cykaan/tellforge)

Badge code and the dark version: [full guide](docs/GUIDE.md#credit).

## License

Apache License 2.0 ([LICENSE](LICENSE)). Use it in any project, open or closed.

Games made with Tellforge must keep its [NOTICE](NOTICE): the factory puts a copy next to every
game it builds, and the game shows "Tellforge ile yapıldı" (Made with Tellforge) on its start
screen. Keep the NOTICE file with the game wherever you share it. A changed version of
Tellforge, or a part of its code, keeps the NOTICE and the copyright line at the top of each
file too, and says which files were changed (Apache-2.0, section 4). The Tellforge name and logo are not
licensed with the code ([TRADEMARKS.md](TRADEMARKS.md)).

© 2026 Kaan Aykol and the Tellforge contributors.
