# 76. Tools to find faults, step 2: the debugger (2026-12-18)

The second part of roadmap item I.

## What was added

- **"🐞 Hata ayıkla"** among the page's buttons (or `#debug` in the address) opens a panel on the
  left and turns on the debug view.
- **Stopping and stepping:**
  - "⏸ Durdur" stops the game without the pause screen, so the picture stays in view.
  - "⏭ Bir kare" (or the "." key) then plays exactly one frame, a sixtieth of a second
    (`window.RR_STEP`, `debug::step_asked`).
  - "▶ Sürdür" goes on.
  - Frames played are counted (`ticks`), so a fault can be found again at the same frame.
- **What the game sees** (`debug::marks`), drawn over the picture as glowing marks, by both
  players. They use the broken bits' drawing, with five more kinds (`debris::MARK`), at most
  1200 of each.
  - **Red tiles:** the edges of the ground the character cannot walk on, within 12 m of it.
    They show what is in the way: a wall, a house, a barrel, water's edge.
  - **Yellow lines:** the way each chaser is walking, corner to corner.
  - **Cyan lines:** from each chaser that sees the character to it.
  - **A purple box and line:** where a chaser that lost the character last knew it to be.
  - **A blue box over a chaser:** it lies in wait.
- **The numbers** (`debug::numbers`, `window.RR_DEBUG`), told in the panel in the page's
  language:
  - the frame;
  - the character's x, y, z;
  - each chaser, nearest first (up to 8 listed): how far it is and what it is about
    (roaming, sees you, searching, lying in wait, knocked down), and for a searching one how
    long ago it knew where the character was.
- For this the navigation code tells what a chaser is about (`Crowd::chaser_view`) and the way
  still ahead of a walker (`Walker::way_ahead`).

## Measured

Unit tests, 182 in all, all passing. The new one: on flat ground with a wall of blocked cells
10 m from the character, four chasers (one seeing, one searching, one waiting, one roaming)
give:

- the wall's red tiles, all on its line;
- three pieces of way;
- one sight line;
- a purple box and line;
- a blue box.

The numbers list them nearest first with the right states.

In the browser (Chromium, "mahalle", a wall, a barrel and a bench by the character, 4
chasers), `76-hata-ayiklayici.png`:

- red tiles along the foot of the wall and round the barrel;
- the chasers' yellow ways;
- cyan lines from the four, who all see the character.
- The panel: frame 68, the character at x 1.9 z -17.0, the chasers at 0.8, 4.1, 7.4 and 7.6 m,
  "görüyor".
- Stopped, the frame stayed at 82. Five presses of "Bir kare" and one of "." gave frames 83,
  84, 85, 86, 87 and 88: one frame each.
