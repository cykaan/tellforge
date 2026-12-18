# 94. All of kımıltı's motion, step 2: a gate that opens, from code (2026-12-19)

The second part of roadmap item L2's moving things.

## What was added

- **Starting and stopping from code:**
  - `oynat("geçit")` (`animate`, `анімувати`) starts a thing's own motion made in kımıltı.
  - `durdur("geçit")` (`pause`, `призупинити`) stops it where it is.
  - Naming a thing the game does not have is a mistake.
- **What loops and what plays once:**
  - A look whose motion loops (the mill) plays from the start, as before.
  - One that plays once (a door) waits, still, until the code starts it.
  - Started again, it plays from its beginning.
- **Where it is solid follows it:**
  - When a once-only motion reaches its end, the players work out again where the look stands
    (`resolid`).
  - The ground it no longer stands on opens again for the character and the walkers, unless
    something built stands there.
  - The ground it stands on now is taken.
  - Started again, it is solid as it is at its beginning.
  - What could be walked on before anything stood there is now kept as soon as the first things
    are placed, so a look that moves away opens the ground under it.
- **A new place, "geçit"** (gate, ворота; `games/things/gecit.kimilti`):
  - two stone posts and a wooden leaf that swings 100° about its hinge in 1.5 s and stays open;
  - in the four "anlat" games and in the editor's list of places (⛩).
- `rr_play::Moving::looped` and `length` say how a look moves.

## Measured

Unit tests, 206 in all, all passing. The new one: `oynat` and `durdur` from key events, and a thing
that is not there.

In the browser (Chromium, "alan"), a gate 7 m ahead and code showing where the character is
(`94-gecit.png`):

- **Shut:** walking ahead for 9 s, the character stopped at z = 6, before the gate at z = 7.5.
- **"o" (`oynat("geçit")`):** the leaf swung open and the gate's ground was worked out again.
- **Open:** walking on for 6 s, the character went through, to z = 13.6.
- No errors in the console.
