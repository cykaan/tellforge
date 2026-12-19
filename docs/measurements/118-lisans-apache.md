# 118. Apache License 2.0, and every game credits Rustreal (2026-12-19)

Before Rustreal goes public, Kaan chose the Apache License 2.0 alone (it was MIT OR Apache-2.0),
with games made with it crediting it. He chose the standard licence over one with an extra
clause of its own, so that it stays an open-source licence everyone knows.

## What changed

- `LICENSE` is the Apache License 2.0; `LICENSE-MIT` is gone; every crate says `Apache-2.0`.
- `NOTICE` names Rustreal and its author. Section 4(d) of the licence asks that works made from
  Rustreal carry it, so:
  - the factory writes `NOTICE` next to every game it builds (test
    `every_game_carries_rustreals_notice`);
  - the Windows package and the other packages carry it.
- Every game shows the credit itself:
  - "Rustreal ile yapıldı" / "Made with Rustreal" / "Зроблено на Rustreal" on its start screen;
  - in the corner credits, before the map's and the terrain's, all through the game.
- README, CONTRIBUTING and BENIOKU say so.

## Checked

The hills game in three languages showed the line on the start screen and in the corner
(`118-rustreal-ile-yapildi.png`), and each built game folder has its `NOTICE`. 250 tests pass.

## What the licence does and does not make sure of

Under Apache 2.0 a game made with Rustreal must keep the NOTICE file with it. Someone who
changes the engine may take the line off the screen: the standard licence does not forbid that,
and a licence that did would no longer be a standard open-source one.
