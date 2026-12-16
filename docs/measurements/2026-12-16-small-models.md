# Measurement 2: smaller models (2026-12-16)

The factory now turns Fl0wers' map into `.rrm` and kımıltı's model into `.rra` (see `format/`),
and gzips both. The player reads only these two formats, so it no longer carries a `.glb` reader.

Game: `games/mahalle` (71 buildings, 36,856 triangles, 100 walkers). Same machine and method as
[measurement 1](2026-12-16-bevy-vs-thin.md): headless Chrome, CPU rendering (SwiftShader).

| | before | after |
| --- | --- | --- |
| map file | 2,356 KB (`.glb`) | 126 KB (`.rrm`, gzipped) |
| walker file | 176 KB (`.glb`) | 22 KB (`.rra`, gzipped) |
| player (`.wasm`) | 3,112 KB | 2,791 KB |
| whole game on disk | 6.6 MB | 3.1 MB |
| download with brotli (wasm, js, page, models) | 1.11 MB | 0.90 MB |
| ready, 100 walkers | 0.64 s | 0.35 s |
| frames per second, 100 walkers | 20 | 20 |

Positions are kept to 16-bit steps inside the map's box: the largest error on this map is 3.7 mm.
Normals are not stored; the player works them out from the triangles. The picture is the same
(`2026-12-16-small-models.png`: before left, after right).

What the player is made of now (`twiggy`, before `wasm-opt`): wgpu's shader translator (naga)
about 1.2 MB, wgpu-core about 0.9 MB, browser bindings about 0.6 MB, our own code about 0.05 MB.
Building the player for size (`opt-level = "s"`) saved only 2 %, so it stays built for speed.
