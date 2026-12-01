+++
id = "01a22e3f-1ff7-7240-b659-9df36ac0ec44"
number = 201
title = "Design: the tab-focused layout and the layout setting"
status = "approved"
tasks = ["ATM-790"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-11-30T20:56:58Z
updated = 2026-11-30T22:45:03Z
+++

The design draft for IN-9, for review with you: `docs/tab-focused-layout-design.md`.

- **A layout setting** in the app (Settings ▸ Appearance): *Project-focused* (default, the webapp's layout in each tab, + on All projects) and *Tab-focused* (Arc-like: New Tab, Pinned and Open in a full-height sidebar).
- **In tab-focused, a task and a document are pages** with addresses of their own (`/projects/<id>/tasks/<key>`, `/projects/<id>/documents/<path>`). Those addresses work in either layout.
- **The scope selector goes** in both layouts. §2 answers IN-9's five problems one by one.
- **Open tabs close on quit**; pinned ones stay.
- Two wireframes (the bundled pack).

§8 has five questions for you (the default, a card's click, grouping, pinning in project-focused, coming back with nothing pinned). §9 proposes seven tasks.
