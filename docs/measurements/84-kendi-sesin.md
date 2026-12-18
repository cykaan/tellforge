# 84. Bringing things in, step 2: one's own sounds (2026-12-18)

The second part of roadmap item K.

## What was added

- **A rule to play a sound** (`Do::Play`): "çal X" in Turkish, "play X" in English, "звук X" or
  "відтворити X" in Ukrainian. X is one word, the sound's name. The engine hands it to the page
  ("\u{3}play X" among the lines it says), and the page plays it. "çal" with no name is an error.
- **"🔊 Ses ekle" in the editor:**
  - An audio file is chosen (mp3, wav, ogg, m4a; at most 8 MB).
  - It is decoded once; a file that does not decode is refused ("Bu ses dosyası çalınamadı").
  - It is played once, so it is heard.
  - It is kept in this browser, in the same store as models (IndexedDB "rustreal", now with a
    "sounds" store too).
  - Its name comes from the file's name ("zil sesi.wav" → "zil_sesi").
  - The game's plan names it (`sounds: [{ name, id }]`), and the button shows how many there are.
  - In "Kurallar", the "then" list has "🔊 zil_sesi çalar" for each sound.
- **In the game:**
  - The page takes the game's sounds from the store when it opens.
  - A rule's sound is decoded on first use and played through the game's own sound (its master
    volume, `RR_MASTER`), so turning the sound off silences it too.

## Measured

Unit tests, 188 in all, all passing. The new one: "çal gıcırtı; söyle Açıldı", "play bell" and
"звук дзвін" are read as playing those sounds; "çal" alone is an error.

In the browser (Chromium; a 0.6 s bell made for the test), in an empty field from the "anlat"
page's editor:

- "🔊 Ses ekle" with "zil sesi.wav" said "🔊 zil_sesi eklendi (0.6 sn)" and played it once.
- "Kurallar" offered "🔊 zil_sesi çalar" under "then" (`84-kendi-sesin.png`).
- A game with "after 1 → çal zil_sesi; söyle Zil!" and "after 2.5 → çal zil_sesi", with the sound
  turned on, played the bell twice, with no errors.
