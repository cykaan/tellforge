# Recipe guide

Every game is a folder with a `recipe.toml` file in it. For a new game, copy a folder (for
example `example-en`), change its `recipe.toml` with a text editor, then press **Build** in the
"Your games" list on the start page.

Setting names can be written in English, Turkish or Ukrainian. A full example:
`example-en/recipe.toml`.

## Sections

| Section | What |
|---|---|
| `name` | the game's name |
| `[map]` | `osm` (a map file) or `place` (a place name, downloaded); `season` (summer, autumn, winter); `terrain` (a height file); `ruin`, `ruin_level` |
| `[player]` | the character played: `model`, `stand`, `walk`, `run` (move names), `actions` (keys 1, 2, 3...), `heli = true` |
| `[characters.rabbit]` | other characters to play as instead, like `[player]`; `walk_speed`, `run_speed` |
| `[[crowd]]` | the walkers: `model`, `count`, `spacing`; `chasers` (how many chase), `chaser_look` (zombie, police, soldier, ghost, bandit); `animals`, `animal` (dog, cat) |
| `[bodies]` | models for chasers and animals: `zombie = "../bodies/zombi.kimilti"` |
| `[goal]` | `collect` (gems; 0: hold out), `time` (seconds), `lives`, `reach = true` (get somewhere far), `ordered = true` (a race) |
| `[light]` | `time` (day, night), `shadows`, `lamps` |
| `[weather]` | `kind` (clear, rain, snow), `amount` (0 to 1) |
| `[traffic]` | `cars` (how many) |
| `[sound]` | `on`, `ambient` (city, wind, none), `music` |
| `[camera]` | `view` (far, near, crowd) |
| `[[thing]]` | a story's things and places: `name`, `kind` (item, zone), `at` (near, middle, far or metres), `hidden`, `model` |
| `[[rule]]` | `when = "took key"`, `then = ["show door", "say The door is open!"]` |
| `[looks]` | models for things by name: `door = "../things/kapi.sculta"` |

## Rules

When: `took X`, `reached X`, `all`, `caught`, `after 60`, `knocked 5`.
Then: `win`, `lose`, `lives +1`, `time +30`, `say text`, `show X`, `hide X`, `chasers +5`.

Someone speaking: `say Polis: Stop!` (at the start: `after 0`). In the game the speaker's name is
shown above the line; lines come one after another, and a tap goes to the next. Everything to take
or reach shows on screen as a **Tasks** list, and what was taken in the **Bag** (tap it, or Tab).

Someone to talk to: `kind = "person"`, `says = ["Hello, traveller.", "The key is east."]` (said when
the character walks up; a `reached guard` rule happens on talking to them). A locked door:
`needs = "anahtar"` (without the key in the bag the door is not reached, and the player is told what
is missing).

Inside the game things keep Turkish names (key is `anahtar`, door `kapı`: see `things/`).

## Models

Sculta-TR (`.sculta`), kımıltı (`.kimilti`, shape and motion together) or a `.glb` from another
program. Examples: `things/` (things), `bodies/` (chasers, animals), `karakterler/` (rabbit, dog,
cat), `kahraman/` (the person).

If something is wrong the build says what; fix it and press **Build** again.
