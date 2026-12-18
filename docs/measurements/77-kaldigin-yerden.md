# 77. Saving a game to go on later (2026-12-18)

Roadmap item 5, "Saving and levels", first part.

(Games made in the editor could already be kept in the browser and as files, since 2026-12-17;
the roadmap now says so.)

## What was added

- **`rr_play::save`:** a game in play as a few lines of text:
  - the character's place and way;
  - how many chasers there are;
  - the game (`Game::save_line`): time and lives left, seconds played, its clock, which gems are
    taken ("-" when there are none);
  - the rules (`Script::save_lines`): their clock and knocks, each thing shown and taken, which
    rules have happened (so a rule does not happen twice) and when an "every" rule is next, the
    bag, the game's own numbers.
- **`save::load`** takes it up again:
  - It is first tried on copies, so a save that does not fit the game (other things, other
    rules, other gems) is refused and changes nothing.
  - Actions put off with "bekle" are dropped.
  - The character gets a moment's safety, as at the start.
- **Both players:**
  - `window.RR_SAVE_ASK` → the save in `window.RR_SAVED` (log `rr-save`);
  - `window.RR_LOAD` → taken up, `window.RR_LOADED` "ok" or why not (log `rr-load ...`).
  - The character is put at its saved place on the ground there.
  - The number of chasers is set again.
- **The page:**
  - "💾 Oyunu kaydet" on the pause screen keeps the save in this browser, one for each game (its
    page and its plan).
  - When that game is opened again, a box asks: "▶ Kaldığın yerden devam et" or "✖ Yeniden
    başla".
  - A game that is won or lost is forgotten.
  - A save that no longer fits (the game was changed) is said so and forgotten.

What is not kept: where walkers, chasers and cars are (they start from their own places), and
walls and barrels broken in play.

## Measured

Unit tests, 184 in all, all passing. The new ones:

- A game with two gems, a clock, lives and rules, played 3 s (a gem and the key taken, an
  "after 2" rule happened), saved and loaded into a new start:
  - one gem taken, the clock under 118 s;
  - the same bag, the door still shown, the same numbers;
  - saved again it is the same text;
  - the rules that happened do not happen again.
- Saves of other games are refused (fewer gems, other rules) without touching the game.
- A game with no gems saves and loads.

In the browser (Chromium, "mahalle", a key, a hidden door, 300 s, 3 lives, 2 chasers),
`77-kaldigin-yerden.png`:

1. The key was taken, the character walked on to z −15.86, and the game was paused and saved:
   "✓ Kaydedildi". The save is 10 lines.
2. Opened again: the character back at the start (z −18.24), the box "Kayıtlı bir oyunun var".
3. "Kaldığın yerden devam et":
   - the character at z −15.86 again, the clock going on from 294.6 s;
   - "Kaldığın yerden devam ediyorsun".
4. A save spoilt by hand (its things changed) was refused with "Bu kayıt artık bu oyuna uymuyor"
   and forgotten (`rr-load script: another game's things`).
