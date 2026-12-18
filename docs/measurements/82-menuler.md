# 82. Menus: a start screen and settings (2026-12-18)

The first part of roadmap item J. Both players share the game page, so both have it.

## What was added

- **A start screen** when a game is opened. The game waits behind it (paused). It shows:
  - the game's name;
  - its level when it is one of a series ("Bölüm 2/3");
  - how to move;
  - "▶ Oyna";
  - "⚙ Ayarlar".

  With a game saved part way, the first button is "▶ Kaldığın yerden devam et" and "✖ Yeniden
  başla" is added; the old small box asks only when there is no start screen.

  The start screen is not shown when the game was asked to start at once:
  - "Onayla ve oyna" on the "anlat" page;
  - a series' first level started there;
  - a saved game played from "Kaydettiklerim";
  - "Oyna" in the editor;
  - after settings changed in the middle of a game, which starts it again.

  `go=1` in the address, or "go" after "#", does the same.
- **A settings window.** The page's buttons were hidden in a game (they were only reachable by
  changing the address). They are now in a window of their own:
  - how many walkers;
  - the view (near or far);
  - shadows;
  - the weather;
  - day or night;
  - the time panel and the debugger;
  - smooth or sharp edges.

  It opens from the start screen, from the pause screen ("⚙ Ayarlar") and from a ⚙ button next
  to "Dur" in the game, which pauses it first. The chosen ones show green.
- **Kept for the next games:** how games look on this device (view, shadows, edges) is kept in
  the browser (`rr-look`) and used by games opened with nothing in the address. The weather,
  the hour and the number of walkers stay each game's own. The view is now written "near" or
  "far", so a game's own default is not overridden when nothing was chosen.
- Clearer words: "60 yaya" (not "60 robot"), "Görüş: uzak/yakın" (how it is, not what the button
  would do), "Hava: ☀ açık / 🌧 yağmur / ❄ kar".

## Measured

In the browser (Chromium, "mahalle"), `82-menuler.png`:

- **Opened directly:** the start screen "Mahalle" with how to move. The game stood still behind
  it (frame 0 and 0, 0.8 s apart).
- **"⚙ Ayarlar":** 12 settings.
- **"Gölge" turned off:**
  - the game opened again with the start screen;
  - `#n60-far-flat` in the address;
  - "far-flat" kept.
- **"▶ Oyna":** the game ran (frames 14 → 22 in 0.8 s); the ⚙ button showed.
- **⚙ in the game:** the game paused with the settings open; the pause screen also has
  "⚙ Ayarlar".
- **A new page with nothing in the address** took "#far-flat": shadows off, as kept.
- **With `go=1`:** no start screen, not paused.
