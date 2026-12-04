+++
id = "01a23d7f-6e90-7383-83db-9e02515a4e1e"
number = 269
title = "Frozen tabs: links from a frozen tab open in new tabs, shown"
status = "approved"
tasks = ["ATM-890"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T20:01:31Z
updated = 2026-12-04T07:03:42Z
+++

Frozen tabs: a frozen tab stays as it is; a link followed in it opens in a new tab, shown at once.

## The rule (`lib/frozen.ts`, one place)

A step **leaves** a frozen tab when it goes to another workspace, another scope (another project, All projects, New Tab, the Workspaces screen), or an item's own page (a task's, a document's, a review's; another review from a review). It **stays in place** for the tab's own controls: another of its project's pages (Board, List, Dependencies, Inbox, Code Reviews…), its filters, search and options (the query), and what opens over its page (a task's details or the document viewer, project-focused). A review's own sub-tabs are its one page.

`navigate` offers each step (not a replace, not a fresh one) to the app's taker first (`useElsewhere`, set in the layout): in a frozen tab, one that leaves opens a new tab, shown; the frozen tab's address and scroll stay. ⌘-click still opens in the background, as anywhere.

## To decide

- **The project chooser** (project-focused, the tab's chevron) changes the tab's project, so in a frozen tab it opens a new tab. That fits "stays as it is"; say if you'd rather it changed the frozen tab.
- **Back** still walks a frozen tab's own history.

## The rest

- **Toggle:** a snowflake beside each tab, in the title bar's strip (project-focused; on a compact pinned tab only while frozen) and on each sidebar row (tab-focused), on hover and kept, in the accent, while frozen; **Freeze / Unfreeze** in a tab's right-click menu, after Pin.
- **Kept:** with the tab over a reload; across a restart by address in the app's prefs (`frozenTabs`), so a pinned (or restored) tab is frozen again; a frozen tab changed in place is kept at its new address, closed is forgotten, reopened (⇧⌘T) frozen again. No change to the app's session file.
- **Help:** frozen tabs and ⇧⌘T in its tabs part. The hint is noted on ATM-793.

## Tests

Unit: the rule (19 cases, each way); freezing kept, by address, after a change in place, closing, reopening, a restart; the menu items; the navigation hook (a filter in place, a review elsewhere and shown, a replace or fresh step never offered); the strip's snowflake (pressed state, no select, compact only when frozen, none without the handler). e2e (`@webkit`, both layouts): freeze by the snowflake; the List view and back in place; a card's review link in a new tab, shown, the board where it was; a card: its task page in a new tab (tab-focused) or its details over the board (project-focused); Unfreeze from the menu, then a link moves the tab. The right-click menu test lists Freeze. Checks, unit tests (2,748) and the functional suite pass.
