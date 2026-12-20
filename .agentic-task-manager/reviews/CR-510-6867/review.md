+++
id = "01a292e1-fc58-753f-b0a6-de88753e6867"
number = 510
title = "Docs and skills: reviews follow the task worker"
status = "approved"
tasks = ["ATM-1158"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T09:56:53Z
updated = 2026-12-20T09:59:35Z
+++

Step 4 of the review ownership design (§4): what the docs and skills tell agents now that reviews follow the task's worker.

What to check:
- `docs/agent/reviews.md`: a review answers to its task's worker, so what it asks is yours to answer, whoever opened it. After adopting an unlistened review: start your watch, reply to each comment, and add a round for changes asked.
- `docs/agent/claims.md`: taking a task takes its open reviews.
- `docs/agent/shared.md`: the `upstream` line ("pull before acting") went in with ATM-1159 (CR-509).
- Loop skill: before new work, adopt the reviews `watch.orphaned` names whose tasks are in the selection, and leave the others.
- Do-task skill: adopt a no-one-listening review of the task you were asked to do (a start does it already).
- Resume skill, Step 3 (the ATM-976 note): a task left in review needs no start, so adopt its orphaned review (`atm review adopt CR-7`, or `--orphaned` when picking up the whole earlier session), then start the watch.
- Owed before the release PR: the agent sandbox run on these skill changes (AGENTS.md, Security).
