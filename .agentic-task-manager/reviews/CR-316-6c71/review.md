+++
id = "01a263ee-73c3-7514-90f4-70b8120d6c71"
number = 316
title = "Unit coverage: waiting on the runtime's clock"
status = "approved"
tasks = ["ATM-953"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T07:08:21Z
updated = 2026-12-11T07:38:48Z
+++

Step 8 of the plan to 100% unit coverage: what waits, waits on the runtime's clock, so no unit test waits in real time.

What to check:

- **`Clock` (atm-common)** gains `wait(told, at_most) -> WakeUp` and `pause(span)`. `SystemClock` waits on the
  channel and sleeps. `FixedClock` runs the next event a test scripted (`meanwhile`), then ends at once: told if a
  change was told, otherwise with its time passed, its time moved on.
- **atm-lib `review_listen::wait` and `watch`** count the time left by what each wait took; a told wait's time is
  the system's own, to the sub-second, so the CLI suite's 1 s timeouts keep their meaning.
- **Behavior:** the watch's and the inbox's cursors record when they were written (`written`, on the runtime's
  clock); the inbox reads the reviews changed since then rather than since the cursor file's time. A cursor written
  by an older atm has no `written` and falls back to the file's time.
- **The claim watcher** (`claim::watch`) pauses on the runtime's clock and takes the command's `WorkingFolder`.
- **Tests:** atm-common's clock tests; atm-lib's listening tests rewritten on scripted events (no thread, no sleep),
  new: woken by another change, a comment while watching, time up over rechecks, a live review open; the CLI's
  `review/listen/tests.rs` (wait, watch, inbox as text and JSON, exit codes); the claim watcher's clock paths.
- **Floors:** atm-cli 87.41 to 88.8, atm-lib 98.96 to 99.
- Left for ATM-954: the watcher's renewals while its shell lives, and a watch ending when its shell goes (both ask
  the system about processes).
