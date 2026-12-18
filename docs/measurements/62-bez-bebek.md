# 62. Physics, step 5: limbs that hang limp (2026-12-18)

The last part of roadmap item C. A body thrown by a car (measurement 59) used to fly as one piece,
its walk playing fast so its arms and legs flailed. Now each limb swings on its own (`limp.rs`).

## What was added

- **Which parts are limbs (`Joints::of`)** comes from the model alone:
  - The root's children that carry triangles: arms, legs, the head.
  - Their children with a shape of their own: forearms, shins.
  - A child that is only its parent's shape (the parent has none, the child sits where it does
    and has nothing under it) belongs to the parent.
- **Where each turns** comes from its shape, not its node. Models often put every node at the
  same place: the walker model's thighs and shins all sit at its feet.
  - An arm or leg turns at the top of its shape (shoulder, hip, elbow, knee).
  - A part whose shape starts above the body's top (a head) turns at its bottom.
- **How each swings (`Limp::step`):** a pendulum from that point, every frame, on top of the
  body's pose.
  - Gravity pulls the middle of its weight down.
  - The point it hangs from being jolted (the hit, the landing, the bounce) pushes it the other
    way, so limbs trail and fling.
  - Swings die away (2.5 per second).
  - A limb bends at most 1.5 radians from its pose, a forearm or shin 1.7, a head 0.5; past
    that it stops.
  - A limb's middle reaching 0.1 m over the ground is pushed back up and rubs to a stop, so it
    lies on the ground, not in it.
- **When:**
  - Fully limp while the body flies, bounces and lies.
  - Back to its pose over the 0.7 s it gets up (`Stumble::limp`).
  - The walk no longer plays fast in the air.
  - The same goes for bodies of their own (zombies, police, animals).
- `Rig::parents` gives the node tree to the players' code.

This is a rag doll for the limbs on a body that moves as one. The trunk itself still flies and
turns as measurement 59 has it, not as a rag doll part.

## Measured

Unit tests, 162 in all, all passing. The new one (`limp`) uses a small body: trunk, head, arm
with forearm, leg.

- It finds 4 limbs. Each turns at its top, the head at its bottom, with the limits above.
- Standing still, arms and legs already hang: they move under 0.1 rad.
- Laid on its back, the arm (sticking up and out) falls more than 0.2 m and never bends past
  its limit. With the ground just under it, the hand stays on top of the ground.
- The body jolted sideways: the leg trails behind by over 5 cm.
- Not limp: the pose is left exactly as it was.

On the real walker model the head, both arms (bending at the elbow) and both legs (bending at the
knee) are found, turning at the shoulders, hips and neck.

In the browser (Chromium, WebGL2 player, "mahalle" map):

- Driving through a crowd of chasers still works, hits logged and no errors.
- To see the limbs, a test-only build (not kept) threw whoever the pistol hit as a 7.5 m/s car
  would.
- `62-bez-bebek.png`: the body landed and lying. One leg is bent up at the knee, the other leg
  and an arm lie apart, each its own way. Then it gets up.

## Not yet

- The trunk is not a rag doll part of its own. Limbs do not hit each other or the trunk.
- The character (the player's own body) is not thrown.
- The wgpu player has the same code (it is shared); it was not run on screen.
