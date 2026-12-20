+++
id = "01a290f5-39e6-7079-be96-345ac31d934a"
number = 487
title = "Review page: the header on one page"
status = "approved"
tasks = ["ATM-1136"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T00:58:39Z
updated = 2026-12-20T04:12:03Z
+++

The review page's header on one page (docs/review-page-design.md §1–§4, §14): no Overview, Diffs or Comments sub-tabs. The files, the diffs and the threads show at once. Test report: `docs/test-reports/ATM-1136/README.md`.

## What to check

- **Header:** whose turn it is, Poke the agent, Request changes, the Approve split (▾ Other decisions) or Submit review, and More (Close review, Skip task, each opening the decision form with its Why box once the menu has closed).
- **The bar under it:** the Files and Threads toggles, the round menu (each round alone with its note's first line, the rounds since an earlier one, the whole review; a live review's Now), the review's tasks, and the open and resolved counts.
- **The threads sidebar** holds the old Overview's About (the facts on one line) and the Comments list, until ATM-1137.
- **A fix the narrower diffs showed** (`DiffCode.svelte`): a line number sat up to half a pixel off its text, a different way wrapped or not, from its row's whole-pixel rounding. Each number now takes that rounding back.

## Not as the design says, on purpose

- No Override and decide: the server has no `can` for it, and the page keeps no rules of its own.
- The old addresses still parse: `/diffs` and `/comments` open the one page, and going to a file still writes `/diffs`.
- The Files and Threads toggles are simple: not kept per review and no keys (ATM-1139).
- The diff tools bar stays in the middle pane until ATM-1138, and there is no toast yet (ATM-1140).
- Poke shows only on an open review the reader didn't write.
- The round notes list became the round menu's notes (`roundNotes` removed).

## Tests

Component tests (ReviewPage, ReviewHeader, ReviewOverview) and `page.test.ts` for the spans, labels and turn text. The e2e specs moved to the one page: `reviews.spec.ts`, `review-page.spec.ts`, `app.spec.ts` and `real-review.spec.ts` (it now times the diffs from the page's opening). They pass in Chromium and WebKit. Screenshots are left for the sprint's end.
