# 65. Smarter enemies, step 1: sight, calls, searching, coming from all sides (2026-12-18)

The first part of roadmap item E, in `rr-nav`'s crowd (`Crowd::chase`), so every game with chasers
gets it. Item D's next step (moves blended by speed) needs `hero.rs`, which another session owns;
it waits for Kaan's go-ahead.

## What was added

- **Sight (`NavGrid::sees`):** a chaser sees its prey only within 30 m (`SIGHT`, as before) and
  with nothing that cannot be walked on in between. A house, a built wall or a map's building
  hides the character. Slopes and steps do not hide.
  - Before, any chaser within 30 m came, through walls.
- **Calls (`CALLS`, 18 m):** a chaser that sees the prey tells the other chasers within 18 m
  where it is. They come too, round whatever hides it from them.
- **Memory and searching (`MEMORY`, 8 s):** a chaser that loses sight goes on to where the prey
  was last known. Arrived and seeing nothing, it looks round there, going to places 2 to 7 m
  about it. After 8 s without seeing it (or being told), it walks about again.
  - Chasers out of sight still drift towards the prey, as before.
- **From all sides:** chasers farther than 7 m from the prey aim at a point of their own: the
  first straight at it, the second 4 m to its left, the third 4 m to its right, and so on. Within
  7 m they all go straight in. A group fans out and closes round.
- **Heading off:** the prey's speed is measured (smoothed, so a jump is not a run). A chaser
  aims where it will be when the chaser gets there, at most 1.2 s ahead.
- Each chaser still looks every 0.5 to 0.7 s, not all at once.

## Measured

Unit tests, 166 in all, all passing. The new and changed ones:

- **Hidden and called:**
  - With a house between a chaser and the prey 20 m away, the chaser does not come.
  - The prey stepping out where another chaser sees it: that one comes. The first, 30 m from
    it (too far to hear), does not.
  - With the first within 18 m, it comes too, round the house.
- **Sides and running:**
  - Three chasers starting together 25 m from the prey are over 3 m apart across their way while
    still farther than 7 m from it.
  - With the prey running east at 4 m/s, a chaser to its south aims over 1 m east of where it
    is.
- **Losing it:**
  - When the prey jumps 85 m away, the chasers go on hunting where they last saw it (ending
    within 9 m of that place).
  - After 8 s they give up. Then, drifting towards it, they find it again.

In the browser (Chromium, WebGL2 player), on the empty field ("alan"): 4 chasers 22 m in front of
the character.

| Between them | Chasers hunting over 5 s |
| --- | --- |
| nothing | 4, 4, 4, … from the start |
| a wall 50 m long, 3 m high, 6 m in front | 0, 0, 0, … (hidden) |
| a wall 16 m long; the character runs sideways past its end | 0 for 8 s, then 4 (seen by one, the others called) |

`65-akilli-kovalayanlar.png`: behind the wall, no warning on screen; past its end, the warning
shows 4 after it. No errors.

## Not yet

- Chasers do not take cover or lie in wait, and do not cut off ways out on purpose.
- Being heard (footsteps, shots) does not draw them yet.
