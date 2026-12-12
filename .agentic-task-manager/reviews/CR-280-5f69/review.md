+++
id = "01a24daf-25e2-73f2-a80f-0b2de54b5f69"
number = 280
title = "Flat tabs: one row of views, Kanban first"
status = "approved"
tasks = ["ATM-902"]
author = "claude:04f0ee31"
reviewers = []
created = 2026-12-06T23:27:33Z
updated = 2026-12-11T00:25:22Z
+++

Flat tabs, the first build task of `docs/ui-simplification-design.md` (§2):
- `ViewTabs.svelte` replaces `ItemTabs` and `SubTabs`: one row of a page's views, a project's (Kanban, Task List, Dependencies, Overview, Inbox, Code Reviews, Documents, Timeline, Progress, Agents) and All projects' (Overview, Kanban, Task List, Code Reviews, Timeline, Progress, Agents), in every layout; no row with a single tab (§2.2). Badges on Inbox and Code Reviews as before.
- Names: Board is Kanban, List is Task List (tabs, back buttons, history). Addresses unchanged (`kanban`, `list`, …).
- A project without a tab in its address opens on Kanban (`DEFAULT_VIEW`), no longer on its Overview.
- The row wraps on a narrow window (ten tabs didn't fit beside the app's sidebar).

Please check:
- The new names and order, and Kanban as the opening tab.
- In the app, tab-focused: the row now shows in the page too (until ATM-904 replaces the sidebar).
- Screenshots change; they are regenerated in the release task.
- The visiting tab (§2.3) moved to ATM-903, which has the enabled-tab list.

Checks: unit 2786 passed, e2e 780 passed (functional, timed and WebKit), svelte-check, ESLint, Prettier.
