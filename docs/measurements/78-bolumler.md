# 78. Levels one after another (2026-12-18)

Roadmap item 5, "Saving and levels", second part.

## What was added

- **A series of levels** (`localStorage` "rr-series", at most 20 kept): a name and its levels,
  each a map and a game's plan. A level's address carries the series and its number
  (`?series=…&level=…`), so it can be opened again, saved part way (measurement 77) and
  played again on its own.
- **Told on the "anlat" page in one text.** The page splits it at the level markers:
  - "1. bölüm", "2. bölümde", "Bölüm 3", "birinci / ikinci / üçüncü … / ilk / son bölüm(de)",
    "seviye";
  - "Level 1", "Stage 2", "first / second / last level";
  - "Рівень 1", "перший / другий рівень", "етап".

  How it reads the text:
  - What comes before the first marker is said of every level ("Gece, karakterle oyna. 1. bölüm:
    … 2. bölüm: …").
  - Each level is understood on its own, so levels can be on different maps.
  - The summary lists "Bölüm 1: …", "Bölüm 2: …".
  - "Onayla ve oyna" starts the first level.
  - Placing things on the map is for one game, so it is off for a series.
- **Chosen from "Kaydettiklerim":** each saved game has a box. Ticked games become "Bölüm 1",
  "Bölüm 2" … in the order they were ticked. With two or more, "🔗 Seçilen N oyunu bölüm bölüm
  oyna" starts them.
- **On the game page:**
  - "📖 Bölüm 2/3" leads the goal bar.
  - A level won offers "▶ Sonraki bölüm (3/3)" (green, chosen first), besides "Tekrar oyna".
  - The last level won says "🏆 Bütün bölümler bitti!".
  - A level lost is played again.

## Measured

In the browser (Chromium), `78-bolumler.png`:

- **Told in Turkish:** "Gece, karakterle oyna. 1. bölüm: mahallede 3 taş topla. 2. bölüm: tepede 5
  zombi kovalasın, hedefe ulaş. Üçüncü bölüm: harabede anahtarı bulunca kapı açılsın, kapıya
  varınca kazanayım." Understood as "Gece taş avı · 3 bölüm":
  - level 1, the town at night, 3 gems;
  - level 2, the hills at night, 5 zombies, reach the target;
  - level 3, the ruins at night, the key and the door.

  No word left unknown. "Haritada kendim yerleştireyim" was off.
- **English and Ukrainian:** "At night. Level 1: … Level 2: …" gives "Night gem hunt · 2 levels".
  "Вночі. Рівень 1: … Рівень 2: …" gives "… · рівнів: 2".
- **Played:** level 1 opened in the town with "📖 Bölüm 1/3" in the goal bar.
  - With a rule winning each level 2 s in, level 1 ended "Kazandın!" with "▶ Sonraki bölüm (2/2)".
  - That opened level 2 on the hills ("📖 Bölüm 2/2").
  - Won, it said "🏆 Bütün bölümler bitti!" with no next button.
- **"Kaydettiklerim":** of three saved games, the third and then the first were ticked. They showed
  "Bölüm 1" and "Bölüm 2", and the button "🔗 Seçilen 2 oyunu bölüm bölüm oyna". It opened the
  ruins as "📖 Bölüm 1/2".
