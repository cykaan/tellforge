# Measurement 28: crowds that differ, game controllers, pausing (2026-12-17)

Three things every engine has and Rustreal did not.

## Walkers that do not all look the same

Every walker was the same orange-shirted robot. Now each walker gets its own look, worked out from
its number, so it is the same every time:

- **its shirt colour**: one of 8 turns round the colour wheel (orange, red, green, teal, blue,
  violet, pink...). Only strong colours change; the grey skin stays.
- **how dark its trousers are**: black, or one of three lighter shades
- **its size**: 0.93 to 1.07

The colours ride in the bottom row of each walker's matrix, which is always 0 0 0 1 otherwise. So
they cost nothing more to send, and both players' shaders take them out (`recolour`). The size is
part of the matrix itself. The map, the character, gems and cars carry 0 0 there and look as
before. A test checks the looks are the same each time, all 8 colours are used, the sizes stay in
range and the colours reach the drawn matrix.

![The WebGL2 and wgpu players, same colours](2026-12-17-variety.png)

## Game controllers

The page now reads a game controller (Xbox, PlayStation and the like, also paired with a phone),
through the browser's own Gamepad API:

- left stick: walk; pushed all the way, or a shoulder or trigger button: run
- right stick: turn the camera
- A B X Y: the four actions
- Start: pause

Tested with a stand-in controller: the left stick pushed ahead gave the input "ahead, running",
and letting go stopped it.

## Pausing

In a game with a character there is now a "Dur" button (and Esc, P, or Start on a controller).
The game also pauses by itself when the page is hidden, for example another app or a locked
phone. While paused, time stands still for everything: the crowd, cars, the clock, chasers, falls.
Orders are not taken. The players read `window.RR_PAUSE`.

Tested: running, the Taş avı clock went 2.0 s in 2 s. Paused with P, it went 0.0 s in 2 s with the
veil shown. Going on with the button, 2.1 s in 2 s. Start on the stand-in controller paused and
went on again.

![Paused](2026-12-17-pause.png)
