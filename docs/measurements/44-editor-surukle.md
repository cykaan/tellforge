# 44. Full editor, step 1: drag, delete, people and locks (2026-12-17)

The engine gaps list now starts with what Unity and Unreal have and Rustreal does not, in this
order:

1. a full editor
2. code of your own
3. physics
4. animation
5. smarter enemies
6. sound
7. effects
8. ready-made content
9. tools to find faults

This is the first step of the editor.

## What was added (the "Haritada kendim yerleştireyim" editor)

- **Drag and drop.** A placed thing is held and dragged to move it: its mark turns orange and
  follows the finger or mouse over the ground. On release it lands on the ground under it, and
  "Geri al" puts it back. Dragging empty ground still pans the view.
  - The ground is asked of the player one point at a time; the newest point waits for the one
    before, so a fast drag does not pile up asks.
- **Picking by tapping.** A tap on a placed thing's mark picks it.
- **Deleting.** A picked thing has "🗑 Sil: X". Rules about it go with it, and so do locks it
  opened. "Geri al" brings all of it back.
- **People.** "+ Kişi" lists bekçi, satıcı, komutan, büyücü, köylü, doktor and yaşlı.
  - A picked person has a box for what they say; several lines are split with "/".
  - On "Oyna" their lines become their own rule (`ulaştı bekçi => söyle Bekçi: …`).
  - A person in a told game opens with their lines in the box.
- **Locks.** A picked place has "🔒 Kilit: …". It goes through the game's things (none → anahtar
  → …), and the place then needs that thing.
- The "when" list of the rules panel has people in it too.

## Checked

In Chromium (900×700), a told game ("gece, kuleye varınca kazanayım") opened in the editor:

- a key, a door and a guard placed by tapping
- the guard given two lines
- the door picked by tapping its mark and locked with the key
- the key dragged about 130 px to the left ("anahtar taşındı")
- the door deleted, then brought back with "Geri al", lock and all
- Played: the game's lines read

```text
thing anahtar item -32.58 -0.00 -4.27 shown
thing kapı zone 20.70 -0.00 -42.83 shown needs anahtar
thing bekçi zone 7.68 -0.00 -11.38 shown person
rule ulaştı kule => kazan
rule ulaştı bekçi => söyle Bekçi: Merhaba!; söyle Bekçi: Anahtar batıda.
```

- No errors.

## Next in the editor

Drawing your own buildings, walls and roads; raising and lowering the ground; a map with no
OpenStreetMap at all.
