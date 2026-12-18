# 57. Code of your own, step 4: choices in a talk (2026-12-18)

Gap B's list is done: a game can ask the player a question and go on by the answer picked.

## What was added

- **In the rules:**
  - `sor Bekçi: Bize yardım eder misin? / Evet / Hayır` (`ask`, `запитати`) asks with 2 to 4
    answers.
  - The answer picked is kept in the number `cevap` (1, 2, …; 0 while unanswered, and again each
    time a question is asked), so rules go on from it: `cevap = 1 => göster kapı`, `cevap = 2
    => kovalayan +3`.
  - `cevap` is not shown among the numbers on screen.
- **On the screen:**
  - The question shows in the talk box with the speaker's name over it and a button for each
    answer.
  - It stays until one is picked; lines said meanwhile wait behind it.
  - The page tells the player its pick through `RR_ANSWER`; the player passes it to the rules
    (`Script::answer`).
- **Told in words on the "anlat" page:** `Bekçiyle konuş, "Bize yardım eder misin?" diye
  sorsun. "Evet" ise kapı açılsın, "Hayır" ise zombiler kovalasın.`
  - A quote followed by "diye sorsun" / "sorsun", or after "asks", "питає", is a question.
  - A quote followed by "ise" / "dersem" / "seçersem", or after "if" / "якщо", is an answer to
    the last question, and what is told after it happens when it is picked.
  - Each quote carries its mark inside its own word (`qq3sor`, `qq3ise`), so the English and
    Ukrainian translation passes it untouched.
  - A question told with fewer than two answers is only said; more than four are cut to four.
  - The summary reads:
    - "Bekçi sorar: “Bize yardım eder misin?” (Evet / Hayır)"
    - "Kural: “Evet” seçilince → kapı ortaya çıkar"
  - A speech verb "der" is now only the word itself, so "dersem" is not taken for "says".
- The guides in three languages describe waiting and questions.

## Checked

- Tests:
  - `a_question_and_its_answers` (script): nothing happens until an answer is picked; "Evet"
    shows the door; one answer and five answers are refused
  - `a_question_with_answers_to_pick` (told): Turkish and English, the rules read in the player;
    Ukrainian with one answer only is said
  - 150 tests in all
- In Chromium, a recipe with a guard next to the start (`57-soru.png`):
  - the question came up with "Evet" and "Hayır"
  - it was still up 4 s later
  - a click on "Evet" gave `rr-answer 1`, then "Teşekkürler!"
