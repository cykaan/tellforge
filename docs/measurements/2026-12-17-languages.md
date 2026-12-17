# Three languages: Turkish, English, Ukrainian (2026-12-17)

Everything a person sees or writes can now be in Turkish, English or Ukrainian.

- **Pages** (tell-a-game page, the game itself with its editor, the package's start page): a TR /
  EN / UA switch (in a game: on its pause screen); the choice is remembered, and the first time
  the browser's language decides (Turkish, Ukrainian or Russian browsers get theirs, others
  English). Thing names, moves and rules are shown in the chosen language.
- **Telling a game**: written in any of the three, whichever the page shows; what was understood is
  said in the page's language. English and Ukrainian are said again word by word in the Turkish
  the translator reads (`players/common/src/lang.rs`), with the changes of order they need
  ("when I take the key" is "anahtar alınca", "play as a rabbit" is "tavşan olarak"); words it does
  not know are listed as written. The same nine games told in the three languages come out the
  same (test `told_in_three_languages`).
- **Recipes**: every setting name also in Turkish (with or without Turkish letters) and Ukrainian
  (quoted), and values too (gece / night / ніч, zombi / zombie / зомбі, köpek / dog / собака...);
  rules also take Ukrainian words. Examples: `games/ornek-tr`, `games/example-en`,
  `games/pryklad-uk`; guides: `games/KILAVUZ.md`, `GUIDE.md`, `ПОСІБНИК.md`.
- **The factory** (`rr`): its summary, progress and errors in the chosen language (`--lang`, else
  RR_LANG, else the system's; Turkish if none). Errors from the recipe reader (unknown or missing
  settings) are said in it too.
- **The package**: the start page lists the recipes in `tarifler` with a Build button; `rr serve`
  builds them in the page's language and opens the game, or shows the error. The read-me comes
  in three files, the launchers' names in three languages.

Measured on Linux from the unzipped package with nothing else installed: the start page opened in
the browser's language and switched to Ukrainian; "Зібрати" on the Ukrainian example built it and
opened the game in Ukrainian (title, pause, the moves' buttons); a broken recipe answered
"помилка в рецепті: мапа: файл osm … не знайдено"; on the English page "play as a rabbit at night,
collect 5 gems in 2 minutes, dogs on the street" and the same told in Ukrainian were understood
and played as the rabbit. No page errors.

![start page, telling in Ukrainian, the built Ukrainian game, the pause screen](2026-12-17-languages.png)

Not checked by a native speaker: the Ukrainian is mine; corrections are welcome.

Tests: the three-language games, said back in each language, numbers kept to their own part of a
sentence, languages told apart, recipes in three languages, the factory's messages in each.
