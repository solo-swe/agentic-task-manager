+++
id = "01a263c2-f0ef-70bb-9489-9ab9a51f54c3"
number = 313
title = "The app unit-tested case by case, every command through the IPC on the mock"
status = "approved"
tasks = ["ATM-950"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T06:20:49Z
updated = 2026-12-11T06:22:03Z
+++

ATM-950: the app's unit tests, case by case. Coverage goes from 89.79% to 91.54%, and the floor is raised to match.

What to check:

- **Commands through the IPC.** `app_commands!` is the one list of commands, expanded for the real runtime (`commands()`) and for the mock in tests (`mock_commands()`); specta's list can't be generic over the runtime. `tests/ipc.rs` calls every command in build.rs's manifest by name through the mock's handler, behind the page's guard. Each command is reached (never "not found"), and arguments are read by their names and types.
- **Menu.** `front_menus` decides what the bar shows and is unit-tested; `menu/bar.rs` only sets the native bar. `Platform::current` is now one function per platform.
- **Session.** `restore(app, path, screens)` is tested on the mock: the windows come back, the pins too, and a frame is put back only when it's on a screen. The app's start now looks up the data folder and the monitors.
- **Removed.** The four read helpers only the integration tests used (they're now test helpers built on `fresh_*`), `front_or_new`'s dead branch, `external_url`'s host check (the `url` crate already refuses a web URL without a host), and the windows' local error mapping (replaced by the tested `From<tauri::Error>`).
- **Inline test modules moved out:** menu, session and windows.

Left for ATM-955, now in its description:
- Each command's `#[tauri::command]` line: llvm-cov counts the real runtime's expansion separately from the mock's, which is the one the IPC test runs.
- Code only the real app runs: the menu bar, the folder dialog, the opener, notifications, the release-only updater, the start.
