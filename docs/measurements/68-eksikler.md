# 68. Gaps closed: the wgpu player on screen, marks over chasers, going through a broken wall (2026-12-18)

Gaps left open in measurements 58 to 67, closed where they could be.

## 1. The wgpu player run on screen

Every step since 58 said "the wgpu player has the same code but was not checked on screen".

- It runs on wgpu's WebGL2 backend (`Backends::GL`), so Chromium with SwiftShader runs it too.
- The town game was built with it (`rr build games/anlat/mahalle/recipe.toml --player
  players/thin/pkg`, 4.1 MB).
- It was driven with the same plan as in 60 and 61: a row of 26 lamps, a built wall, a pit.
- Logged: `rr-built pieces=2`, `rr-smash 1 0` (a lamp), `rr-smash 0 1` (crash), `rr-wall
  opened=18`. No errors.
- On screen, as in the WebGL2 player:
  - the lamp falling over the car with its glass flying;
  - the hole broken through the wall with both halves standing;
  - the wall's bits and the car's paint;
  - skid marks (first picture).
- A pit and a pond built side by side look the same in both players.

## 2. "?" and "!" over chasers

- `Crowd::alert`: 2 when a chaser sees the prey (or did within the last second), 1 when it comes
  to look (it heard something, or lost sight), 0 otherwise.
  - A noise now counts as known a second ago, so it shows as "?", not "!".
- `Walkers::marks` draws over each chaser, facing the camera:
  - a red "!" (two boxes) that bobs, when it sees the character;
  - a "?" (four boxes) that sways, when it comes to look;
  - the small turning cube as before, when it walks about.
- Both players have room for 4 boxes a chaser (`MARK_PARTS`).
- Tested: the chaser that hears a shot behind a house is at 1 ("comes to look"), the one 60 m off
  at 0, and the one that sees the prey at 2.
- On screen (second picture):
  - Left: behind a wall 1.5 m high, after a shot, a "?" over the chaser who came to look.
  - Right: on open ground, a "!" over each of the four who see the character.

## 3. Going through a broken wall, on screen

- A wall 50 m long was built across the car's way, with 3 chasers behind the car.
- The car broke through it (`rr-wall opened=18`) and stopped 5 m beyond, and the character got
  out.
- The chasers came through the hole to it within seconds. Round either end is 25 m farther. They
  closed round it (third and fourth pictures, the camera turned to look back).

## 4. Left as it is: saving after a broken wall

- A game saved from the editor keeps its walls whole even after one was broken in play.
- This is on purpose: what is saved is the game as built, and each new play starts with it whole
  (as broken things come back when a level starts again). Not changed.

## Measured

Unit tests: 170, all passing. Clippy is clean for both players, with and without `physics`.
