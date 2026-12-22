# 122. Smooth on a weak graphics card too (2026-12-22)

Measurement 120 was the processor's part of a frame. This is the graphics card's. There is none here:
the pictures are drawn by the processor (SwiftShader), which says what costs most, not how fast a
real card is.

## What costs most

One street of Messina at 1280x720, effects turned off one at a time:

| | ms a frame |
| --- | --- |
| everything on | 492 |
| no smooth edges | 257 |
| no shadows | 395 |
| no glow | 409 |
| no motion blur | 448 |
| no shade in corners | 463 |
| none of them | 115 |

## What was done

- **The strong card is asked for** (`powerPreference: "high-performance"`). On Windows laptops with
  two cards, Chrome may still use the weaker one; only a Windows setting changes that. The settings
  screen names the card in use, and a game that has to be drawn plainly on a weak one says how to
  change it, once.
- **The picture fits the machine** (`rr_play::pace`): when frames come slower than about 52 a second
  and it is not the processor's fault, the picture is drawn smaller and plainer, in six steps, and
  finer again when there is room (tried again once a minute at most). In the settings: Automatic,
  Best, Fastest. Here it went from 492 ms a frame to about 95.
- **Fewer calls**: each part's layout is kept (vertex arrays). 1094 `vertexAttribPointer` calls a
  frame are 170 now; `bindBuffer` 357 to 93.
- **Far shadows** are drawn anew every third frame once the picture is plain.
- The matrices of a frame go to the card without a copy left for the browser to clear away.
- The picture follows the window's size (it was stretched before).

Looked for and not found: nothing is compiled or made anew in the middle of a game, but for two
small buffers when the weather changes. 2000 frames with the draws left out: median 1.0-1.2 ms,
99% 5.8-7.3, worst 12-14.

## Not done

- No real graphics card was measured.
- The wgpu player (`players/thin`) has none of this yet.
