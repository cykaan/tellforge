# 64. Animation, step 2: the character's feet on slopes (2026-12-18)

Measurement 63 put the walkers' feet on sloping ground. Now the player's own character's feet go
there too.

## What was added

- The character's moves are played in `hero.rs`, which another session owns. That file is not
  changed.
- Instead, the players fit the feet where they draw the character
  (`feet::character`):
  - They take its node matrices as posed and placed.
  - They find its legs once from its model (`feet::Legs::of`, as for walkers).
  - On foot they fit them to its ground: the body goes down to the lower foot, the other leg
    bends at the knee. At most 0.45 m (`HERO_FEET_MOST`).
- Not done while it is knocked down, swimming (water over 0.3 m deep), driving or flying.
- Both players (WebGL2 and wgpu) do the same.
- Its footstep sounds still follow its moves as played.

## Measured

- The feet fit itself is the one measured in 63 (unit tests, 164 in all, all passing).
- In the browser (Chromium, WebGL2 player), on the empty field ("alan"), a hill 2.2 m high and
  9 m wide was built with its middle 4.5 m from where the character starts, so it stands on the
  hillside. The camera was turned to see it from the side.
- `64-karakterin-ayaklari.png`:
  - left: built with the fit turned off;
  - right: with it. Its knees bend and its feet stand on the hillside.
- The difference is small: the hill there is about 0.4 m up per metre, so about 0.1 m across
  its stance.
- Driving through a crowd in the town still runs with no errors.

## Not yet

- Walking, running and turning moves blended by speed (the next step).
- The wgpu player was built and checked, not run on screen.
