# 103. Effects after the picture, step 3: motion blur (2026-12-19)

When the camera turns or goes by things, what it sees is smeared the way it moved across the
screen. The character, and whatever is near, stays sharp. Both players have it, and the
settings can turn it off.

## How it works

- **Where each point was** (`light::smear`): the last frame's view and projection times the
  inverse of this one's (`reproj`, worked out once a frame) gives, for each pixel and its depth,
  where that point was on the screen a frame ago. The difference is the way it moved.
  - WebGL2 reads the depth buffer (kept as a texture, as for the shade in corners).
  - wgpu reads its picture of how far ahead each pixel is, and puts it back into the camera's
    projection to do the same.
- **Smeared** when the picture goes onto the screen: 8 looks along the way it moved, averaged.
  The shade in corners and the glow are added after.
  - **As a shutter:** half of each frame's movement is smeared (`BLUR_SHUTTER`), as a film
    camera open half of each frame. A slow frame rate smears more, which also hides its jerks.
  - **Not near:** nothing nearer than 8 m smears, and all of it from 15 m (`BLUR_NEAR`). The
    character and what it rides move with the camera, so it would be wrong to smear them.
  - **Not too long:** at most 4 % of the screen (`BLUR_MOST`).
  - Under half a pixel of movement, nothing is done: standing still costs one depth look.
- Only the camera's own movement smears. A car going past a still camera is not smeared.
- **Setting:** on unless the recipe says `blur = false` or the address has `noblur`. The
  settings (⚙) have "Hareket bulanıklığı: açık / kapalı" ("Motion blur", "Розмиття руху").

## Measured

Unit tests, 223 in all, all passing. New (`light`), with the WebGL2 player's own projection:

- Standing still: a point 20 m ahead does not move.
- Turned a little left since the last frame: that point moved right on the screen (more than 1 %
  of its width), not up or down.
- Gone 1 m ahead: a point 5 m to the side moved outwards; the one straight ahead did not.
- The setting: on, off with `noblur`.

In the browser (Chromium, software drawing, about 6 frames a second), "mahalle", running
forward and turning right (W and D held) for 1.5 s:

- `103-hareket-bulanikligi.png`: WebGL2 above, wgpu below; left without, right with. With it, the
  houses, trees and far street are smeared sideways as the camera turns. The character and the
  road near it stay sharp.
- Dragging the camera with the mouse showed no blur in the first two tries. The view hardly
  moved between frames, and the first version scaled the smear to 1/90 s, which on 6 frames a
  second is almost nothing. That is why it is now a shutter share of the frame (see above).
- Frames per second on software drawing (no graphics card), without → with: WebGL2 6.6 → 5.7,
  wgpu 5.7 → 4.5.
- No errors in the console in either player.

## Not yet

- Things moving on their own (cars, walkers) are not smeared for their own speed.
- What is near and moving with the camera can draw a faint smeared edge of the background over
  its outline.
