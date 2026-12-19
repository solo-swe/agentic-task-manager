+++
id = "01a28fa0-3303-7212-8159-de00e54283f1"
number = 477
title = "The saved view and the loader out of the state class: ViewSettings and PageLoader"
status = "approved"
tasks = ["ATM-1143"]
author = "claude:04883633"
reviewers = []
created = 2026-12-19T18:46:10Z
updated = 2026-12-19T19:06:10Z
+++

The saved view and the loader moved out of `DashboardState`, each into a module of its own, following the pattern of `UpdateOffer` and `ProjectCache` in bb12995. No behavior change.

## What is in it
- **`view-settings.svelte.ts`, `ViewSettings`**, read as `dashboard.view`:
  - what it holds: the filters, the search, each page's settings (Kanban, List, Progress, Graph, Agents, Activity) and the key it is saved under;
  - the Sprint filter as it applies, and whether the board is narrowed;
  - its actions: toggling and clearing the filters, setting the sprint scope, `snapshot()`, `save()` and `apply(view)`.
  - It gets the sprints and the tab shown from the dashboard as functions.
  - The address syncing of the filters (`?sprint=`, the echoes) stays in the state, since it is navigation.
- **`page-loader.svelte.ts`, `PageLoader`**, read as `dashboard.loader`:
  - its methods: `load`, `reload`, `poll` (the missed tick), `machinesChanged`, `wantArchive`, `reloadWorkspaces` and `peek` (a task opened on the Omniboard);
  - what it holds: every validator, the latest-wins tickets, the remote lists' last answers, `loadError` and `reloading`.
  - It fetches. The state shows each answer through a few public methods: `showRoute`, `showProjectData`, `showPeeked`, and `showLoaded(project, { loaded, claims, worktrees })`.
  - Switching project calls `forgetProject()`. A kept project is resumed with its validators (`resumeProject`), and is kept with `projectValidators()`.
- Every component and test that read these now reads `dashboard.view.…` or `dashboard.loader.…`. The two widgets whose `view` prop defaulted to the whole dashboard (Agents, Activity) now default to `dashboard.view`.

## To check
- `ViewSettings.sprintSelection` is now a getter, not a `$derived`. A derived reading a function set in the constructor trips TypeScript's "used before its initialization". The value is the same, and it is read inside the dashboard's own deriveds.
- The old `applyView(view, includeTab)` was only ever called with `false`, so `apply()` has no tab branch.
- The state class still holds the page's own data and its navigation. The loader writes the public list fields (`projects`, `remote`, `listedIn`, `projectSources`, `workspace`) directly, as the code it came from did.

## Tests
- New unit tests for each module: `view-settings.test.ts` (11 tests) and `page-loader.test.ts` (14 tests, with the page and the server's answers faked).
- The component and state tests were updated.
- Unit and integration: 3228 passed. Checks: 987 passed. svelte-check and ESLint are clean.
- The functional e2e in Chromium passed, apart from the screenshots, which need Docker. The timed tests passed.
