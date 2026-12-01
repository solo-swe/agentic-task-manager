+++
id = "01a230b7-b553-729b-bce4-c3c09c15413c"
number = 221
title = "Timeline: the routes, the app commands and atm project timeline"
status = "approved"
tasks = ["ATM-816"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T08:27:55Z
updated = 2026-12-01T08:28:33Z
+++

The timeline's reads (docs/timeline-design.md §4, §6): the routes, the app's commands and `atm project timeline`, on ATM-815's `atm_lib::timeline`.

- **The window** (`timeline::window_of`, shared by all three): `from` and `to`, each a date (`2026-11-01`: its day's start; for `to`, its last second) or an ISO time. Without `to`, now; without `from`, the 30 days before `to`; a blank value is none. A date that isn't one, or a window ending before it starts, is refused (`Invalid`: `400`, exit 2). `bucket` is `day` or `week`.
- **Routes:**
  - `GET …/projects/<p>/timeline?from=&to=&bucket=` (v2 and v1);
  - All projects': `GET <w>/timeline?from=&to=` and `api/timeline`, each listed project's sprints and releases only (`timeline::across`), named by its key, else its name; a missing or unreadable project is left out, and a bucket there is `400`;
  - read only, with an `ETag` (`304` while unchanged).
  - *Now* is to the minute, so a sprint or review still going (which runs to now) moves the answer once a minute, not on every poll.
- **The app's commands:** `project_timeline` and `timeline`, the same reads, in the capability. The page's IPC maps both routes to them, ready for ATM-817.
- **`atm project timeline [--from --to --bucket] [--json]`:** `--json` is the routes' answer. Without it, a plain list, oldest first (`timeline::lines`), of the window's own events only: a sprint or review that began before the window is drawn across it, but its start isn't listed. With a bucket, a line per day or week of task counts.
- **Docs:** `docs/multi-project-api.md` §2.5b, `docs/agent/commands.md` (the command; task names in it are data), and the security doc's entry for the reads.

Worth a look: caching. The design's §4 said "cached by the files' versions, as the stats are", but the stats have no cache either. The `ETag` here is of the answer: a poll of an unchanged window is a 304 that still reads the files. If the page's polling makes that slow (ATM-817's timed test of a year's window will tell), a cache keyed by the store's stamp and the reviews' and inbox's versions is the next step. All projects' read lists the workspace's projects as the projects route does (their summaries included), then reads each one's timeline.

**Tests:**
- atm-lib: the window (defaults, dates, times, a day's edges, refusals), `across`, the plain list (each kind in words, oldest first, buckets, only the window's own events).
- atm-api with a fake atm-lib: each query's window and bucket, bad ones refused before atm-lib is asked, the `ETag` and 304, each refusal; All projects' over a workspace with a missing and an unreadable project, no bucket.
- The app: both commands, their defaults and refusals, refused from elsewhere.
- CLI scenarios: the list, `--bucket week`, `--json`, an empty window, refusals.
- The page's IPC mapping.

cargo test (workspace), clippy, fmt, the CLI suite, `pnpm run check`, unit tests (2299) and the full functional e2e (686) pass. The CLI suite's run hit one connection reset in the documents-listing serve test, while files ran side by side; it passes alone and in the file runs.
