# 54. Swimming body, walkers out of new water (2026-12-18)

## What was added

- **The character swims.** In deep water its body tips forward round the waist and lies in the
  water (up to about 70°); where it is shallow it wades upright, and in between it leans
  (`built::swim_tilt`, from how deep the water is under it, `built::water_depth`). Its legs and
  arms keep their walking moves.
- **Walkers step out of new water.** When ground is taken away (a pond laid where walkers stand,
  a wall, a house), anyone standing on it is put on the nearest ground they can walk on, up to
  40 m away, and picks a new way from there. This uses `NavGrid::nearest_walkable` and
  `Walker::put` in rr-nav.

## Checked

- Tests:
  - `the_nearest_ground_to_stand_on` (rr-nav)
  - in `walls_and_houses_from_numbers`: the water's depth 1 m mid-river and 0 on the bridge;
    upright when shallow; head forward and down when deep
  - 145 tests in all
- In Chromium, a pond laid round the start (`54-yuzme.png`):
  - the walkers that had stood there were out of it when the game began (none in the water,
    unlike before)
  - the character walked in and leaned forward into the water as it got deeper
