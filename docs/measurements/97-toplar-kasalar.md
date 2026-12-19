# 97. Physics for everything, step 1: balls and crates knocked about (2026-12-19)

The first part of roadmap item M.

## Why not Rapier

Rustreal already has Rapier, but only in a player of its own for games with `[physics]` (the
falling boxes). Rapier makes the player about 570 KB larger, gzipped (933 KB against 360 KB).

Loose things in every game need far less: spheres and boxes over the ground the walkers already
use. So they are written here in about 250 lines (`players/common/src/props.rs`) and cost every
game a few KB.

## What was added

- **`rr_play::props`:** balls (0.35 m radius) and crates (0.8 m), at most 64 in a game.
  - They fall, bounce (losing two thirds), and rub on the ground: a ball rolls far, a crate stops
    soon.
  - A ball rolls down slopes; a crate slides only down steep ones (over 0.6).
  - A ball turns as far as it rolls. A crate settles flat, keeping which way it faces.
  - **Walls:** a cell the walkers cannot stand on throws them back, each way on its own.
  - **Each other:** pushed apart, trading their speeds along the line between them.
  - **Shoved:** by whatever walks or drives into them, at its speed (a ball a little faster): the
    character (or the car it drives), and the cars.
  - **Kicked:** an action that strikes (kick, swing, roll, rear, bite) sends those in front flying,
    a little upwards and spinning. A shot does not.
  - **Blasts** (barrels) throw them away, harder the nearer.
  - **Walkers** hit by one going over 3 m/s go down, and count as knocked.
- **Drawn with the flying bits** (`debris`), as two new kinds:
  - a ball in red and white stripes, so it is seen to roll;
  - a wooden crate.
  - The players draw them as before, with nothing new in their drawing.
- **The players:** they make them from the balls and crates built in the editor, move them each
  frame, and write where they are in `RR_PROPS`.
- **The editor:** "⚽ Top" and "📦 Kasa" (a crate turns with "Yön"), one tap each. Built pieces of
  these two kinds hold no ground.

## Limits

- Not kept in saved games: they start again where they were built.
- Not made from code or told on the "anlat" page yet.

## Measured

Unit tests, 213 in all, all passing. Five are new:

- a kicked ball rolls, stays this side of a wall and comes to rest on the ground;
- walking into a crate shoves it ahead, and it stops when left;
- a ball rolls down a slope, while a crate stays;
- two balls trade speeds, a fast one knocks a walker over, and a blast throws them;
- the ball's mesh is 1 m across.

In the browser (Chromium, "alan"): a ball 2.5 m ahead, a crate beside it, a row of five balls at
z = 12, and two crates at z = 16 (`97-toplar-kasalar.png`).

- **Walking ahead for 2.5 s** shoved the ball from z = 3 to z = 5.2, while the crate beside it
  stayed at z = 3.
- **Walking on, then a kick (key 2)** sent the ball flying to z = 15.4. It hit the middle ball of
  the row, which rolled on from z = 12 to z = 13.5.
- No errors in the console.
