# 53. Water that moves and shines, swimming, pits without the map's shadow (2026-12-18)

## What was added

- **Water that moves.** In both players the water's own colour (`built::WATER`) is recognised
  in the picture's shader:
  - little waves (two layers of noise, drifting with a clock) bend its light
  - it takes in some of the sky, more when looked at low
  - the sun glints on it
  - The WebGL2 player has a `clock` uniform for it; the wgpu player carries the clock in a spare
    number of its globals (`sun_colour.w`).
- **Swimming.** The character is no longer kept out of water. Its walking ground is lowered
  under ponds and rivers by up to 1 m (`built::SWIM_DEPTH`), smoothly from the shore, so it wades
  in and swims with the water at its waist. Under a road across a river (a bridge) the ground
  stays where it was. Walkers still keep out of water.
  - `built::Lifts::apply` takes whether the walker swims.
  - The players lower the character's ground and block the water for the walkers only
    (`built::is_water`).
- **Pits without the map's shadow.** The pits' lids are drawn in the sun's view too (the
  WebGL2 player sets the lid program's view to the sun's for the shadow pass; the wgpu player has
  a second lid pipeline for it). The map's ground over a pit casts no shadow into it any more.

## Checked

- The test `walls_and_houses_from_numbers` checks the swimmer's ground:
  - 1 m down in the middle of the river and of the pond
  - not lowered under the bridge
  - no step over 0.4 m on the way in
  - the walkers' ground not lowered at all
- 144 tests in all.
- In Chromium (WebGL2 player):
  - The pit from step 8 now shows lit earth (`53-cukur-golgesiz.png`).
  - Two looks at a pond 1.5 s apart differed in 60 442 of 150 000 pixels: the waves move.
  - A first try was too strong (icy, white everywhere) and was toned down.
  - The character walked from the start into a pond and stood in it to its waist
    (`53-yuzme.png`).
- **Not right yet:**
  - Walkers that were already standing where a pond is laid stay on top of the water.
  - The character walks rather than swims (no swimming moves yet).
