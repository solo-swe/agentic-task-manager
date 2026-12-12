+++
id = "01a2612a-f965-72ad-a9ca-b4cac4398502"
number = 292
title = "Time typed: atm-common’s Instant, the clock’s, in every crate"
status = "approved"
tasks = ["ATM-933"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T18:15:36Z
updated = 2026-12-10T18:37:57Z
+++

Time typed, as CR-283 asked: "i64 -> Instant, and used as such everywhere". The handoff's "ATM-933" section has the whole account.

What to check:
- `crates/atm-common/src/instant.rs`: atm's own `Instant` (UTC, to the second). It is read and written exactly as atm writes a time (`Display`/`FromStr`/serde), ordered, and moved by `Duration`. Also: `duration_since`, `seconds_since` (signed), the calendar fields, `days_until`/`end_of_day`, `parse_rfc3339` (a time a person types), `From<SystemTime>`. It is not `std::time::Instant`, which can't be written to a file or compared between processes.
- `Clock::now() -> Instant` (`now_iso`/`local_now` gone); `FixedClock::at(Instant)`. `time` is private to atm-common.
- Every crate on `Instant`/`Duration`: the task's methods and readers, sprints, releases, the inbox, reviews, claims and leases, workspace entries, the lock, summaries, the timeline, stats, server and process start times. `Project::now()`; `MemoryRuntime::NOW` is an `Instant`.
- A time given on the command line (`vcs merge --at`, `release add --released-at`, `review watch --since`) is parsed at the CLI's edge; atm-lib takes the `Instant`. Their refusals moved from atm-lib's tests to the CLI's.
- Kept as numbers on purpose: the review watch's lease and reminder files (Unix seconds, their format), the claim watcher's `--until` (fractional seconds), file stamps (nanoseconds), the stats' milliseconds (the dashboard's unit), days (`YYYY-MM-DD`), the merge drivers' raw comparisons.
- Behavior: files written are byte for byte the same (the CLI suite proves it). A stored time that isn't one now reads as absent where it was echoed (listed in the handoff's ATM-933 section). `release edit --released` without a time uses the project's clock. A `--at` merge time is stored normalized. The hidden `_claim-watch --started` takes a time.

Checks: clippy clean; 2186 tests; repository checks 838; the CLI suite (926 ok, 0 failed).

Left: ATM-931 (the server record a `ServerRecord`), ATM-932 (a task of typed fields), ATM-934 (`ProjectInfo`); ATM-925, the audit.
