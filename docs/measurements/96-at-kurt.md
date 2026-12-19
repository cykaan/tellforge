# 96. All of kımıltı's motion, step 4: horses and wolves (2026-12-19)

The last part of roadmap item L2.

## What was added

- **Four kımıltı files, shaped after kımıltı's own examples** (`examples/at.kimilti`,
  `examples/kurt.kimilti`), with a four-legged figure line (front and hind legs, knees, neck, head,
  tail):
  - `games/bodies/at.kimilti` and `kurt.kimilti` walk a 12-second round, for the crowd.
  - `games/karakterler/at.kimilti` and `kurt.kimilti` are characters to play.
    - **Their moves:** `bekle`, `yürü`, `tırıs`, `koş` (a gallop), `atla`, `sarsıl`, `öl`.
    - **The horse also:** `şahlan` (rear) and `ye` (graze).
    - **The wolf also:** `saldır` (bite) and `ulu` (howl).
- **The four "anlat" games:**
  - `at` and `kurt` under `[bodies]`, and both as characters.
  - **Horse:** keys şahlan, ye, atla; walks 1.6 m/s, gallops 7.5 m/s.
  - **Wolf:** keys saldır, ulu, atla; walks 1.2 m/s, runs 6 m/s.
  - **Both:** shaken when caught and falling when the game is lost (measurement 95).
- **In the engine:**
  - horses and wolves are animals that may walk among the people (`ANIMALS`);
  - wolves may also chase;
  - rearing and biting knock down who is in front, as a kick does.
- **On the "anlat" page:**
  - "at olarak oynayayım", "kurt olayım";
  - "sokaklarda 10 at dolaşsın";
  - "kurtlar beni kovalasın" (wolves near a word of chasing chase; otherwise they walk about);
  - the same in English and Ukrainian (horse, wolves, кінь, вовки);
  - its help and the summary say what the horse and the wolf do.
  - Horses and wolves are only the exact words: "atla" (jump) and "kurtar" (rescue) are not them.
- The editor lists them as characters to play, with 🐎 and 🐺.

## Measured

Unit tests, 208 in all, all passing. The new one checks:

- playing as a horse with wolves chasing;
- playing as a wolf with horses about;
- wolves that only walk about;
- "atla ve prensesi kurtar" giving no animals;
- the English sentence.

In the browser (Chromium; `96-at-kurt.png`):

- **"boş bir alanda at olarak oynayayım, kurtlar beni kovalasın":**
  - the summary said "8 tanesi (dört ayak üstünde koşan gri kurtlar) yakına gelince seni
    kovalıyor" and "🐎 At olarak oynuyorsun: …";
  - the horse galloped, and on key 1 it reared;
  - a grey wolf ran after it.
- **"mahallede kurt olayım, sokaklarda 10 at dolaşsın":** the wolf was played in the town, and the
  summary said "10 at insanların arasında dolaşıyor".
- **"boş bir alanda 30 at dolaşsın":** brown horses walked about the field (below in the picture).
- No errors in the console.
