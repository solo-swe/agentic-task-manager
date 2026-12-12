+++
id = "01a265a4-d25d-73f7-93eb-b8854cd52d9c"
number = 326
title = "The sidebar’s Projects section and the web chooser’s order"
status = "approved"
tasks = ["ATM-904"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T15:07:10Z
updated = 2026-12-11T22:45:28Z
+++

The sidebar's Projects section and the web app's chooser (docs/ui-simplification-design.md §3.1, §3.2, §4). The one layout, New Tab's going, the upgrade of saved tabs and the Try minimal invitation are split into ATM-961.

## What to check

**A project's place in its workspace's order** (commit f5f7a17)
- atm-common's `WorkspaceRecord::move_project`: before another project or last; itself is refused, and so is a project not listed.
- atm-lib: `Workspace::move_project` and `Workspaces::move_listed_project`.
- atm-api: `PATCH /api/v2/workspaces/<w>/projects/<p>` with `{before}`.
- The app's `move_workspace_project` command.
- The dashboard's `moveProject`.
- The security doc (I11, I27) and the API doc.

**The rows** (`app-tabs.svelte.ts`)
- A row is an `AppTab` with `home`: a project's ID, or `*` for All Projects.
- Rows come first, before the pinned tabs. `syncRows` keeps each workspace's rows in its order, and a row keeps its tab and history when reordered.
- Rows are never closed, pinned, frozen or moved by hand, and the app doesn't keep them as tabs (`kept`). They do survive a reload.
- `rowAddress`: a row starts at its project with no tab named, which opens on the first shown tab (ATM-903).

**The layout** (`+layout.svelte`)
- It syncs the rows from the workspace's list once that list is in. `listedIn` in the state prevents building one workspace's rows from another's during a switch.
- With no sidebar (project-focused), there are no rows.
- A row keeps its project's tabs. A task's, document's or review's page, or another scope, opens a new tab (`frozen.ts` `leavesRow`).

**The Sidebar**
- The Projects section sits above New Tab, Pinned and Open.
- Each row shows its name with its key, its logo or monogram, and a badge (`tab-rows.ts` `rowBadge`: `needsYou` plus the inbox's questions). All Projects is outlined and only shown with more than one project.
- Reordering by drag (among the projects' rows only) or ⌥↑ and ⌥↓ (`rowStep`), announced in a live region. A refusal shows the workspace notice.
- The rail shows the same rows on the same lines.
- The right-click menu (`context-menus.ts`) has Open in New Tab, Copy Link and the project's workspace items. Close Other Tabs leaves rows alone.

**The web chooser** (`ProjectSelector`): the projects in the workspace's order, then All Projects (only with more than one project), then Configure Workspaces….

## Tests

- Unit tests:
  - `app-tabs` (11 for rows), `tab-rows` (badge, homes, steps, sections), `frozen` (`leavesRow`), `context-menus` (a row's menu)
  - atm-common, atm-lib, atm-api and the app for the move
- Component tests: Sidebar (7 for the section) and ProjectSelector.
- e2e:
  - the app's Projects rows (click, own tabs, a page out opens a tab, the menu, ⌥↓ reorders through the fixture's `move_workspace_project`)
  - the chooser's order in `projects.spec`
  - `app.spec`'s tab selectors leave the rows out
- The CLI suite's `serve.test.mjs` covers the PATCH route, and the app's integration test checks the move against atm-lib's own call.

## Not here (ATM-961)

- ⌘1 to ⌘9 on the rows
- `/new` as the first row
- removing New Tab and the layout setting
- the upgrade of kept tabs

Until then, the app keeps an Open tab at whatever page it started on.
