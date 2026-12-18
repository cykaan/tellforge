# 92. A real programming language, step 6: libraries, and the lines run (2026-12-19)

The last part of roadmap item L.

## What was added

- **Libraries:**
  - In the code panel, "📚 Kütüphane" saves the code written there under a name (one word),
    in this browser.
  - Each saved library has "＋ kullan", which writes `kullan ad` (`use`, `використати`) at the top
    of the code, and "Sil".
  - The game carries every library its code uses, and the ones those use, after its own code,
    each after a line `kütüphane ad`. A game sent as a file or a link plays in a browser that has
    never seen the library.
  - When the game is edited again, a library this browser has is taken anew; one it does not have
    is kept as the game carried it.
  - In the engine (`code::Program::parse`), each library is read as a piece of its own:
    - its functions and events join the code's;
    - what it does at the start runs before the code's own;
    - its mistakes say where they are in it ("kütüphane araçlar satır 2: …");
    - `kullan` with a name the game does not have is a mistake;
    - a name used twice is a mistake.
- **Following the code step by step:**
  - While the 🐞 debug panel is open, the code keeps the last 40 lines it ran, with each value it
    gave ("satır 6: toplam = 4", "araçlar 1" for a library's line).
  - The panel shows the last 16 under "— adımlar —", next to the code's names and its log.
  - With `dur()` and "⏭ Bir kare", the code can be followed frame by frame.
  - Kept only while the panel is open, so it costs nothing otherwise.
- The editor colours `kullan` as a word of the language.

## Measured

Unit tests, 204 in all, all passing. The new one checks:

- a library's function used by the code;
- a mistake inside a library said with its library and line;
- `kullan` with a missing library;
- a broken library;
- the exact lines run, with a loop's turns and values.

In the browser (Chromium):

- **In the editor ("anlat" page):**
  - the library panel first said there were none;
  - two functions were saved as "araçlar";
  - "＋ kullan" put `kullan araçlar` at the top of new code;
  - the code was checked;
  - the game's plan carried "kütüphane araçlar".
- **In a fresh browser with no library**, the same link with the debug panel open
  (`92-kutuphane.png`):
  - it said "Merhaba Kaan!" (a library function);
  - the log had "12 kare 144";
  - the panel showed the names (`sayaç`, `i`, `toplam`) and the lines run, going into the
    library ("araçlar 1") and back.
- No errors in the console.
