+++
id = "01a238e9-b43a-712c-a5ad-11d293c569ee"
number = 257
title = "Configure Workspaces, Add project in New Tab, a project’s workspace items"
status = "approved"
tasks = ["ATM-845"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T22:39:29Z
updated = 2026-12-03T01:08:09Z
+++

Configure Workspaces… in the project chooser, Add project… in New Tab, and a project's right-click workspace items (docs/workspaces-sidebar-design.md §5.2–§5.4, §3).

Started while ATM-844 is in review, on your word to go on (its dependency on ATM-844 dropped, as on ATM-843).

## What changed
- **Project chooser** (`ProjectSelector.svelte`, project-focused and the webapp): ends with a line and a muted *Configure Workspaces…* with a gear icon (Lucide's `settings`, added to the icon set). It opens the Workspaces screen on the workspace shown.
- **New Tab's chooser:** the projects end with *Add project…*, a link to the screen on this workspace with Add project open (`&add`).
- **A project's right-click** (the app's menu): on New Tab's project rows, All projects' cards, the project chips on All's board and list (`data-project-menu`), and a project tab's row (the sidebar's, and the strip's). The items:
  - *Add to workspace ▸* the other workspaces and *New workspace…*;
  - *Move to workspace ▸* the same: added there, then removed here (its tabs here closed); an add that is refused removes nothing;
  - *Remove from <workspace>…*: the screen with that project's removal asked in its card (a new `&remove=<project>`).
  - These come from `workspaces/project-menu.ts`, with the API injected. `context-menus.ts` gains a `project` target and submenus (`MenuItem.items`), which `AppContextMenu` draws with Bits UI's `Sub`.
  - A link inside a card keeps its link menu. A right-click on a project's button counts as the project's even though WebKit selects the word under it; text selected elsewhere in a card still gets Copy.
- **A tab of a project the workspace doesn't list:** its sidebar row shows the project's monogram, dashed, in place of the page icon. Its right-click offers *Add <project> to <workspace>*, from the workspace that lists it (found from the workspaces' members).
- **A refused change** says why in the status bar (`#workspace-notice`) until the next change.
- **The screen stays in the workspace shown:** new `dashboard.workspacesScreen()` writes the screen's address with `/w/<w>/`, so following it in the tab-focused layout doesn't take the window to `default`. It's used here, by `openWorkspaces` (the Workspaces menu, ATM-846), and by the sidebar switcher's `+`, *Edit workspace…* and *Delete workspace…* (ATM-843, CR-256: its addresses were missing it).
- **Docs:** design §5.3, how the items work.

## Not done
- *Move to workspace ▸ New workspace…* opens the new-workspace form like *Add to* does. Nothing is removed from here, since the new workspace doesn't exist yet.
- A tab of a project the workspace doesn't list can't load its page today: no workspace route serves it. Only its mark and menu are new.

## Tests
- `project-menu.test.ts`: the items for a listed project; add, move (and a refused add removing nothing), New workspace…, Remove from…; no other workspace; an unlisted project added from the workspace listing it, or none.
- `context-menus.test.ts`: the project target (a card, a link inside it, a chip on a task card, WebKit's selection on a button versus text selected in a card); a project's items, none offered; a project tab's items as a group before Close.
- `ProjectSelector`, `NewTabPage`, `Sidebar` (the unlisted project's mark), `WorkspacesPage` (`&remove`), `address`, `WorkspaceSwitcher` (the addresses in the workspace shown): component tests.
- e2e: in the app, a project's right-click on New Tab, Add to ▸ work through the app's command, and Remove from… asking on the screen (`@webkit`); New Tab's Add project… on another workspace's screen, the window staying there; in the webapp, Configure Workspaces…. The app fake answers `add_workspace_project`.
- **Checks:** the check, the unit tests (2677) and the full functional e2e (680 passed); the new specs in WebKit too.
