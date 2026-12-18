# 56. Code of your own, step 3: rules that wait (2026-12-18)

A rule can now put off part of what it does.

## What was added

- **In the rules (`rr_play::script`):**
  - `wait 5` (`bekle 5`, `чекати 5`) among a rule's actions puts off everything after it by 5
    seconds. Example: `aldı anahtar => söyle Koş!; bekle 5; gizle kapı`.
  - Several waits add up (`… bekle 5; …; bekle 2; …` happens at 5 s and 7 s).
  - A number changed after a wait changes then. Waits run 0 to 3600 seconds.
- **Told in words on the "anlat" page:** "Anahtarı alınca kapı açılsın, 10 saniye sonra kapı
  kapansın" → `aldı anahtar => göster kapı; bekle 10; gizle kapı`.
  - "N saniye/dakika sonra" (and "sonra N saniye", as Ukrainian "через N секунд" reads) is a
    wait, no longer taken for a "when".
  - Actions keep the order they were told in.
  - Things can go away now in told games too: "kapansın", "kaybolsun", "gizlensin", "yok
    olsun" → `gizle`. Each thing goes with the verb told after it.
  - The summary reads "Kural: anahtar alınınca → kapı ortaya çıkar, 10 saniye sonra, kapı
    kaybolur".
  - English: "10 seconds later the door closes" (later, close, shut, disappear, vanish).
  - Ukrainian: "через 10 секунд двері зачиняться" (через, зачин-, закри-, зник-).
- The editor's Kod help mentions `bekle 5` in all three languages.

## Checked

- Tests:
  - `waiting_puts_off_what_comes_after`: the door is still there at 4 s and gone at 5 s; a
    number changes with it; the second line comes 2 s after; a negative wait is refused
  - `rules_that_wait`: Turkish, English and Ukrainian; the rule reads in the players; nothing
    left unknown
  - 148 tests in all
- On the "anlat" page in Chromium, the sentence above gave that summary, with the door hidden
  at first.
