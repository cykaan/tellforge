# Measurement 30: rules told in plain Turkish (2026-12-17)

The "anlat" page now reads a story as well as settings, and makes it the game's own rules
(measurement 29), with no AI:

> Gece, anahtarı bulunca kapı açılsın ve zombiler kovalasın, kapıya varınca kazanayım

becomes

- Eşya: anahtar (200 m ötede)
- Yer: kapı (80 m ötede), başta gizli
- Kural: anahtar alınınca → kapı ortaya çıkar, 8 robot kovalamaya başlar
- Kural: kapı yerine varınca → kazanırsın
- 3 can (there are chasers)

How it reads a story (`describe::story`):

- **Things to take**: anahtar, sandık, mektup, kristal, iksir, kitap, çanta, bomba, telsiz, ilaç,
  şifre. **Places to reach**: kapı, çıkış, kule, köprü, kale, sığınak, liman, istasyon,
  meydan, tapınak. Endings that soften the last letter are understood: sandığı, kitabı, ilacı.
- **"When"**: a verb ending "-ınca" (bulunca, varınca, alınca), "-dığında" or "-dıktan sonra",
  after the thing it is about. Reaching or taking follows from the thing (a place is reached)
  and the verb (var, ulaş, gir, gel, git).
- **"Then"**: whatever follows in that part of the sentence, and in parts joined by "ve" until the
  next "when": aç/görün/göster (the other thing named is hidden until then), kazan, kaybet,
  kovala/zombi/polis (8 chasers), can (a life), süre (30 s).
- **Not said how it is won**: a thing and a place with nothing else said, as in "sandığı bul, sonra
  kuleye git": the thing opens the place and the place wins. Things alone: take them all. A place
  told: reaching it wins.
- The page's game opens on a map built in advance, so the things are placed when it opens, on that
  map. They are written as "@metres" (`thing anahtar item @200 shown`), and the player puts them
  on the ground.

Browser run: the sentence above on the "anlat" page, then a bot heading where the arrow points.
The arrow first pointed at the key 200 m away; the bot won at the door after about 89 s with 3
lives (the image).

The AI button's instructions now include stories, so a free description can be rewritten into
one.

![Won](2026-12-17-told-rules.png)
