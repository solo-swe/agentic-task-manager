+++
id = "01a2923b-d48f-7067-ae5f-9d9c9c19893a"
number = 495
title = "Review page: ? lists the keys"
status = "approved"
tasks = ["ATM-1142"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T06:55:24Z
updated = 2026-12-20T07:17:59Z
+++

`?` on a review page opens the list of its keys (docs/review-page-design.md §11). Escape or Close closes it.

What to check:

- The list: n and p, c and Shift+C, ] and [, v, find, both sidebars, zoom, and `?`. It writes ⌘ and ⌥ on a Mac, Ctrl and Alt elsewhere.
- A key typed in a box is the box's: `?` and `n` typed in a comment box are text, and the list stays closed.
- Tests: the table and the key are in the keys unit tests; a component test opens and closes the list and types `?` in a box; one e2e test covers `?`, Escape, and `?n` typed in the comment box.

No screenshots this sprint.
