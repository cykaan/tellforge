# 107. Sound: echo in streets and rooms, walkers' voices (2026-12-19)

The sound now changes with the place: little echo in an open field, a clear echo off the walls in
a street between houses, a room's ring under a roof. Walkers near the ears say things now and
then, each in a voice of its own. Both players have it.

## What was added

- **How a place echoes** (`rr_play::sound::echo_at`). Round the ears, 16 ways out to 40 m, it
  looks for ground that cannot be walked on (a house, a wall); the end of the map is open.
  - **Reverb:** 0.08 in the open, up to 0.38 when walls stand all round.
  - **Echo:** none until about a quarter of the ways are closed, then up to 0.45. It comes back
    after the time to the walls and back at 343 m/s (30 to 250 ms).
  - **Under a roof** (where the map says the sky is closed; known when the camera follows a
    walker): a room, reverb 0.55, a short echo.
- **The sound of the place** (`rr_audio::Audio::echo`). Everything heard also goes through:
  - a reverb: 1.6 s of noise dying away, made on the spot, no file;
  - an echo: a delay fed back at 30 % through a soft filter, so each repeat is darker.
  - Their levels and the delay glide over half a second as the ears move. They are worked out
    four times a second.
- **Walkers' voices** (`rr_audio::Chatter`, `Say`, `voice_of`):
  - Every 1.2 to 3.5 s, one of the walkers within 18 m of the ears (not one lying down) hums,
    laughs, coughs, whistles a few notes or calls "hey!".
  - Each walker has its own voice, from low (0.75) to a child's (1.5), the same every time.
  - A walker within 40 m going down (knocked over, thrown) cries out.
  - All made from tones and noise, like the other sounds.

## Measured

Unit tests, 232 in all, all passing (the factory's timing test included). New:

- `sound`: on a 60 m open field, no echo. In a 10 m street between houses, more reverb and an
  echo over 0.1, coming back in 25 to 60 ms. Under a roof, more reverb still. With the sky open
  everywhere, the same as not knowing.
- `rr-audio`: in a minute, 17 to 50 things said, only by the walkers within 18 m, every everyday
  kind at least once and no "oof". With no one near, nothing. Voices differ (from 0.75 to 1.5,
  spread over more than 0.4) and stay the same for each walker.

In the browser (Chromium, WebGL2 player, sound on after a tap):

- "alan", an open field with 30 walkers: reverb 0.08, echo 0, and walkers said something about
  once every two seconds (`said=` in `rr-sound`).
- "mahalle", in a street with 40 walkers: reverb 0.25, echo 0.37, coming back after 121 ms.
- The audio context running, the page's master out about 0.011 loud (RMS) in both, and no errors
  in the console. A test cannot listen, so how it sounds was not judged by ear.
- The wgpu player has the same code; it was checked but not run here.

## Not yet

- When the character is played (not watched), the player does not have the map of where the
  sky is open, so it hears no room under a roof; streets and fields still echo.
- Footsteps sound the same on every ground.
