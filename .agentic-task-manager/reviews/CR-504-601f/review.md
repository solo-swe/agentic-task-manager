+++
id = "01a29298-75ce-71d4-9b55-d4135ea7601f"
number = 504
title = "Design: reviews that survive sessions, machines and people"
status = "approved"
tasks = ["ATM-974"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:36:34Z
updated = 2026-12-20T08:37:42Z
+++

The design for ATM-974's two remaining cases: a review that outlives its agent's session (ATM-IN-49), and several people working on both stores.

- §1 traces where each case gets stuck in today's code. Rounds, asking for a review and the summary are the author's only. The watch and the reminder count only one's own reviews or tasks one started, and a session never "starts" a task that is already in review. The cursor is per session. On `json-git`, a decision made on another clone reaches the agent only at its next pull.
- §2 is the model:
  - a review answers to its task's **worker**; the author stays as history;
  - taking a task, or `atm review adopt`, takes its review over and carries over the read position;
  - who decides is unchanged (I23);
  - "no one listening" is shown in status, in the nudge and on the dashboard;
  - decisions travel across clones.
- §3 and §4: what the CLI, status, the dashboard, the skills and `docs/agent/` show and say.
- §5: six build tasks, in order. §6: four questions for you (Q1 worker beside author, Q2 adopting from a live worker, Q3 the watch fetching upstream on json-git, Q4 nudging every agent).
