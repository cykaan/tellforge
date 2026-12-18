# 61. Physics, step 4: breaking through walls (2026-12-18)

A wall built in the editor ("Duvar") now breaks when the driven car runs into it hard.

## What was added

- **Breaking:** the car hitting something faster than 6 m/s (`WALL_BREAKS`) with a built wall
  within 0.6 m of a point just ahead of its front breaks it (`Piece::wall_gap`).
  - The wall is cut where it was hit: a hole 3.4 m wide (`Piece::broken`). What is left on each
    side stays as its own wall; a side shorter than 0.3 m goes.
  - The car goes on through at 55% of the speed it had, instead of bouncing back.
  - 26 bits of the wall (its colour, `debris::WALL`) fly the way the car went, and the car sheds
    its own paint as in any hard crash. A crunch and glass are heard.
  - The player logs `rr-wall opened=<cells>`.
- **The way through opens (`NavGrid::reopen`):** the cells of the hole are walkable again for the
  walkers (chasers come through it) and for the character.
  - Only cells that could be walked on before anything was built open
    (`NavGrid::open_cells`, kept when the first piece is built). A map's own house under the wall
    stays shut.
  - Cells under what still stands (the rest of the wall, other pieces) stay shut.
  - Each opened cell takes the height of the walkable cells round it.
- **Drawing again:** `apply_built` (taken out of `read_built`) draws the pieces and puts new ones
  in the way. Breaking a wall calls it, as does the page changing the built pieces.
- **Cars and thin walls:** a car's corners must now be on cells someone can walk on.
  - Before, the ground height blended over a wall one cell thick, so the car drove through
    editor walls.
  - Now it is stopped (or breaks through, above).

## Measured

Unit tests, 161 in all, all passing. The new ones:

- `built`:
  - The point-to-wall distance is right.
  - A 20 m wall broken at 8 m leaves two walls with 3 m clear between their faces, the far one
    keeping the wall's end.
  - Broken at its very end, one wall is left. A 2 m wall goes altogether.
- `nav`:
  - A wall across a grid, broken from x = 9 to 11, opens exactly those 3 cells.
  - The cells under the wall's two halves and a house that was always there stay shut.
  - A path then goes through the hole.
- `traffic`: a car driven at a wall one cell thick is stopped short of it with a hit over 5 m/s.

In the browser (Chromium, WebGL2 player, "mahalle" map), a 50 m wall 2.5 m high was built across
the car's way (`rr-built pieces=1 cells=104`) and driven at with run:

- `rr-wall opened=18` and `rr-smash 0 1`;
- the car went through and on to the edge of the ground 30 m further.

`61-duvar-kirma.png` shows:

1. before;
2. the hole, with the wall's two halves on each side and its bits and the car's paint in the air;
3. the bits on the ground behind;
4. driving on.

## Not yet

- Walkers going through the hole were checked in the unit test (a path through it), not on
  screen.
- Houses built in the editor do not break.
- The page's own list of pieces still has the whole wall: a game saved from the editor after
  playing keeps it whole.
- The wgpu player has the same code; it builds and passes its checks but was not run on screen.
