+++
id = "01a28b2d-2397-7498-8a2f-3b50968f7fee"
number = 458
title = "Design: a simpler code review page"
status = "approved"
tasks = ["ATM-913"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T22:02:00Z
updated = 2026-12-19T07:19:05Z
+++

The design of a simpler review page, from the analysis's §3.8 and its wireframe, with three wireframes. I checked they draw in the dashboard.

- **One page, diff first:** the Overview, Diffs and Comments tabs go. A two-row header stays at a fixed height on every review; the notes sit under it; the files are on the left and the threads on the right, each closable.
- **§2's table settles every control today:** what stays, what moves behind a menu, what goes. For example, the round and view pickers become one menu, Split, Unified and Final become a Layout menu with Wrap, and the comment arrows move to the threads sidebar.
- **Decisions (§4):** only what this reader may do now. Approve is primary, Request changes beside it, and the rare ones (Close, Skip task, Override) under More, each saying what it ends. Poke becomes *Poke the agent*, shown only while the review waits on its author.
- **Threads sidebar (§5):** in document order, collapsing, Jump to its place, Next and Previous thread, Follow off by default, marks in the margin.
- **Updates (§6):** everything through the toast, decisions by others included, so nothing moves. That replaces the analysis's banner, one of the three questions.
- **§10 splits the build into seven tasks,** to create once the design is approved.

Three questions at the end: the keys for threads, toast or banner for others' decisions, and whether any of the Overview's facts belong in the header.
