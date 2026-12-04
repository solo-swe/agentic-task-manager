+++
id = "01a23ff8-9572-77ea-8b30-4e2c9d032501"
number = 272
title = "Filters and search are the tab’s, in the address; the per-project saved view goes"
status = "approved"
tasks = ["ATM-894"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-04T07:33:05Z
updated = 2026-12-04T07:55:11Z
+++

The filters and the search are the tab's, in its address; the per-project view kept across restarts goes, on trial (as agreed on CR-269).

## The address
`filter-params.ts` reads and writes every filter group and the search, beside the Sprint filter (T-323), one parameter per value: `?sprint=active&status=in_review&status=blocked&label=ux&q=login`.
- **Where:** on the pages they apply to (Overview, Board, List, Dependencies, Progress, Agents).
- **Steps:** a filter change is a step (Back walks them); a search change replaces the entry, so typing isn't a step per key.
- **Leaving:** a step to another page leaves them behind (`withView`; the Reviews list's own `q` and `status` are never touched), and so does a step to another project.
- **Following an address** (Back, a link, a tab's own address):
  - each group keeps the values the Filters offer (`filterOptions`: a status no task has yet is one, a type no task has any more isn't);
  - unknown sprints are dropped;
  - the echoes of the dashboard's own writes are skipped (WebKit showed it: a filter's echo arriving after a search was typed undid the search).

## The tab's view
The view (filters, search, every page's options, the graph's zoom, Agents' window, the Activity range) is kept per tab and project in the window's session (`atm-dashboard:tab-view:<tab>|<project>`, sessionStorage).
- It is kept over a reload, not a restart.
- A switch of tab shows that tab's own view.
- A page reached without filters in its address gets the tab's last ones back. So Board → Inbox → Board in one tab keeps them, and another tab never sees them.
- The browser's own tab is one tab (`''`).
- The per-project views older atms kept in localStorage are removed on the first load. Settings ▸ *Reset view* is gone.

## Links with filters
The project Overview's status counts and the Progress popup's *In review / Blocked / In progress* and its status legend are real addresses (`/kanban?sprint=all&status=…`): one step, nothing set before it.
- ⌘-click and Copy Link carry the filter.
- A frozen tab decides by its page (ATM-890).
- On All projects the popup sets the filters in place as before: All projects' filters aren't in the address yet (its Board and List keep sharing them across tabs).

## Effects on the other layout
Both layouts change the same.
- In project-focused (one tab per project) it matters mostly over a reload and for links.
- In tab-focused two tabs of a project now keep their own.

## To decide
- **All projects' Board and List** still share their filters (the window's). Their own address parameters would be a follow-up; say if you want it.
- **The CHANGELOG and What's new lines** (the saved view given up on trial, filters in the address) are for the release task, which opens 0.48.0's entries; they aren't there yet.

## Tests
- Unit:
  - `filter-params` round trips (none, one, many, commas, the search), unknown sprints and blanks, a project without sprints, the links' addresses, `withView` leaving them;
  - the state: kept over a reload, another tab's defaults, the address winning with unknown values dropped, an old saved view removed;
  - `view-store` in the session;
  - no Reset view;
  - the Overview's links.
- e2e (`saved-view.spec`, rewritten):
  - in the address as chosen; a link with filters; Back walks them;
  - a fresh browser tab on the defaults with nothing in localStorage;
  - options kept over a reload; each project its own in the tab; dropped values from the address.
- e2e, tab-focused (`@webkit`): two tabs of one project with their own filters and searches across switches; the popup's ⌘-clicked link opening a tab with its filter.
- The graph tests' helper seeds the tab's view.

Checks, unit tests (2,786) and the functional suite (760, Chromium and WebKit) pass.
