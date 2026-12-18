# 93. All of kımıltı's motion, step 1: things that move (2026-12-19)

The first part of roadmap item L2. Until now a look made in kımıltı was baked standing, as at its
first moment, and drawn still. Whatever kımıltı moved in it stayed still in the game: turning
(`döndür`), moving (`git`), growing (`ölçekle`), paths (`yol`) and hinges.

## What was added

- **The factory:** a look whose model has clips is kept whole as well, with its nodes and clips
  (`look-N.rra`, the same format as the walking bodies). The game's settings list which looks
  move (`moving`). The still bake (`look-N.bin`) stays, for where it is solid and how far it
  reaches.
- **`rr_play::Moving`:** bakes such a model again for any moment:
  - with the same corners in the same order as the still bake;
  - playing its show, or else its first clip;
  - round and round if the clip loops (`döngü`), else staying at its end, so a door opened stays
    open.
- **Both players (WebGL and wgpu):** each frame, every moving look's clip goes on and its corners
  are sent to the graphics card again. It is drawn wherever its things stand, as before.
- **People of the game keep still.** A body made in kımıltı may walk a round of its own, and
  someone to talk to should stand where they are met. So a look used by a person (`person`)
  stays still.
- **The mill moves** (`games/things/degirmen.kimilti`): the same shapes as before, with its sails
  turning about the hub, once every 6 seconds:

  ```text
  klip don, döngü
  süre 6
  kanatlar: döndür y 360, 0..6, tekrar, menteşe=(0,-1.5,4.6)
  ```

  The four "anlat" games use it.

## Limits

- What moves is not yet solid where it moves to: the still bake decides where one cannot walk
  (next step).
- A look's motion plays from the start of the game; code cannot start or stop it yet.

## Measured

Unit tests, 205 in all, all passing. The new one checks a blade turning about y:

- the same corners as the still bake at its start;
- its tip from +x to −z after a quarter of the clip;
- the same pose one round later;
- a clip that does not loop staying at its end.

In the browser (Chromium), a mill 30 m ahead and a villager (a person) 6 m ahead, three frames a
second apart (`93-hareketli-nesne.png`: WebGL in "alan" above, wgpu in "mahalle" below):

- **The sails** stood at another angle in each frame. Around the mill, 1608 and 1719 pixels
  changed in WebGL, and 1174 and 707 in wgpu, where a tree hides half of it.
- **The villager**, whose body walks a round in kımıltı, stood still where he is met.
- No errors in the console.
- The "alan" game now has 8 looks with clips: the mill, and 7 people's bodies, which keep still
  as people.
