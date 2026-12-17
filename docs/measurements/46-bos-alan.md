# 46. Full editor, step 3: an empty field, and roads (2026-12-17)

A game can now start from nothing: an empty field with no OpenStreetMap town on it, built up in
the editor. Roads can be laid too.

## What was added

- **An empty field map.** A recipe's `[map]` may say `field = 400` (TR `alan`, UK `поле`)
  instead of `osm` or `place`: a flat field that many metres across.
  - It has no Fl0wers and no OpenStreetMap, and builds in under half a second.
  - It is laid in 10 m squares of two shades of grass (dry in autumn, snowy in winter).
  - The whole of it can be walked on.
  - A field cannot also have `osm`, `place` or `terrain`, and is 50 to 2000 m across.
- **"Boş alan" on the "anlat" page.** A fourth base, `games/anlat/alan` (400 m, summer, no cars
  or lamps), built with the other three. It is understood from:
  - Turkish: "boş (bir) alan", "düz alan", "açık arazi", "çayır", "çimen", "düzlük", "tarla"
  - English: "field", "meadow"
  - Ukrainian: "поле", "луг", "галявина"
  - The summary reads "Boş, düz bir alan (üstüne editörde inşa edersin)"; the game is named
    "Alan" / "Field" / "Поле".
- **🛣 Yol** in the editor: two taps (one end, then the other) lay a 6 m wide road of dark asphalt
  just over the ground. Roads are in no one's way. They move, delete and undo like walls and
  houses.
- `rr_play::built` has a third kind (road), and the players keep a mesh for each of the three
  (`built::KINDS`).

## Checked

- Tests:
  - `an_empty_field_to_build_on`: three languages, nothing left unknown
  - `an_empty_field_is_flat_ground_to_walk_on`: 100 squares, over 90% walkable
  - `walls_and_houses_from_numbers`: roads lie flat and block nothing
  - 143 in all
- On the "anlat" page, in Chromium, "boş bir alanda kuleye varınca kazanayım" opened the field in
  the editor. On it:
  - a wall, a 40 m road and a 5-floor house were built
  - the house was dragged to a new place (`46-bos-alan.png`)
  - "Oyna": `rr-built pieces=3 cells=143` (the wall and the house block the ground; the road does
    not)
  - no errors

## Next in the editor

Raising and lowering the ground (hills and pits on the field), and keeping what was built (with
saving, gap 5).
