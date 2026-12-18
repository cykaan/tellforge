# 73. Ready-made content, step 2: skeleton, knight, pirate, ninja (2026-12-18)

The second part of roadmap item H.

## What was added

Four new figures. Each comes twice, from one description (so the two always look alike):

- a **walking body for chasers** (`games/bodies`, like the zombie's);
- a **character to play** (`games/karakterler`), built like the hero, with the same moves:
  stand, walk, run, swing, kick, roll, wave, shoot.

The four:

- **İskelet:** a body of bone, ribs, dark eye sockets and teeth, a bone for a club.
- **Şövalye:** silver armour, a helmet with a slit, a red plume and cape, a gold crest, a sword
  and a red shield.
- **Korsan:**
  - red shirt and blue sash, a black tricorn hat with a white mark;
  - an eye patch and a brown beard;
  - a cutlass and a pistol.
- **Ninja:** all in black, a red sash and headband, only the eyes showing, a sword (and a
  scabbard on the back).

Told on the "anlat" page:

- **As chasers:** "6 iskelet kovalasın", "skeletons chase me", "пірати женуться".
- **As the one played:** "şövalye olarak oynayayım", "play as a knight", "граю за ніндзя".
- **Both at once:** "şövalye olarak oynayayım, 4 korsan kovalasın". A figure followed by
  "olarak" / "olayım" is the one played, not a chaser; the chasers are what else is said.
- The summary says what they look like and, for the one played, that it swings, kicks, rolls
  and shoots.
- The "robot" was left out: in these games "robot" already means the people walking about.

Elsewhere:

- The page's character menu and the factory (`chaser_look`, `[bodies]`) know the four.
- The help text for the AI and the person was updated.
- Each "anlat" game is about 0.4 MB bigger (1.7 to 2.0 MB).

## Measured

Unit tests, 179 in all, all passing. The new one:

- "gece 6 iskelet kovalasın" gives 6 skeleton chasers.
- "şövalye olarak oynayayım, 4 korsan kovalasın" plays the knight with 4 pirates chasing.
- "ninja olarak oyna" plays the ninja with no chasers.
- The same in English (knight and skeletons) and in Ukrainian (ninja and pirates).
- Each figure has a chaser look.

In the browser (Chromium, "mahalle"), `73-yeni-figurler.png`:

- top, the four as Sculta-TR draws them;
- below, four games, with the camera turned in the right column:
  1. the knight played, pirates chasing;
  2. the ninja played, skeletons chasing;
  3. the pirate played, ninjas chasing;
  4. the skeleton played, knights chasing.

  Each chaser walks in its own body with the "!" over it.
