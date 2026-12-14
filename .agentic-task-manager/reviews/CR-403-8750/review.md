+++
id = "01a275dc-1891-72d1-b65d-a22b7af78750"
number = 403
title = "The Workspaces screen lists a workspace's remote projects, by machine"
status = "approved"
tasks = ["ATM-1053"]
author = "claude:04883633"
reviewers = []
created = 2026-12-14T18:41:28Z
updated = 2026-12-14T19:13:26Z
+++

The Workspaces screen lists a workspace's remote projects after its own, grouped by machine (*On box*), and counts them, in its heading and in the left column (ATM-1049's F3; docs/remote-projects-design.md §2).

**What to check**
- atm-lib: `Workspace::remote_members()` and the workspaces' summary, which counts the usable remote entries.
- atm-api: `GET api/v2/workspaces/<id>/members` answers `{members, remote}`; its ETag moves when a remote entry is added. The app's `members_of` answers the same.
- Dashboard: `loadRemoteMembers`, `byMachine` and `remoteEntryLabel` (`workspace-screen.ts`); `WorkspaceEditor.svelte`'s groups, with the machine's state in the heading when it isn't connected. The empty message shows only when there are no remote entries either.
- **Second commit (34ce48e):** the editor reads its lists again whenever the workspaces are reloaded, not only when it opens. The rerun of ATM-1049 found that a project added through the Add machine dialog didn't show until the screen was opened again.
- Docs: `docs/multi-project-api.md` and `docs/security-architecture.md`.

**Tests:** unit, component (a new one for the reread) and e2e (`remote-projects.spec.ts`, the Workspaces specs: 22 pass).

**Test report:** [docs/test-reports/ATM-1053/report.md](docs/test-reports/ATM-1053/report.md), from ATM-1049's run in the real app against Docker machines.
