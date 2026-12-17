# 47. Keeping what was built: saving editor games (2026-12-17)

What you make in the editor is no longer lost when the page closes.

## What was added

- **💾 Kaydet in the editor.** It asks for a name (the game's own name at first), then:
  - "Bu tarayıcıda kaydet": the game is kept in this browser (`localStorage`, key `rr-games`).
    Saving again overwrites the same game, so it can be saved as often as wanted while
    working.
  - "⬇ Dosya olarak indir": the game downloads as `<name>.rustreal.json`, to keep anywhere or
    send to a friend.
- **"Kaydettiklerim" on the "anlat" page.** Every kept game is listed with its name and time,
  and has:
  - "▶ Oyna": play it
  - "✏️ Düzenle": open it in the editor again, everything where it was left (things, people,
    locks, rules, gems, chasers, walls, houses, roads, the start)
  - "⬇ Dosya": download it
  - "Sil": delete it (asks for a second tap first)
- **"📂 Dosyadan oyun aç".** A `.rustreal.json` file is checked (that it is a Rustreal game on a
  known map) and added to the list.
- All of it in Turkish, English and Ukrainian.
- What is kept is the game as "Oyna" makes it (the same settings the player reads), with the map
  it is on.

## Checked

In Chromium, on the "anlat" page:

1. "boş bir alanda kuleye varınca kazanayım" was told and a 5-floor house built on the field in
   the editor.
2. The game was saved as "Kale baskını", then downloaded (`Kale baskını.rustreal.json`).
3. Back on the "anlat" page, "Kaydettiklerim" listed it. The downloaded file was opened from
   "📂", and the list then held two.
4. "Düzenle" reopened the editor with the start and the house (`🏠1`) where they were.
5. "Oyna" played it with the house blocking the ground (`rr-built pieces=1 cells=90`).

There were no errors.

A browser's own storage is per browser and may be cleared, so the file is the lasting copy. On the Claude page the file is handed over through the page's `downloads` capability (the viewer confirms it); in the package and under `rr serve` it is an ordinary download.
