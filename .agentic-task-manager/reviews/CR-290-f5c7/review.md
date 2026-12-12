+++
id = "01a260cf-db79-7430-86e0-6aa7515ef5c7"
number = 290
title = "The CLI’s process-bound commands: unit-tested where they decide, the processes integration-only"
status = "approved"
tasks = ["ATM-927"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T16:36:04Z
updated = 2026-12-10T17:05:13Z
+++

The CLI's process-bound commands, as decided: what decides something is unit-tested, what only runs a process stays the CLI suite's.

What to check:
- `main.rs` (`src/tests.rs`): the command line (`--dir`, `--json`, global options, `--agent`), the command table (one row per kind of command: filter, refresh, renew, remind), error reports (the JSON line now goes through `output::err`), parse errors' codes; `renew_own_claims` and `remind_to_watch` now take a `WorkingFolder`.
- Completion: `Values` takes a `WorkingFolder`, so each completer is checked on a memory project; `candidates_in` for a folder, `candidates` opens the shell's. The shell is a `Shell` value enum with `activation`.
- `atm service`: the decisions tested on a `TestDir` state folder. `started_as_recorded` takes the start time instead of the process.
- `claim heartbeat --auto`: the hook's stdin read as a `HookCall`; the renewal is `renew_due_claims_of(actor, folder)`.
- Left integration-only: `process.rs`, the server's start and stop, `hold`'s watcher and the watcher's loop, `atm db init`'s setup. The watcher and `init` open a project by its folder; that is ATM-929's to change.
- No behavior change.

Checks: clippy clean; 1,954 unit tests, 199 integration tests, 838 repository checks and the CLI suite pass.
