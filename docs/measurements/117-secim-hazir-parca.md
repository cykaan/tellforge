# 117. Selecting, copying and prefabs in the editor; language in the settings (2026-12-19)

The last editor gaps against Unity and Unreal: working on many pieces at once, copying them,
and keeping groups to use again (Unity's prefabs, Unreal's blueprints of placed actors).

## What was added

- **⬚ Seç (Select):** a tap on one corner of an area and one on the other; every piece built
  inside it (walls, houses, roads, hills, trees, rocks, water, pits, street things, laid ground)
  is chosen and drawn in blue. Dragging one chosen piece moves them all by as much.
- **With pieces chosen:**
  - 📋 Kopyala (Copy): kept in this browser, so it can be pasted into another game too;
  - ↻ Seçileni çevir: a quarter turn about the group's middle;
  - ⭐ Hazır parça yap: kept under a name, for every game in this browser;
  - 🗑 Seçileni sil: all of them;
  - ✕ Seçimi bırak.
- **📌 Yapıştır (Paste):** each tap on the map puts one more copy there.
- **⭐ Hazır parçalar (Prefabs):** the named groups; pick one, tap the map, as many times as
  wanted. ✕ deletes one.
- **Keys:** Ctrl+C, Ctrl+V (then a tap), Ctrl+Z, Delete, Esc.
- Each of these is undone by "Geri al".
- A game saved or downloaded keeps what was pasted as its own pieces, so it opens anywhere.
- **Settings:** the language (Türkçe, English, Українська) and the sound, also from the start
  screen. The language is kept for the next games.

## In the browser

An empty field (`117-secim-kopya.png`):

| step | the page said |
| --- | --- |
| 3 trees, then Seç over them | "3 parça seçildi. Birini sürüklersen hepsi gider." (3 drawn blue) |
| Kopyala, Yapıştır, a tap | "3 parça kondu." Trees: 6 |
| Hazır parça yap "üçlü koru", then from Hazır parçalar | "3 parça kondu." Trees: 9 |
| Seçileni çevir | "3 parça çeyrek tur döndü." |
| Seçileni sil, then Ctrl+Z | trees 6, then 9 again |
| one chosen tree dragged | all three moved by the same amount on screen |

The settings window in Turkish, then English pressed: the page opened again in English, and the
next game opened in English too (`117-ayarlar-dil.png`). No page errors.

## Not yet

- Characters, gems and chasers are not taken into a selection (only what is built).
- A prefab is a group of pieces, not a thing with its own rules.
