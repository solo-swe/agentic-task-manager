+++
id = "01a24001-2c85-77a4-a7d1-9977bf4b7d4d"
number = 273
title = "The hidden sidebar is the sidebar itself, its labels hidden: no row moves"
status = "approved"
tasks = ["ATM-893"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-04T07:42:28Z
updated = 2026-12-04T07:53:42Z
+++

The hidden sidebar's rail is now the sidebar itself with its labels hidden, row for row, as Chrome's vertical tabs collapse: showing or hiding it moves nothing up or down.

## The rail
- **Its layout:** the same nav, classes and boxes as the sidebar, 44 px wide, from the window's top. Its top strip sits under the title bar, which keeps the window's width.
- **New Tab** is a **+** in its row. **Pinned** and **Open** are **P** and **O** on their headings' lines, with the divider kept. Each tab's icon sits on its row's line, with its project's color mark and its badge as a dot.
- **Same heights:** every row keeps the sidebar row's height. The label and the row's freeze and × buttons stay in it, unseen and without width, in one grid cell, so the height comes from the same things.
- **The empty Pinned hint** is one line in both (ellipsis in the sidebar).
- **The workspace mark** stays at the bottom.

## Scrolling
One scroll position: the sidebar shown over the rail (a hover) opens scrolled as the rail is, and gives its scroll back when it closes (only while it is still there to read).

## Effects on the other layout
Project-focused has no sidebar: nothing changes there.

## To decide
- **O** marks Open (the task offered a short rule or O); it matches P. The divider is there too.
- The rail's rows are plain buttons (no `role="tab"`, no IDs), as before; the sidebar shown over it has the tabs.

## Tests
- Component:
  - the rail's parts in order: +, P, the pinned rows, O, the open rows; labels present and hidden;
  - the same tabs in the same order as the sidebar's.
- e2e (`@webkit`):
  - 18 tabs (two pinned) in a short window: every row's top, New Tab, both headings and each tab, equal to the pixel, shown and hidden;
  - the open list scrolled in the rail, then the sidebar shown over it, every row over its icon;
  - ATM-771's test updated: the rail from the window's top, its top under the title bar.
- The help and the layout design §5.1 say so.

Checks, unit tests (2,787) and the functional suite (761) pass; the new e2e passes 8 of 8 in both engines. The rail's screenshots change in the release task.
