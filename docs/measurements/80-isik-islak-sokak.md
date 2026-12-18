# 80. Looks, step 2: light and wet streets (2026-12-18)

The second part of roadmap item 6. Both players (WebGL2 and wgpu) draw the same.

## What was added

- **Light bouncing off the ground:** sunlight that falls on the ground lights, a little, what
  faces sideways or down (the lower parts of walls, people's undersides) in the ground's colour.
  It is stronger the higher the sun is.
- **Sky light in the shade:** where the sun does not reach, the open sky lights a little more
  (18%), so shade is bluer and less flat.
- **A sheen:** a soft highlight of the sun on every surface, as on cars and people.
- **Wet streets in the rain**, by how hard it rains (a new value for the shaders: `wet` in
  WebGL, `extra.x` in wgpu, whose uniform buffer grew from 496 to 512 bytes):
  - The ground and roads (the map's and built ones) get darker.
  - They show the sky, more at a low look.
  - The sun glints on them.
  - Here and there are puddles, almost mirrors.
  - Water and everything that is not lying flat stay as they were.

## Measured

Unit tests unchanged and passing (148 in rr-play, rr-format and rr-factory). Both players built with no warnings.

In the browser (Chromium, "mahalle"), `80-isik-islak-sokak.png`: the same place dry and in rain,
WebGL2 above and wgpu below.

- Dry: the walls' shaded sides take a warm light from the ground; shade is bluer.
- Rain, first try: the street became pale grey all over, too much sky in it. The sky's share was
  lowered (4% to 54% by angle, mostly in puddles).
- Rain, after: the street is dark and wet, with pale puddles. The rain streaks fall as before.
- The wgpu player draws the same with no errors.
