# 58. Physics, step 1: cars that skid, roll and fly (2026-12-18)

The first part of roadmap item C. A car the character drives no longer goes exactly where it
points: it moves by its own speed and way (`traffic::Ride`), and its tyres hold only so much.

## What was added

- **Sliding:** turning harder than the tyres hold (`GRIP`, 10 m/s² sideways) slides the car.
  - At normal top speed (50 km/h), full lock settles at about 1 m/s sideways: a slight slide.
  - With run (80 km/h), the slide grows; full lock held about 2.5 s rolls it over.
  - Full gas and full lock at a lower speed spin it round in circles (doughnuts).
  - Sliding, or braking hard above 6 m/s, leaves dark skid marks from the back wheels (the last
    400 stay on the ground), and the tyres squeal (`Audio::screech`).
- **Rolling over:** sliding faster than 8 m/s sideways, or sliding faster than 3 m/s sideways into
  something (the edge of the ground, a wall, another car), rolls it over.
  - It hops up and turns over about its length, as fast as it slides along, while it scrapes to a
    stop.
  - It goes over at least onto its roof. It then settles on whichever is nearer, its wheels
    (it drives on) or its roof (`wrecked`: it no longer drives; the character gets out with E).
  - A roll is heard as a thud. The player also logs `rr-roll` and `rr-wreck`.
- **Flying:** over a crest at speed, the ground falls away faster than the car would fall, so it
  leaves the ground. It flies on, nose following its way up or down, and lands further on.
  - Landing hard while sliding trips it over.
  - A kerb is a bump, not a ramp: the climb rate is smoothed, and it only flies when it was going up
    faster than 2.5 m/s.
- **Bouncing:** running into something, it bounces back at 30% of its speed. Before, it stopped
  dead.
- **How it is drawn:** it leans in a turn, tips nose up or down along a slope, and is lifted so
  that it always rests on its lowest corner (on its side, on its roof).
- **Two keys at once:** the page shortens W+D to length 1, as walking wants, which gave only 70% gas
  and steering. Driving now takes both whole (`traffic::whole`).
- For tests the player sets `RR_RIDE` = [x, y, z, speed, slide, roll, on its roof].

## Measured

Unit tests (`traffic.rs`, 5 tests):

- a slow full turn holds the road (slide under 1 m/s, no marks);
- a fast one slides (over 2 m/s) and leaves marks;
- kept on, it rolls, comes to rest, and on its roof does not drive (upside down: the matrix turns
  up into down);
- up a 4 m ramp at speed it flies over 1 m above the ground and lands past it;
- into the edge of the ground it bounces back, not through.

In the browser (Chromium, WebGL2 player, the "mahalle" map, measured through `RR_RIDE`):

| What was done | What happened |
| --- | --- |
| Shift+W 2.3 s, then Shift+W+D | the slide grew 2.4 → 5.3 → 7.2 m/s in 1 s, with skid marks |
| It reached the edge of the ground sideways | `rr-roll`; on its side within 0.35 s, then on its roof (`rr-wreck`, roll = π), stopped |
| A hill built in the editor (12 m wide, 3 m high) in its way, Shift+W | it went over the top at 19.5 m/s and flew: 3.9 m up as it passed the hill's far foot, about 15 m through the air, with its shadow under it |

The picture `58-araba-fizigi.png` shows four moments:

- sliding with skid marks;
- flying off the hill;
- rolling over on its side;
- at rest on its roof, wheels up.

Tests: 152 passed. Clippy is clean for the native code and for both players, also with the
`physics` feature.

## Not yet

- Only the car the character drives has this. Cars driving themselves still go as before. A car
  that is run into is not pushed.
- The wgpu player has the same code but was not checked on screen.
- No smoke from the tyres and no dents.
