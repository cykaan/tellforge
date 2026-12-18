# 88. A real programming language, step 2: later, the screen, keys and places (2026-12-19)

The second part of roadmap item L, added to the game's own code (measurement 87).

## What was added

- **`sonra 2 { … }`** (`after`, `потім`): the block runs 2 seconds later, with the names it had
  then. In a loop, each block keeps its own turn's values.
  - `bekle(2)` is refused, with a hint to use `sonra`, because it would stop the whole game.
  - At most 500 blocks may wait at once.
- **`ekran("Altın", altın)`** (`screen`, `екран`): a line of the code's own on the screen, next to
  the rules' numbers. Called again, it changes the line; with no value, it takes the line away.
- **Keys:**
  - `tuş("e")` (`key`, `клавіша`) is whether a key is held now.
  - `olay tuş e { … }` runs each time the key goes down, once however long it is held. The same
    event can be written as a one-line rule: `rule tuş e => …`.
  - Keys are named as the browser names them (letters, `space`/`boşluk`, `enter`, `yukarı` …).
  - Keys pressed while typing in a box do not count.
- **Places:**
  - `konum("kutu")` (`position`, `місце`) and `konumum()` (`me`, `я`) give `[x, y, z]`.
  - `taşı("kutu", x, y, z)` (`move`, `перемістити`) moves a thing, also with `x, z` or a list.
    The thing is drawn and reached where it now is.
- **Saved games** keep the code's screen lines and where every thing is.
- The editor's help for the code lists all of these.

## Measured

Unit tests, 199 in all, all passing. Two are new:

- **`sonra`:** blocks run in order with their own values, and `bekle` is refused with the hint.
- **A game:**
  - "e" held over two steps counts once, and pressed again counts again;
  - the box moves 5 m each time;
  - a second later the character's place is said;
  - the space bar is read every second;
  - the screen lines and places survive saving and reading back.

In the browser (Chromium, "alan"), a game with a tower 6 m away and 10 lines of code:

- **At the start**, the screen read "⭐ Basış 0".
- **Pressing "e"** (held for 0.6 s, then pressed again) changed it to "⭐ Basış 2".
- **The tower** was 4 m further each time: the arrow went from 1 m to 8 m.
- **A second after each press**, the game said:
  - "Bir saniye önce bastın, toplam 1";
  - then "… toplam 2".
- **"f"** said "Yerim [0.5, 0, 0.5]" (`88-kod-tus.png`: before and after).
- No errors in the console.
