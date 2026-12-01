+++
id = "01a22f5e-b4c5-7337-91e6-71b2f4aecc85"
number = 211
title = "Timeline events in atm-lib: a window, buckets, each kind"
status = "approved"
tasks = ["ATM-815"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T02:11:05Z
updated = 2026-12-01T05:31:18Z
+++

The timeline's events in atm-lib (docs/timeline-design.md §2, §4), `atm_lib::timeline`: one place for the CLI, the routes and the app (ATM-816 next).

- **A window** (from, to, both included) and an optional **bucket** (a UTC day, or a week from Monday).
- **What it gathers:**
  - sprints overlapping the window, one still going running to now, a planned one only when it has dates (as you answered on CR-203);
  - releases made in the window, or planned in it by their target;
  - tasks started and done only, the archive included (an archived task is done unless skipped); with a bucket, counts per bucket instead of each event;
  - reviews open at any time in the window, with their rounds in it and their decision (approved or closed; changes asked isn't one);
  - inbox items added, injected and discarded, the archive included.
- **A pure function** (`events_in`, from plain sources) and `timeline(project, …)` reading the store, so the rules are tested as tables without a store.
- **Left out on purpose:** git tags as releases (the design's §4 mentions them; atm's own releases carry the dates, and reading tags would put git in a read path). **Caching** by the files' versions is the routes' `ETag`, as for the stats: ATM-816.

Worth a look: a review's decision time is its header's `updated` (the decision is its last change), and an open review spans to now, so a long-waiting review shows across the window.

**Tests:** 9 tables of cases: the window's edges, buckets (midnight UTC, Monday), tasks (each kind, the archive, a skipped one, the last second, after the window, per week and day), sprints (before, across, going, planned with and without dates, later), releases (made, planned, outside, undated), reviews (decided, waiting, closed before, changes asked), inbox (added, injected, discarded, outside, restored), an empty project, and a project read from its store. clippy and fmt pass.
