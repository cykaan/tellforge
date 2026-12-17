# 49. Full editor, step 6: trees and rocks (2026-12-17)

The map can be dressed with nature in the editor: single trees, groves and rocks.

## What was added

- **🌳 Ağaç.** One tap plants a tree, 5 to 10 m tall, a little different each time: its height,
  its shade of green and the width of its leaves (the look is worked out from where it
  stands, so it stays the same after saving).
- **🌲 Koru.** One tap plants a grove of seven trees round the tap, 5 to 9 m apart. "Geri al"
  takes the whole grove back at once.
- **🪨 Kaya.** One tap lays a lumpy, flattened rock. "Boy" makes it small, medium or big (1, 2 or
  3.5 m).
- **In the game:**
  - Trees and rocks are in the way: a tree at its trunk (0.8 m), a rock across its size.
  - They have small marks in the editor and move, delete, undo and save like the other pieces.
- **Drawing:** trees (a trunk and two cones of leaves) and rocks are drawn, flat-shaded, in the
  same mesh as the hills (`built::shape_mesh`). That mesh is now up to 40 000 triangles, about
  450 trees: a tree is 76 triangles, a rock 22.
- Piece kinds 4 (tree) and 5 (rock) in `rr_play::built`.

## Checked

- The test `walls_and_houses_from_numbers` now also checks that:
  - trees and rocks are read from their numbers
  - they block the ground under them
  - the tree's mesh tops out at its height
  - nothing goes deep under the ground
  - a mesh too big is cut to whole triangles
- 143 tests in all.
- In Chromium, on the empty field (`49-agac-kaya.png`):
  - a grove ("Dikildi (7 ağaç)"), a single tree and a rock were put down, with the hill, wall
    and house from before
  - "Oyna": `rr-built pieces=12 cells=175`
  - no errors
