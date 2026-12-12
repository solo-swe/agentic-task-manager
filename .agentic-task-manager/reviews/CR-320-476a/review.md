+++
id = "01a26450-4800-7548-8967-e54c4e25476a"
number = 320
title = "Every crate at 100% unit line coverage"
status = "approved"
tasks = ["ATM-956"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T08:55:12Z
updated = 2026-12-11T09:07:50Z
+++

Every crate is at 100% unit line coverage (the adapters left out), and every floor in tests/coverage/floors.json is 100. `cargo make coverage-combined` runs every line of every adapter, or lists it as the program's own.

What to check:

- **Each case its test.** The new tests cover a review store that can't be read (a watch, the inbox, the hook), an archive that can't be read (stats, status, timeline), a project whose settings name an unknown store, a drafts or session file whose folder can't be made, the other projects' labels in the summary, a live review covering a finished task, a task listed without an ID, task data over the limit in the app, a New Window whose label is taken, and a restore without the main window.
- **Merged branches.** Where a part kept in memory never fails (`MemoryStore`'s vocabulary and archive, the review store's create), the error is read in the same expression as the success. Is any of these hiding a case that should have its own test?
- **New adapters on the allowlist** (`floors.json`). Each is the system's part that the mock runtime or a debug build doesn't have:
  - `reviews/live/watch.rs`;
  - the CLI's `output/process.rs` and `completion/shell.rs`;
  - the app's `updates/check.rs`, `install.rs` and `restart.rs`, `folder_dialog.rs`, `badge/notification.rs`, `external/opener.rs` and `windows/maximize.rs`.
  
  Their rules moved out and are unit-tested: `lock_taken`, `opener_on`, `is_task_file`, `shows_change`, `due` and `member_tasks`.
- **Behavior kept.**
  - `menu::chosen` returns `ControlFlow`, and the app's start calls `exit(0)` on Quit.
  - The badge lost its `'0'` glyph, which was never drawn.
  - The I24 security check now reads `opener_on`, the same three programs as before.
- **Checks run.**
  - clippy, both with and without all features; fmt.
  - Every unit test (2517), the integration tests (198), and the CLI suite (959 pass, 0 fail).
  - `pnpm run test:checks`.

Found on the way and not changed: `atm review live --task T-9` opens a live review that names a task the project doesn't have, where `atm review create` refuses it.
