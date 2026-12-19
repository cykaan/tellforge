# 108. Sound: footsteps by what is underfoot (2026-12-19)

Footsteps now sound of the ground they land on. Both players have it.

## What was added

- **What each patch of the map is** (`blaze::Land`, now `Floor` per 1.5 m patch, from the map
  alone):
  - grass (ground coloured as grass, green or dried);
  - bare earth (other ground);
  - road (asphalt that faces up);
  - stone (stone or plain parts that face up, under 3 m high);
  - none (off the map).
  A road or stone laid over ground wins. Walls and roof slopes are not underfoot. The fire's
  grass (measurement 106) is the same "grass".
- **What a step sounds of** (`sound::underfoot`, the same for walkers and the character):
  - built water (a pond, a river) first: wading;
  - then snow lying, over everything but roads, and over roads too when it snows hard
    (over half);
  - then the ground, with hard ground wet in the rain. Grass and earth stay as they are in the
    rain.
- **Each its own sound** (`rr_audio::Audio::step_on`, `Ground`, all made from noise and tones):
  - asphalt: a knock and a scuff (as before);
  - stone: a harder, brighter click;
  - grass: a soft swish, hardly a knock;
  - earth: a dull thud;
  - snow: a crunch of four tiny bursts;
  - wet: a knock with a splash;
  - water: a slosh and a splash.
- **Echo fixes** (measurement 107):
  - The map of where the sky is open is now loaded while playing too, so under a roof is a room
    for the character as well.
  - Only a roof with walls round at least half of it is a room: leaves overhead in the open are
    not.
  - The echo is worked out on the character's own ground, where water is no wall (standing in
    a pond had sounded like a stone hall).

## Measured

Unit tests, 233 in all, all passing. New:

- `blaze`: on the test field, a road, grass, and off the map, each as it is. Underfoot: grass,
  the road hard, the pond water, off the map hard. Rain wets the road and not the grass. Snow
  lies on the grass at 0.3, on the road only at 0.8. Wading beats snow.
- `sound`: leaves overhead in the open are not a room.

In the browser (Chromium, WebGL2 player, sound on), the character walking forward for 9 s, the
kinds of footsteps heard each second (`rr-steps`):

| where | heard |
| --- | --- |
| "alan" | grass |
| "alan", a pond built ahead, walked into | water; the echo stayed as the open field's (0.08, none) |
| "mahalle" | hard (asphalt) |
| "mahalle" in rain | wet |
| "mahalle" in heavy snow (0.8) | snow |
| "alan" in snow (0.4) | snow |

No errors in the console. A test cannot listen, so how they sound was not judged by ear.

## Not yet

- No wooden floors: the maps have none (no bridges or decks).
- Cars and the helicopter do not make a sound of the ground under them.
