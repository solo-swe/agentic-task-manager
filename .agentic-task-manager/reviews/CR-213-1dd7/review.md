+++
id = "01a2302b-d682-70a6-ae34-f90805561dd7"
number = 213
title = "Project-focused layout in the app"
status = "approved"
tasks = ["ATM-804"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T05:55:09Z
updated = 2026-12-01T06:52:50Z
+++

The app's project-focused layout (docs/tab-focused-layout-design.md §4): the webapp's page in each tab, with no sidebar. It is the default since ATM-803.

- **One rule:** `dashboard.withSidebar`, true only in the tab-focused layout (in the app, so never on the web). It decides whether the window has the sidebar, and so whether the page shows the item tabs (a project's six, All projects' four) or leaves that to the sidebar.
- **The tab's project and its chevron:** first on the tab's line, the project's logo and name (*All projects* on the overview) with the project chooser. Choosing another one changes this tab, as the webapp's chooser does.
- **No sidebar, rail or toggle:** the title bar keeps Back and Forward and macOS's room for the traffic lights. View ▸ Show Sidebar does nothing and shows unchecked.
- **+ (and ⌘T, File ▸ New Tab)** opens a tab on All projects' Overview (`/projects`), at the end of the strip. Tab-focused keeps the chooser (`/new`). The tab actions read the layout from the window, so tests pass their own.
- **Switching layouts** redraws at once: the same tabs, the same page.

Worth a look: tab-focused still shows 0.44.0's sidebar until ATM-807 replaces it, so the e2e specs about the sidebar now open the app tab-focused (`asApp()`'s new `layout`, tab by default; the ATM-803 default test passes none). Pinned tabs drawn as icons in the strip (§7) come with pinning (ATM-809).

**Tests:** unit: where a new tab opens in each layout, the menu's Show Sidebar in each layout, the title bar in each (no toggle or flush edge project-focused, open or closed), the tab's scope and chevron in each (`AppLayouts.component.test.ts`). e2e (`app.spec.ts`, WebKit-tagged): project-focused has no sidebar; it has the item tabs, which navigate; the chevron moves the tab to All projects and back; + and ⌘T open All projects at the end; Show Sidebar does nothing. A second test switches layouts both ways on the same page and tab. `pnpm run check`, the unit tests (2248) and the full functional e2e (675) pass.
