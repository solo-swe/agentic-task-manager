+++
id = "01a28d97-636a-7065-8185-71a73821d5ab"
number = 470
title = "Comment, reply, resolve and edit answer at once"
status = "approved"
tasks = ["ATM-982"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T09:17:18Z
updated = 2026-12-19T09:53:59Z
+++

Comment, reply, resolve and edit answer at once; an agent's commands no longer wait on a full diff.

**Measured first** (a release atm on a clone of this repository, CR-453, `ATM_TIMINGS=1`):
- An agent's command took ~560 ms once a review of its work had changed: the review listener's `work_of` diffed the whole working copy (`git add -A` into a temporary index). It now asks `git status` for the uncommitted files (`VersionControl::uncommitted_files`): ~135 ms.
- On the page, each write took ~10 ms, then the page read the whole review again: ~360 ms, 250 of them building the round's diff, which a comment doesn't change.

**Changed:**
- A comment's, a reply's, a resolve's and an edit's answer carries `change` (`review_pages::review_change`): the review's header, the chain the comment is in (its comments, not its place), `needs_you` and `can`. The REST routes and the app's commands send it.
- The page applies it (`withChange`) and drops any read still on its way: a chain it shows keeps its place; a new one on the round shown is placed as atm places it there (at its lines, never drifted, in view). A new chain on another round, or on a live review's working copy (which the comment makes a round), and an answer without `change`, still read the page.
- A write now takes ~60 ms end to end, the page included.
- Timing phases for the review page and the listener (`ATM_TIMINGS=1`).
- Fixed on the way: the lint error CI's lint job failed on (`{' '}` in the review's loading line).

**Not here:** Approve still reads the page after it: a decision sends the drafts, whose places only a read gives. The `ReviewStore` API (change feed, versions, queries) is ATM-1147.

**To check:**
- `crates/atm-lib/src/review_pages/page.rs`: `review_change` shows the same chain, header and `can` as the page (its test compares them).
- `dashboard/src/lib/reviews/page.ts` `withChange`: when a new chain is placed locally, and when the page reads instead.
- `dashboard/src/lib/shell/ReviewsTab.svelte` `applied`: the read in flight dropped.
- The e2e: a reply shown with no read of the review; a comment and a reply timed against the 200 ms budget (with the browser's clock: the fake clock's frames aren't painted ones).

Seen while testing, not changed: `reviews.spec.ts`'s "Final on a live review … redraws nothing" failed once in a run of the review specs on 4 workers, and passed 16 of 16 repeated alone on 4 workers.
