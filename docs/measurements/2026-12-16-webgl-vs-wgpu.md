# Measurement 3: WebGL2 directly vs wgpu (2026-12-16)

Trial for choice A: the same player drawing with WebGL2 directly (`players/webgl`, about 450 lines)
instead of through wgpu (`players/thin`). Same `.rrm`/`.rra` files, same page, same scene.
Headless Chrome, CPU rendering (SwiftShader), 1000x640; game `games/mahalle`.

## Size

| | wgpu | WebGL2 |
| --- | --- | --- |
| player `.wasm` | 2,791 KB | **110 KB** |
| player `.js` | 71 KB | 26 KB |
| download with brotli, whole game | 904 KB | **190 KB** |

## Speed (ready time / frames per second)

| | wgpu | WebGL2 |
| --- | --- | --- |
| 1 walker | 0.38 s / 22.8 fps | 0.13 s / 32.1 fps |
| 100 walkers | 0.30 s / 17.8 fps | 0.12 s / 20.5 fps |
| 400 walkers | 0.34 s / 12.5 fps | 0.14 s / 14.5 fps |
| 100 walkers, street level | 0.30 s / 24.8 fps | 0.15 s / 35.5 fps |

## Picture

Mean pixel difference over the scene: 0.07 to 0.09 out of 255, i.e. the same picture
(`2026-12-16-webgl-vs-wgpu.png`: wgpu left, WebGL2 right; that image is from before the sRGB fix).

Two things the trial had to match by hand, because wgpu does them by itself:

- edge smoothing off: the browser turns it on for WebGL by default, wgpu turns it off; on the CPU
  renderer it cost about half the frame rate;
- sRGB output: model colours are linear and wgpu converts them for the screen; the WebGL2 shader
  now does the same step.

## Decision

Pending: the CPU numbers above all favour WebGL2; the iPhone 15 Pro test decides. If it holds,
the browser player becomes WebGL2 and wgpu stays for the desktop and phone apps.
