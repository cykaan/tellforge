# Measurement 18: far walkers drawn plainly (2026-12-17)

The ninth item of "what Unreal and Unity have that Rustreal has not": detail that goes down with
distance. A walker is 1068 triangles, and its round head alone is 960 of them. Walkers more than
60 m from the camera are now drawn plainly: each part is the box round it, in its average colour,
moving as the part moves (`rr_play::plain`), so 120 triangles a walker. They cast no shadow either
(at that distance a walker's shadow is a few pixels). Walkers nearer than 60 m are drawn in full as
before. Both groups use the same matrices, one draw per part for each group.

Seen from over the town the two are the same to the eye (left before, right after):

![Before and after, from far](2026-12-17-far-walkers.png)

Test: `a_part_drawn_plainly_is_its_box_in_its_colour`.

## Frames per second

Headless Chrome drawing on the CPU (SwiftShader), mahalle, without smooth edges:

| | before | after |
| --- | ---: | ---: |
| WebGL2, 400 walkers, far | 7.3 | 12.1 |
| WebGL2, 1000 walkers, far | 6.8 | 11.5 |
| WebGL2, 400 walkers, street level | 12.3 | 14.2 |
| wgpu, 400 walkers, far | 5.7 | 9.8 |
