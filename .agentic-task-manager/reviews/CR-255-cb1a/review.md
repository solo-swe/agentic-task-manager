+++
id = "01a237c5-234d-72f4-bc10-a492992ccb1a"
number = 255
title = "The Workspaces screen: every workspace, its look and projects, a new one; a members read"
status = "open"
tasks = ["ATM-844"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T17:19:56Z
updated = 2026-12-02T22:15:53Z
+++

Round 4: Remove and Delete asked in place, and the project-focused layout's first tab at All projects' Overview, after the review's comments.

## What changed
- **Remove and Delete… ask in place:** inside the project's card and under the workspace's head, not in a dialog over the page. Cancel has the focus, Escape is Cancel. The text is the same (folders and tasks stay, the tabs that close). `Dialog.svelte`'s `portal` option, added for these dialogs in round 2, is gone.
  - The gray screen wasn't reproduced: the dialog opened and removed the project in Chromium and WebKit, in the browser and with the page playing the app, in both layouts.
- **Project-focused, no New Tab chooser:** a tab at `/new` goes to All projects' Overview in its workspace (`AppTabs.leaveNewTabs`), at the app's start (the tab-focused layout leaves one at New Tab after a quit) and when the layout changes to project-focused. A tab the window opens with none to show starts there too.
- **Docs:** `workspaces-sidebar-design.md` §5.1 says the confirmations are in place.

## Tests
- `workspaces-screen.spec.ts`: removal in the app, in both layouts, in Chromium and WebKit (the app fake answers `workspace_members` and `remove_workspace_project`); the browser's removal checks the confirmation is visible and also runs in WebKit.
- `app.spec.ts`: a tab kept at New Tab, project-focused, starts at All projects' Overview, as + opens one. The New Tab page's fit is checked in the tab-focused layout only.
- `app-tabs.test.ts`: `leaveNewTabs`, tab-focused (nothing moves) and project-focused (each tab, its history entry, the active one's address).
- `WorkspacesPage.component.test.ts`: asked inside the card, no overlay, Cancel focused, Escape and Cancel change nothing.
- **Checks:** the check, the unit tests (2628) and the full functional e2e (677 passed).
