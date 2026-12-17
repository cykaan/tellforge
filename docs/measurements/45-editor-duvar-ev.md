# 45. Full editor, step 2: walls and houses (2026-12-17)

You can build on the map in the editor now, not only place things on it.

## What was added

- **🧱 Duvar.** Two taps (one end, then the other) build a wall 3 m high and 0.6 m thick, of grey
  stone.
- **🏠 Ev.** Two taps (one corner, then the opposite one) build a house filling the rectangle
  between them, of warm plaster. "Kat" sets how many floors it has: 1, 2, 3, 5 or 10 (3.2 m a
  floor).
- Built pieces have marks (🧱1, 🏠1) and behave like everything else in the editor:
  - drag a mark to move the whole piece
  - tap a mark to pick it, then "🗑 Sil" to delete it
  - "Geri al" to undo
- They show in the editor at once. The page writes the pieces to `RR_BUILT` (seven numbers each:
  kind, first point x y z, second point x z, height) and counts each change in `RR_BUILT_V`; the
  player redraws them when the count moves on.
- In the game the pieces come in the settings (`built`), and their ground is blocked for the
  character and the walkers, as a place's walls are.
- Both players (WebGL2 and wgpu) draw them, as stretched and turned cubes (one draw call per kind,
  at most 400 of each).
- The pieces are worked out in `rr_play::built`: from the numbers, the cube's turn and stretch, and
  the rectangles of ground they stand on.

## Checked

- Test `walls_and_houses_from_numbers`, 141 tests in all.
- In Chromium (900×700, the "anlat" page's editor):
  - a wall built across a street with two taps
  - a 5-floor house built with two taps
  - the house dragged to a new place (its numbers moved with it), as in
    `45-editor-duvar-ev.png`
  - "Oyna": the game reported `rr-built pieces=2 cells=195`, both pieces blocking the ground
  - no errors

## Next in the editor

Roads (painted on the ground), raising and lowering the ground, and a map with no OpenStreetMap at
all (an empty field to build on).
