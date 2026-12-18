# 63. Animation, step 1: standing still and feet on slopes (2026-12-18)

The first part of roadmap item D.

## What was added

- **Easing into standing (`Rig::pose_still`):** a walker's walk only played as far as it walked,
  so one who stopped froze mid-stride.
  - Each walker now has how much it walks (`going`, 0 to 1). It goes towards 1 while the walker
    covers more than a quarter of its walking speed, towards 0 otherwise, over about 0.2 s.
  - Its pose is taken that far back to the model's rest pose. One who stops eases into standing
    straight, and one who starts eases back into its stride.
  - The same goes for bodies of their own (zombies, police, animals).
- **Feet on slopes (`feet.rs`):** a walk made on flat ground, played on a slope, leaves the uphill
  foot in the ground and the downhill one in the air.
  - **Which nodes are legs** comes from the model alone: the root's children whose shape reaches
    the feet, each with one shin below.
  - **Where they bend** comes from the shapes: the hip at the top of the thigh, the knee at the
    top of the shin, the foot at its bottom. The walker model puts all those nodes at its feet.
  - **The fit:** the ground is looked up under each foot. The whole body goes down as far as the
    lowest foot's ground (at most 0.45 m).
  - Each other leg is bent: the hip stays, the thigh turns so the knee goes forward, the shin
    turns so the foot lands on its ground. The bones keep their length.
  - A foot lifted in a step stays lifted by as much over its ground.
  - Not done while a walker is knocked down or thrown (then its limbs hang limp, measurement 62).
- `Rig::parents` and `Rig::pose_still` are new in `rr-anim`.

## Measured

Unit tests, 164 in all, all passing. The new ones:

- `rr-anim`: posed halfway into a lift, then a quarter, then none, as `still` goes 0, 0.5, 1.
- `feet`, on a small body with two legs and an arm (all nodes at the feet, as in real models):
  - Both legs are found, the arm (no knee) is not.
  - On flat ground nothing changes.
  - On a slope rising 0.4 m per metre, the body goes down 0.048 m and both feet are within 1 cm
    of their ground. The thigh keeps its 0.45 m. The knee goes forward (+z, the way it faces).
  - However steep, the body goes down at most what it is allowed.
- On the real walker model both legs are found: hip 0.85 m, knee 0.40 m, foot at 0.

In the browser (Chromium, WebGL2 player), a hill 2.2 m high was built in the editor in front of
the character on the empty field ("alan") with 60 walkers. `63-ayaklar-yerde.png` shows the same
moment without the fit (above, built with it turned off) and with it (below). The walker on the
slope stands lower, its uphill leg bent and its feet on the hillside. The difference is small at
that distance.

The town map ("mahalle") with a hill was also run: walkers walk as before, no errors.

## Not yet

- The character's own feet: its moves are played in code another session owns (`hero.rs`), not
  changed here.
- Running and walking moves blended by speed: the walker model has one move only.
- Feet on steps are fitted the same way, but steps on the maps are mostly kerbs a few
  centimetres high.
