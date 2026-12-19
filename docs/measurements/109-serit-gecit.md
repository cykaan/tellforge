# 109. Looks: road edge lines and zebra crossings (2026-12-19)

The last part of roadmap item 6. Both players (WebGL2 and wgpu) draw the same. As before, the
lines are found from the road cells alone (`roads.bits`), with no lines in the map.

## What was added (`rr_play::markings::lines`)

- **Edge lines.** On roads wide enough for two lanes, there is a solid white line along each
  edge, 0.35 m in from it.
  - It is drawn only where the edge runs straight (along an axis or at 45°), so it breaks at
    junctions and corners rather than zigzagging round them.
  - A tree or a lamp standing on the road no longer counts as a hole in it. Before, it would
    have had lines drawn round it. (This also applies to the middle dashes.)
- **Zebra crossings.** On each wide road, 3 m before it opens into a junction, there is a
  crossing. A junction is where the road ahead is at least 4 m wider than the road here.
  - Stripes are 0.5 m wide, one every metre, 3 m long along the road.
  - They run from edge to edge but stop 0.35 m short of each edge.
  - Two crossings are at least 6 m apart.
  - The middle dashes stop within 2.5 m of a crossing.
- At most 6000 lines in all (the effect buffers grew to hold them).

## Measured

Unit tests, 234 in all, all passing. The new test uses the same 60 × 40 m ground as measurement
81: a road 8 m wide with a 3 m lane across it.

- **Edge lines:** along both edges of the road, 0.35 m in. More than 40 on each side, with no
  gaps over a metre, and none where the lane crosses. The narrow lane has none.
- **Crossings:** one 3 m before the lane on each side. Each has 6 to 8 stripes of 3 m, all
  inside the edges.
- **Dashes:** none on a crossing.

In the browser (Chromium, "mahalle", WebGL2), `109-serit-gecit.png` shows the character walking
up the main street:

- The street has its dashed middle line and a solid line along each edge.
- The side street has a zebra crossing before the junction.
- No lines circle the tree on the pavement edge.

The wgpu player shows the same.

## Not yet

- No stop lines at the junctions and no arrows.
- Crossings sit only before junctions, not in the middle of long streets.
