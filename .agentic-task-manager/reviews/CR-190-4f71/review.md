+++
id = "01a22999-63e0-771a-9178-dfa7efc24f71"
number = 190
title = "ATM-784: a reload on a review no longer pushes a ?sprint= entry"
status = "approved"
tasks = ["ATM-784"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-29T23:17:28Z
updated = 2026-11-30T01:55:29Z
+++

IN-2: from a Board card's CR link to the review, then a decision; Back took 2–3 clicks.

**The cause wasn't the decision itself.** After the decision the app reloads the project (its change notice). `syncSprintParam` ("App runs it on every change") then wrote the Sprint filter into the address of any project page, and a review is a project page (`/projects/<id>/reviews/CR-2`). Its address never names `?sprint=`, so every such reload pushed a new entry: the review plus `?sprint=…`. Back first went to the review without it.

**The fix:** `SPRINT_VIEWS` in `lib/tabs.ts`, the views the Sprint filter applies to: the Overview, Board, List, Dependencies, Progress and Agents. `syncSprintParam` writes only there, so a review, the Inbox and the Documents never gain `?sprint=`. My first cut left out the Overview; `saved-view.spec` and `tabs.spec` showed it carries the filter.

**Tests:**
- `app.spec.ts`, for each decision (approve, request changes, close): card → CR link → decision → the app's change notices → one title-bar Back → the board. These failed before the fix and pass now. The app fake answers `submit_review_decision` and `close_review` for them (`helpers.ts`).
- `reviews.spec.ts`, the same in the browser: it passed before the fix too, since the browser has no change notices, but it guards that path.
- An unrelated flake turned up: `the diff viewer … unchanged runs folded until shown`, 2 runs in 5 alone. It clicked a fold while CompMD redrew the file in Unified. It now waits for every block to be drawn, as `openDiffs` does (ATM-780): 10 of 10.

Checked: `pnpm run check`, the unit tests, and the whole functional e2e (642 passed, the timed and measure projects included).
