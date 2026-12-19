# 98. Physics for everything, step 2: a door on hinges and a hanging chain (2026-12-19)

The second part of roadmap item M, in the same light physics as the balls and crates
(`players/common/src/props.rs`).

## What was added

- **A door on hinges (`Door`):**
  - **Made in the editor** with two taps: the hinge, then the other edge; 0.6 to 3 m wide,
    2.1 m high.
  - **Pushed:** whoever walks into it (the character, a car, a walker) turns it about its hinge,
    away from them, as far as keeps it clear, and as fast as they go.
  - **Left alone:** it slows to a stop.
  - **Its limit:** it opens at most 100° either way, and bounces back a little there.
  - **Drawn** as a dark wooden panel with a metal post at its hinge.
  - **Not solid:** it is pushed rather than walked into, so nothing is held for it.
- **A hanging chain (`Chain`):**
  - **Its frame:** two posts 3.2 m high and a bar; ten links of 22 cm hang from the middle, with a
    weight (a ball) at the end.
  - **How it moves:** each link moves as a point kept 22 cm from the next (eight passes a step),
    falling and keeping its speed.
  - **Run into** (the character, a car, a walker), it swings out of the way and back.
  - **Its weight** knocks the balls and crates it swings into.
- **Two new pieces in the editor:** "🚪 Menteşeli kapı" (two taps) and "⛓ Zincir" (one tap).
- **Drawn with the flying bits:** a new kind for the door's wood; the posts, frame and links in
  dark metal; the weight as a ball.
- **For tests:** the players write how far each door is open and where each chain's weight is in
  `RR_JOINTS`.

## Measured

Unit tests, 215 in all, all passing. Two are new:

- **The door:** walking through the middle of a doorway pushes it open more than 45° the way one
  goes, never past its limit, and left alone it stops.
- **The chain:** it hangs straight with its weight where it should be; run through, it swings out
  more than 15 cm; every link stays 22 cm from the next.

In the browser (Chromium, "alan"): a door across the way 3.5 m ahead, a chain 8.5 m ahead, and a
ball just beyond it (`98-kapi-zincir.png`).

- **The door:** shut at first. The character walked into it after 2 s: the door turned 0.5, then
  1.73 radians, bounced back off its limit, and came to rest at 1.46 (84°).
- **The chain:** run into after 4.9 s, its weight swung up to 2.17 m and back (from 1.0 m). The
  ball beyond it was knocked from z = 9.6 to 16.3, by the weight and by the character after it.
  Five seconds later the weight hung almost still again (z = 8.92 against 9.0).
- No errors in the console.
