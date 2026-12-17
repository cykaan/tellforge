# 43. People to talk to, and locked doors (2026-12-17)

The bag is now used, and the game has people in it to talk to.

## What was added

- **Locked places.** A place can need a thing first (`needs anahtar`). Without the thing in the
  bag, reaching it does not count, and the player is told once what is missing ("Kapı kilitli:
  önce anahtar lazım" / "The door is locked: you need the key first" / "Двері замкнено: спершу
  потрібно ключ"). The message comes again only after walking away and coming back.
  - The task list puts "Al: anahtar" before "Ulaş: kapı".
- **People to talk to.** A thing of kind `kişi` / `person` / `людина` is someone standing in the
  game. Walking up to them is talking: their lines (`says`) are said with their name above them, and
  their task reads "Konuş: bekçi" / "Talk to: guard" / "Поговори: охоронець".
  - Once someone has been talked to, the arrow stops pointing at them.
  - On the "anlat" page, people stand in a body of their own:
    - bekçi: the police body
    - komutan: the soldier body
    - satıcı, büyücü, köylü, doktor, yaşlı: a walker
- **Telling it.** The reader understands both in three languages:
  - Talking: `Bekçiyle konuş, "Anahtar kulenin yanında!" desin`, `Talk to the guard, he says
    "…"`, `Поговори з охоронцем`. A line after "talk to someone" is theirs, and "he/she/o/він" is
    read as that person.
  - Locked: `Kapı anahtarla açılsın`, `kapı için anahtar lazım`, `The door needs the key`, `Для
    дверей потрібен ключ`. A locked door stands from the start, and is not hidden until the key
    is taken.
  - People named: bekçi, satıcı, komutan, büyücü, köylü, doktor, yaşlı (ihtiyar), with their
    English and Ukrainian words.
- **Recipes.** In a `[[thing]]`:
  - `kind = "kişi"` with `says = ["…", "…"]` (TR `der`, UK `каже`)
  - `needs = "anahtar"` (TR `gerekli`, UK `потрібно`)
- A person's name is shown in the page's language ("BEKÇİ" in Turkish, "GUARD" in English).

## Checked

- Tests: `a_door_needs_its_key_and_a_person_talks`, `people_talk_and_doors_need_keys`,
  `people_say_their_lines_and_doors_need_keys`. 140 tests in all.
- In Chromium, a recipe with a guard beside the start, a locked door and a key far away:
  - the guard (police body) stood beside the character and said both lines in turn, under "BEKÇİ"
    in Turkish and "GUARD" in English
  - the locked-door line showed in both languages
- On the "anlat" page, `Bekçiyle konuş, "Anahtar kulenin yanında, acele et!" desin. Kapı anahtarla
  açılsın. Anahtarı bul, kapıya varınca kazan. Gece olsun.` read as:
  - a person 40 m away
  - a door that needs the key
  - the rule `Bekçi der ki: “…”`
  - nothing left unknown
- The English telling read the same.
