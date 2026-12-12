+++
id = "01a260c9-df21-7649-9592-c7c3d9ee6426"
number = 289
title = "The app's window commands and the server's start: unit-tested where they aren't process-bound"
status = "approved"
tasks = ["ATM-926"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T16:29:32Z
updated = 2026-12-10T17:31:56Z
+++

The app's window commands and the server's start (ATM-926), as decided case by case.

What to check:
- The app's window commands (`app/src-tauri/src/commands/windows.rs`, 0% to 93% of lines): `commands/windows/tests.rs` calls each as the page does, from a mock app's window, its state on `MemoryRuntime`'s workspaces.
  - Subscriptions to a workspace and to a project tell of a change until their own window ends them; another window can't end them.
  - Each refusal keeps nothing.
  - A window's links wait for its page.
  - The agents' skills are read and installed in a `TestDir`.
- `AppState::new(workspaces, folders)`: the folders the agents' skills are read from and installed in (`UserFolders`) are now the state's. The app passes `UserFolders::of_user()`. The two commands no longer read the user's folders themselves. The app's integration tests (`state_in`) keep them inside their scratch state folder.
- atm-api (`crates/atm-api/src/lib.rs`):
  - `serve` keeps only what binds ports and waits for signals; that part stays with the CLI suite's `atm service`.
  - `ServerFacts::of(runtime, port)` builds the facts, and `ServerFacts::write_record` writes the record.
  - The new `tests.rs` covers:
    - the facts, and every request `serve_request` takes: the Host, the methods, the page and its policy, whoami, the version check, a read from another site, the assets;
    - each check of a change, and one that passes to its route;
    - the session token in the page, `same_token` and `from_another_site`;
    - the record (private) and `forget` (only this process's).
- The app's start (`lib.rs`) stays integration-only. The handoff says why, and suggests the run loop's window events as a possible later unit.
- Handoff and diagram: ATM-926's section, plus CR-282's outcome (ATM-929, ATM-930).

Behavior: none in a real run.

Checks: clippy clean; 1932 unit tests; 199 integration tests; repository checks 838; the CLI suite.
