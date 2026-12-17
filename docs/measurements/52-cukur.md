# 52. Full editor, step 8: pits (2026-12-18)

The ground can be lowered in the editor too.

## What was added

- **🕳 Çukur.** Two taps: the middle of the pit, then its edge. "Derinlik" sets 2, 4 or 8 m.
  Like a hill it is kept gentle enough to walk in and out of: at most a quarter as deep as it is
  wide.
- **The ground is lowered under it.** Both walking grids go down, the walkers' and the
  character's, as a hill lifts them (the same `built::Lifts`, now also going down; where a hill
  and a pit overlap the bigger change wins). A tap in a pit in the editor finds its floor, so
  things put there lie at the bottom.
- **How it is drawn without cutting the map:**
  - The map's ground is one fixed mesh. Right after the map is drawn, each pit's **lid** (a disk
    just over the ground) is drawn with no colour, writing the depth there as far away as it can
    be.
  - The pit itself (an earth-coloured bowl, in the same mesh as hills, trees and water) is drawn
    afterwards and so shows where the map's ground was.
  - Everything drawn after the map (walkers, the character, houses, trees) is drawn as usual.
  - In the WebGL2 player the lid is a small program that writes `gl_FragDepth = 1`. In the wgpu
    player it is a pipeline that writes `frag_depth` with no colour output.
  - Up to 64 pits.
- **Limits:**
  - The map's own ground still casts its shadow into the pit, so the bottom is dark (it reads as
    a shaded hole).
  - On a town map, a building of the map standing in front of a pit (between it and the camera)
    can be drawn over by the pit, as the lid marks that spot far away. The empty field has no
    such buildings.

## Checked

- The test `walls_and_houses_from_numbers` now also checks pits:
  - a 3 m pit on a 12 m radius
  - its middle cell lowered by 3 m
  - its bowl about 3 m under the ground
  - a lid of 40 triangles just over the ground
- 144 tests in all.
- In Chromium (WebGL2 player), on the empty field, a 4 m pit was dug beside the earlier pieces
  (`52-cukur.png`):
  - a tap at its middle found ground at -3.24 m
  - the pit showed through the field's grass
  - the game played (`rr-built pieces=16`), with no errors
- The wgpu player builds and passes its checks; its pits were not looked at on screen.
