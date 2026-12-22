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
| `[player]` | the character played: `model`, or `look` in Turkish words (`look = "kırmızı şapkalı dev bir şövalye"`: kımıltı makes it anew from one of the game's characters or from the table of beings (dinosaur, dragon, elephant, penguin, robot, king… 95 of them; `players/common/src/varliklar.txt`), told in Turkish, English or Ukrainian: colours, size, width, hat, crown, helmet, hair, beard, glasses, mask, horns, cape, wings, backpack, sword, shield, gun), `stand`, `walk`, `run` (move names), `actions` (keys 1, 2, 3...), `heli = true` |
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

When: `took X`, `reached X`, `all`, `caught`, `after 60`, `knocked 5`, `gathered 3` (3 gems
taken).
Then: `win`, `lose`, `lives +1`, `time +30`, `say text`, `show X`, `hide X`, `chasers +5`, `blow X`,
`teleport X` (puts you there), `night`, `day`, `weather rain 0.8` (`snow`, `clear`), `speed +50`.
`after 3` (3 seconds in) is a "when" too. On the page they can be told in plain sentences: "when I
reach the tower, night falls", "when I drink the potion, run faster", "after 3 seconds it snows".

Someone speaking: `say Polis: Stop!` (at the start: `after 0`). In the game the speaker's name is
shown above the line; lines come one after another, and a tap goes to the next. Everything to take
or reach shows on screen as a **Tasks** list, and what was taken in the **Bag** (tap it, or Tab).

Someone to talk to: `kind = "person"`, `says = ["Hello, traveller.", "The key is east."]` (said when
the character walks up; a `reached guard` rule happens on talking to them). A locked door:
`needs = "anahtar"` (without the key in the bag the door is not reached, and the player is told what
is missing).

Inside the game things keep Turkish names (key is `anahtar`, door `kapı`: see `things/`).

### Rules of your own (without limits)

- **Numbers:** rules keep numbers of their own; they show on screen with ⭐ and start at 0.
  `score +1`, `score -2`, `score = 0` change one; `score >= 10` (or `>`, `<`, `<=`, `=`) waits
  for it. To write one on screen: `say Score: {score}`.
- **Together:** `took anahtar and score >= 3`: both at once.
- **Again and again:** `every 30` every 30 seconds; `every knocked` each time a walker is
  knocked down; `every gathered` each time a gem is taken.
- **Waiting:** `say Run!; wait 5; hide kapı`: what comes after `wait 5` happens 5 seconds later.
- **A question:** `ask Bekçi: Will you help? / Yes / No`: the player picks one on screen; it is
  kept in the number `cevap` (1, 2, …): `cevap = 1 => show kapı`.

```toml
[[rule]]
when = "every knocked"
then = ["score +1", "say Score: {score}"]

[[rule]]
when = "score >= 10"
then = ["win"]
```

In the editor, "Rules" has a **Code** box written the same way (`when => what`, a rule a line);
"Use the code" says at once what is wrong.

## Models

Sculta-TR (`.sculta`), kımıltı (`.kimilti`, shape and motion together) or a `.glb` from another
program. Examples: `things/` (things), `bodies/` (chasers, animals), `karakterler/` (rabbit, dog,
cat), `kahraman/` (the person).

If something is wrong the build says what; fix it and press **Build** again.

### Drifting

A line `drift` alone in the script puts the player in a drift car; the points its slides earn are in the number `drift`:

```
drift
rule drift >= 3000 => win
```

Gas + steering slides it, Space is the handbrake. The multiplier grows to ×5 as a slide goes on; running into something loses that slide's points. The word "neon" hangs glowing signs on the buildings.
