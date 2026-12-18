# 72. Ready-made content, step 1: 20 more things and places, 5 bodies (2026-12-18)

The first part of roadmap item H.

## What was added

- **10 things to take** (models in `games/things`, made in Sculta-TR):
  - fener (lantern, glowing);
  - yüzük (ring with a red stone);
  - taç (crown);
  - pusula (compass);
  - kalkan (shield);
  - çekiç (hammer);
  - bilet (ticket);
  - tılsım (blue evil-eye amulet);
  - madalya (medal on a ribbon);
  - kupa (trophy).
- **10 places to reach:**
  - mağara (cave);
  - kuyu (well with a roof and bucket);
  - çiftlik (red barn with a hay bale);
  - fabrika (factory with a chimney);
  - hastane (hospital with a red cross);
  - okul (school with a clock tower and flag);
  - değirmen (windmill);
  - saray (palace with a golden dome and two minarets);
  - mezarlık (graveyard with an iron fence);
  - çadır (striped tent).
- **Bodies of their own** for the people to talk to that until now walked as plain walkers
  (`games/bodies`, kımıltı):
  - satıcı (striped shirt, apron, fez, moustache);
  - büyücü (purple robe, pointed hat with a star, white beard);
  - köylü (cap, brown waistcoat);
  - doktor (white coat, stethoscope);
  - yaşlı (white hair and moustache, glasses, grey cardigan).
- **Words:** each new thing is known when told:
  - in Turkish, with its endings ("tacı", "çekici", "yüzüğü", "çiftliğe");
  - in English ("crown", "cave", "trophy", ...);
  - in Ukrainian ("корону", "печери", ...).
  - Its name is said back in the chosen language.
  - "kılıç" (sword) and "harita" (map) were left out: "kılıç" already means the character's
    sword, and "harita" would be read in "haritada" (on the map).
- **The editor:** the new things are in its "+ Eşya" and "+ Yer" lists, with their own icons.
- All four "anlat" games carry the new models; each is 0.2 to 0.3 MB bigger.

## Measured

Unit tests, 178 in all, all passing. The new one:

- "Tacı alınca mağara açılsın. Mağaraya varınca kazanayım." gives the rules `aldı taç => göster
  mağara` and `ulaştı mağara`.
- "Çekici ve yüzüğü bulunca değirmene git, çiftliğe varınca kazan." names all four things.
- The same story told in English and in Ukrainian finds the crown and the cave.
- The names are said back in English and Ukrainian.

In the browser (Chromium, "mahalle"), `72-hazir-icerik.png`:

- top, the 10 things and the 10 places as Sculta-TR draws them;
- middle, the five new bodies (next to the police body for comparison);
- bottom, a game with all of them placed round the character:
  - the things on the ground in a ring;
  - the five people standing in their own bodies;
  - the places farther off.
