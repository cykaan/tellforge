# 69. Sound, step 1: engine, calls, sounds from where they happen, muffled through walls (2026-12-18)

## What was there already

Roadmap item F asked for "sound that comes from where its source is, music". Both were in
`rr-audio` before this list was made:

- Footsteps and bumps are placed (`PannerNode`, louder near the camera, from their side).
- The place has its sound: wind, a town's hum, rain.
- Music is made on the spot (pads and plucks; day in C major, night in A minor, faster when
  hunted).

What was missing was in the newer parts.

## What was added

- **The engine (`Audio::engine`, `engine_tone`):** while the character drives, a saw and a square
  tone go through a filter.
  - Idling it is low (38 Hz) and quiet.
  - With gas and speed it climbs, through gears: the pitch rises within each 8 m/s and drops
    back at the change.
  - It gets louder as the car goes faster and is pushed harder.
  - Out of the car, or on its roof, it dies away.
- **From where they happen:** these were heard from nowhere in particular; now each comes from its
  place:
  - a crash, a lamp breaking, a wall broken through (`Audio::smash(at, …)`);
  - tyres squealing (`Audio::screech(at, …)`).
- **Chasers call out (`Audio::cry`, `Walkers::alerts`):** when a chaser's alertness rises (see
  measurement 68), it calls from where it is:
  - a sharp rising "hey!" when it sees the character;
  - a low "hm?" in two notes when it comes to look.
  - The voices are a saw through a soft filter, a little different each time.
- **Muffled through walls:** a chaser's call from where the character cannot see (a house or a
  wall in between, `NavGrid::sees`) goes through a 650 Hz low-pass at 45% loudness.
- **A shot no longer hits through walls:** the pistol only hits someone the character can see.
  Its streak stops at the first wall (`NavGrid::sight_to`).
- For tests the players log `rr-cry <alert> <muffled>`.

## Measured

Unit tests, 171 in all, all passing. New and extended:

- `rr-audio`: the engine is louder and higher with gas, its pitch drops at a gear change and
  climbs on, it is louder fast than slow, and silent off.
- `rr-nav` (an existing test, extended): one sees up to a house's side, and all the way where nothing is in between.

In the browser (Chromium, WebGL2 player, "mahalle"), an analyser on the game's master output
(`RR_MASTER`), averaged over 1.5 s:

| Moment | Loudness (RMS) | Strongest tone 25–300 Hz |
| --- | --- | --- |
| on foot (the town's hum, music) | 0.013 | — |
| in the car, idling | 0.032 | 75 Hz |
| full gas, speeding up | 0.052 | 75 Hz |
| faster | 0.063 | 199 Hz |
| out again | 0.014 | — |

On the empty field with 4 chasers:

- **Behind a wall 1.5 m high:** the shot hit no one (`rr-shot 0`; before this step it hit one
  through the wall). All 4 came to look, each calling `rr-cry 1 1` ("hm?", muffled).
- **On open ground:** 4 calls `rr-cry 2 0` ("hey!", clear), and one `1 0`.

No errors.

## Not yet

- No echo in streets or rooms.
- Walkers other than chasers make no sounds of their own.
