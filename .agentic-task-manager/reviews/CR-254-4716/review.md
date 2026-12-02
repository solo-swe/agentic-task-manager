+++
id = "01a237b3-c5da-7594-8d61-db6cad894716"
number = 254
title = "The Workspaces menu, and each workspace’s mark and name in the title bar switcher"
status = "open"
tasks = ["ATM-846"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:00:58Z
updated = 2026-12-02T18:37:49Z
+++

The Workspaces menu in the app's menu bar, and each workspace's mark and name in the title bar's switcher (docs/workspaces-sidebar-design.md §6, §7).

## What changed
- **The Workspaces menu** (`app/src-tauri/src/menu.rs`), between Go and Window on every platform:
  - each workspace in the user's order, labeled by its icon and name (its ID without a name), the one shown checked;
  - Next Workspace and Previous Workspace;
  - New Workspace…, Configure Workspaces… and Add Project to Workspace….
  - It has no shortcuts. The Go menu's Workspace submenu moved here; Go keeps the projects.
- **Rebuilt when the workspaces change:** each of the app's workspace commands (ATM-840) rebuilds the menu bar after it succeeds, on the main thread (where menus are made), and only where there is a menu bar. On Windows and Linux the page draws the menus from `menu`, which reads the workspaces as they are.
- **What the page does** (`menu-actions.ts`):
  - **Next/Previous** move through the workspaces in the user's order, around the ends; with one workspace, nothing happens.
  - **The other three** open the Workspaces screen: New on `/workspaces?new`, Configure on `/workspaces?w=<shown>`, Add project on `/workspaces?w=<shown>&add` (`address.ts`'s `workspacesPage`).
- **The switcher** (`WorkspaceSelector.svelte`) shows each workspace, and the one shown, by its mark and name. A new `ui/WorkspaceMark.svelte` draws the mark: its emoji, else its name's initial, on its color (the projects' palette by name, `project-colors.ts`'s `workspaceColor`), else a neutral one. The sidebar's switcher (ATM-843) can use the same mark.
- **The page reads the look:** `loadWorkspaces` now keeps `name`, `icon` and `color`, each only as a non-empty text.

## Tests
- **Rust:** the Workspaces menu on each platform with no workspace, one and several (labels, the one checked, its own items, no shortcut, between Go and Window). Labels by icon and name in the user's order, and after a rename. The Go menu no longer lists workspaces. The menu order per platform; the places.
- **Unit:** Next/Previous (around the ends, one alone), the screen's three items, `workspaceAfter`'s table, `workspacesPage`, the look kept by `loadWorkspaces`, `workspaceColor`.
- **Component:** `WorkspaceSelector.component.test.ts` checks the mark, the color and the name; an initial without an icon; neutral without a color or with an unknown one; hidden with one workspace.
- **e2e:** `workspaces.spec.ts` reads the switcher's name (the mark is decoration) and adds a test of the marks and colors.
- **Checks:** clippy, the app's tests (138), the check, 2528 unit tests and the full functional e2e (729) pass.

## Depends on ATM-844
The three screen items lead to `/workspaces`, which ATM-844 builds; until then they reach a page the dashboard doesn't have. I noted the addresses on ATM-844.

## To check
- How the labels read in the macOS menu bar with emoji.
- Should the menu bar on macOS also list a project-less workspace's "New Workspace…" when there is only `default`? It does now.
