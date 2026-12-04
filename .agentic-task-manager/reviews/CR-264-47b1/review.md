+++
id = "01a23b46-a9b0-7794-b0d0-0e9d497647b1"
number = 264
title = "Workspace icons get the app’s own right-click menu"
status = "approved"
tasks = ["ATM-884"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T09:40:16Z
updated = 2026-12-04T03:46:48Z
+++

A workspace icon's right-click menu is now the app's own right-click menu (the one tabs, cards and selected text get), so it looks and works the same: text size, padding, highlight, disabled items, the line before Delete.

- `context-menus.ts`: a `workspace` target, found by `data-workspace-menu` (checked before a selection, as WebKit selects the word under a right-click); `workspaceItems` in the deps.
- `workspaces/workspace-menu.ts`: the items (Edit workspace…, Move left / right, off at the ends, Delete workspace… apart, never for `default`), as their own unit.
- `AppContextMenu.svelte` makes them: the Workspaces screen on it, or a move; a refused move sets the workspace notice, which the switcher shows under its row.
- `WorkspaceSwitcher.svelte`: its own menu, its move code and the CSS rule only it used are gone; each icon and each workspace in `⋯` carries `data-workspace-menu`.

Tests: the items and what each does (`workspace-menu.test.ts`); the target and its menu (`context-menus.test.ts`); the switcher's marks naming their workspace and no menu of its own; e2e (`@webkit`): the app's menu on an icon, and its item's text size and height equal to a tab's menu's. Checks, unit tests and the functional suite pass (one run had an unrelated WebKit scroll test fail under load; it passed 3 of 3 alone and the whole suite passed again).
