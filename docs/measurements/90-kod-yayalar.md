# 90. A real programming language, step 4: walkers, and a debugger for code (2026-12-19)

The fourth part of roadmap item L.

## What was added

- **Walkers, from the code:**
  - `yayalar()` (`walkers`, `перехожі`) lists where every walker is, `[x, y, z]` each.
  - `yaya(3)` (`walker`, `перехожий`) gives walker 3's place, or `yok`.
  - `en_yakın_yaya()` (`nearest_walker`, `найближчий`) gives the number of the walker nearest the
    character.
  - `yürüt(3, x, z)` (`send`, `відправити`) sends walker 3 there by the shortest way round
    walls (`rr_nav::Crowd::send`). From there it walks about again unless it is sent on.
  - A number that is not a walker is a mistake ("1 ile 20 arası bir yaya").
- **A debugger for code:**
  - `yaz(…)` (`print`, `друк`) writes a line to the code's log, with the second it was written
    (the last 200 lines are kept).
  - `dur()` (`stop`, `стоп`) stops the game at that line, as a breakpoint does. The 🐞 debug
    panel opens by itself and says "⏸ kod satır 9'de durdu".
  - From there, "⏭ Bir kare" goes one frame on and "▶ Sürdür" goes on.
  - While the game runs, the panel also shows every name of the code and its value, the rules'
    numbers, and the log's last 12 lines.
  - Only what changed is sent to the page.
  - P is the game's own pause key, so `olay tuş p { dur() }` would also bring up the pause screen.
    Another key is better.

## Measured

Unit tests, 202 in all, all passing. Two are new:

- **nav:** a walker sent to the other side of a house goes round its end, never through it, and
  gets within 1 m of the place.
- **script:**
  - the nearest walker is found and sent;
  - the log line holds its place;
  - `dur()` stops the game at its line;
  - the code's view is sent only when it changed;
  - a walker that is not there is a mistake.

In the browser (Chromium, "alan", 20 walkers), with code that sends the last walker to the
character every second and writes how far away it is:

- **The distance in the log:** 25, 23, 22, 20, 19, 18, 16, 15, 13, 12, 10, 9 m, so the walker
  walked to the character.
- **"k" (with `olay tuş k { dur() }`):**
  - the game stopped (`RR_PAUSE`);
  - the debug panel opened with "kod satır 9'de durdu", the names `gelen = 20` and
    `ben = [0.5, 0, 0.5]`, and the log (`90-kod-yayalar.png`).
- No errors in the console.
