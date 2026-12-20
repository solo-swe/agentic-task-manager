+++
id = "01a28b3c-7313-7438-b132-19d37901e576"
number = 459
title = "Each project remembers its own tab"
status = "approved"
tasks = ["ATM-1074"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T22:18:44Z
updated = 2026-12-19T01:19:27Z
+++

Each project now remembers the tab it was last on, kept per project in the dashboard's preferences, so it survives a reload and a restart.

- **New `lib/project-tabs.ts`:** `rememberTab`, `rememberedTab` (only a tab the user's view still shows; junk reads as none) and `onOwnTab`, the address a project opens on: its own tab, or no tab named, so its first.
- **The state:** a tab a project's address names (a load, a link, Back) or a tab chosen becomes its own. An address naming none remembers nothing. `projectAddress` opens another project on its own tab (the project selector, cards, the app's new tab), so the tab chosen in one project no longer carries over to the next. A `view` asked for still wins.
- **The app:** a sidebar row made fresh (after a restart, a new window) starts on its project's own tab (`syncRows`' new `start`, `rowAddress`'s `tab`). A row already there keeps its own address, as before.
- **Not changed:** what ATM-1122 decided, that an address naming no tab shows the first tab and never guesses. The remembered tab is written into the address that opens the project, so the page, its title and Back agree.

Tests: `project-tabs.test.ts` (new), plus new cases in `state.test.ts`, `app-tabs.test.ts`, `customization.test.ts`. e2e: `projects.spec.ts` (three projects on three tabs, after a reload, a link) and `app.spec.ts` (rows after a restart). The functional suite passes (799). Test report with screenshots: `docs/test-reports/ATM-1074/report.md`.
