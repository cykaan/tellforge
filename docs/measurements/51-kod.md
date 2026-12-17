# 51. Code of your own, step 1: numbers, joined conditions, repeating rules (2026-12-17)

Gap B begun. The rules a game is made of now go past "when this happens once, do that": a game
can keep numbers, join conditions and repeat rules, and they can be typed by hand in the editor.

## What was added (in `rr_play::script`, the players and the editor)

- **Numbers of the game's own.**
  - Any word that is not one the rules already use names a number. `puan +1`, `puan -2` and
    `puan = 0` change it; `puan >= 10` (`>`, `<`, `<=`, `=`) waits for it.
  - Every number starts at 0 and shows on screen (`⭐ puan 3`, first in the task panel).
  - `söyle Puan: {puan}` writes the number in.
  - Numbers change at once, so a later rule sees the change in the same moment.
- **Joined conditions:** `aldı anahtar ve puan >= 3` (`and`, `ve`, `і`, `та`) happens only when
  everything in it holds at once.
- **Repeating rules:**
  - `her 30` (`every`, `кожні`) happens every 30 seconds, first at 30 s.
  - `her devirdi` (`every knocked`, `кожен збито`) happens each time a walker is knocked down;
    twice for two at once, at most 20 times in one moment.
  - Every other rule still happens once.
- **Typed by hand: the "Kod" box.** In the editor's rules panel, a box holds the game's rules, one
  a line (`ne zaman => ne olsun`). "✔ Kodu uygula" checks them in the player itself (an export,
  `check_rules`, reads them as the game will) and says at once what is wrong, or puts them in use.
  It has a short help in three languages.
- **Recipes** take the same rules (`[[kural]]`), and the factory checks them (`rr check` names
  what is wrong).

## Checked

- Test `numbers_joined_conditions_and_repeating_rules`:
  - two walkers knocked down at once count twice
  - `{puan}` is written in
  - `puan >= 3` with the key not yet taken does not win, then wins once both hold
  - `every 10` fires at 10 s, not again a second later, and again 10 s after
  - `after 1 => bonus = 5` sets a number
  - nonsense is refused: an action word as a name, `>= x`, `every 0`, a dangling `ve`
  - the English and Ukrainian forms read
- 144 tests in all.
- In Chromium, in the editor, the Kod box:
  - `puan >= kazan` was refused: "Kodda bir yanlış var: rule: when => then: …"
  - `her 2 => puan +1; söyle Puan {puan}` and `puan >= 2 => kazan` were taken (`51-kod.png`)
  - in the game the screen showed `⭐ puan 0`, then "Puan 1", "Puan 2", `⭐ puan 2` and
    "Kazandın!" after about 4 s
- A recipe with `her devirdi` and `puan >= 5 ve süre 30` built; a recipe with `puan >= ` was
  refused by `rr check`.

## Next in gap B

Telling numbers in plain words on the "anlat" page ("her robot devirdiğimde bir puan, 10 puanda
kazanayım"); rules that wait ("5 saniye sonra kapıyı kapat"); choices in a talk.
