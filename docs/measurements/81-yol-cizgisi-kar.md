# 81. Looks, step 3: road lines and lying snow (2026-12-18)

The third part of roadmap item 6. Both players (WebGL2 and wgpu) draw the same.

## What was added

- **Road lines (`rr_play::markings`).** The map has no road lines, only which ground cells are
  road (`roads.bits`, the cars' roads). From those alone:
  - Each road cell's distance to the road's edge is worked out (two passes over the cells).
  - The cells along the ridge of that distance are the road's middle. Of two side by side (an
    even width), one is kept.
  - The way the road runs is where the distance stays the same.
  - Roads wide enough for two lanes (their middle 2.5 m or more from each edge) get a white dash
    1.5 m long every 3.5 m, a few centimetres over the road. At most 1200.

  They are drawn with the broken bits' boxes (a new kind, `debris::LINE`) and stay where they
  are. The players now read the road cells in every game, not only in those with cars.
  `#plain` leaves them out.
- **Snow lying on the ground** when it snows, by how hard:
  - Whatever faces up turns white: ground, roofs, the tops of leaves, people's heads and
    shoulders.
  - It is patchy.
  - On roads only half, as if cars had been through.
  - Water stays as it is.

  This uses a new shader value, `snowy` in WebGL and `extra.y` in wgpu.

## Measured

Unit tests, 187 in all, all passing. The new one: on a 60 × 40 m piece of ground, with a road 8 m
wide and a lane 3 m wide across it:
- the road gets 7 to 9 dashes over 28 m, all on its middle, 3 to 4 m apart, along it;
- the narrow lane gets none away from the crossing.

In the browser (Chromium, "mahalle"), `81-yol-cizgisi-kar.png`, WebGL2 above and wgpu below, dry
and in snow:

- **Dry:** the street's dashed middle line runs on into the distance. A side street crossing it
  shows one dash across.
- **Snow:** the ground is white and the street grey with half its snow, the lines still showing.
  There is snow on the character's head and shoulders.
