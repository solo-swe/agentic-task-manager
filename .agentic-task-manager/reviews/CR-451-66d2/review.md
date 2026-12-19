+++
id = "01a28aa5-b663-712c-9a4d-9fe286f766d2"
number = 451
title = "Remove a remote project from a workspace, in the app and with atm"
status = "approved"
tasks = ["ATM-1107"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T19:34:05Z
updated = 2026-12-19T04:13:10Z
+++

A remote project, or all of a machine workspace's, leaves a workspace: from its right-click in the sidebar, from its card on the Workspaces screen, and with `atm workspace remove-project --machine`. Nothing on the machine changes, no connection is made, and the machine stays in your machines. The test report is `docs/test-reports/ATM-1107/report.md`.

**What to check**

- **atm** (`atm workspace remove-project --machine M (PROJECT | --all) [--server-workspace W] [WORKSPACE]`):
  - The entry is found among those the workspace lists of the machine (`entry_to_remove`, in `workspace.rs`), by the project's ID there, or else its name, as `add-project --machine` takes it.
  - Without `--server-workspace`, it searches all of the machine's workspaces. When several entries match, it refuses, naming each, and says what tells them apart.
  - The report's real run found that the first version searched only the machine's `default` workspace; that is fixed.
- **atm-lib**: `remove_from_workspace` keys an entry by `RemoteEntryKey`, a project's ID or `All`, in its server workspace. A machine's group goes with its last entry.
- **The app**: the new command `remove_remote_project` is registered, given its permission, and listed in I27 in `docs/security-architecture.md`. It writes only the workspace file, as `move_remote_project` does.
- **The dashboard**:
  - The remote project's right-click gets *Remove from &lt;workspace&gt;…*. It opens the Workspaces screen with `&remove=<page ID>`, which asks about the project's own entry, else about the all-entry of its machine workspace.
  - Each remote card has a ×, and asks in place, as a local project's card does. The tabs to close are those whose project no other entry lists.
- **Two fixes found while taking the report's screenshots**:
  - The right-click menu was drawn under the sidebar it opened from. Bits UI leaves its wrapper's inline z-index at `auto`; see `AppContextMenu.svelte`. The bug predates this task.
  - The tabs note said "Its 1 open tab … close"; it now says "closes".
- **Not run**: the real app on a real machine (the Docker harness), and the screenshots (`visual.spec.ts`, Docker). `docs/agent/commands.md` changed, so the release's sandbox run is due.
