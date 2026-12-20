+++
id = "01a29315-70e6-7013-94d6-17acbaccbc5c"
number = 513
title = "Design: atm enforces its workflow on facts, for agents"
status = "approved"
tasks = ["ATM-977"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T10:53:05Z
updated = 2026-12-20T11:05:54Z
+++

The design for atm enforcing its workflow on facts, for agents, from ATM-IN-48 and the rules audit (CR-512).

To check:
- §2, the CMD incidents, each traced to the rule that would have caught it.
- §3, the new agent rules: F1 the watch before a claim or a review, F2 a commit before done (or `--no-commit` with why), F3 no decision on a task the agent worked on, F4 no acting under another name, F5 refusals that name the skill and step. Each warns for a release, then refuses.
- §4, rule levels in `meta.enforce` (a person's to change), for user-defined workflows.
- §5, the harness rules `atm agents hooks install` writes (Claude Code now, the others from their docs).
- §7, MCP: not now, and why.
- §8's build tasks (proposed, not created) and §9's three questions.
