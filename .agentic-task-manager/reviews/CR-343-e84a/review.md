+++
id = "01a26bbd-1421-719d-989b-c68dec08e84a"
number = 343
title = "A status change on 10,000 tasks back to 0.48.0 speed, with phase timings and bench targets"
status = "approved"
tasks = ["ATM-986"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T19:31:23Z
updated = 2026-12-13T02:01:12Z
+++

## What changed

CI's large-file benchmark went over its 8 s limit for a status change on 10,000 tasks (9.7 s and 9.8 s). It was a real
regression: a release build took 1.16 s against 0.48.0's 0.46 s.

**Found by profiling, with no profiler.** `ATM_TIMINGS=1` makes atm print each phase's duration to stderr
(`atm_common::timings::phase`, a guard that says its time when dropped; one environment read, cached, and nothing said
without it). `cargo make bench-profile` builds a release atm and runs a start and a done on the benchmark's
10,000-task file with timings on (`bench.mjs --profile`, so the generator stays in one place). `cargo make bench` runs
CI's check.

**The cause.** One status change read and checked `tasks.json` four times: once for the command's snapshot (about 200
ms), again under the lock in `apply` (200 ms), a third parse in `write_tasks` to tell a change that changed nothing
(230 ms), and a fourth for the output after the snapshot was dropped (175 ms).

**The fix** (`crates/atm-db/src/jsongit.rs`):
- The snapshot (`TaskSnapshot`) keeps the text it was parsed from. Under the lock, `apply` reads the file's text. It
  starts from the snapshot only when that text is still the file, and parses the file again otherwise. A file changed
  by someone else in between is never missed.
- `write_tasks` tells "nothing changed" by comparing records (the one read against the one written), not by parsing
  the file again.
- After the writes, the snapshot is what was written. A tolerant store reads the file again instead, so it can say
  what is wrong with it.
- `files.rs`: `read_task_text` and `tasks_of_text` split reading from parsing, and `load_tasks` is the two together.
- `changes.rs`: `record_change` borrows the record instead of cloning it.

Result: 0.50 s in a release build, against 0.48.0's 0.46 s. On the debug build CI checks, 1.75 s where it was 4.27 s
(the limit is 8 s).

**Also in this commit:** two unit-coverage gaps that `cargo make coverage-rust` found (CI doesn't run that gate):
- `decide.rs`'s unreachable "isn't a review's decision" arm is gone. A `ReviewDecision` is read from the command once,
  and the review's arm matches every case.
- The menu test built no submenu, because ATM-964 put the Workspaces menu behind its feature flag. It now turns the
  feature on and checks that a submenu is built.

## Please check
- `apply`'s reuse rule: the snapshot is used only when it was read strictly (a tolerant snapshot has no text) and its
  text equals the file's under the lock.
- "Nothing changed" now compares records, not JSON values. A no-op change on a file in another layout still writes
  nothing (tested). A record that would normalize something on write is no longer written by a no-op change. I think
  that is right: a no-op shouldn't rewrite the file.
- The new tests in `jsongit/tests.rs`: a file changed between the read and the change, changes in a row, a failed
  change, a tolerant store.

## Checks run
- `cargo clippy --workspace --all-targets -D warnings`, `cargo fmt`.
- `cargo make unit-rust`: 2,627 pass. `cargo make coverage-rust`: 100% in every crate.
- `cargo make integration-rust`: pass. `cargo make integration-cli` (the CLI suite): pass.
- `cargo make bench`: 10,000 tasks, write 1.75 s, merge 3.96 s. `cargo make bench-profile`: 0.50 s and 0.52 s.
