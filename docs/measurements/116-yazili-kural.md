# 116. Rules told in words, in three languages (2026-12-19)

Kaan asked that new kinds of rules be told in words, as places and characters now are. The
page already read "anahtarı alınca kapı açılsın" and "10 puanda kazan". It now also reads what
a rule does in plain words, in Turkish, English and Ukrainian, and the players do it.

## What a rule can now do, told in words

| told | the rule's line | what the game does |
| --- | --- | --- |
| "kuleye ışınlan", "teleport me to the tower", "телепортуй мене до вежі" | `ışınla kule` | puts the character at the thing (new) |
| "gece olsun", "night falls", "настане ніч"; "sabah olsun" | `gece` / `gündüz` | the sky, sun, fog and lights change (new) |
| "yağmur yağsın", "kar yağsın", "hava açılsın" (and in EN/UK) | `hava yağmur 0.7`, `hava kar 0.7`, `hava açık` | rain or snow starts, or stops (new) |
| "hızlı koş", "run faster", "yavaşla" | `hız +50` / `hız -40` | the character runs faster or slower (new) |
| "10 altın kazan", "I get 10 gold", "отримаю 10 золота" | `altın +10` | a number of the game's own, by the name told |
| "3 can kazan", "I get 3 lives"; "1 canım gitsin", "I lose a life" | `can +3`, `can -1` | lives |
| "5 zombi gelsin", "5 zombies come" | `kovalayan +5` | more chasers |
| "köprü çöksün", "the bridge collapses", "міст обвалиться" | `patlat köprü` | the thing blows up |
| "yakalanırsam", "if I get caught", "якщо мене спіймають" | when `yakalandı` | a rule for being caught |
| "3 saniye sonra …", "after 3 seconds …", "через 3 секунди …" | when `sonra 3` | a rule on the game's clock (new) |

In recipes and the game's own code the new actions are written `ışınla kule` (`teleport`,
`телепорт`), `gece` / `gündüz` (`night` / `day`), `hava yağmur 0.8` (`weather rain|snow|clear`),
`hız +50` (`speed`).

Things that were read wrongly before and are now right:

- "olsun" was taken for dying ("öl"); "gece olsun" no longer loses the game.
- "hazineyi bulunca" makes a treasure of its own, not gems to collect.
- "3 dakika içinde kaleye ulaşamazsam kaybedeyim" is the game's clock, not a rule that loses
  on reaching the castle.
- the summary says each new action plainly ("kule yerine ışınlanırsın", "you run 50% faster").

## Tests

- `rules_told_in_other_words_in_three_languages`: 31 sentences in three languages, each with the
  rule it must make, and none with unknown words.
- `rules_put_the_character_at_a_thing_and_change_the_sky_and_its_speed`: the script does the
  new actions, a missing thing is nowhere to go, and wrong lines are refused.
- All tests: 249 passed, 0 failed. clippy clean (also for the browser players, with and
  without physics).

## In the browser

Through the package's opener, on the town map:

| written | what the game logged |
| --- | --- |
| "Mahallede oyna. 3 saniye sonra gece olsun ve kar yağsın ve hızlı koş, 6 saniye sonra kuleye ışınlan." | `rr-speed +50`, `rr-sky night=true snow=0.70`, `rr-jump 4 -99`, then "Kazandın!" (the tower reached) |
| "Play in a town. After 3 seconds it starts raining, after 5 seconds teleport me to the tower." | `rr-sky rain=0.70`, `rr-jump 4 -99` |
| "Грати в місті. Через 3 секунди настане ніч." | `rr-sky night=true` |

No unknown words in any (`116-kural-gece-isinlan.png`, `116-kural-yagmur-en.png`).

## Not yet

- Only the words in the dictionary. A new way to say one is a line to add.
- Fog is still light rain; wind, storms and seasons cannot be changed by a rule.
- A rule cannot yet make things (a new chest, a new walker kind) in the middle of a game.
