# 83. Bringing things in, step 1: one's own 3D models (2026-12-18)

The first part of roadmap item K.

## What was added

- **"📦 Model ekle (.glb)" in the editor.** A file is chosen from the computer or the phone, and
  the page reads it itself (`glbTriangles`). Nothing is installed and nothing leaves the device.
  - **Parts:** every mesh in the file's scene, with its place, turn and size from the nodes
    (matrices or turn, place and scale, parent to child).
  - **Shape:** triangles. Normals come from the file, or are worked out when it has none.
  - **Colour:** the material's base colour, times the corners' own colours, times its picture
    texture where there is one. Pictures are decoded in the page and turned from sRGB to the
    game's linear colours.
  - **Pictures on few corners:** a triangle with a picture is cut into up to 8 × 8 small ones,
    each coloured from the picture at its own middle. A picture shows even on a box with four
    corners a side; at most about 60 000 small triangles per part.
  - **Placed:** set on the ground and in the middle. A model far too big (over 60 m) or too
    small (under 5 cm) is brought to 1.5 m.
  - **Refused:** over 300 000 corners ("Bu model çok büyük"), or a file that is not a .glb
    ("Bu dosya okunamadı").
- **Kept in this browser** (IndexedDB "rustreal" → "models") under an id. A game names its
  models in its plan (`models: [{ name, id }]`), so the address stays short.
  - The name comes from the file's name, with an ending added if it is already taken ("kupa"
    is one of the game's own things, so a "kupa.glb" became "kupa_2").
  - The editor opens again with the model among the game's looks. It is first in the "+ Eşya"
    and "+ Yer" lists with a 📦, placed and used in rules like any other thing.
- **On opening a game,** the page takes its models from the store before the player starts. They
  become looks of the game, given to the player as its own files.

What is not yet: models do not travel with a game sent as a file or a link (they stay in the
browser where they were brought in); the pictures are taken onto small triangles, not drawn as
real textures.

## Measured

In the browser (Chromium), `83-kendi-modelin.png`:

- Two files were brought into an empty field from the "anlat" page's "Haritada kendim
  yerleştireyim":
  - a box 1.2 m high, turned 45°, with a 4 × 4 red-and-white checker picture, written by hand
    for the test;
  - a trophy made with Sculta-TR.
- Plan: `models: [dama_kutu, kupa_2]`. The "+ Yer" list began "📦 dama_kutu, 📦 kupa_2".
- Both were placed by the start and the game was played. The page passed them to the player
  (`looks: dama_kutu, kupa_2`), with no errors.
- **First try:** the box was white all over. Each corner took one colour from the picture, and
  all its corners fell on the same white square.
- **After cutting into small triangles:** the box shows its red-and-white checker and the
  trophy its gold.
