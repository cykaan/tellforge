# Measurement 19: bumping into people, music and action sounds (2026-12-17)

## The character among the crowd

Reported from playing: the player's character ran straight through walkers. Its own code pushes it
out of people only up to 4 m/s, and it runs at 5.3 m/s. Now (`rr_play::stumble`, apart from the
character's own code, which is untouched):

- after each of the character's steps it is put back out of every walker nearer than 0.8 m (where
  the ground allows): it cannot pass through anyone, and brushing past it slides round;
- running into someone (faster than 3.2 m/s in the last moments; a touch slows it, so its speed at
  the touch itself says little) knocks it down: it tips over its feet the way it was going (the
  model has no fall clip, so the whole body is turned about the feet), lies for 0.8 s, gets up, in
  1.65 s in all; meanwhile it takes no orders, and two thuds are heard. Walking into someone only
  stops it.
- In "Taş avı" a walker now catches the character within 0.85 m (it is kept 0.8 m away, so a touch
  is still a touch).

Tests: `the_character_cannot_pass_through_a_walker` (running at 5.3 m/s straight at someone it
never comes nearer than 0.8 m nor gets past; walking 0.4 m to one side it goes round),
`a_fall_goes_down_lies_and_gets_up`. Played in headless Chrome, running about "Kahraman": two falls
in 30 s (the walkers make way, so it takes running into one), the frames below.

![Falling and getting up](2026-12-17-bumps.jpg)

## Music

Quiet music made on the spot (`rr_audio::music`): a slow pad of chords (C, A minor, F, G by day;
A minor, F, C, G at night, sparser and longer notes) with soft plucked notes from the key over it,
an eighth note at 84 beats a minute, a chord a bar. In a game with a clock it goes a third faster
in the last 30 s. No files. `[sound] music = false` turns it off; `#...-quiet` in a page's address
too. Its level was halved after the first try, where it was as loud as the gem chime.

Test: `every_bar_starts_with_its_chord_and_plucks_fit_the_key`.

## Action sounds

The character's actions are heard by their names: a swing (savur and others) is a whoosh, a kick
(tekme) a whoosh and a hit, a roll (takla) a long whoosh and a landing; a greeting (selam) is quiet.
