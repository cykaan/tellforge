# 114. A character told in words, made by kımıltı (2026-12-19)

Asked for by Kaan: writing makes a new character, not only one of the game's own.

## What was added

- **`rr_play::kilik`**: a character from words ("kırmızı şapkalı dev bir şövalye", "mavi
  gömlekli, sakallı, şişman bir adam", "altın taçlı minik beyaz bir kedi").
  - **Starting points (20):**
    - the game's hero ("adam", "kadın", "çocuk"…);
    - its eight other playable characters: şövalye, korsan, ninja, iskelet, kedi, köpek, tavşan,
      at, kurt;
    - the crowd's bodies: büyücü, polis, asker, zombi, hayalet, haydut, doktor, köylü, satıcı,
      yaşlı. These walk a path and have no clips of their own, so they get the hero's clips and
      keep their own things tied on (a wizard's hat).
  - **Size:** minik 0.6 … dev 1.6, devasa 2. Width: zayıf 0.8 … şişman 1.35. Every part is
    scaled with Sculta-TR's `scale`, and moved out as far as it is scaled. The motion stays the
    starting character's, so it still walks, runs and does its actions.
  - **Colour, 16 names.** A colour goes to what follows it:
    - a thing: "kırmızı şapkalı";
    - a part: "mavi gömlekli", "siyah pantolonlu", "kahverengi botlu", "yeşil tenli";
    - otherwise all of it: "mor iskelet", where every part in the body's colour gets the new one.
  - **Things added (14), each tied to what it sits on:**
    - on the head: şapka, taç, miğfer, saç, sakal, gözlük, maske, boynuz;
    - on the body: pelerin, kanat, çanta;
    - on the forearms: kılıç, kalkan, tabanca.

    They are placed from where the head, body and forearms are in that character, so a hat sits
    on a cat's head too.
  - `Look::words` writes the character back in words that read the same again.
- **Recipes:** `[oyuncu] gorunus = "…"` (`[player] look`). The factory writes the kımıltı model
  and builds it like any other. The clips, actions and speeds are those of the recipe's
  character of that kind (a cat walks like the cat). The guides say so. A look that says
  nothing about a character, or a player with neither a model nor a look, is told so.
- **The "anlat" page** reads a character:
  - before "olarak / olayım" ("… bir şövalye olarak oyna");
  - after "karakter(im) / kahraman(ım)" ("karakterim … olsun").

  The summary has a line "Karakter: dev kırmızı şapkalı şövalye (kımıltı ile yeni yapılır)",
  and the settings carry `"look"`. Rustreal.exe (`/rr/yap`) builds it on the map asked for (a
  town, the hills, the ruins, the field), or on a real place's map (measurement 113), and the page
  plays it.
  - Without Rustreal.exe, the game's own of that kind is played, where there is one; else the
    hero.
- **The camera** stands higher and further back for a character taller than a person (up to 3
  times as far), so a giant is seen whole.
- **Fixed on the way:** the fire spread in a different order each run (a hash map's order), so
  its test failed now and then (35 burnt where 40 were wanted, about one run in 30). It now
  spreads in a fixed order, and 25 runs in a row passed.

## Measured

Unit tests, 243 in all, all passing. The new ones:

- **`kilik`:**
  - the words of four characters are read: kind, size, width, colours and things;
  - the characters are written back and read again the same;
  - "şövalye" or "bir ninja" alone change nothing;
  - the model: a red hat, a cape and a sword tied on after the figure's line;
  - every part scaled 1.6 times and moved as far;
  - the knight's clips kept;
  - "mor iskelet" with no bone left in its old colour;
  - green trousers on the thighs only;
  - a wizard (a crowd's body) gets the hero's clips and keeps its hat;
  - a hat sits on a cat's head.
- **`describe`:** five sentences, each read with no unknown words:
  - a knight with a hat;
  - "karakterim … olsun";
  - a wizard (no file to play as, so the person is played without Rustreal.exe);
  - a plain "şövalye olarak oyna" (as before);
  - a cat in Messina (a place and a character together).
- **`rr-factory`:** a recipe's `gorunus` gives a model that starts with its words, is scaled,
  and has the knight's clips from the recipe.

kımıltı built six characters and they walk (`114-yazili-karakter-kimilti.png`):

- the knight with a red hat;
- a man with a blue shirt, yellow hair, a beard and glasses;
- a little white cat with a gold crown;
- a thin green wizard with wings and horns;
- a skeleton with a purple shield and a sword;
- an orange ninja with a mask and a backpack.

In the browser, with the package's folders on Linux (`114-yazili-karakter.png`):

| written | built and opened | game |
| --- | --- | --- |
| "Kırmızı şapkalı, pelerinli dev bir şövalye olarak oyna, 5 taş topla" | 1.7 s, `ozel-mahalle-…` | the giant knight in the town, seen whole |
| "Messina'da altın taçlı beyaz bir kedi olarak oyna" | 3.0 s, `yer-messina-k…` | the cat on Messina's map, with the cat's moves (zıpla, tekme, selam) |
| "karakterim mavi gömlekli, sarı saçlı, sakallı, şişman bir adam olsun, gece tepede 3 taş topla" | 2.7 s, `ozel-tepe-…` | the man on the hills at night |

All had no unknown words, `rr-ready walkers=60`, and no console errors.

## Not yet

- New rules told in words (the next step).
- Only Turkish words for characters.
- The walk is the starting character's: a giant takes a person's steps, so it looks slow.
- Things are added at fixed places, and do not suit every body. Wings are flat; horns on a
  helmet are hidden.
