+++
id = "01a2886f-9cfe-7354-b5c7-5b2a86ad8d5a"
number = 446
title = "The review page tested alone, on a fake API"
status = "approved"
tasks = ["ATM-1114"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T09:15:45Z
updated = 2026-12-19T03:32:09Z
+++

The review page tested alone, on a fake of its routes (analysis §3.11): 34 cases, 12 of them written as the page should behave and marked `test.fail` with the task that fixes them.

## The fake
- `tests/fixtures/review-page.ts`: CR-7 as atm serves its page, typed with the page's own `ReviewPageData`. Its src/app.rs diff is long enough to scroll. The generated route types don't exist yet; that is ATM-1121 (backlog), per your answer.
- `tests/e2e/review-fake.ts`: `ReviewFake` on the e2e fixture's review routes.
  - Events the test drives: `comment`, `reply`, `resolve`, `newRound` (the round before stays served to an ask naming it), `decide`, `taskChanged`, `refuseWrites`, `holdWrites` (a slow answer, released by the test), `dropFeed` and `restoreFeed`, `withFile`, and `openTab` (a second tab served the same).
  - `deliver()` runs the page's clock 10 s, its poll. Nothing waits in real time.
- `helpers.ts`: `acceptReview` (a review's page served again after a refusal).

## What the page passes today
- **A comment being typed keeps its text, caret and lines** through every kind of update (all 8).
- Nothing moves for: nothing changed, a new round, a decision, the task changing.
- A decision by someone else while composing: Approve goes, the comment is kept and can be posted.
- Comments land with their round, side and lines: new side, old side, round 2 since round 1.
- A Resolve shows at once and survives a slow answer. A refused comment stays in its box with atm's reason.
- A changed image old and new; a binary file says it's binary; a submodule shows its two commits.
- Two tabs each keep their own comment through an update. The feed dropping says so; coming back clears it and keeps the comment.

## What fails, marked with its fixer
- **ATM-981:**
  - Nothing moves: another person's comment is drawn at once (not held); a reply above the reader pushes line 60 down 94 px; a resolve elsewhere folds its thread and moves it 129 px; the problem line pushes the diff down 47 px.
  - The toast: counts, Show keeping the line, Close leaving a mark (none of it exists yet).
  - A new round switches the view: with no round in the address, round 3 replaces round 2.
- **ATM-982:** a comment shows only after atm answers.
- **ATM-913:** jumps (a thread to its line and back; next and previous).

## To check
- Stable: 102 of 102 over three repeats.
- A test task with no change to atm or its skills, so no sandbox run is needed.
