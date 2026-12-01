+++
id = "01a22f21-6352-706d-ba4b-51e753016484"
number = 206
title = "claim hold on Windows: one open, retries, tests that wait for events"
status = "approved"
tasks = ["ATM-823"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T01:04:06Z
updated = 2026-12-01T05:30:14Z
+++

The Windows `claim hold` test that failed on PR #65 (run 46540450397), found from that run's own log.

**What the log showed**
- The watcher followed the **right** process: pid 4604 is `/usr/bin/bash`, the shell running the test's line (its `ps` child has it as parent). So `shell_pid`'s MSYS rule held.
- The watcher was still alive afterwards: it hadn't given up, its renewal was just late. Four `git.exe` processes were running at that moment: each renewal reopened the project, and opening it runs git (the version control's check), plus `checked_out_branch` in every change. On a loaded Windows runner one renewal took longer than the 1.5 s the test's shell slept.

**atm (`crates/atm-cli/src/commands/claim.rs`)**
- The watcher opens the project **once**, not at every renewal, so a renewal costs fewer processes.
- It stops only when a renewal is **refused** (`Conflict`: no live claim, or another agent holds it). A renewal that fails otherwise (the store locked or being replaced, git slow, the project unreadable for a moment) is tried again at the next interval; the shell's end and `--until` still end the watch. Before, any error ended it, so a claim could lapse during a long command over a moment's trouble. That's a real fix for Windows users too (antivirus, editors and the dashboard reading the store).
- `the_watch_ends_on_a_refusal_only`: a table of outcomes.

**The tests (`tests/scripts/claims.test.mjs`)**
- *It renews while the shell lives:* the shell forgets the renewal, then **waits for a renewal to bring it back** (30 s deadline), instead of `sleep 1.5`. Each read and write is retried while the watcher replaces the file. The watcher's end: a 30 s deadline instead of 5 s.
- *It stops at --max:* the shell waits until the watcher has stopped (30 s deadline) and records it, proving `--max` stopped it while the shell still ran, instead of checking right after a fixed `sleep 2`. It reads `/proc` as the file's `alive` does, for CI's unreaped zombies.
- *Released:* a 30 s deadline.
- Nothing skipped or weakened: each assertion is the same, only waiting for its event.

**Checks:** the new unit test, the whole CLI suite (927 pass), clippy, fmt, Prettier, on macOS.

**Still to prove (the task's "done when"):** five green Windows runs in a row in CI. That needs `dev/0.46.0` pushed and CI dispatched five times (`gh workflow run CI --ref dev/0.46.0`), on your word.
