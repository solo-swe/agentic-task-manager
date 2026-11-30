+++
id = "01a22e2a-618d-7149-94de-8d9ec76bde6b"
number = 197
title = "Omniboard: choose which projects it shows"
status = "changes_requested"
tasks = ["ATM-796"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:34:19Z
updated = 2026-11-30T22:41:07Z
+++

A **Projects** menu on the Omniboard's Board and List (IN-14), beside *Active sprints / All tasks*: each project shown or left out, with **All** and **None**.

- The address keeps the projects left out (`/board?hide=shop`), so a reload, Back and a link open the same board. The List shares it.
- The browser remembers the last choice. Opening `/board` without `?hide=` applies it and writes it back into the address, so the page's link is always the board you see.
- *None* shows a line saying every project is left out, instead of an empty board.
- It keeps the left-out projects rather than the shown ones, so a new project shows up on its own.
- The label says *All projects*, *No projects*, the one project's name, or *2 of 3 projects*.

Worth a look: the menu's place in the toolbar, and whether remembering per browser (as *Group by project* and *Active sprints* are) is what "remembered per user" should mean.

Tests: the address helpers and the menu (unit), and an e2e test: leave one out, reload, the List, a plain `/board`, then None and All. The checks, 2175 unit tests and the full e2e (663) pass.
