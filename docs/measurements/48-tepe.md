# 48. Full editor, step 5: hills (2026-12-17)

The ground can be raised in the editor: hills, on any map, the empty field included.

## What was added

- **⛰ Tepe.** Two taps: the middle of the hill, then its foot (how wide it is). "Yükseklik"
  sets 3, 6, 10 or 20 m.
  - A hill is kept gentle enough to walk up: it is at most a quarter as high as it is wide, so
    a 20 m hill needs to be 80 m across. No step between two 1 m cells is more than the 0.4 m a
    character climbs.
  - Its shape is smooth: flat at the top and at its foot (a cosine).
- **The ground is lifted under it.** Both walking grids are lifted under the hill: the walkers'
  (which the editor also picks on, so things put on a hill sit on it) and the character's. The
  lift is kept (`built::Lifts`) and put back whenever the hills change, so moving or deleting a
  hill in the editor leaves the ground as it was. Cells no one can walk on stay as they were.
- **Drawn** as one grass-green mesh of all the hills (10 rings × 28 sides each, with smooth
  normals), redrawn when they change; at most 32 hills, in both players.
- Hills move (by their middle, keeping their height), delete and undo like the other pieces,
  and are saved with the game.

## Checked

- The test `walls_and_houses_from_numbers` checks hills:
  - a hill asked 50 m high on a 20 m radius is kept to 5 m
  - its mesh tops out at 5 m
  - more than 500 cells are lifted, the middle by 5 m
  - no step between neighbouring cells is over 0.4 m
  - a blocked cell stays blocked
  - everything goes back when the hill is taken away
- 143 tests in all.
- In Chromium, on the empty field:
  - a 20 m-asked hill with a 25 m radius was built (kept to about 6.3 m)
  - a tap on its middle found ground 5.8 m up
  - walkers walked over it (`48-tepe.png`)
  - the game played with the wall and the house blocking the ground; no errors
- **Not checked:** the character walking up a hill in the game. It uses the same lifted ground
  as the walkers, but it was not tried.

## Not yet

Pits (lowering the ground) need the ground's own mesh cut, which the editor cannot do yet; they
are left for later.
