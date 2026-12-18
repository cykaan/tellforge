# 86. Bringing things in, step 4: carried in the game's file (2026-12-18)

The last part of roadmap item K. Models (with their pictures) and sounds brought in were kept only
in the browser they were added in. A game's file now carries them.

## What was added

- **Saving a game as a file** (".rustreal.json"), from the editor's "💾 Kaydet → ⬇ Dosya olarak
  indir" or the "anlat" page's "Kaydettiklerim → ⬇ Dosya":
  - The file gets an "assets" part with the models and sounds the game's plan names, taken from
    this browser's store.
  - Each one is packed with gzip and written as base64.
- **Opening a game from a file** on the "anlat" page ("📂 Bir oyunu dosyadan aç"): the assets go
  back into that browser's store under the same names before the game is kept, so it plays there
  as it did where it was made.
- Older files without assets still open as before.
- Links (the game written in the address) still carry only the plan: a game with its own models or
  sounds is sent as a file.

## Measured

In Chromium, with the test box from measurement 85 and the bell from measurement 84:

- **Saved:** added in the editor, placed, and downloaded as "Kutulu oyun.rustreal.json". The file
  is 45 KB with the model, its 512 × 512 picture and the sound.
- **Opened elsewhere:** a fresh browser with an empty store opened the file. It said "Açıldı ve
  kaydedildi: Kutulu oyun", and its store then held the model and the sound under the same names.
- **Played there:** "▶ Oyna" started the game with the picture loaded (`textures` 1) and the sound
  known ("zil_sesi"). The box showed with its picture (`86-dosyayla-tasima.png`, bottom left).
- No errors in the console.
