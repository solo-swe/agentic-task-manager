+++
id = "01a265ca-db95-778e-992b-98c244089bd9"
number = 332
title = "The web app reaches other workspaces through Configure Workspaces, the leftover selector gone"
status = "approved"
tasks = ["ATM-907"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:48:43Z
updated = 2026-12-12T05:01:17Z
+++

The web app reaches another workspace through **Configure Workspaces…**, as docs/ui-simplification-design.md §4 says. It no longer has a selector beside the chevron.

**What changed**
- **Removed:** `WorkspaceSelector.svelte`, its test and its CSS. The sidebar switcher's `⋯` keeps `.workspace-option`.
- **Workspaces screen:** the web app's button is now **Open workspace**, which opens that workspace's page via `dashboard.openWorkspace`. The app keeps *Make active*, since its sidebar has the switcher.
- **Empty workspace:** its *No projects yet* note has no chevron, so it now links to *Configure Workspaces…*. Without this, a web window in an empty workspace had no way out.

**Two bugs found on the way, both fixed**
1. **The screen's steps dropped `/w/<w>`.** Choosing a row, *New workspace*, *Cancel* and the step after a deletion all went to bare `/workspaces`, which is *default*'s. So on the web, a window in another workspace quietly switched back to *default*. They now go through `dashboard.workspacesScreen`, which keeps the workspace.
2. **Coming back looped to the screen.** `openWorkspace` remembered the Workspaces screen as the page a workspace "last showed". So going back to a workspace you had left from the screen opened the screen again. It now remembers the page shown before the screen, or falls back to the landing page.

**Tests**
- e2e, `workspaces.spec.ts`, with two workspaces: the title row shows no selector (the chevron is followed directly by the version chip). The test goes through Configure Workspaces… and Open workspace into the empty one, then via the note's link and Open workspace back to *default*'s project. Also covered: `/` opening the workspace opened last.
- `WorkspacesPage`: web vs app buttons, and the screen's steps staying in another workspace.
- `state.test.ts`: coming back to a workspace left from the screen.

**Checks:** the functional e2e (svelte, webkit, timed) passes apart from the screenshots. vitest, svelte-check and eslint are clean.
