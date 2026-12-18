# 67. Smarter enemies, step 2: hearing, cutting off, lying in wait (2026-12-18)

## What was added

- **Hearing (`Crowd::noise`, `Walkers::noise`):** a noise at a place calls every chaser within its
  reach (not resting after a catch or a knock) to come and look there.
  - They need not see it.
  - They go to where the noise was, then look round there as for a prey lost from sight
    (measurement 65).
  - Noises and how far they carry:
    - a shot (the pistol): 40 m;
    - a crash: a car into something hard, a lamp knocked over, a wall broken through; 35 m;
    - a car's engine while driven faster than 3 m/s: 14 m;
    - running feet (faster than 3.5 m/s on foot): 9 m.
  - Engines and feet are given every 0.4 s. Walking is not heard.
- **Searching takes time there:** a chaser's 8 s of looking for a lost prey now count from when it
  gets to the last known place (a quarter as fast on the way). One far off (or called round a
  house) does not give up halfway.
- **Cutting off:** with three or more chasers after a prey that runs (faster than 1.5 m/s), all
  but the two nearest run to where it will be in 3 s, to meet it there. The nearest come at it
  as before (from their sides, a little ahead).
- **Lying in wait (`WAITS`):** a chaser that gives up searching stands still where it is for 6 s,
  watching. If it sees the prey or hears it, it comes. Then it walks about again.

## Measured

Unit tests, 170 in all, all passing. The new ones:

- **A noise draws them, and one that gives up waits:**
  - A chaser behind a house from the prey does not come. A shot there (40 m reach) brings it,
    round the end of the house, to within 12 m of the spot. Another, 60 m off, does not hear it.
  - With the prey then gone far, it searches, gives up, and stands within 0.5 m of where it gave
    up for the next 3.5 s.
- **The farthest cut it off:**
  - Four chasers 10, 12, 20 and 25 m south of a prey running east at 4 m/s.
  - The two farthest aim over 8 m ahead (east) of it. The nearest aims within 6 m of it.

In the browser (Chromium, WebGL2 player, empty field): 4 chasers 22 m away behind a wall 50 m
long and 3 m high.

- Hidden for 5 s: no one hunting.
- Then the pistol (key 4) was fired: 3 hunting at once, 4 by 4 s later (one called by the
  others).

`67-ses-pusu-yol-kesme.png`: before the shot, no warning on screen; after it, 4. No errors.

## Not yet

- Chasers do not take cover: they have nothing to shoot back with.
- What chasers hear does not yet show (a "?" over one that comes to look).
