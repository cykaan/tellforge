# 85. Bringing things in, step 3: pictures as real textures (2026-12-18)

The third part of roadmap item K. Until now a `.glb` model's pictures were turned into colours: each
triangle was cut into up to 8 × 8 small ones, each coloured from the picture at its middle. Writing
and fine patterns came out blurred, and the model grew up to 64 times bigger.

## What was added

- **The page** (`glbTriangles`):
  - Each picture a model uses becomes a real texture, 512 × 512 pixels, at most 4 a model.
  - Its corners are coloured (u, v, -1 - which picture), with no cutting into small triangles.
  - The pictures are kept in the browser with the model, beside its triangles.
  - Parts with vertex colours or a tinted base colour, and pictures past the fourth, are still
    coloured the old way.
  - When a game opens, all its models' pictures go into one `textures.bin` (at most 8 in a game;
    a model's pictures past that are drawn grey), and `RR_CONFIG.textures` says how many.
- **`rr_play::pictures`** (new): the sizes and limits, and each picture's smaller copies for far
  away (512, 256, … 1). The copies are averaged as light, not as sRGB numbers, so fine patterns do
  not darken far away.
- **Both players**:
  - The pictures are loaded as a list of textures (WebGL2 `TEXTURE_2D_ARRAY` on unit 1; wgpu a
    `texture_2d_array` with a repeating sampler, bindings 3 and 4).
  - The shaders read a corner coloured (u, v, negative) as a place on a picture.
  - The picture is sampled before any branch, so far-away copies are picked right.
  - Everything else is drawn exactly as before.
- **Fixed on the way:**
  - A game with 0 walkers on a map with walking spots crashed the player (an empty walker body
    was given its own way). It now gets the plain walkers, none of them.
  - wgpu's GL backend makes a list of one texture a plain texture, which the shader then read as
    black, so the list always has at least two.
  - A crash now writes `rr-panic` with its place and reason to the console, not just
    "unreachable".

## Measured

Unit tests, 189 in all, all passing. The new one checks:

- a picture's 10 smaller copies;
- half-light averaging (a black and white pattern gives 186, not 128);
- the limit of 8 pictures;
- a broken end being left out.

In the browser (Chromium), with a 1.2 m box made for the test, its picture a 1024 px checker with
"RUST reel" written on it, added from the editor:

- **Kept in the browser:** 36 corners (12 triangles; before, up to 64 times more) and 1 picture of
  512 × 512.
- **Shown in a game:** WebGL in "alan" and wgpu in "mahalle", picture and writing sharp from a few
  metres (`85-gercek-dokular.png`: WebGL left, wgpu right).
- **Everything else:** maps, people and the rest looked as before.
