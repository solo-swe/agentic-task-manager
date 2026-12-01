+++
id = "01a22e40-2907-73fe-9c62-414c0753d2a5"
number = 202
title = "Design: replies on inbox items"
status = "approved"
tasks = ["ATM-799"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:58:06Z
updated = 2026-11-30T22:35:29Z
+++

The design draft for IN-18, for review with you: `docs/inbox-replies-design.md`.

- **A thread on each item:** notes, questions to the requester, and answers. A question is open until answered, and the item is *waiting on the requester* while it is.
- **Who writes what** (§3): notes and questions by the project's people and the triage agent, answers by the requester, including an agent of the project that left the item. No agent at work ever replies.
- **Where a question reaches the requester** (§4): this project's inbox page, badge and status, or, for another project, that project's status line and an *Asked of you* list.
- **The thread stays** through inject, discard and the archive.
- **Also covered:** the CLI, the route and the command (§5), the page (§6), and the security notes (§7: a new field agents act on, and another project writing answers).

§8 has four questions for you. §9 proposes five tasks.
