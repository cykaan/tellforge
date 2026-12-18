# 60. Physics, step 3: things that break (2026-12-18)

Things now break when the car the character drives runs into them, and their bits fly about.

## What was added

- **Bits (`debris.rs`):** a bit is a small box thrown out from where something broke.
  - It flies and spins.
  - On the ground it bounces (30% of its fall), slides with friction and settles flat.
  - It lies 10 s, then sinks into the ground over 2 s and is gone.
  - At most 240 bits are about at once; new ones replace the oldest.
  - Kinds (colours): dark metal, glass, a lamp's glowing head, and the four car paints. Each kind
    is drawn as copies of one box, in both players.
- **Street lamps (`Lamps::run_into`):** the driven car going faster than 1.5 m/s knocks over every
  lamp its body touches.
  - The lamp falls the way the car goes, faster and faster, flat in 0.9 s, with a small bounce.
  - It gives no more light at night.
  - Its glass (12 bits) and glowing head (4) shatter from 4.2 m up, and 3 bits of its post fly.
  - The car loses 30% of its speed for each lamp.
- **Car crashes (`debris::car_breaks`):** running into something faster than 7 m/s, or starting
  to roll over, sheds bits of the car's own paint (4 to 14, more the harder) and glass from its
  front, or from its middle when it rolls.
- **Sound:** a crunch and glass tinkling down (`Audio::smash`). The player logs
  `rr-smash <lamps> <crash>` for tests.

## Measured

Unit tests (158 in all, all passing):

- `debris`:
  - 20 bits thrown along +x come to rest on the ground within 5 s, ahead of where they broke.
  - 13 s later they are gone.
  - There are never more than 240.
  - The paint kinds match the car colours.
- `debris`, a car and a lamp:
  - A car at 12 m/s knocks over the lamp at its front, slows to 8.4 m/s, and the lamp sheds 12
    glass, 4 head and 3 metal bits.
  - A 12 m/s crash sheds 9 bits of its (blue) paint. A 3 m/s bump sheds nothing.
- `lamps`:
  - A slow car knocks over nothing.
  - A fast one knocks over the lamp it touches, once. The lamp lies flat the way the car went
    within 1.5 s, and the far lamp is untouched.
  - The fallen lamp no longer lights.

In the browser (Chromium, WebGL2 player, "mahalle" map): a row of 26 lamps 1.6 m apart was set
across the car's way, and the car driven through it at full speed. `60-kirilan-seyler.png`:

1. before;
2. the lamp hit falling over the car, glass bits in the air (`rr-smash 1 0`);
3. glass lying scattered on the road behind;
4. the car against the edge of the ground at 22 m/s (`rr-smash 0 1`), its red paint bits
   around it.

## Not yet

- Walls built in the editor do not break: the car bounces off them. Breaking one means also
  opening the walkers' way through it, which the engine does not yet do for pieces taken away.
- The wgpu player has the same code; it builds and passes its checks but was not run on screen.
