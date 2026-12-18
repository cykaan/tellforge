# 79. Looks, step 1: materials without picture files (2026-12-18)

The first part of roadmap item 6.

## What was added

- **The map knows what it is made of.**
  - `.rrm` maps are now version 2 (`RRM2`): each colour group also carries a material
    (`rr_format::material`):
    - ground, road, wall (plaster), roof, stone, leaves, bark, glass, or plain.
  - The factory takes it from the names Fl0wers gives the parts of the map ("ground", "roads",
    "walls_…", "roofs_…", "facade_slabs", "facade_glass", "trees_…", "tree_trunks…").
  - Version 1 maps are still read (as plain).
  - The players carry the material to the shader in the length of each map normal (1 +
    material), so the vertices stay as they were.
- **Patterns, the same in both players** (WebGL2 and wgpu). They are drawn in the world's own
  metres, from noise and lines, with no picture files, so the games are no bigger:
  - **Bricks** on walls built in the editor (12 cm rows, 30 cm long, each brick a little lighter
    or darker, darker mortar); larger stone blocks on stone fronts.
  - **Roof tiles** in rows down a pitched roof, each tile its own shade; gravel on flat roofs.
  - **Asphalt** on roads, built ones too: fine grain, broad patches, and here and there short thin
    cracks.
  - **Grass grain** on the ground.
  - **Stains** on plastered walls.
  - **Clumps** of light and dark in leaves.
  - **Streaks** up tree trunks.
  - **Glass:** the sky in it, more at a low look, and the sun's glint.
- **No shimmer:** how many metres one pixel covers is worked out first (`fwidth`). A pattern
  finer than about three pixels fades out, so far surfaces stay calm.
- `#plain` in the address (or `detail = false` in a recipe) turns patterns off, as it did the
  old surface noise.

## Measured

Unit tests, 186 in all, all passing. The new ones:

- a version 1 map is still read, with every group plain and its colours kept;
- the materials are found from the names (ground, roads, walls, roofs, stone, glass, a door as
  plain, broadleaf leaves, birch bark).

In the browser (Chromium, software drawing, "mahalle"), `79-malzemeler.png`, the same place
without and with the patterns (`#plain` and not):

- **A wall built by the character:** flat grey before, brick rows after.
- **The built road and the street:** asphalt grain and patches.
- **Buildings from above (the editor):**
  - stains on the plaster fronts;
  - the windows lighter with the sky in them;
  - gravel on the flat roofs.
- **Tiles on the pitched roof** show up close and fade at that height, as meant.
- The wgpu player (WGSL) compiled and drew the same, with no errors.

While testing: changing only the "#" part of the address does not open the page again. The first
comparison therefore showed the same picture twice; the test now opens an empty page in between.
