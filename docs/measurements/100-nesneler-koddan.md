# 100. Physics for everything, step 4: props from code, lines and the "anlat" page (2026-12-19)

Balls, crates, hinged doors and chains could only be put down in the editor (measurements 97
and 98). Now the game's code, its lines and the "anlat" page put them down too, and a saved
game keeps them where they got to.

## What was added

- **Code** (`script.rs`, the game's calls, in Turkish, English and Ukrainian):
  - `top(x, z)`, `kasa(x, z)`, `zincir(x, z)` (or x, y, z): a ball, crate or chain there.
  - `menteşe(x, z)` or `menteşe(x, z, x2, z2)`: a door hinged at x z, 1.1 m wide (or as far as
    x2 z2).
  - `nesneler()`: where the balls and crates are, a list of [x, y, z].
  - `it(sıra, hız_x, hız_z)`: pushes ball or crate number `sıra` (from 1).
- **Lines:** `prop ball|crate|door|chain x y z` or `@metres` (placed around the start, like
  the story's things).
- **The "anlat" page** (`describe.rs`, `lang.rs`): "3 top", "birkaç kasa", "zincir",
  "menteşeli kapı"; "five balls, two crates and a hinged door"; "три м'ячі і ланцюг". Up to 20
  of each, put down around the start, each 2.5 m further than the one before. "Top olmasın"
  puts none. "Topla" is still collecting, and a "kapı" alone is still the story's door. The
  summary says what is there: "⚽ 3 top, 📦 2 kasa, … etrafta: itebilir, tekmeleyebilirsin".
- **The players** (WebGL2 and wgpu): add what the lines ask for on the first frame, also with
  no goal or no one to play. They add what the code asks for as it runs. At most 64 of a kind
  (`props::MOST`, as before). `Props::add` is what the editor's pieces go through too.
- **Saving** (`save.rs`, `Props::save_lines`/`load_lines`): every ball and crate where it lies
  and how it is turned, every door and how far open, every chain. Loading puts them back at
  rest, and the lines' own props are not put down a second time. A spoilt prop line is refused
  and nothing changes.
- Built pieces are now read before the rules each frame, so the editor's pieces do not wipe
  what the rules put down.

## Measured

Unit tests, 220 in all, all passing. New:

- `props`: each kind is added, a wall is not; moved, saved and loaded back, positions, turns,
  door openings and chains are as they were and at rest; spoilt lines are refused; at most 64.
- `script`: one ball from a line far away waits to be placed, then comes once; the code's ball,
  crate (on a 0.5 m step), door (1.2 m wide) and chain come at once; `nesneler()` counts 2;
  `it(1, 2, 0)` pushes the first at 2 m/s; bad lines are refused.
- `save`: a ball moved to (5, 7) and a door opened −0.8 rad are back there after loading, even
  though the game's lines would put the ball at its start.
- `describe`: the sentences above in three languages; "10 elmas topla", "anahtarı bulunca kapı
  açılsın", "top olmasın" give none.

In the browser (Chromium, WebGL2 player):

- "anlat" page, "boş alan, 3 top, 2 kasa, bir zincir ve menteşeli kapı olsun, karakterle oyna":
  the summary lists them, the game gets 7 `prop` lines, and 3 balls, 2 crates, a door and a
  chain are there (`RR_PROPS`, `RR_JOINTS`). `100-nesneler-koddan.png`, left: a ball ahead.
- Code on "alan": `top`, `kasa`, `zincir`, `menteşe` put down 4 (`rr-props +4`). Two seconds
  in, `it(1, 0, 6)` sends the ball from z 4 to 18.9. The screen line says `nesne 2`. Right: the
  crate, door and chain, and the ball rolling away.
- Saved: 4 `prop` lines. Loaded into a new start of the same game: "ok", and the ball is at
  z 20.8, where it was saved, not back at 4.
- No errors in the console.

## Not yet

- Props from the "anlat" page go around the start in every direction, not only ahead.
- Changing the editor's pieces while playing puts back only the editor's own props.
- The wgpu player has the same code; it was built and checked but not run on screen.
