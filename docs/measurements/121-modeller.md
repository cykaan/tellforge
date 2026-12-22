# 121. Figures, cars and things given form (2026-12-22)

The people of a game were boxes with a ball for a head. They have a body with a waist and
shoulders, a face, hair, hands and shoes now. Before, and after:

![A street of Messina, before and after](121-modeller.png)

- **Figures** (`rr_play::form`): just before kımıltı builds a figure, the plain boxes of its known
  parts (`govde`, `kafa`, `sol_uyluk`...) are rewritten as turned shapes. The files in `games/`, the
  characters told in words and the 95 beings of the table all go through it, and none of them had
  to change. Names, places and joints are kept, so every move fits as before. All 95 beings were
  built with it, without an error.
- **People** have skin in place of the grey, a tone of their own each (in both players' shaders),
  and hair whose shade changes with their clothes. The pages say "people", not "robots"; "robot" is
  still understood when written.
- **Cars**: a bonnet, a boot, glass between painted pillars, wheels with rims, bumpers, lights,
  mirrors.
- **Gems** are cut stones, not cubes (as many triangles). **Trees** built in the editor are firs or
  leafy ones. The **tower** has a door, windows and battlements.
- Found on the way: the tails of four-legged beings stood apart from the body (a wrong sign).

## What it costs

A walker had 1068 triangles, nearly all in its round head; it has 2176 now, about 130,000 for
the usual 60 walkers when all are near. Walkers farther than
60 m are drawn plainly as before. The
CPU's part of a frame did not change (game, walking: median
0.8 ms, 99% 6.1 ms). Nothing was measured on a real graphics card.
