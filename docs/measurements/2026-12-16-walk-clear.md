# Measurement 5: walkers kept clear of buildings (2026-12-16)

Walkers used to stand on a fixed grid, whatever was there. On the test town 52 of the first 100
grid places had a walk that went into a building, under a tree or under a roof.

Now the factory decides where walkers go, once, while it builds the game: it takes the walker's
walk (where its root node goes during the animation), and tries it at grid places around the map's
centre, `spacing` metres apart. A place is kept only if a person-sized upright capsule (0.45 m
radius, 1.9 m tall, feet 0.25 m up so the ground does not count) touches nothing along the whole
walk, checked every half metre, and has open sky above every point (so a walk inside a building,
which never touches a wall, is refused too). The places go into `game.js`; the players just use
them, so they need no physics for this and stay as small as before.

Test town, spacing 16 m: 455 clear places (enough for the page's 400-walker button), found in
about 0.1 s. Picture: `2026-12-16-walk-clear.png`, 400 walkers: none in a building, the park or the
mosque.

Walkers never bump into each other either: they all walk the same steps at the same moment, so two
walkers always stay as far apart as their places are.

Not yet: hills (places assume the ground is at height 0, which is what Fl0wers gives without
elevation data) and walkers that choose their own way.
