# 71. Effects, step 2: barrels that blow up, and "patlat" in the rules (2026-12-18)

The second part of roadmap item G.

## What was added

- **A barrel (editor piece 9, `built::Kind::Barrel`):** red with dark bands and a yellow lid, a
  metre high, 0.8 m across. In the editor it is one tap ("🛢 Varil"), like a tree or a rock. It
  stands in the way of walkers, the character and cars.
- **What sets it off (`barrels.rs`):**
  - a shot that passes through it (the first barrel along the shot; a person in front of it takes
    the shot instead);
  - a car against it moving at 2 m/s or more, the character's car or any other;
  - another explosion within 4.2 m (60% of a blast's 7 m reach).
  - Each lights a short fuse (shot 0.05 s, car 0.1 s, blast 0.3 s plus 0.04 s a metre), so a row
    of barrels goes up one after another, not all at once.
- **A barrel going up:** it is gone from the map and its ground can be walked on again, 18 bits
  of metal fly up, and an explosion (a little smaller than a car's) goes off where it stood, with
  everything an explosion does (measurement 70): people thrown, the character knocked down
  within 4.9 m, chasers coming to look, the sound.
- **Any explosion now also:**
  - lights the barrels near it;
  - sets cars within 4.2 m on fire (they burn and blow up in turn, as in measurement 70); cars
    farther, up to 7 m, are hurt a little.
- **"patlat" in the rules (`Do::Explode`):** `patlat X`, `explode X`, `blow X`, `підірвати X`.
  The thing goes away and an explosion goes off where it was, once. Told in words: "Anahtarı
  alınca kapı patlasın" / "When I take the key the door explodes" give `patlat kapı`, and the
  summary says "kapı patlar".
- Both players (WebGL2 and wgpu) do the same; the explosion code they had is now one function
  in each (`blast`), used by cars, barrels and the rules. They log `rr-barrel <x> <z>`.

## Measured

Unit tests, 177 in all, all passing. The new ones:

- **A shot** from (0, 0) to (20, 0) finds the nearest of three barrels in its way; short of it or
  2 m to the side, none.
- **A chain:** of barrels at 0, 2, 4 and 30 m, the first one shot sets off the next two, each
  later than the one before; the one 30 m away stays.
- **The rules:** "patlat varil" after the key is taken gives one explosion where the barrel
  stood, hides it, and gives no second one; a rule naming a thing that does not exist is an error;
  Ukrainian "підірвати" reads the same.
- **In words:** Turkish and English sentences give `patlat kapı`.

In the browser (Chromium, "mahalle"), `71-patlayan-variller.png`:

1. 12 barrels in a ring 6 m round the character;
2. shot once: the first barrel goes up, flames and smoke, a parked car nearby thrown;
3. all 12 gone one after another (12 `rr-barrel` in about 4 s), metal bits on the ground; the
   character, 6 m off, stays on its feet;
4. driving into a ring of barrels: they go up in front of the car;
5. a rule `after 3 => patlat kutu; söyle Bum!`: "Bum!" and the explosion 3 s in;
6. the editor: four barrels placed with the new "Varil" button.

The same ring test on the wgpu player gave the same 12 `rr-barrel` lines.
