# 42. On-screen interface: tasks, bag, dialogue (2026-12-17)

Gap 4 begun: what the game asks, what you carry and who is speaking are now on the screen.

## What was added

- **Tasks** (`Görevler`, `Tasks`, `Завдання`). The list is made from the game's own rules: what
  they wait for (take X, reach X, take everything), in their order.
  - A task about a thing that is still hidden appears only when the thing shows, and the list
    blinks then (the key opens the door, and "Reach: door" appears).
  - Done tasks are ticked and crossed out.
  - The closed list shows the first open task and a count (`📋 Ulaş: kapı (1/2) · 🎒 1`). A tap or
    Tab opens it, and pausing opens it too.
- **Bag** (`Çanta`, `Bag`, `Сумка`): the things taken, in the order they were taken.
- **Dialogue**:
  - Lines said by rules wait in a queue (`RR_SAYS`). Before, two lines said at once lost the first
    one.
  - Each line stays long enough to read (2.2 s plus 55 ms a letter, at most 7 s), and a tap goes to
    the next.
  - `Name: words` shows the speaker's name above the line.
- **Telling a game with dialogue**: a quoted line becomes something said.
  - Turkish: `komutan "Sandığı bul!" desin`, `haydut: "Seni gördüm!"`.
  - English: `the cop says "Stop!"`, `"Run!" shouts the captain`.
  - Ukrainian: `поліцейський каже «Стій!»`.
  - The speaker's name stays in the language it was told in. A line said before any rule is said
    at the start (`süre 0`, shown as "başta / at the start / на початку").
  - A speaker named like a chaser ("polis") only speaks; it no longer sends chasers.
  - The summary reads `Komutan der ki: “…”`, `Cop says: “…”`, `Поліцейський каже: «…»`.

## How it reaches the page

The engine writes `RR_BOARD` (lines `b NAME`, `t take|reach|all 0|1 NAME`) only when it changes,
and appends lines said to `RR_SAYS`. The page draws both.

## Checked

- Tests: `bag_and_tasks_follow_the_game` and `quoted_lines_are_said_by_whoever_says_them`, 137 in
  all.
- In Chromium (WebGL2 player), a key game with two lines said at once:
  - both lines were read in turn, with "POLİS" above the first
  - the list went from "Al: anahtar" to "Ulaş: kapı (1/2) · 🎒 1"
  - the same in Ukrainian ("Дійди: двері")
- On a phone-sized screen (400×820), lines show above the move buttons, clear of the timer.
- Told on the "anlat" page: `Başta komutan "Sandığı bul, kuleye koş!" desin. Sandığı alınca kule
  açılsın ve haydut: "Seni gördüm!" Kuleye varınca kazan.`
  - It read as three rules, with nothing left unknown.
  - The game opened with "KOMUTAN / Sandığı bul, kuleye koş!" and the task "Al: sandık".

## Next in gap 4

Menus (a start screen, settings), using things in the bag (a key opens a door only when carried),
and talking to someone by walking up to them.
