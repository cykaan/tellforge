# 89. A real programming language, step 3: making things, and a code editor (2026-12-19)

The third part of roadmap item L.

## What was added

- **`yarat("altın1", "eşya", x, y, z)`** (`make`, `створити`): makes a thing to take (`eşya`) or
  a place to reach (`yer`). It is drawn, taken or reached like the game's own, and events may
  name it before it is made (`olay aldı altın1 { … }`).
  - At most 64 things are made in a game; the players keep room for them.
  - A name already used makes nothing.
- **`ışınla(x, y, z)`** (`teleport`, `телепорт`): puts the character there, on the ground if there
  is ground.
- **`eşyalar()` and `yerler()`** (`items`, `places`): the names of the things to take and places
  still there, as lists.
- **Saved games** keep the things the code made.
- **The code editor:**
  - colours for words of the language, text, numbers, notes (`#`) and functions called;
  - line numbers;
  - Enter keeps the line's indent, with one more after `{`, and a `}` alone goes back one;
  - Tab writes four spaces;
  - when the code has a mistake, its line turns red and comes into sight.
- **Mistakes in calls and lists:** a missing `)` or `]` is now said on the line where it is
  missing, not on the next.

## Measured

Unit tests, 200 in all, all passing. Two are new or changed:

- **Making things:**
  - three things made in a loop are drawn and taken;
  - taking one runs its event, which lists what is left and puts the character elsewhere;
  - a place is made from a list;
  - everything comes back from a saved game;
  - only 64 of 100 are made.
- **A missing `]`** is said on its own line.

In the browser (Chromium), in the "anlat" page's editor, a 12-line program typed key by key:

- **Indents** were kept by themselves; the closing braces went back.
- **A missing `)` on line 6:** "Kodda bir yanlış var: kod satır 6: burada ) olmalı", with line 6
  in red (`89-kod-editoru.png`, top).
- **Fixed and played:**
  - five gold pieces were made in a row;
  - the screen read "⭐ Kalan 5";
  - "t" put the character at [30, 0, 30], which the code then said
    (`89-kod-editoru.png`, bottom).
- No errors in the console.
