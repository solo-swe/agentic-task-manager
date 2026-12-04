+++
id = "01a23b6e-c5df-774f-ab5d-306231eedb8c"
number = 267
title = "Levels design: atm opens up with what a user uses"
status = "open"
tasks = ["ATM-888"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-03T10:24:05Z
updated = 2026-12-03T10:29:16Z
+++

The levels design, from your comment in CR-262, for your review before it is split into tasks (§7).

The choices to look at:
- **Your eight levels** (§1), each with what it shows; documents belong to level 1. A level hides parts of the dashboard, never what atm does (the CLI and skills are the same at every level).
- **Opened by use first** (§2): a project with a sprint opens level 2, a review opens 3, and so on, so nothing a user already has is ever hidden; also by choice from the path, by following a link, or all at once with *Show everything*.
- **Gamified lightly** (§3): a *Your atm* path with what is open and one next step to try; a small note when a level opens; no points, streaks or scores.
- **The Help, tour and hints follow the levels** (§4): a Help topic per level, a tour path per level instead of one long tour.
- **Users from before** keep everything (§6), with an offer to try levels.
