+++
id = "01a232bb-230f-763c-b8c1-4443fa7cb6d4"
number = 228
title = "Each tab's bar in the app's title bar"
status = "open"
tasks = ["ATM-830"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-01T17:50:54Z
updated = 2026-12-01T18:32:28Z
+++

Round 2: your 11 points from chat. Everything is in the tab-focused app only: the web and the project-focused layout are as before (a new test checks the project-focused pages keep their frames and the bar under the title bar).

1. **Approve's shape:** the review's button styles were scoped to the page, so the row moved into the title bar lost them. They now apply there too, a little smaller on the bar's line, drawn whole.
2. **Poke:** right before Approve. Both took the free space before them, so Poke floated mid-bar; now only the first does, in the title bar.
3. **A task's page:** its key and name take the title's place in the bar. The details fill the tab's content, with no panel frame or width limit.
4.–6., 8. **One top room:** `--tab-content-top` (tokens.css, 16px) is the room between the title bar and every tab's content. The pages' own top padding gives way to it, and All's empty toolbar takes no room. A test measures it on 13 tabs; all are 16px now (they were 0 to 32).
7. **A document's page:** the bar shows *Doc: title*, the path and the document's links, nothing of the tasks. The page has no frame, its reading column centered.
8., 9., 11. **Sub-tabs** (Board · List · Dependencies, All's Board · List, Progress · Agents) are back in the tab's content.
10. **The tasks' bar** (search, Filters, counts, Progress and Activity) is in the title bar only on the task views: a project's Board, List and Dependencies, and All's Overview, Board and List. A reviews list keeps its search. The Timeline, Overview, Inbox and Documents, and a task's or a document's page, show none of it.

Checks: check, unit tests (2,433), the full e2e (701; new: the room under the title bar on 13 tabs, what each tab puts in the bar, a review's buttons there, project-focused unchanged).
