# 104. Effects after the picture, step 4: sharper shadows near the camera (2026-12-19)

Shadows near the character are now about three times sharper. The edges of thin things (a
pistol, a bench's slats, fence rails) are clean lines instead of steps. Both players have it.

## How it works

- **Two shadow maps.** The first is as before: the sun's view of 90 m round what the camera
  looks at, 2048 texels across (4.4 cm a texel).
- The second is new: 30 m across (`light::NEAR_HALF` = 15), the same 2048 texels (1.5 cm a
  texel). It sits a little ahead of the character, 5 m on along the way the camera looks
  (`light::near_shadow_area`), so what it walks into is in it.
  - It is drawn only while the camera follows the character. Seen from far or in the editor,
    the first map is enough.
  - Like the first, it moves only by whole texels, so its edges do not crawl as the camera
    moves.
- **Read** near the camera from the finer map. From 75 % to 95 % of the way to its edge it
  blends into the wide one, so there is no line where they meet. Beyond that the wide map is
  used, as before.
- **Drawing it:** WebGL2 draws the scene a second time into its own depth texture (texture
  unit 4). wgpu does the same into a second depth picture, with a copy of the shaders' settings
  holding the nearer sun's view, so the same shadow pipelines draw it.
- `#farshadow` in the address turns it off, to compare.

## Measured

Unit tests, 224 in all, all passing. New (`light`):

- With the camera 8 m behind the character, the character, a point 8 m ahead and one 3 m to the
  side and 2 m ahead are all well inside the near map (under 80 % of the way to its edge).
- The near map is three times finer than the wide one: the same metre covers three times as
  much of it.

In the browser (Chromium, software drawing), "alan" with a fence and a bench near the
character, glow, corner shade and blur off to see only the shadows:

- `104-keskin-golge.png`: WebGL2 above, wgpu below; left the wide map only (`#farshadow`), right
  with the near one. The pistol's shadow is a dotted, stepped line on the left and a straight one
  on the right. The bench's legs and the character's shadow have clean edges.
- Edge strength in that part of the picture (mean difference between neighbouring pixels): 5.02
  → 5.20 (WebGL2) and 5.04 → 5.20 (wgpu).
- No seam where the two maps meet in either player.
- Frames per second on software drawing: WebGL2 14.2 → 12.2, wgpu 10.1 → 9.5 (the scene's
  shadow is drawn twice).
- No errors in the console.

## Not yet

- Shadows still never reach past the wide map (45 m from what the camera looks at).
