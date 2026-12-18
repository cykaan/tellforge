# 59. Physics, step 2: bodies thrown by a car (2026-12-18)

Someone a car hits hard no longer only tips over where they stood. They are thrown.

## What was added

- **Thrown or knocked:** a hit slower than 6 m/s (`stumble::THROW`) is a fall as before. A harder
  one throws the body (`Walkers::throw`, `Stumble::thrown`).
- **The throw (`stumble::throw`):**
  - The body goes up at 0.3 × the hit speed (2 to 7 m/s).
  - It goes along the way it was hit at 0.9 × the hit speed for as long as it is in the air, so
    it stays near the front of the car.
  - At 72 km/h (20 m/s) it rises about 1.8 m and lands about 29 m on.
- **In the air:**
  - It turns over about its middle: a quarter turn (onto its back) for a soft throw, a whole turn
    more from 3 m/s up, two more from 6. Every throw ends on its back.
  - Its walk plays fast while it flies, so its arms and legs flail.
  - It never goes into the ground: its middle is kept as high as its head, feet and back need at
    that angle.
- **Afterwards:** it lands, bounces once (a third as high), lies limp for 2.2 s and gets up in
  0.7 s.
  - A chaser does not come after the character meanwhile.
  - A thrown body counts as knocked down for `her devirdi` rules, like a fall.
- **Walls:**
  - A thrown body moves far in one step. It now stops at a wall instead of jumping a thin one.
    Every cell on the way must be clear (`Crowd::knock_over`, `line_clear` for long steps).
  - This also holds for walkers sliding after a fall.

This is not a full rag doll (each limb its own body). The whole body flies and turns as one, with
the arms and legs flailing on top. Real limp limbs are a later step.

## Measured

Unit tests, all passing (155 in all):

- `stumble`: a 20 m/s throw rises over 2 m at its middle and turns upside down at some moment.
  Its head and feet never go 0.2 m below the ground. After landing it lies flat (head and middle
  under 0.4 m) with its head the way it was thrown. It is down for exactly as long as `throw`
  says, then stands.
- `lib`: a walker thrown at 20 m/s goes over 1 m up, over 8 m along, turns upside down, then
  stands again where it landed. One hit at 4 m/s only falls.
- `nav`: thrown at a one-cell wall, it stops before the wall.

In the browser (Chromium, WebGL2 player, the "mahalle" map):

- Driving fast through a crowd of chasers, hits were logged (`rr-hit`) with no errors.
  - Seen from behind the car, bodies thrown at 20 m/s go up over the car and away.
  - They are hard to catch in a picture, as the car follows them.
- So the throw was also checked with a test-only build, not kept: the pistol threw whoever it hit
  as an 11 m/s car would, with the camera turned to the side. `59-savrulan-beden.png`:
  - before the shot;
  - the body in the air, lying flat with its arms and legs spread, flying off to the left.

## Not yet

- Limbs that each fall on their own (a real rag doll).
- Bodies are not stopped by cars or by other walkers in the air.
- The wgpu player has the same code but was not checked on screen.
