+++
id = "01a238dc-e6c5-73f6-9517-47ff316f28fb"
number = 256
title = "The sidebar’s workspace switcher"
status = "approved"
tasks = ["ATM-843"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T22:25:30Z
updated = 2026-12-03T00:37:48Z
+++

The sidebar's workspace switcher, in the tab-focused layout (docs/workspaces-sidebar-design.md §4).

Started while ATM-844 (the Workspaces screen, committed) is still in review, on your word to go on with the last two tasks: its dependency on ATM-844 was dropped for that, here and on ATM-845.

## What it does
- **A row of marks at the sidebar's bottom** (`workspaces/WorkspaceSwitcher.svelte`), one per workspace in the workspaces' order: its emoji, or its initial on its color (`WorkspaceMark`). The current one is filled; its name and project count are under the row.
- **Pointing** at a mark names it and says what waits on you there: the current workspace's count from its projects as the page has them, the others' read from their project lists when the pointer reaches the row (`switcher.ts` `waitingIn`). A dot marks one with something waiting.
- **A click** switches the window to that workspace's tabs (`dashboard.openWorkspace`, ATM-842). **`+`** opens the Workspaces screen on a new workspace.
- **`⋯`:** the workspaces that don't fit the sidebar's width go into a menu at the row's end. The current one always stays in the row (`fitting`, `splitRow`).
- **A two-finger swipe sideways on the sidebar** switches to the next workspace or the one before: once per swipe, not past either end, and scrolling up or down isn't a swipe (`Swipe`, `neighbor`).
- **Right-click a mark:** *Edit workspace…* (the screen, on it), *Move left / right* (disabled at the ends; `atm workspace move`'s order), *Delete workspace…* (not for `default`). It opens the screen with the deletion asked: a new `&delete` in the screen's address, read by `WorkspaceEditor`, so there is one confirmation. The window's own right-click menu leaves the switcher alone.
- **The hidden sidebar's rail** shows the current workspace's mark at its bottom.

## Tests
- `switcher.test.ts`: which marks fit (one, several, overflowing, too narrow), the current one kept in the row, neighbors at the ends, the swipe (distance, once per swipe, a pause, scrolling up or down), the waiting counts (summed, `default`'s route and another's, an unreadable list), the title.
- `WorkspaceSwitcher.component.test.ts`: several workspaces, one, overflowing into `⋯` and choosing there, an emoji versus an initial, click and `+`, the waiting counts on pointing, the right-click menu's items (`default` without Delete, the ends disabled) and what each does, a refused move.
- `Sidebar.component.test.ts`: the switcher at the bottom, the swipe switching and a vertical scroll not; the rail's workspace mark.
- `address.test.ts`, `WorkspacesPage.component.test.ts`: `&delete` written and read; the screen opening with the deletion asked, never for `default`.
- `app.spec.ts` (`@webkit`): in the app, tab-focused: a click, a swipe, the right-click menu (no app menu over it), Delete asking on the screen, and `+`.
- **Checks:** the check, the unit tests (2659) and the full functional e2e (677 passed); the new spec in WebKit too.
