# 124. Drift games and neon nights (2026-12-22)

"Drift game with neon lights at Shibuya Crossing, Tokyo at night, in the rain" builds and plays.

- **Drift car** (`traffic::Drift`): full lock turns it faster than its tyres turn its way, so the back
  comes round; it settles at 15 to 70 degrees, is held on the gas, straightens when let go and never
  rolls over. Space is the handbrake. It starts on the widest road near the start.
- **Points**: sideways speed times speed, times a multiplier that grows every 2 s to 5. A slide pays
  0.9 s after it ends; a crash loses it. They go to the number `drift` (a line `drift` in the script).
- **Neon signs** (`neon`): up to 420 on a town's walls, made-up characters, one mesh; the 12 nearest
  light the street. Told with "neon".
- **At night**: some windows are lit, a driven car has headlights, and lamps and signs shine as long
  streaks in a wet road.
- **Smoke is soft** now (round, see-through puffs, drawn last), not cubes; tyre smoke is new.
- **"Shibuya, Tokyo"** kept only "Shibuya", which is found somewhere else. The town goes with it now.
- `window.RR_CAM` puts the camera where the page likes, for filming.

Played in a browser on the real map of Shibuya: one slide of 13 s from the crossing down the street,
x5, 6870 points, "You win!". The path was searched for with the same physics and played back by keys;
the browser followed it to the centimetre.

Not yet: the wgpu player has the drifting but not the signs, the headlights or the soft smoke. The
wheels do not turn. People do not get out of a drifting car's way: most runs hit one. How it runs on
a real graphics card has not been measured.
