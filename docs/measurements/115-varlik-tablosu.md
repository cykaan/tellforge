# 115. Beings by name with no AI model, in three languages (2026-12-19)

Kaan asked that writing a name ("dinozor") should make that character, with no AI model behind
it, and in Turkish, English and Ukrainian.

What a being looks like has to come from somewhere. In place of a model, it now comes from a
table written once: `players/common/src/varliklar.txt`. A generator turns each line into
Sculta-TR shapes, named as kımıltı's figures want them, so kımıltı moves them.

## What was added

- **The table: 95 beings, one line each**, with their names in all three languages. For
  example:

  `ejderha, ejder | dragon | дракон : dort boy=1.6 uzun=2.6 boyun=1.0 kuyruk=2.4 burun renk=… kanat diken boynuz`

  - **Body types:**
    - two legs;
    - four legs;
    - bird (two legs, its arms wings, a beak);
    - no legs (a snake or a fish, whose four short legs are hidden in its body).
  - **Measures:** height, length, width, head, neck, tail, legs and arms.
  - **Colours:** body, head, legs and features.
  - **What it has:**
    - ears (long, pointed, round, big), horns, trunk, mane, beak, wings, spikes, fin, antennae,
      shell, stripes, spots, a snout, a box head;
    - eyes, unless it has none;
    - the costume pieces (hat, crown, helmet, beard, cape, sword…).
  - **A near game character** (`yakin`), played where it cannot be made.
  - **What is in it:**
    - fantasy: dinosaur, brontosaurus, dragon, robot, astronaut, alien, witch, fairy, ogre,
      dwarf, mummy, vampire, snowman, devil, angel, monster, unicorn, werewolf, mermaid;
    - about 25 jobs and people: firefighter, cook, footballer, cowboy, samurai, viking,
      princess, king, queen, sailor, pilot, nurse, clown…;
    - about 30 mammals: bear, polar bear, panda, lion, tiger, elephant, giraffe, zebra, cow,
      pig, fox, monkey, gorilla, kangaroo, camel, deer, rhino, hippo…;
    - 9 birds;
    - reptiles, fish and insects: crocodile, turtle, snake, frog, shark, whale, octopus,
      spider, bee, butterfly, snail…
- **The generator (`rr_play::varlik`):**
  - Two-legged beings are built from a person's proportions, scaled to the being's height,
    width, head, legs and arms. They get the person's clips (walk, run, swing, kick, roll,
    fire, greet, crouch, guard).
  - Four-legged and legless beings get a body, four legs, a neck tilted up (steeper for a
    giraffe), a head (with a snout if it has one) and a tail. They get the wolf's clips (walk,
    trot, run, attack, howl, jump).
  - The features are placed from where the head and body are.
  - The size, width, colour and costume words of measurement 114 work on beings too
    ("minik pembe fil", "taçlı ejderha").
  - In a game, four-legged beings take the wolf's actions (saldır, ulu, atla) at speeds from
    their size.
- **Three languages:**
  - All the words of measurement 114 (colours, sizes, widths, costume pieces, parts, the
    game's 20 characters) now have English and Ukrainian too. English is read as written or
    plural. Ukrainian is read by stems, so case endings are read ("лицаря", "капелюсі",
    "золотою короною").
  - A being's name is read longest first ("kutup ayısı" / "polar bear" is not a bear;
    "kraliçe" is not "kral"), with endings ("dinozoru", "penguins", "слона"). A name comes
    before a colour ("білка" is a squirrel, not "білий").
  - The page reads a character in English after "as", "character" or "hero" ("Play as a
    giant knight with a red hat", "My character is a tiny pink elephant"). In Ukrainian it
    reads after "грати за" or "персонаж" ("Грати за дракона", "Мій персонаж — маленький білий
    кіт із золотою короною").
  - The summary line is in the page's language. While a told character is shown, the line
    "X olarak oynuyorsun" for the game's own is left out.

## Measured

Unit tests, 247 in all, all passing. The new ones:

- **`varlik`:**
  - the whole table reads, with every being named in English and Ukrainian;
  - names are found in three languages, with endings, longest first;
  - for every one of the 95 beings, every part its figure moves and every tied part is in
    its model, and it has a walk and a run.
- **`kilik`:** a character said back in English and Ukrainian.
- **`describe`:**
  - "dinozor olarak oyna" (the wolf where it cannot be made);
  - "karakterim minik pembe bir fil olsun";
  - three English sentences, one with a place too ("a polar bear in Oslo");
  - three Ukrainian sentences;
  - each with the character, its size, colours and things, and the rest of the game read
    (night, 5 gems).

kımıltı built twelve and they walk (`115-varliklar-kimilti.png`):

- dinosaur, dragon (wings, spikes, horns), elephant (trunk, ears), giraffe, penguin, robot
  (antennae), tiger (stripes), snake, astronaut;
- "a tiny pink elephant";
- "велетенський лицар у червоному капелюсі";
- king (crown, beard, cape).

In the browser, through the package's opener (`115-varliklar-oyunda.png`):

| written | built and opened | game |
| --- | --- | --- |
| "Dinozor olarak oyna, gece 5 taş topla" | 1.6 s | the dinosaur at night, with the person's actions |
| "Play as a tiny pink elephant with a gold crown in Messina" | 3.5 s | the elephant on Messina's map, with saldır, ulu, atla |
| "Грати за дракона, збери 3 камені" | 1.7 s | the dragon with its wings |

None had unknown words; all showed `rr-ready walkers=60`.

## Not yet

- Only what is in the table. A name not in it is an unknown word (it can be added as one
  line).
- Fish and snakes walk on hidden legs (no swimming or slithering), and birds do not fly.
- Ukrainian summaries do not make adjectives agree ("золотий корона").
