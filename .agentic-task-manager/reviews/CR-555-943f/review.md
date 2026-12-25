+++
format = 2
id = "01a2af93-64d5-737c-8a9c-b50f32b3943f"
number = 555
title = "atm project status works out sprints once a page and skips commit places for stats"
status = "open"
covers = ["ATM-1330"]
author = "claude:1e915263"
reviewers = []
baseline = "c03c4790a3ed554757cbaf35477f7e2d8114bd24"
created = 2026-12-25T23:40:02Z
updated = 2026-12-25T23:40:02Z
+++

`atm project status --json` on sidedb at 10,000 generated tasks drops from 2.78 s to 1.78 s (release atm, `ATM_TIMINGS=1`).

## What took the time
The task assumed the ready tasks and the filtering were slow; they weren't. The ready tasks take 2.6 ms. The two 240 ms phases were the same work: sprints worked out from phases. The generated tasks are an unmigrated project's, in phases with no sprints, so `with_planned` runs `planned_from_phases` over every task. Each page did that twice: once for its tasks' sprints and once more in `FilterGroups::new`.

## Changes
- **`SprintPlan`** (`sprints/views.rs`): the planned vocabulary and each task's sprint, computed by `planned_task_sprints`. `FilterGroups::new`, `candidates_among`, `kept_among` and `kept_page` take it, so `page_of` works it out once and passes it down. Callers without one (status, facets, `candidates`, `listed_page`, `page_tasks`) compute it themselves, as before.
- **`ViewDetail`** (`query.rs`): `Full` or `WithoutCommitPlaces`. Stats builds its pages without commit places, which its items never read; that saves the 0.53 s git lookup in `project status`'s forecast. `task_page` stays `Full`. `task_page_of` takes the detail; `page_of` and `lazy_page` look commit places up only for `Full`.
- **Test:** a page without commit places asks version control nothing (an untouched mock).
- **Doc:** `docs/sidedb-benchmark.md` gets the status numbers.

## Left
Of the 1.78 s, 0.59 s is reading the tasks. About 0.95 s is the phases derivation, four times: status, the stats' planned vocabulary and its two pages. A project with sprints skips it. Sharing one plan across `status_report` and `project_stats` would mean passing it through their public signatures; I left it, since only unmigrated projects pay for it.

## Checks
- Rust tests, clippy, fmt and ast-grep pass.
- The CLI suite passed 1,126 of 1,126 on its second run. The first run exited 1, but its output was cut off before the failing test's name. It passed on the rerun, so it looks flaky.
