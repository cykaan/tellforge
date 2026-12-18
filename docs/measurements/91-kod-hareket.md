# 91. A real programming language, step 5: the character's kımıltı moves from code (2026-12-19)

## Where the moves come from

Every body in Rustreal's games is a `.kimilti` file: the player's character, the crowd, the
chasers, the animals, and the characters one can play as (iskelet, şövalye, korsan, ninja …).
When the factory builds a game, it runs kımıltı on each one and takes its shape, bones and moves:

- standing, walking and running;
- the character's own actions ("savur", "tekme", "takla", "ateş", "selam").

Until now only the keys 1–5 played those actions.

## What was added

- **`hareket("selam")`** (`act`, `дія`): the character does that move, as if its key were
  pressed. It also does what the move does in the game: a kick knocks walkers down, a shot shoots.
- **`hareketler()`** (`acts`, `дії`) lists the character's moves by name.
- **A name that is not one of its moves** is a mistake that lists the ones there are.
- The player hands the moves (from the game's recipe, as kımıltı made them) to the code when the
  game starts, and plays the move by writing it in the page's own input array.

## Fixed on the way

The first try changed a copy of the page's input, so the move never played:
`js_sys::Array::from` copies an array. The page's own array is now taken as it is.

## Measured

Unit tests, 203 in all, all passing. The new one: a key event plays "selam", the moves are listed
in the log, and a move that is not there is said with the list.

In the browser (Chromium, "alan"), with 4 lines of code:

- **The log:** `hareketler: ["savur", "tekme", "takla", "ateş", "selam"]`.
- **"h" (`hareket("selam")`):** the character raised its arm and waved.
- **"j" (`hareket("takla")`):** it flipped (`91-kod-hareket.png`: still, waving, flipping).
- **"u" (`hareket("uç")`):** it said "⚠ kod satır 4: hareket: karakterin "uç" diye bir hareketi
  yok (savur, tekme, takla, ateş, selam)".
- No errors in the console.
