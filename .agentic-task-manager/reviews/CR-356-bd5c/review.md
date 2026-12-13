+++
id = "01a26dba-46bd-71a3-96ca-d1dbe976bd5c"
number = 356
title = "The switched-off app tests run again on every platform"
status = "approved"
tasks = ["ATM-997"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:47:34Z
updated = 2026-12-13T04:53:36Z
+++

CR-348, cause G: app tests switched off on one platform. None is now: 24 ran nowhere on Windows, 2 nowhere on macOS.

**Windows (24 tests, T-482's ignores).** Found the cause in Tauri 2.12.7 (`Webview::is_local_url`). On Windows, a call counts as the page's own only from the platform's page, `http://tauri.localhost`. The tests called from `tauri://localhost`, which is a remote page there. Tauri's ACL refused those calls ("Plugin not found") before the app's guard saw them. **The real app is not affected:** its page on Windows is `http://tauri.localhost`, which counts as local, and `navigation::may_invoke` lets it through (its unit test lists it).
- `navigation::PLATFORM_PAGE` and `PLATFORM_FRAMES` (test-only) are the platform's page and `CompMD` frame origins. Every IPC test calls from them.
- All 24 `ignore`s are removed: integration_tests.rs (21), navigation.rs (1), tests/ipc.rs (2).

**macOS (2 tests), as you said: isolate the menu code and leave it out of coverage.** macOS makes a native menu only on the main thread, and a test never runs there.
- `menu/native.rs` (`add`, the entries as Tauri's items) and `menu/system_items.rs` (`predefined`) are new adapters. `build` moved into `menu/bar.rs`, already an adapter, beside `refresh` and the new `remake`. `remake` is the "make the menus again after a workspace change" step, which used to live in `commands/workspaces.rs`'s `changed`. Each file is under 40 lines of code. The allowlist entries are in `tests/coverage/floors.json`.
- `each_platforms_menus_build` and `a_change_makes_the_menus_again_where_there_are_some` are removed.

**Also:** the completion test now runs the completer it finds. That covers `completion.rs` 221–222, which the gate reported as missed (an ATM-987 leftover).

**Other ignores:** the only one left in the workspace is atm-fs's sleeper, which is a helper process, not a test.

**Checks:** atm-app 216 passed, 0 skipped; clippy clean; `cargo make coverage-rust` 100% on every crate. Windows and macOS CI will confirm the rest.

`docs/windows-macos-failures.md` §G now records the cause and the fix.
