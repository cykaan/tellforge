# 87. A real programming language, step 1: the game's own code (2026-12-19)

The first part of roadmap item L. Until now a game's rules were one-line sentences ("aldı anahtar
=> göster kapı"). A game can now have code of its own, in a language written for Rustreal
(`players/common/src/code.rs`).

## Why a language of our own

Ready-made script languages (Rhai, Lua) were considered. This one was written instead because:

- its words can be Turkish (`eğer`, `her x içinde`, `fonk`, `olay`), as well as English and
  Ukrainian;
- it shares the rules' events and numbers directly;
- it adds nothing to download;
- it cannot reach outside the game.

## The language

```text
kod
altın = 0
fonk değer(ad) {
    eğer ad == "elmas" { dön 20 }
    dön 5
}
olay aldı anahtar {
    altın += değer("anahtar")
    puan += 10
    eğer çantada("anahtar") { göster("kapı") }
    söyle("Kapıya", uzaklık("kapı"), "m, puan {puan}")
}
olay ulaştı kapı ve puan >= 30 { kazan() }
```

- **Values:** numbers, text, `doğru`/`yanlış`, `yok`, lists (`l[1]` is the first, `l[-1]` the
  last).
- **Statements:**
  - `=`, `+=`, `-=`, `*=`, `/=` (also on a list's place);
  - `eğer` / `değilse eğer` / `değilse`;
  - `iken` (while), `her x içinde …` (for each);
  - `kır`, `devam`, `dön`.
- **Functions:** `fonk ad(a, b) { … }`. They may call themselves, at most 60 deep.
- **Events:** `olay WHEN { … }` (also `when`, `подія`). WHEN is anything a rule can wait for, and
  each event becomes a rule, so it fires the same way (once, or each time for `her 5` /
  `her devirdi`).
- **Shared numbers:** the numbers the rules name (`puan`) are the same in the code, both ways.
  The code's other names are its own.
- **Built in:** `uzunluk`, `aralık`, `ekle`, `çıkar`, `içerir`, `yazı`, `sayı`, `rastgele`,
  `yuvarla`, `aşağı`, `mutlak`, `karekök`, `en_az`, `en_çok`.
- **The game:** `söyle`, `kazan`, `kaybet`, `göster`, `gizle`, `can`, `süre`, `kovalayan`,
  `patlat`, `çal`, `uzaklık`, `zaman`, `çantada`, `görünür`.
- **Safety:**
  - A run is stopped after 200,000 steps (a loop that never ends).
  - An error says its line ("⚠ kod satır 12: bilinmeyen diye bir şey yok") on the screen, and that
    event is not run again.
- **Saved games** keep the code's names and values (written as code) and whether its start has
  run.

## In the editor

- "💻 Kod" opens a panel to write code (Tab writes four spaces).
- "✔ Kodu dene ve kullan" checks the code as the game will read it, with the things and rules it
  names. A mistake is shown with its line, counted from the code's first line.
- The code is kept in the game after a line `kod`, and comes back when the game is edited again.
- The old "Kod" text box for one-line rules is now called "Kurallar, yazıyla".

## Measured

Unit tests: 197 in all, all passing.

Eight are new:

- seven for the language: numbers, text, lists, loops, a function calling itself, three languages,
  events, errors with their lines, a loop that never ends, saving and reading back, random numbers
  staying in range;
- one with the rules: a key gives gold and points and shows the door, the distance to it is said,
  a rule sees the code's points, the door wins, and the game is saved and read back mid-way.

In the browser (Chromium), in an empty field from the "anlat" page's editor:

- **A mistake:** half-finished code was refused with "Kodda bir yanlış var: kod satır 2: burada )
  olmalı".
- **A 12-line program** (a function, a counter every second, a list, chasers, and an event with
  a mistake on purpose) was accepted. The button then read "💻 Kod (12 satır)"
  (`87-kod.png`).
- **In the game**, one after another:
  - "Merhaba! 7 kare = 49";
  - "Üç saniye geçti, liste [1, 2, 3]";
  - "⚠ kod satır 12: bilinmeyen diye bir şey yok".
- No errors in the console.
