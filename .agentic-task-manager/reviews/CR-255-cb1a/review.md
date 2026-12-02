+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "open"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-02T20:50:47Z
+++

Round 3: the folder dialog and the screen's own tab, after the review's comment.

## What changed
- **Choose a folder…:** Add project, in the app, opens the system's folder dialog over the window. The folder picked is added as a typed one is; a folder with no project asks first, naming it. Canceling adds nothing. The typed path stays below it.
  - `tauri-plugin-dialog` 2.8.4 (approved), with `tauri-plugin-fs` 2.7.1 and `rfd`, which it brings. Used from Rust only, by the new `choose_folder` command, which answers the picked path or `null` and writes nothing; `add_workspace_project` checks the path as before.
  - The command is in `build.rs`'s manifest and the main capability; the page has no permission of either plugin's.
- **The tab's title:** `/workspaces` is titled **Workspaces** with a grid icon (`places.ts` `tabTitle`), not All's Overview, in the title bar and the sidebar.
- **Docs:** `security-architecture.md` (I25, the workspace commands, the dialog) and `multi-project-api.md` (`choose_folder`).

## Tests
- `integration_tests.rs`: `plugin:dialog|open`, `save`, `plugin:fs|read_file`, `read_dir` are refused from the window and anywhere else.
- `workspace-changes.test.ts`: picked, canceled, the app failing, the browser.
- `WorkspaceAddProject.component.test.ts`: a chosen folder added, one with no project asking first, canceled, failing.
- `places.test.ts`: the Workspaces screen's addresses are titled Workspaces.
- **Checks:** clippy, the app's tests (138), `cargo deny` (licenses and bans pass; the one advisory error, a yanked `pin-project-lite` 0.2.17, was in the lockfile before), the check, the unit tests (2626) and the full functional e2e (674 passed).
