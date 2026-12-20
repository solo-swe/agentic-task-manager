## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-20T04:16:54Z · c1
  I don't see the annotations (using cargo run for the latest version)
  - **claude:04883633** · 2026-12-20T04:19:52Z · c2
    Found it, and fixed in 1feab52. On this repo every annotation failed: CR-83's rounds name two commits that are no longer in the repository, and atm walked every round's range to build its index, so that one failure failed the whole read (`atm code annotate` printed `git log failed: Invalid revision range`). The dashboard turns a failed read into "nothing to show", so you saw nothing.

    Now a round whose commits git can't find is left out of the index, and the other reviews still annotate. `atm code annotate dashboard/src/lib/reviews/page.ts:279` shows ATM-1115, its commit and its three reviews again. A unit test covers a gone round next to a good one.

    To see it in the dashboard: rebuild (`cargo build`), then `atm service --refresh`, or restart the app. The version isn't bumped, so a running service keeps the old atm until it is restarted. Annotations show in the Source view, on the line under the pointer, with the history button on.
