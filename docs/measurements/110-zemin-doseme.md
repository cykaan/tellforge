# 110. Editor, step 11: ground laid by hand (2026-12-19)

Roadmap item A ("draw your own ground"). The editor can now lay ground over the map. It works in
both players (WebGL2 and wgpu).

## What was added

- **"🎨 Zemin" in the editor.** Tap one corner, then the opposite one. The "Zemin: …" button
  chooses what is laid:
  - grass;
  - earth;
  - sand;
  - paving;
  - a wooden deck.

  It is a new built piece (kind 18, `built::Kind::Patch`). What it is goes in its height number
  (1 to 5). Saved games and files keep it like any other piece. It is in no one's way.
- **It follows the ground.**
  - Grass, earth, sand and paving are laid in tiles of about a metre. Each corner sits 5 cm over
    the walkers' ground, hills included.
  - A deck stands level, 15 cm over the highest ground under it, with its sides going down into
    the ground.
  - Before this, built pieces knew only the height of their first point. A patch laid at that
    one height let the map's ground show through it in spots (seen in the first browser try,
    then fixed).
- **How it looks**, from patterns with no picture files, as in measurement 79:
  - paving is square slabs, 60 cm, in staggered rows, each its own shade, with dark joints;
  - a deck is boards 15 cm wide, with ends here and there, each board its own shade, and grain
    along them;
  - grass, earth and sand get the ground's grain.
- **Fixed while doing it:** the patterns for built pieces were chosen by colour after the map's
  patchy shading had already changed that colour. So hills and other shapes drawn with the map
  never got their patterns. The check now uses the piece's own colour.
- **Underfoot** (`blaze::Land::paint`): what is laid replaces the map's ground under it. It is
  worked out again whenever what is built changes, and the map's own ground comes back when a
  patch is deleted.
  - Grass is grass: steps swish on it, and fire creeps over it.
  - Earth and sand are earth.
  - Paving is stone: it does not burn.
  - A deck is wood: a new sound, a low, hollow knock that rings a little (`rr_audio::Ground::Wood`).
    It is wet in the rain and does not burn.

## Measured

Unit tests, 236 in all, all passing. The new ones:

- `built`:
  - the five covers are read from their numbers;
  - the rectangle is right whichever way round the corners are given, and is at least a metre
    each way;
  - it is in no one's way;
  - 4 × 4 m of paving is 16 tiles facing up, 5 cm over the ground, in its colour;
  - a deck's top is 15 cm up and its four sides face out;
  - on sloping ground, paving follows the slope and a deck stands level over the highest point.
- `blaze`:
  - steps sound of wood on a deck, stone on paving, and grass on grass laid over a road;
  - the ground beside them is unchanged;
  - a deck is wet in the rain;
  - laid grass burns and the deck does not;
  - deleting the patches brings the map back as it was.

In the browser (Chromium, "alan"), `110-zemin-doseme.png` shows, from left: WebGL2, wgpu, and the
editor. The test laid a deck, then paving, then sand in a row, with earth beside them.

- **Walking up them (`rr-steps`):**
  - "wood" on the deck;
  - then "stone" once onto the paving.
- **Drawn:**
  - boards on the deck;
  - slabs on the paving;
  - sand and earth plain with grain;
  - no map ground showing through.
- **The editor:**
  - "🎨 Zemin" says what to tap;
  - "Zemin: tahta" is chosen by pressing the cover button four times;
  - two taps lay a deck, which shows on the map with its 🎨1 mark.
- No errors in the console.

## Not yet

- The character's feet sink 15 cm into a deck: the ground is not lifted under it.
- A deck does not burn.
- The "anlat" page does not take ground covers in words yet ("tahta iskele olsun").
