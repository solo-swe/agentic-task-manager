+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "approved"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-03T01:07:56Z
+++

Round 6: the project-focused layout keeps tabs per workspace, as the tab-focused one does. You found that a workspace switch left the strip's tabs unchanged.

## What changed
- **Tabs per workspace in both layouts** (`app-tabs.svelte.ts`, `+layout.svelte`): the app always keeps one set of tabs per workspace (`perWorkspace`). The layout now decides only where a blank tab starts (`tabFocused`): New Tab in the tab-focused layout, All projects' Overview in the project-focused one.
- **The strip** (`AppTitleBar.svelte`) shows the workspace's own tabs (`appTabs.shown`), as the sidebar does. A switch shows the other workspace's tabs as the window left them, and its active tab. A workspace with no tabs yet opens one at its All projects. Coming back shows the first workspace's tabs and the tab that was active.
- **Dragging along the strip** moves a tab among the tabs shown (`moveShown`), leaving the other workspaces' tabs where they are.
- The webapp has no tabs. A switch there opens the page that workspace last showed, else its landing page (round 5).
- **Design §7** now says this, in place of "neither has tabs per workspace".

## Tests
- `app-tabs.test.ts`: in the project-focused layout, a switch shows each workspace's tabs, and a workspace with none starts at `/w/<w>/projects`. A drag moves a tab among those shown, with the other workspace's tabs in place. The tab-focused cases are unchanged.
- e2e: in the project-focused layout, a switch to work shows only work's tab. Switching back shows default's two tabs, the second still active, with its board.
- Checks: the check, the unit tests (2680) and the full functional e2e (681).
