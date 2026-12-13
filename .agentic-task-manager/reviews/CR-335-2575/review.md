+++
id = "01a26769-f191-7713-9a93-081ecd9c2575"
number = 335
title = "One layout in the app: the sidebar with its Projects rows, no New Tab, Try minimal for earlier users"
status = "approved"
tasks = ["ATM-961"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T23:22:06Z
updated = 2026-12-12T04:53:45Z
+++

One layout in the app, the sidebar with its Projects rows (ATM-961).

What to check:

- **Gone:** the project-focused layout, the strip of tabs in the title bar (TitleBarTabs), Settings’ Layout choice, and New Tab everywhere: the sidebar’s button and rail icon, the menu’s item (new_tab), a tab’s right-click item, and the New Tab page (NewTabPage, new-tab.ts). A tab now opens from a link, ⌘-click, Open in New Tab or Duplicate.
- **/new** (an address kept by an earlier version) shows the workspace’s first Projects row, or All Projects if it lists none, and closes its tab (App.svelte’s effect, tab-rows’ newTabRow).
- **⌘1 to ⌘9** (Ctrl elsewhere) show the Projects rows in order (tab-actions’ rowNumberOf and selectRow, the layout’s keydown). The menu’s views moved to ⌥⌘1 to ⌥⌘6 (menu.rs, with a test).
- **The upgrade:** on the first start in a workspace, each kept tab on a project’s own home page becomes its row, on that page, once per workspace (app-tabs’ syncRows with upgrade, rowsUpgraded in prefs, read as an array only).
- **An earlier version’s user keeps everything:** the customization’s answers carry kept (atm-common’s CustomizationRecord::keeps_any, atm-lib’s CustomizationSnapshot, the API route and the app commands). A user with earlier prefs and nothing kept gets Show everything, saved as theirs, and the Try minimal card (TryMinimal.svelte): Try minimal switches to the defaults, with Switch back for 30 seconds; Keep everything or × closes it. A new user keeps the defaults, unasked. Only an explicit kept false triggers it.
- **Docs:** docs/multi-project-api.md §2.11 and docs/security-architecture.md (customization: kept is read only). CHANGELOG, and WHATS-NEW’s sidebar bullet merged.

Tests: the unit, integration and check suites (3162), coverage over its floor, svelte-check, ESLint and Prettier clean, Rust customization and menu tests. In e2e, the project-focused and New Tab specs are removed or rewritten for the sidebar; new specs cover /new, ⌘1 to ⌘9, the upgrade and Try minimal. The whole functional suite passed (the screenshots fail locally, as always), as did WebKit and the timed project, the timed test run alone. The Linux screenshots that show the title bar may need regenerating in the release task.
