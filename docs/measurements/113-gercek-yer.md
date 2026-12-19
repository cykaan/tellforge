# 113. Telling a game in a real place (2026-12-19)

A game told on the "anlat" page can now be set anywhere in the world. Its town is built from the
real map by Fl0wers. Asked for by Kaan, so a friend using the Windows package (measurement 112)
can write a place and play there.

## What was added

- **The page reads a place** (`describe::place_of`). It finds:
  - a capitalised name with an ending after an apostrophe: "Messina'da", "New York'ta",
    "İstanbul Kadıköy'de", "Roma'ya";
  - "in" or "at" and a name, in English;
  - "yer:", "harita:" or "place:" and a name, to the end of the sentence.

  The name is taken out of the sentence before the rest is read, so it is not an unknown word.
  A common word that starts a sentence is not part of the name ("Gece New York'ta" →
  "New York"). The game is played on a town. The first summary line says
  "Messina (gerçek harita: Fl0wers internetten indirip kurar)", and the settings carry
  `"place"`.
- **Rustreal.exe builds it** (`GET /rr/yer?ad=…&mevsim=…`).
  - It makes a recipe from the town's recipe (`anlat/mahalle`), with the place's map:
    `place`, a 250 m radius, and summer, or winter if snow was asked for.
  - It builds that with the factory beside it. Fl0wers fetches the map from OpenStreetMap and
    builds it; kımıltı and Sculta-TR make the characters and things.
  - The game goes into the folder it serves, as `yer-<name>`. The page then opens it with the
    told settings.
  - A place built once opens at once the next time.
  - It answers only the page itself: the request needs the header `X-Rustreal: 1`, which
    another site's page cannot send. One build runs at a time.
  - The factory runs without a window of its own.
  - On a bad name, or with no internet, the page shows the error Fl0wers gave.
- **Without Rustreal.exe** (the page on claude.ai, say), the page says a real place is built
  when it is opened with Rustreal.exe from the Windows package. A second press plays it in the
  town.
- **Saved games and files** on a place (`yer-…`) are kept and listed like the others.
- **No doubled road lines.** Fl0wers 0.11 paints lane lines and crossings on its maps. The
  factory now sees that paint (`road_paint`, `lane_markings`) and tells the players
  (`"painted":true`), and they then draw none of their own (measurement 109).
  - The paint counted as asphalt before. It is now plain white.
  - The three "anlat" towns are painted by Fl0wers now. The field is not.

## Measured

Unit tests, 239 in all, all passing. The new ones:

- `describe`: ten sentences, with the place and the rest each as expected. Three of them name
  no place:
  - no capital;
  - a capital at the start with no ending;
  - "Brug'un" (a genitive).

  Also, "Messina'da gece karlı harabede 4 taş topla" is played on Messina's map, at night, with
  4 gems and no unknown words.
- `rr-open`:
  - folder names: "İstanbul Kadıköy" → `istanbul-kadikoy`, "São Paulo" → `sao-paulo`, and a
    name in Cyrillic by its letters' numbers;
  - error answers are safe JSON.

In the browser, with the package's folders on Linux, the same code as Rustreal.exe:

- **Writing "Messina'da gece 5 taş topla, 10 araba olsun":**
  - the summary began "Messina (gerçek harita…)", with no unknown words;
  - "Oyna" showed "Messina haritası kuruluyor…", and the game opened 3.1 s later at
    `yer-messina` (`rr-ready walkers=60`);
  - at night, with the OpenStreetMap credit, Fl0wers' own lane lines and none of ours
    (`113-gercek-yer.png`).
- **The second time**, "Messina'da gündüz zombiler kovalasın" opened in 0.1 s.
- **Errors:**
  - a made-up name answered at once with Fl0wers' "no place found for …";
  - without the header, the answer was "not from this page".
- **The page served on its own** (no Rustreal.exe): "Roma'da 3 taş topla" showed the message,
  and the second press opened the town.

## Not yet

- Not run on Windows itself (see measurement 112).
- A place's own hills come only with a terrain file. Fl0wers fetches none by name, so places
  are flat.
- Ukrainian place names in their own case endings ("у Києві") are not recognised. "місто:" and
  a name are.
