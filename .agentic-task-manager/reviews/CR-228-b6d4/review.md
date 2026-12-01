+++
id = "01a232bb-230f-763c-b8c1-4443fa7cb6d4"
number = 228
title = "Each tab's bar in the app's title bar"
status = "open"
tasks = ["ATM-830"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:50:54Z
updated = 2026-12-01T19:02:46Z
+++

Round 3: your next notes. Tab-focused only, as before.

- **A task's tab** is named by the task's key, `ATM-756`, in the sidebar and the window title, instead of *ATM - Tasks*. A document's own page is named by its file (*ATM - design.md*).
- **A document's page:** no gray desk, frame or shadow. The document is the tab's content, edge to edge under the title bar, its text column centered on the page's color, the line numbers in a plain gutter at its left. I couldn't render a document in the app's test fixture (it stays *Loading…* there), so the line numbers are untested in this layout: please look at one.
- **Analysis' sub-tabs:** I couldn't reproduce it. A new test clicks Agents on a project's and on All's Analysis, in the tab-focused app, in Chromium and in WebKit; it switches each time. More in chat.
- **All's List as cards:** a task of its own, ATM-832.

This round's commit also carries CR-230's fixes (one commit for both).

Checks: check, unit tests (2,445), the full e2e (705).
