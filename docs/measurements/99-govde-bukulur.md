# 99. Physics for everything, step 3: the trunk bends (2026-12-19)

A thrown or fallen person was a rag doll only in the arms, legs and head (measurement 62): the
trunk stayed straight on the legs. Now it bends at the hips.

## What was added

- **The waist (`limp::Joints`):** found from the model alone. The trunk is the root's shape;
  it bends when it stands up (taller than wide or deep) and has legs: limbs reaching well under
  it. Everything but the legs bends with it, turning at the middle of the trunk's bottom (the
  hips). Its weight is straight over the hips, as high as the middle of the trunk, head and arms.
- **How it swings:** like the limbs (gravity, the body's jolts, the ground), done first, so the
  arms and head swing from where the trunk has bent them.
  - Unlike a limb, it holds itself up: 70 per s² standing, only 35 % of that while limp. That is
    a little more than gravity tips it over by, so a limp trunk sags when tipped and straightens
    up again by itself.
  - At most 1.1 rad (63°). The middle of its weight stays 0.18 m over the ground.
- **The neck:** a head turns on a stiff neck now (300 per s², 35 % while limp). Before, the
  bending trunk would tip it, and nothing held it up.
- The limb physics is one function (`Limp::swing`) for limbs, neck and waist.
- Horses, wolves, dogs and cats (long bodies) have no waist: they stay as before.

## Measured

Unit tests, 216 in all, all passing. The new one (`limp`, the same small body as before):

- It finds a waist; only the leg keeps out of it.
- Tipped 0.8 rad at the hips, the limp trunk sags: the head goes over 0.25 m lower. Never past
  1.1 rad. The leg's top stays exactly where it was.
- With the ground 0.3 m under the head, the head stays on it.
- Standing again (not limp), the trunk straightens up (under 0.05 rad).
- A body wider than it is tall has no waist.
- The first test still holds: standing, nothing moves more than 0.1 rad.

On the real police body (kımıltı `polis.kimilti`) the waist is found at the belt (0.85 m), its
weight at 1.44 m; the two thighs and two shins keep out of it. The horse and the dog have none.

In the browser (Chromium, WebGL2 player, "alan"): 20 walkers were sent by code to a spot 7 to
9 m ahead, and a thing next to them was blown up (`patlat`).

- `99-govde-bukulur.png`, left: in the air, the green body's trunk is bent at the hips over its
  legs; the others tumble with their arms and legs apart.
- Right: getting up, the pink body's trunk is folded forward over its legs.
- No errors in the console.

## Not yet

- The trunk is one piece: it bends at the hips, not along the back.
- Limbs and trunk still do not hit each other.
- The character (the player's own body) is not thrown.
