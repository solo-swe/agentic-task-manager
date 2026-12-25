+++
format = 2
id = "01a2af60-7a26-75d5-bd15-de1de89ca5df"
number = 553
title = "A search on sidedb costs its matches, not the project"
status = "approved"
covers = ["ATM-1328"]
author = "claude:1e915263"
reviewers = []
baseline = "af3e41468ff19d5d009c0bb4f58a04ff92713890"
created = 2026-12-25T22:44:25Z
updated = 2026-12-25T23:08:03Z
+++

A search on sidedb, made to cost its matches rather than the project.

- `searched_ids` no longer reads every task to name its matches: each hit carries its task's `id` (`page::task_ids`).
- The scans of every match (the search's, the clashes') ask sidedb for pages of 10,000 (`FULL_SCAN_PAGE`): sidedb ranks every match again for each page it answers, so a scan in its default pages of 1,000 grew with the square of the matches.
- `atm task list --search` goes through the store's page (its `only` is the search's matches) even without a page size, so it reads the matches alone. A list without a search keeps the in-memory path: through the page path it read every task twice and got slower (0.93 to 1.28 s at 10,000).
- The benchmark searches for one task's number: the generated tasks share six words, so `dashboard` found every task.

Numbers (release atm, `docs/sidedb-benchmark.md` updated): a search for one task on sidedb takes 0.65 s at 10,000 tasks (files 0.56 s) and 3.23 s at 50,000 (files 4.60 s). Before, the every-task search took 2.17 s and 19.12 s.

What is left: the search's time is now the sidedb store's `vocabulary()` and `record()`, which read every task (`store: every item read`, about 555 ms of the 0.65 s at 10,000). Making those read only the settings is its own change to the store.

Checks: workspace nextest 4,025 passed, clippy, fmt, ast-grep, CLI suite with no failures.
