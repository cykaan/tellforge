# 66. Animation, step 3: moves mixed by speed, leaning into turns (2026-12-18)

The character's moves (`hero.rs`, changed with Kaan's go-ahead; it was another session's code).

## What was added

- **Mixing clips (`Rig::blend`):** several clips posed at once, each at its own time, mixed by
  their weights (each new one takes its share of what is mixed so far).
- **Standing, walking, running by speed:** before, the character switched between its stand,
  walk and run clips at fixed speeds, easing 0.18 s from the pose it was in.
  - Now all three are mixed by speed (`Hero::mix`).
  - Below 60% of its walking speed it is more and more standing.
  - Between walking and running speed it is that share of each: half-way, half of each.
- **In step:** walking and running keep one stride count (0 to 1) between them. It goes on by
  the distance covered over the mixed stride length (walking's and running's, mixed the same
  way). The feet stay in step through the change and do not slide.
  - Standing keeps its own time, so it breathes or sways as its clip has it.
- **Actions** (swing, kick, …) play as before. When one ends, the character eases from it into
  the mix.
- **Leaning into turns:** it leans in, 0.035 rad for each rad/s it turns at each m/s it goes, at
  most 0.3 rad. The lean eases in and out, about its feet.
- What is reported as its clip (for the rules and the tests) is the one with the most weight.

## Measured

Unit tests, 168 in all, all passing. The 7 earlier character tests pass unchanged:

- its foot stays put while it stands (walking and running, sliding under 1.2 cm);
- walls;
- actions;
- it never jumps whatever is pressed;
- people in the way.

The new one:

- Walking, then run held: it passes half-way (30–70% running) and ends running. The foot moves no
  more in a frame while it changes than it does once running.
- Going straight it stands upright. Running in a circle to the right it leans up to between 0.05
  and 0.3 rad, its top towards the inside of the turn. Stopped, it is upright again and
  standing.

In the browser (Chromium, WebGL2 player, empty field), `66-hareket-karisimi.png`:

1. walking;
2. a quarter of a second after Shift: half-way to running, arms swinging wider;
3. running;
4. running and turning right, leaning into the turn.

No errors.

## Not yet

- Turning on the spot has no clip of its own (the models have none): it turns as it stands.
- Walkers have one clip (walking), so they only mix walking with standing (measurement 63).
