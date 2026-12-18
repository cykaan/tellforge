# 95. All of kımıltı's motion, step 3: the character reacts by itself (2026-12-19)

The second part of roadmap item L2.

## What was added

- **Four moves in kımıltı** for the person and the four characters who stand on two legs (iskelet,
  korsan, ninja, şövalye): `çömel` (crouch), `savun` (block), `sarsıl` (shaken) and `öl` (fall).
  Each is one line in their `.kimilti` file.
- **Made by itself:**
  - The factory adds `sarsıl` and `öl` after the character's actions when its model has them and
    they are not keys of their own. The game's settings say where they are (`reacts`).
  - The page keeps them when one plays as another character.
  - The list of actions for the keys and buttons stays as it was.
  - **Caught:** it is shaken at once, whatever it was doing.
  - **The game lost** (caught too often, out of time, or by a rule): it falls and stays down; keys
    do nothing more.
  - In the engine: `Hero::react(k, stay)`, and `Hero::acting()` to say which move it is doing.
- **Moves that do something:** `çömel` and `savun` are keys 6 and 7 in the four "anlat" games.
  - While crouching, the chasers lose sight of the character.
  - While blocking, it is not caught.

## Measured

Unit tests, 207 in all, all passing. The new one checks:

- a move made at once while walking, and then back to going about;
- a move held at its end, going nowhere, with keys doing nothing;
- a move it does not have doing nothing.

The factory's settings for "alan": actions `savur, tekme, takla, ateş, selam, çömel, savun`, and
reacts `[8, 9]`. The cat, the dog and the rabbit have none (`[0, 0]`).

In the browser (Chromium, "alan"), a chaser 4 m away, 3 lives:

- **Caught:** the character jolted (`95-kendi-tepkileri.png`, left).
- **Caught a third time:** "Yakalandın", and the character fell and stayed down (right).
- **Five seconds with the chaser, three times:**

  | What the character did | Lives left | Chasers after it |
  | --- | --- | --- |
  | Nothing | 1 | |
  | Key 7 (`savun`) pressed now and then | 3 | 1 still after it |
  | Key 6 (`çömel`) pressed now and then | 3 | none |
- No errors in the console.
