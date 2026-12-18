# 55. Code of your own, step 2: numbers told in plain words (2026-12-18)

The rules of step 1 (numbers, repeating rules) can now be told on the "anlat" page in a sentence,
in three languages, with no code.

## What is understood

- **Each time a walker is knocked down:** "Her robot devirdiğimde 1 puan kazanayım" →
  `her devirdi => puan +1`. "...2 puan kaybedeyim" → `puan -2`.
- **On a clock:** "Her 30 saniyede 5 yıldız gelsin" → `her 30 => yıldız +5` (also "her dakika").
- **A goal:** "10 puanda kazanayım", "100 yıldıza ulaşınca kazan", "ulaş 30 puan, kazan" (the
  win may be in the next part of the sentence) → `puan >= 10 => kazan`; "0 puanda kaybet" →
  `puan <= 0 => kaybet`.
- **The numbers:** puan (also "skor") and yıldız. Gold, money and coins stay the gems to
  collect, as before: "20 altın topla" is still a gem goal.
- **English:** "each time I knock someone down I get a point; reach 10 points to win" (every,
  each, point, score, star, knock, earn).
- **Ukrainian:** "кожні 20 секунд 3 очки; набери 30 очок, щоб перемогти" (кожн-, очк-, бал-,
  зірк-, збив-, набер-, отрима-).
- **The summary:**
  - "Kural: her robot devrildiğinde → 1 puan kazanırsın"
  - "Kural: puan 5 olunca → kazanırsın"
  - "Kural: her 20 saniyede → 1 puan kaybedersin"
  - English and Ukrainian likewise
- What is said after such a rule (chasers, weather) is about the whole game, not added to it.
- A game whose only rules are about numbers now plays them: before, the players took a game's
  rules only when it had things to take or reach.

## Checked

- Test `numbers_told_in_words`: Turkish, English and Ukrainian; gems unchanged; nothing left
  unknown. 147 tests in all.
- On the "anlat" page in Chromium: "Boş bir alanda gece oynayayım. Her robot devirdiğimde 1 puan
  kazanayım, 5 puanda kazanayım. Her 20 saniyede 1 puan kaybedeyim."
  - read as the three rules above
  - the game opened on the field with `⭐ puan 0` on the screen
