# Measurement 15: walkers walk the way they face (2026-12-17)

Reported from playing: walkers' legs walked straight ahead while they went sideways, sometimes
they seemed to jump, and they paid no attention to the player's character.

## What was wrong

- **The way the walker faces was guessed wrong.** It was taken from where the animation's root
  goes in its first quarter second. The walker's clip ("kimilti", 12 s) walks a diamond-shaped path,
  and its first quarter second is a corner: there the root sweeps round, 150–170° off the body,
  against about 100–110° on the straight parts. So the walkers were turned about 70° off the way
  they went: legs stepping forward, body going sideways.
- **They went faster than their legs.** The speed was the clip's path length over its length in
  time (3.3 m/s), which counts the sweeps round the corners; the legs carry the body 1.39 m/s. Feet
  slid 2.4 times as fast as they stepped.
- **Legs kept time, not distance.** A walker slowed down or stopped by others still stepped at full
  speed (walking on the spot, sliding when pushed).
- **A late frame made them jump.** A step could be up to 0.25 s of walking: on a phone that hitches,
  0.8 m at once.
- **The player's character was not in the crowd's sums**: walkers steered round each other but
  walked straight into (and through) the character.

## What changed

- `rr_play::stride`: from a walk clip, the way the model faces and how fast its legs carry it,
  measured on the foot on the ground (it goes back under the body as fast as the body goes
  forward), in the body's own terms, so corners in the clip's path do not count. On the walker:
  +90° (exactly the way its legs face) and 1.39 m/s.
- Walkers walk at that speed (the factory's `speed` is now the legs' speed), and each walker's legs
  go on as far as it walked: slower when it slows, still when it stands.
- A step is at most 0.1 s of walking; a slow frame slows them for a moment.
- `Crowd::guests`: walkers make way for the player's character the way they do for each other,
  with a wider berth (1.2 m), looking 3 s ahead at how it moves; they are pushed off it only within
  0.6 m, so someone who runs into a walker still touches it (in "Taş avı" that still costs a life).

## Measured

On the test town, 30 s at 60 frames a second (`walkers_move_the_way_they_face`):

| | jumps (a frame's move more than twice a walking step) | sideways (over 40° off the way it faces, while walking) | biggest move in a frame |
| --- | ---: | ---: | ---: |
| 50 walkers, before | 0 | 1.7% | 0.06 m |
| 50 walkers, after | 0 | 0.5% | 0.02 m |
| 300 walkers 4 m apart, before | 0 | 2.2% | 0.07 m |
| 300 walkers 4 m apart, after | 0 | 1.1% | 0.03 m |

These count only the crowd's own sums; the 70° turn of the body came on top of them in the player,
and is gone. Footsteps: 2.05 a second per walker, all on the ground.

Tests: `the_walker_faces_where_its_legs_carry_it`, `walkers_move_the_way_they_face`,
`walkers_make_way_for_a_guest` (three walkers pass someone standing in their way, never nearer
than 0.8 m; without looking ahead they would brush past).

## The camera that follows a walker (same day)

The near camera followed the first walker from 9 m behind and 5 m up, whatever was there, and so
now and then from inside a tree. Now (`rr_play::Follow`) it looks along the ground behind the
walker and stays in front of the first cell with leaves or a roof overhead (or no ground: a wall),
low and close when it has to (at most 1.5 m behind, 2.1 m up), and eases back out when there is
room again. It uses the factory's open-sky map, which every game with walkers now carries (before,
only games with a player's character). Test: `the_follow_camera_comes_in_under_trees_and_out_again`;
in a 15 s recording of the street-level view it did not go into a tree.
