# 111. Editor, step 12: turning and sizing what is built (2026-12-19)

Roadmap item A. Before, a piece built in the editor could only be dragged or deleted. Now, when
one is picked (tap its mark), buttons below it change its shape. What can be changed depends on
what it is.

| piece | turned | sized |
| --- | --- | --- |
| wall, road, river, fence | ↺/↻ 15° about its middle | ➕/➖ longer or shorter (1 to 400 m) |
| bench, stall, crate, hinged door | ↺/↻ 15° where it stands (a door about its hinge) | — (their size is their own) |
| house, laid ground | ↻ 90° (the game keeps them square to the map) | ➕/➖ both ways (at least 2 m for a house, 1 m for ground) |
| hill, pond, pit | — (round) | ➕/➖ wider or narrower (radius 1 to 200 m) |
| tree, rock | — | ➕/➖ bigger or smaller |
| wall, house, hill | — | ⬆/⬇ taller or lower |

Each press is a quarter more (×1.25) or a fifth less (×0.8). Each can be undone with "Geri al".

This is in the page only. The game already turned walls, roads, fences and benches any way. Houses
and laid ground stay square to the map, because the ground they block or cover is worked out as a
rectangle.

## Measured

In the browser (Chromium, "alan", the editor), `111-dondur-boyutlandir.png` shows before (top)
and after (bottom). Starting from a wall, a house, a tree and a bench:

- **Wall:** ↻ 15° six times, then ➕ twice, then ⬆ twice. It turned from along X to along Z, from
  20 m long to 31.2 m, and from 3 m high to 4.7 m.
- **House:** ↻ 90°, then ➖. It went from 8 × 12 m to 12 × 8 m, then to 9.6 × 6.4 m, about the
  same middle.
- **Tree:** ➕ three times took it from 7 m to 13.7 m.
- **Bench:** ↺ 15° three times turned it 45°.
- **Undo:** "Geri al" three times undid the bench's three turns and nothing else.
- The buttons shown for the wall were ↺ 15°, ↻ 15°, ➕, ➖, ⬆ and ⬇.
- No errors in the console.

## Not yet

- Turning a house or laid ground other than by a quarter.
- Picking several pieces at once, and copying.
