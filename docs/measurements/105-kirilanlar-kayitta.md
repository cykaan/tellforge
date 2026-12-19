# 105. Saving and levels: what was broken, and a score carried on (2026-12-19)

Two things left over from item 5 of the roadmap (saving and levels):

- A saved game now keeps the walls broken through and the barrels blown up in play.
- A level's own numbers (a score) go on into the next level of a series.

## What was added

- **Breaks** (`save::Break`): each barrel blown up (where it stood) and each wall broken through
  (where it was hit) is noted in order as it happens. A saved game keeps them as lines,
  `broke barrel x z` and `broke wall x z`.
- **On loading**, they are broken again quietly: no bits flying, no blast, no sound, no chain of
  barrels set off again (those that went up in the chain are in the list themselves). The ground
  under them is opened again for walkers and the character, as when they broke.
  - A wall is found again by the place it was hit (`Piece::wall_at`, the wall or fence within a
    metre). Broken there, it leaves the same pieces as the first time.
  - Loaded into a game that went the same way so far, only the breaks still to come are done
    (`save::breaks_to_do`). Loaded into one that went another way, all of them are; what is
    gone already is passed over.
  - A spoilt `broke` line is refused, and nothing changes.
  - When the page's editor builds the map afresh, the list starts again.
- **Levels** (`Script::carry_out`, `carry_in`): when a level of a series is won, the page takes
  the game's own numbers from the player (`window.RR_NUMBERS`, e.g. `{"puan": 5}`) and gives them
  to the next level (`carry` in its settings).
  - There the numbers start where they were left. A number the next level's rules also name
    counts on from there. One they do not name is still shown on the board.
  - The answer to the last question is not carried. A number that is not a number is not
    carried either.

## Measured

Unit tests, 227 in all, all passing. New:

- `save`: three breaks kept and read back in order; `breaks_to_do` gives the rest after the
  first, nothing when all happened, and all when the game went another way; spoilt lines are
  refused.
- `script`: 7 points from level one; level two adds 3 to make 10; a level that never names the
  points still shows "puan 7"; a value that is not a number is not carried.
- `built`: the wall hit at (4, 10.3) and the one at (19.6, 3) are found again; a barrel is not a
  wall; broken again, it leaves the same pieces.

In the browser (Chromium, WebGL2 player, "alan"):

- Three barrels, and a blast set off by code next to one: two went up in a chain ("yapı" in the
  measuring panel 3 → 1). Saved: `broke barrel 1.5 8` and `broke barrel -1.5 9`.
- The same game started again and that save loaded at once, before its blast: "ok", "yapı" 1,
  and no blast or barrel heard or seen going up. `105-kirilanlar-kayitta.png`, left: after the
  blast; middle: loaded.
- A series of two levels in the browser: the first adds 5 points and is won. The numbers it
  ended with were `{"puan":5}`. "▶ Sonraki bölüm" started the second with `{"puan":5}`, and its
  own rule made it 8; the board shows "puan 8" (right).
- No errors in the console. The wgpu player has the same code; it was checked but not run here.

## Later the same day: mended, and a wall broken by a car in the browser

- **Mended on loading.** A save loaded into a game that broke something it did not (broken after
  the save was made) first puts everything built back as it was before anything broke
  (`built_base`): walls whole, barrels back, all of it in the way again (`rr-mend`). Then the
  save's own breaks are done again.
- Breaking again now says so (`rr-again wall opened=…`, `rr-again barrel …`), so a test can tell.

Measured in the browser ("mahalle", a 50 m wall across the road, the character next to a car,
driving into the wall at full speed; it took three tries for the car to reach the wall):

1. Saved with the wall whole: no `broke` lines.
2. Driven into it: `rr-wall opened=18`, the wall now 2 pieces with a hole, and the save has
   `broke wall 162.19 -154.34`. `105b-duvar-yeniden.png`, left.
3. The first save loaded in the middle of that game: "ok", `rr-mend 1`, the wall 1 piece again
   and 9 cells of ground in the way again. Middle: the wall whole behind the car.
4. The second save loaded: the hole again, `rr-again wall opened=Some(18)`, the same 18 cells as
   the first time, 2 pieces.
5. A fresh start of the game with the second save loaded: the same, at once.
6. No errors in the console.

## Not yet

- A car or walker standing where a mended wall comes back stays inside it until it moves out.
