# Measurement 1: Bevy vs a thin wgpu player (16 December 2026)

Same scene in both: the Fl0wers sample neighbourhood (71 buildings, 80 trees, 36,856 triangles,
2.3 MB `.glb`) and a robot modelled with Sculta-TR and walking a closed path with kımıltı
(172 KB `.glb`), repeated 1, 100 and 400 times. Browser build (WebGL2), same Rust release profile
for both (`opt-level = 3`, thin LTO), then `wasm-bindgen` and `wasm-opt -O3`.

- **A, Bevy 0.20.1** with only what the scene needs: glTF, animation, 3D drawing (no audio, UI, 2D).
- **B, thin player** (`players/thin`, ~550 lines on wgpu 30): the still map is merged into one
  buffer and drawn in one call; each robot part is drawn for all robots at once (instancing).

## Size (what the browser downloads)

| | wasm after wasm-opt | brotli (wasm + js) |
| --- | --- | --- |
| A, Bevy | 35.2 MB | **5.04 MB** |
| B, thin | 2.96 MB | **0.79 MB** |

## Speed

Headless Chrome on the cloud machine's CPU (SwiftShader, no GPU, 1280×720). These numbers compare
the two players with each other; a phone with a GPU will be much faster for both.

| Robots | A: ready | A: frames/s | B: ready | B: frames/s |
| --- | --- | --- | --- | --- |
| 1 | 2.05 s | 4.0 | 0.30 s | 20.6 |
| 100 | 2.21 s | 4.0 | 0.29 s | 16.2 |
| 400 | 2.39 s | 4.0 | 0.28 s | 12.3 |

"Ready" is from opening the page to the first frame with the robots walking.

![Close to the first robot: A left, B right](2026-12-16-near.png)
![400 robots: A left, B right](2026-12-16-400-walkers.png)

## Notes

- Bevy's frame rate stays at 4 whatever the number of robots: on a software renderer its
  physically based lighting is the bottleneck. The thin player uses simple lighting.
- Bevy's size comes mostly from code (31 MB of the 35 MB); a size-first profile (`opt-level = "z"`)
  would shrink both players, not measured here.
- Fat LTO for Bevy ran out of the machine's 8 GB, so both use thin LTO.

## Decision

The thin player is the base of Rustreal: about 6× smaller to download and about 7× faster to start,
and it already does what this first step needs. Physics (Rapier) and effects get added to it piece
by piece, each turned on only when a game's recipe asks for it.
