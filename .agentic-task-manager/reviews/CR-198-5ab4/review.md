+++
id = "01a22e33-6f65-74f8-a838-0bb15c345ab4"
number = 198
title = "Inbox: states from its tasks, as filters"
status = "approved"
tasks = ["ATM-798"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:44:12Z
updated = 2026-11-30T22:34:40Z
+++

The inbox page's filters by what became of an item (IN-16): **Not processed** (was *Open*), then *Injected* split into **Tasks created**, **Planned**, **In progress** and **Closed**, then **Discarded** and **All**, each with its count.

**How an injected item is placed** (`dashboard/src/lib/inbox-outcome.ts`), from its tasks' states:
- **Closed:** every task done or skipped (an archived task counts as done, as atm already says).
- **In progress:** at least one at work, in review, blocked or done, the rest not all closed.
- **Planned:** at least one in a sprint, none started.
- **Tasks created:** otherwise.
- A skipped task says nothing of work started: *one skipped, one to do* is by the one to do.
- A task atm can't find is left out. An item none of whose tasks are found stays under *Tasks created*.

**atm:** `task_states` now gives a task's `sprint` when it has one (`crates/atm-lib/src/inbox.rs`), for this project's tasks only. A task of another project has no sprint, because atm reads only its name, status and kind from there, so such a task is *Planned* only once started. Worth a look: whether that's fine, or the other project's sprint should be read too, which would add to what is read across projects (security doc).

**The page** asks atm for every item once, and the filters and counts are worked out from that answer. Another filter is no new request (a test holds this; before, the effect asked again on any change of the address). An old `?state=injected` link opens the default filter.

Tests: each derivation as a table (mixed states, archived, missing, no kind, another project's), the filters and counts, the address, and component tests of the filters. The checks, clippy, the atm-lib inbox tests, 2204 unit tests and the full e2e (663) pass.
