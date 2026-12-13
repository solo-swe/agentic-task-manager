+++
id = "01a2641d-9157-75f1-b320-9d8708157bff"
number = 318
title = "Thin mains over a tested run, the CLI's and the app's"
status = "approved"
tasks = ["ATM-955"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T07:59:49Z
updated = 2026-12-11T08:02:19Z
+++

Thin mains, the CLI's and the app's, over a tested run (ATM-955).

What to check:

- **The CLI**: `main.rs` only reads the process (arguments, folder, `--dir`) and calls `cli::run`, which returns the exit code. `cli/tests.rs` runs one line of each command group through `run` on a project in memory, and covers the reminder an agent with an open review gets and what it hasn't read.
- **Who runs atm** comes from the runtime: `actor.rs` takes a `ProjectRuntime`, whose new `git` part is faked by `MemoryRuntime::asking(ScriptedGit)`.
- **The hooks' standard input** is read once, by `standard_input.rs`, and kept in the `WorkingFolder`.
- **The app**: `lib.rs` builds the app in `app()` and hands what its windows tell it to small functions, tested on the mock runtime (`tests/lifecycle.rs`). The real start is `start.rs`, `start/events.rs` and `unreadable.rs`.
- **The decision the task asked for**: code only the real program runs is an allowlist entry with `run_by: program`. It is held to the adapter's line limit and listed by `coverage-combined` with what runs it, but not required to be covered. `#[tauri::command]` lines are no longer counted.
- **Floors**: atm-cli 98.39, the app 96.99, atm-lib 99.12.

Checks run: clippy (workspace, `-D warnings`), fmt, `coverage-rust`, `coverage-combined`, the repository checks (838 passed), and the CLI suite (959 passed, 0 failed).
