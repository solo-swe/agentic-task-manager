+++
id = "01a29238-f95b-72b5-bd8c-e5d4cfcb728c"
number = 494
title = "Review page: the toast for every update"
status = "approved"
tasks = ["ATM-1140"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T06:52:17Z
updated = 2026-12-20T07:16:07Z
+++

Others' updates to an open review are held behind one toast (docs/review-page-design.md §7): nothing on the page moves until you press Show.

What to check:

- **The toast**, bottom right, over the page: it counts what came (*2 new replies · 1 comment · 1 file changed · round 4*), with Show and Close. Closed, its count stays on the title row beside the round menu, and pressing that opens the toast again.
- **What is held:** others' new threads and replies; comments resolved, edited or gone; a live review's files that changed, came or went; a new round. A live review's files are compared by their change, not the revision they are read at, so a new tree with the same text changes nothing and shows at once.
- **What shows at once:** your own actions, and your own comments however they arrive; the header (a decision by someone else, the status), what you may do now, and your drafts. None of these move anything.
- **A new round** is offered (*Round 4 new*) and never switched to. A page whose address names no round shows the latest once you press Show.
- **The feed dropping** now says so over the page, bottom left, instead of pushing the diffs down.
- **Tests:** `lib/reviews/updates.ts`, the counting, is unit-tested case by case. The page's toast and its count have a component test. ATM-1114's Playwright cases for the toast, nothing moving (another person's comment, the feed dropping) and a new round no longer fail. The older review tests where an update from someone else arrives now press Show, then check that nothing moved. That includes the live review's frame-by-frame test, which samples through Show.

Not done: a decision made on a stale view isn't refused with the review's version. The header and what you may do update at once, so the decision buttons are already current, and atm's own refusal shows as before. No screenshots this sprint.
