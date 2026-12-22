# 120. Smooth: the map tab and the game (2026-12-22)

Kaan saw the map (editor) tab stutter. The CPU time of every frame was measured one by one (GL draws
turned off, the clock stepped by hand at 60 a second, two slow cores, no graphics card).

| | median | 99% | worst | frames over 8 ms |
| --- | --- | --- | --- | --- |
| editor, before | 6.3 ms | 28.1 | 48.3 | 513 of 1200 |
| editor, after | 0.2-0.5 ms | 2.2-3.4 | 4.8-12.1 | 0-1 of 1200 |
| game, walking, before | 8.9 ms | 60.7 | 142.1 | 1022 of 1800 |
| game, walking, after | 0.6-0.8 ms | 7.1-9.5 | 20.7-40.1 | 12-33 of 1800 |

("After" is several runs; the walkers take different ways each time.)

## What stuttered, and what was done

- **Looking for ways.** A walker, chaser or car that wanted a new way searched the whole map in one
  frame. Searches now go on over many frames, some thousand cells each; cars never look for a road
  they cannot get to; a car blocked at the kerb no longer asks for a new way every frame.
- **The marks over the map** were thrown away and made again every frame, and came one picture
  late. They are kept and moved, with the same picture.
- **The camera of the editor** jumped with each zoom step. It glides now, and the ground stays under
  the finger.
- **The clock** of a frame is when the browser shows it, not when the code happens to run.

## The design

![The editor on a computer and on a phone](120-akici.png)

- The editor's 35 buttons covered 40% of a computer's screen and nearly all of a phone's. They are
  in six tabs now, one line that slides; Undo, Save and Play are always there.
- The game's top row no longer overlaps on phones; the words on how to play leave after 12 seconds.
- The describe page shows what was understood beside the text on wide screens; on phones the
  examples are one line that slides.

## Two mistakes found on the way

- "Collect 5 gems, when I reach the tower it starts snowing" ended the game at the tower: winning
  there was added though it was not told. Now the last gem wins.
- The arrow kept pointing at a place already reached. It goes on to what is left.

## Not done

- Nothing here was measured on a real graphics card: this is the CPU's part of a frame only.
- "When I collect 2 gems it starts snowing" is still misread (2 becomes the goal, and it snows from
  the start): there is no rule yet for a number of gems.
