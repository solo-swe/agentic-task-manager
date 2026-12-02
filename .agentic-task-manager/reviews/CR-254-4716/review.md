+++
id = "01a237b3-c5da-7594-8d61-db6cad894716"
number = 254
title = "The Workspaces menu, and each workspace’s mark and name in the title bar switcher"
status = "approved"
tasks = ["ATM-846"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:00:58Z
updated = 2026-12-02T20:43:33Z
+++

Round 2: the Workspaces menu after the review's comment.

## What changed
- **One item for the screen:** New Workspace…, Configure Workspaces… and Add Project to Workspace… all opened the Workspaces screen, so one is left: **Configure Workspaces…**, on the workspace shown. New workspace and Add project are on the screen itself.
  - The actions `new_workspace` and `add_project_to_workspace` are gone, from the app's menu (`menu.rs`, `ACTIONS` is 33) and from the page (`api/menu.ts`, `menu-actions.ts`).
  - `openWorkspaces()` now takes no argument and opens the screen on the workspace shown.
- **Select Workspace:** the workspaces are now a submenu, **Select Workspace ▸**, at the top of the menu. It is made from the workspaces as they are, in the user's order, by icon and name, the one shown checked. It is rebuilt when a workspace is made, renamed or deleted, as before.
- **The menu now reads:** Select Workspace ▸ · Next Workspace · Previous Workspace · — · Configure Workspaces….

## Tests
- `menu.rs`: `the_workspaces_menu_selects_a_workspace_then_has_its_own_items`, for no workspace listed (no submenu), one and several, on each platform. `every_action_has_one_item…` still finds each action once, now inside the submenu too.
- `menu-actions.test.ts`: next, previous and the screen.
- **Checks:** clippy, the app's tests (138), the check, the unit tests and the full functional e2e pass.
