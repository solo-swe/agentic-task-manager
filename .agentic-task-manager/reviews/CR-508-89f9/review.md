+++
id = "01a292cd-2f04-72d8-a3c8-ec0fe9ff89f9"
number = 508
title = "Say when no one is listening to an open review"
status = "approved"
tasks = ["ATM-1157"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T09:34:10Z
updated = 2026-12-20T09:50:38Z
+++

An open review is **listened to** while its worker's (else its author's) watch holds its lease; otherwise everyone is told (docs/review-ownership-design.md §2.4, §3).

What to check:
- **One signal** (`review_listen/listener.rs`): `ReviewListener` is watching, away (an agent that has run atm on this project here), elsewhere (never seen here: another clone, perhaps; "not known here"), person, or no one. Only away and no one count as unlistened. It replaces ATM-1156's `FormerWorker`, so an adoption's `from` is the same type (JSON `{kind, actor}`).
- **Said everywhere:** `atm status` and `atm project status` ("2 open reviews have no one listening: …", `--json` `unlistened` / `unlistened_reviews`); `atm loop next --json` `watch.orphaned` (others' reviews the agent may take: not its own, no other agent's claim on the task), even while its watch runs; a stderr line to **any** agent, once per review per session (Q4), kept on the stored reminder (`orphans_named`).
- **`--orphaned`** now takes exactly the unlistened reviews the runner may take: not a person's, not one whose agent isn't known here.
- **The dashboard:** the review page says "No one is listening" (or "Listening: not known here") beside the actions; Approve stays. The review list marks "No one listening". The API's list entries and page gain `listener` (none for live and ended reviews).
- Status never fails over reviews it can't read (the list is empty then).
