# 102. Effects after the picture, step 2: shade in corners (2026-12-19)

Corners are a little darker now: where a wall meets the ground, where two walls meet, round a
crate pushed against a wall, under a walker's feet. Both players have it, and the settings
can turn it off.

## How it works

- **The depth.** The scene is drawn off screen as for the glow (measurement 101), with how far
  ahead each pixel is kept too:
  - WebGL2: the depth buffer itself, as a texture (from the smoothed picture's samples, the
    first sample of each pixel).
  - wgpu: a second picture the scene draws into, of how far ahead each pixel is (16-bit floats),
    as its depth buffer cannot be read there.
- **How shut in a pixel is** (`light::crease`, the same in both players' shaders), worked out
  half as wide and high:
  - It looks at pairs of pixels on opposite sides, 0.15 m and 0.4 m away there, four ways for
    each distance: 8 pairs.
  - On a plane, 1 / depth changes evenly across the screen, so the middle matches its
    neighbours. In a corner the middle lies behind them. How far behind, against the distance
    looked, says how shut in it is. A bump in front counts for nothing.
  - A neighbour more than twice that distance nearer or further is something else (a walker in
    front of the ground, a wall seen past them). It counts for nothing.
  - So does a dip under 0.2 % of the depth: the depth picture is only so fine.
  - It fades out from 35 to 60 m away.
- **Smooth, not banded.** Each pixel in a block of 4 × 4 looks its own way round (turned by
  1/16 of a step each), and the result is blurred across and down. With the same 8 ways
  everywhere, every edge showed up as several faint copies of itself; and with pixels read at
  half steps, the open ground showed streaks.
- **Laid over the picture** with the glow: up to 55 % darker in a full corner
  (`light::AO_STRENGTH`), never on what glows or the sky. The wgpu player darkens in linear
  light, so it raises the shade to the power 2.2 to look the same as the WebGL2 player, which
  darkens the screen's colours.
- **Setting:** on unless the recipe says `ao = false` or the address has `noao`. The settings
  (⚙) have "Köşe gölgesi: açık / kapalı" ("Corner shade", "Тіні в кутах").

## Measured

Unit tests, 222 in all, all passing. New (`light`):

- A camera 2 m over the ground looking along it, a wall 10 m ahead. The open ground at three
  heights on the screen: under 0.02. The wall: 0. Where the wall meets the ground: over 0.3.
- A bump: 0. A wall 3 m behind someone: under 0.01. The ground 1.6 m behind a walker's leg: 0.
- The setting: on, off with `noao`, off when the recipe says so.

In the browser (Chromium, software drawing, 800 × 600), "alan" with two walls meeting in a
corner, a crate by the wall and one against it:

- `102-kose-golgesi.png`: WebGL2 above, wgpu below; left without, right with. The foot of the
  wall, the inside corner, round the crate against the wall and under the character are darker.
  The open ground, the walls' faces and the sky are as before.
- Pixels more than 8 (of 255) darker with it: 18 570 (WebGL2) and 19 330 (wgpu) of 480 000.
  The two players match.
- "mahalle" by day: the street, pavements and walkers show no streaks or halos.
- A view of the shade alone, while tuning, first showed copies of every edge and streaks on
  the open ground. That is why the pixels are read whole, each turned its own way and blurred
  (see above).
- Frames per second on software drawing (no graphics card), without → with: WebGL2 14.9 → 8.8
  on "alan", 8.1 → 5.9 on "mahalle"; wgpu 11.9 → 8.4 and 6.9 → 5.7. On software it costs a
  lot (it reads 17 depths a pixel); on a graphics card these passes take a fraction of a frame.
  The setting turns it off on a weak device.
- No errors in the console in either player.

## Not yet

- It darkens the whole colour, not only the light from the sky. A sunlit corner is darkened
  too, a little.
- No normals are used, so a corner seen exactly along one of its walls shows less.
