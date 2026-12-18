# 70. Effects, step 1: fire, smoke, explosions (2026-12-18)

The first part of roadmap item G.

## What was added

- **Puffs (`Debris::fire`, `smoke`, `explode`):** fire and smoke are puffs: boxes that rise, slow,
  grow and get smaller towards their end, so they fade. They are drawn with the bits of measurement
  60, as four more kinds, so neither player changed for them:
  - flame (glowing orange);
  - embers (glowing red);
  - thick smoke (dark grey);
  - thin smoke (light grey).
  - At most 200 puffs at once.
- **Fire:** 40 puffs a second at full strength. Two thirds are flames that live about half a
  second, some embers flying higher, the rest smoke rising over it.
- **Smoke:** thin grey to thick dark, 4 to 14 puffs a second.
- **An explosion:**
  - 34 balls of flame thrown out every way at 6 to 15 m/s, growing as they fly, gone within a
    second;
  - 12 embers;
  - 16 puffs of smoke rising after;
  - 14 bits of metal.
- **Hurt cars (`debris::burning`):** a car now adds up the hard knocks it takes (`Ride::damage`,
  the hits over 4 m/s); on its roof it counts as done for.
  - Hurt over 20: it smokes thin grey from its engine.
  - Over 60, or on its roof: it smokes thick for 4 s, then catches fire (engine first, then the
    whole car). It blows up 12 s after it began to burn.
  - With the character in it, it burns on but does not blow up till they get out.
  - Blown up, it is black, thrown up a little, can no longer be driven, and smoulders.
- **The blast (both players):**
  - People within 7 m are thrown away from it, harder the nearer (6 to 20 m/s, as a car's hit,
    measurement 59).
  - The character within 4.9 m on foot is knocked down.
  - Chasers within 60 m come to look.
  - It is heard as a crack, a long deep roar and crackling, from where it is (`Audio::boom`).
- The player logs `rr-boom <x> <z>`.

## Measured

Unit tests, 173 in all, all passing. The new ones:

- **Fire and smoke:**
  - A second of fire makes flames and smoke, and the smoke rises over 1.5 m.
  - Left alone, all of it is gone 5 s later.
  - An explosion makes over 20 flames and 14 bits of metal. Twenty more never go past 200 puffs.
- **A hurt car:**
  - Hurt 30, it only smokes thin.
  - Done for, with the character in it for 20 s, it burns but does not blow up.
  - Once out, it blows up once, black, and not again.

In the browser (Chromium, WebGL2 player, "mahalle"): the car was driven fast in a tight turn
till it rolled onto its roof (`rr-roll`, `rr-wreck`), then the character got out and stood by it.
`70-ates-duman-patlama.png`:

1. and 2. flames over the engine with smoke rising;
3. the explosion 12 s after it began to smoke (`rr-boom`): smoke, metal bits, the character thrown to
   the ground;
4. the car black and smouldering, the character up again.

No errors. The first try drew the smoke too thick and big, hiding the flames. It was made lighter
grey, smaller and thinner before the pictures.

## Not yet

- Nothing but cars burns or blows up: no barrels, no "patlat" in the rules yet.
- Fire does not spread or hurt.
