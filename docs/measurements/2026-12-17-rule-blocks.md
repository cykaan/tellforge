# Measurement 29: rules of the game's own (2026-12-17)

The first step towards "make the game you want": a game can now have its own things and its own
"when this happens, do that" rules, instead of only the five kinds of game.

```toml
[[thing]]
name = "anahtar"
kind = "eşya"        # eşya/item: taken when the character comes near; bölge/zone: a place reached
at = "uzak"          # yakın 30 m, orta 80 m, uzak 200 m (along the ground), or metres
# hidden = true      # shown by a rule

[[rule]]
when = "aldı anahtar"
then = ["göster kapı", "söyle Kapı açıldı!", "kovalayan +8"]
```

- **When** (`when`): `aldı X` (a thing taken), `ulaştı X` (a place reached), `hepsi` (every
  thing taken), `yakalandı` (caught by a walker), `süre N` (N seconds into the game),
  `devirdi N` (N walkers knocked down in all). The English words work too: took, reached, all,
  caught, after, knocked.
- **Then** (`then`): `kazan`, `kaybet`, `can +N`/`-N`, `süre +N`/`-N`, `göster X`, `gizle X`,
  `söyle ...` (shown on screen for a moment), `kovalayan +N` (more of the walkers come after the
  character). In English: win, lose, lives, time, show, hide, say, chasers.
- Each rule happens once. Things to take are drawn like gems; places are tall teal glowing posts.
  The arrow at the top points to the nearest thing to take or place to reach.
- The factory places the things along the ground from the start, at least 15 m apart. It writes the
  things and rules as short lines that both players read (`players/common/src/script.rs`). It reads
  them back itself first, so a mistake shows when building, not in the game: a rule naming a thing
  that is not there, a word it does not know, a `;` inside an action. A game with rules is won only
  by a rule; a clock or lives running out still lose it ("Kaybettin" when a rule says so).

New example: `games/anahtar` ("Anahtar ve kapı"). The key is 200 m away. Taking it shows the door
(80 m from the start) and sends 8 chasers. Reaching the door wins. Knocking 5 walkers down gives a
life back. At 120 s it says one minute is left. The clock is 3 minutes, with 3 lives.

Browser run with a bot that heads where the arrow points (SwiftShader). It took the key ("Anahtarı
buldun! Kapı açıldı ama peşindeler!" on screen). "Bir dakika kaldı!" showed at 120 s. It reached
the door and won with 38 s left and 3 lives ("Kazandın!", the image).

Tests: reading things and rules in Turkish and English and saying mistakes plainly; the key
opening the door, once only, the clock, being caught, the arrow; every thing taken and walkers
knocked down; placing things near and far along the ground; the factory's checks of the example
recipe.

![Won at the door](2026-12-17-rule-blocks.png)

Next for rules: from plain Turkish on the "anlat" page, and more to happen (opening a way,
changing the weather or night, a score).
