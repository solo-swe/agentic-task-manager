+++
id = "01a29288-c33f-72d0-bcfe-579c5ad6c9b1"
number = 501
title = "Pinned and Open tabs each have their own grouping setting"
status = "approved"
tasks = ["ATM-1151"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:19:26Z
updated = 2026-12-20T08:26:23Z
+++

Settings ▸ Sidebar now has two tab layout choices, **Pinned tabs** and **Open tabs**, each either "Project in each title" or "Grouped by project". So you can, say, group pinned tabs by project and keep open tabs titled.

**To check**
- Settings ▸ Sidebar: the two choices, and the preview following each one.
- The sidebar: each section laid out by its own setting, the rail (hidden sidebar) too. Dragging within a grouped section stays within its project's group. An ungrouped section moves freely.
- On update, both sections start from your earlier single setting (`sidebarTabLayout`). Once you pick one, it is stored per section (`sidebarTabLayouts`).

**Code:** `knownTabLayouts` in `lib/sidebar-look.ts` reads the stored layouts. `dashboard.sidebarTabLayouts` and `setSidebarTabLayout(section, layout)` are in `state.svelte.ts`. `Sidebar.svelte` takes each section's own setting (`groupedIn(pinned)`).

**Tests:** unit tests for reading the stored layouts (each case), component tests (Pinned grouped with Open titled, and the other way around, in the sidebar and in Settings), and the sidebar e2e specs (svelte and webkit), which now click Open's choice. The screenshots of Settings ▸ Sidebar change, and are left for the sprint's end.
