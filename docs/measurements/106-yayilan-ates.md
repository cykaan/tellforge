# 106. Effects: fire that spreads, and chimneys that smoke (2026-12-19)

A blast now sets the grass round it on fire, and the fire spreads. Wooden things built in the
editor burn away, and built houses burn. Houses have chimneys that smoke a little. Both players
have it (the code is shared, `rr_play::blaze`).

## What was added

- **Where grass is** (`blaze::Land`): worked out once from the map, in patches of 1.5 m. Grass
  is the map's ground (`material::GROUND`) coloured as grass, green or dried: greener than it is
  blue. Snow, stone and paving are not grass. Roads stop the fire.
  - "alan": 71 289 patches; "mahalle" (autumn): 72 960; "tepe": 205 758.
- **The fire** (`blaze::Blaze`):
  - A blast sets every patch of grass within 3 m on fire.
  - A burning patch burns 5 to 9 s. Each second it has a 45 % chance of setting a neighbouring
    patch alight, then it is burnt and never burns again.
  - At most 150 patches burn at once, and 900 in all, so a fire never eats the whole map.
  - Rain makes it burn out up to 4 times sooner and spread less. A downpour (over 80 %) stops
    it spreading and puts out what burns on built things.
- **Built things** (`blaze::burns`):
  - Benches, stalls and fences within 1.8 m of a burning patch catch fire, burn 10 s and are
    gone. The ground under them opens again.
  - Their going is kept in a save (`broke burnt x z`) and done again on loading, as broken walls
    and barrels are (measurement 105).
  - A built house catches along its walls, burns 30 s with flames on its roof, then smokes black
    for a minute. It stays standing.
- **Drawn** with the flames and smoke cars already had. The 10 patches nearest the camera
  flame, and each fire and smoke now gets its own share of puffs (before, they took turns from
  one count).
- **Chimneys** (`blaze::chimneys`, `house_chimney`): one at the top of each 14 m patch of
  pitched roof on the map ("mahalle" 98, "tepe" 69), and one near the end of each built house's
  roof. Each is drawn as a brick stack, 0.5 × 1.2 m. The 6 nearest the camera (within 90 m)
  give off a thin grey smoke.

## Measured

Unit tests, 230 in all, all passing. New (`blaze`), on a 60 m field of green ground with a
6 m grey road across it and a house with a pitched roof:

- The field is grass and the road is not. A blast lights more than 5 patches. Over 60 s it
  spreads to more than 40, never past the road, never more than 150 at once. It burns out where
  it began, and lighting there again lights nothing.
- In rain, less burns than dry; in a downpour, less again and under 20 patches.
- A bench by the fire burns away (only that one; one across the road does not); a house next to
  it catches. In a downpour nothing built burns away.
- One chimney at the house's roof top; a built house has one above its roof, a bench none.
- `save`: `broke burnt` lines kept and read back.

In the browser (Chromium, WebGL2 player, "alan"), a bench, a fence and a one-floor house near
a blast set off by code:

- `rr-boom 0.0 10.0 fire=13`. The fire spread over the grass towards the character, the house
  caught, and the bench and the fence burnt away (`rr-burnt 3.0 10.0`, `rr-burnt -2.0 13.0`).
  Saved: `broke burnt 3 10`, `broke burnt -2 13`. `106-yayilan-ates.png`, first three: 2, 10
  and 26 s after the blast.
- The same in a downpour: it lit 13 patches, but nothing built burnt away and the fire went
  out.
- The save's two `broke burnt` lines loaded into a fresh start of the game: built pieces 3 → 1,
  `rr-again burnt true` twice.
- A built house of 3 m: its chimney on the roof with thin smoke rising (last picture).
- No errors in the console. The wgpu player has the same code; it was checked but not run here.

## Not yet

- Burnt ground is not drawn darker.
- The fire does not hurt the character, nor frighten the walkers.
- The map's own houses do not catch fire; only houses built in the editor do.
- Cars set alight by a fire only by its blasts.
