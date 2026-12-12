+++
id = "01a2694e-bb2e-702b-9d47-2b3f8b8aa279"
number = 341
title = "ATM-964 finished: the tests on the Settings and Help pages, and the docs"
status = "approved"
tasks = ["ATM-964"]
author = "claude:04883633"
reviewers = []
created = 2026-12-12T08:11:37Z
updated = 2026-12-12T08:16:53Z
+++

The rest of ATM-964 after CR-340's approval: the tests moved to the Settings and Help pages, and the docs.

**To check:**
- **Back buttons name a page as its tab does.** A review opened on its own now says *← Code Reviews*, like one opened from the list (it said *Reviews*). Its tooltip is *Back to Code Reviews* (was *All reviews*). See `ReviewsTab.svelte` and `ReviewPage.svelte`.
- **e2e specs** for theme, refresh, documents, widgets, projects, app, reviews and the Omniboard now drive Settings ▸ Look, General, Documents and Header and tabs, the ⋯ menu and the Help page.
  - The About dialog's project tests are gone: a project's facts are on its Overview tab.
  - In the app, Settings is a tab of its own, and the tests say so.
- **Unit tests** that a979370 left stale are fixed: the Omniboard's name, back labels, and the appearance fake, now with a test of one's own colors per mode.
- **Docs:**
  - `docs/settings-page-design.md`: status *built*, and a new §6 on what was built differently from the mock.
  - `docs/help.md`: a Settings topic.
  - `docs/multi-project-api.md`: the `/settings/<section>` and `/help` routes, with the real section names.
  - `docs/security-architecture.md`: the features field and the two pages.
  - CHANGELOG and WHATS-NEW for 0.49.0. The 903, 905 and 906 entries now point at Settings instead of the gone dialog.

**Not in this change:**
- The screenshots: they are regenerated in the release task.
- Help's *Layouts and tabs in the app* topic still describes the two layouts that ATM-961 removed.
- ATM-969, in the backlog, makes the Sprints, Releases and Forecasts switches work.

Every functional e2e test, Vitest test and `pnpm run check` passes.
