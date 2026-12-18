# 75. Tools to find faults, step 1: the profiler (2026-12-18)

The first part of roadmap item I.

The players had an "Ölçüm" panel, opened with `#prof` in the address or the "Ölçüm" button. It
showed the frame split into six parts, but one of them, "crowd", held almost everything:
- the walkers;
- the character;
- the cars;
- the broken bits and explosions.

## What was added

- **Nine stages (`prof::STAGES`):**
  - walkers (their steps, the chasers' thinking, their poses);
  - character (with what it drives or flies);
  - effects (bits, fire, smoke, explosions, barrels);
  - cars;
  - physics;
  - rules and weather;
  - sound;
  - upload;
  - draw calls.

  Both players mark them the same way.
- **The slowest frame:** each second the longest time from one frame to the next is kept with
  that frame's own stages. The panel says which stage took most of it.
- **Stutters:** frames over twice the second's average (and over 20 ms) are counted.
- **The last 240 frames** (about 4 s) are kept (`window.RR_PROF_HIST`):
  - drawn as a bar graph, green under 17 ms, yellow under 34, red above;
  - on a slow machine the graph grows to the slowest frame, so differences still show;
  - the 95th percentile is given.
- **What is in the game:** walkers (and how many chase), cars, broken bits, smoke and fire
  puffs, built pieces.
- **"📋 Raporu kopyala":** copies a report to send to whoever is finding the fault. It has:
  - the page;
  - the browser;
  - the screen size;
  - the panel's text;
  - every one of the last frames' times.

  If copying is not allowed, it is downloaded as `rustreal-olcum.txt`.
- The log line `rr-prof` has the nine stages, the slowest frame and its biggest stage, and the
  stutters.
- The panel moved to the right, so it no longer covers the task list.

## Measured

Unit tests, 181 in all, all passing. The new one:

- Of 60 frames, one whose walkers take 40 ms is found as the slowest (42 ms), with "walkers,
  40 ms" as its cause, and counted as the one stutter.
- The history keeps exactly 240 frames.

In the browser (Chromium with software drawing, "mahalle", 80 walkers, 5 chasers, 12 cars, 10
barrels), `75-olcer.png`:

- The processor's part of a frame is about 1.2 to 1.7 ms. Walkers and sound are the biggest,
  0.3 to 0.5 ms each.
- "Graphics card + browser" is about 108 ms. On this machine the picture is drawn without a
  graphics card, so the drawing is where the time goes; the game's own work is not.
- The copied report came out whole, with 104 frame times.
