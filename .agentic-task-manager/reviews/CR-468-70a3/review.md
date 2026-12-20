+++
id = "01a28d53-9016-76d2-b1be-19ec631670a3"
number = 468
title = "A review page loads in a fraction of a second"
status = "approved"
tasks = ["ATM-1134"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T08:03:13Z
updated = 2026-12-19T08:24:18Z
+++

CR-453's page took 14 s because each round's tree was rebuilt over and over. Now each round's tree is rebuilt once per load: 0.36 s for any view of CR-453 on a release atm (CR-459: 0.11 s).

## The cause
Rounds of the review's own commits have no tree of their own: each is rebuilt from the round before it, back to the first. The page asked for trees once for the view and twice for each chain and draft, and every ask rebuilt every round before it.

## What to check
- `crates/atm-review/src/rounds.rs`:
  - `round_tree` takes a tree its rounds kept (`RoundDiffs::kept_tree`) and keeps one it rebuilt (`keep_tree`); both are provided methods that do nothing by default;
  - `RoundTrees` keeps them for as long as it lives.
- `crates/atm-lib/src/review_pages/view.rs` (`shown_with`) and `atm review show --round` read their rounds through `RoundTrees`.
- The page (`ReviewsTab.svelte`): after 2 s, "Loading CR-N… still reading it, N s" counts the seconds. A failed read already showed atm's message, and the e2e test now checks it.

## Left out, for you to decide
- **Keeping trees between loads.** The task asked for this, but here a second load costs the same as the first. The budget is met without it (0.36 s against 500 ms). Rebuilt trees are loose objects in git, which `git gc` can prune, so a kept tree needs a check that it still exists. The task also asks that the cache be the one ATM-1071's recipes use, and that cache doesn't exist yet (only `RecipeKey`). `kept_tree` and `keep_tree` are the hook for it. Say if you want it here rather than with ATM-1071.
- **The benchmark.** The new unit tests count the diffs read instead (once per round, none on a second load from rounds that keep trees), which the task allowed.

## Tests
The Rust workspace, clippy, fmt and checks pass. The reviews and app e2e specs pass; the only failures were the visual screenshots, which compare only in Docker. Coverage misses the same 40 lines as before. UI test report: [docs/test-reports/ATM-1134/report.md](docs/test-reports/ATM-1134/report.md).
