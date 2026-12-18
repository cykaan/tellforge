# 74. Ready-made content, step 3: street furniture (2026-12-18)

The third part of roadmap item H.

## What was added

Four more pieces for the editor (`built::Kind`, pieces 10 to 13). They are drawn from boxes and
cones in the engine itself, with no model files:

- **Bank (bench):**
  - three wooden slats and a back, on iron legs;
  - one tap;
  - a "Yön" button turns it a quarter at a time.
- **Tezgâh (market stall):**
  - a wooden counter with four crates of fruit (orange, red, yellow, green);
  - four poles and a red-and-white striped awning;
  - one tap, and it turns like the bench.
- **Çit (fence):**
  - white posts every 1.2 m and two rails, a metre high;
  - two taps, like a wall;
  - a car that hits it hard breaks a hole through it, as through a wall (measurement 61), and the
    way through opens.
- **Çöp kutusu (litter bin):** green, with a dark lid; one tap.

All four stand in the way of walkers, the character and cars. A turned bench or stall covers
the ground its own way round.

The cuboid helper that draws them (`built::cuboid`) can be used for more such pieces later.

## Measured

Unit tests, 180 in all, all passing. The new one:

- The pieces are read from the editor's numbers.
- A bench along X is long along X, and turned it is long along Z.
- Each is drawn.
- A fence 12 m long, hit in the middle, leaves two fences and a hole there.
- A bench is not broken like a wall.

In the browser (Chromium, "mahalle"), `74-sokak-esyalari.png`:

1. to 3. benches turned different ways, a market stall, bins and two fences round the
   character, from three sides.
4. A car driven fast into a fence round it: `rr-wall opened=22`, the fence broken through, its
   bits flying.
