# 101. Effects after the picture, step 1: glow (2026-12-19)

What shines now glows round its edges: street lamps at night, fire and blasts, the sun, and
glints brighter than white. Both players have it, and the settings can turn it off.

## How it works

- **What glows** is worked out while the scene is drawn, and kept in the picture's alpha
  (the screen's own alpha is never written):
  - things lit from within (colours above 1: lamp heads, flames, embers, the debug marks): all
    of it at night, 30 % by day;
  - anything lit brighter than white (glints on water, glass and wet streets), more the
    brighter it is;
  - the sun's disc in the sky;
  - less through the haze, by how far away it is.
- **The passes** after the scene (`Bloom` in the WebGL2 player, `Glow` in the wgpu one):
  1. The scene is drawn off screen. With smooth edges it has 4 samples a pixel there, blended
     into one picture after. The screen's own smoothing is then off, as it is not needed.
  2. What glows (colour × alpha) is taken into a picture a quarter as wide and high.
  3. That is blurred across and down twice (Gaussian, 9 pixels in 5 looks; the second time
     twice as wide).
  4. The picture and its glow go onto the screen together (strength 1.3,
     `light::GLOW_STRENGTH`). What is bright already gets less, so it does not burn out to
     white.
- The wgpu player keeps its small pictures in 16-bit floats and adds the glow in linear light.
  The WebGL2 one works in the screen's sRGB, so its glow is a little softer.
- **Setting:** on unless the recipe says `glow = false` or the address has `noglow`. The
  settings (⚙) have a "Parlama: açık / kapalı" button (English "Glow", Ukrainian "Сяйво"),
  kept for the next game like the others.
- Without glow, the wgpu player's shaders write alpha 1 (`fs_opaque`, `fs_sky_opaque`), so the
  screen stays opaque as before.

## Measured

Unit tests: `light::glow_asked` (on, off with `noglow`, off when the recipe says so); 221 in
all. 220 pass. The factory's timing test (`own_way_cost_per_frame`, 400 walkers under 8 ms in a
debug build) failed in this machine's runs today with and without this change (8.1 to 13.8 ms):
the machine was slower, the code is not.

In the browser (Chromium, software drawing; "mahalle" at night, 800 × 600), the code blew up a
thing 9 m ahead, and the picture was taken a quarter of a second later:

- `101-parlama.png`, top: WebGL2 player, without glow (left) and with it (right). Bottom: the
  wgpu player, the same. With glow, the flames and the lamp behind them have a warm halo; the
  rest of the street is unchanged.
- Pixels that differ by more than 30 (of 765) between glow and none: 18 619 (WebGL2) and
  22 431 (wgpu) of 480 000, all round the bright things.
- By day with no fire: almost nothing changes (WebGL2: mean difference 1.8 of 765, mostly the
  walkers having moved).
- Frames per second on software drawing: WebGL2 7.1 → 6.5 at night, 8.3 → 7.6 by day; wgpu
  6.4 → 5.8 and 7.2 → 5.6. On a real graphics card the passes cost far less.
- No errors in the console in either player.

## Not yet

- Car headlights are not lamps of their own, so they do not glow.
- A picture whose size changes (the window turned) keeps the size the game started with, as
  before.
