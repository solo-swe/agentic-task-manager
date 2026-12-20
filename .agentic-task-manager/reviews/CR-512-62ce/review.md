+++
id = "01a29313-43f8-7517-b268-0d040a4162ce"
number = 512
title = "The rules audit: every refusal, its reason and class"
status = "approved"
tasks = ["ATM-1020"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T10:50:43Z
updated = 2026-12-20T11:24:19Z
+++

The audit of every rule atm enforces that refuses a workflow step, from the code as it is today: task states, claims, reviews, the inbox, sprints, version control and the server.

To check:
- Each rule's class (keep, change, remove) and recommendation, §1–§5. Most are kept; the ones to change are T1 (a person starting with dependencies open), T4 (a person's done from review in one step), and the claim rules C1, C2, C3, C5, C6, which ADR-017 §4 already replaces.
- Your four examples: the first-author round (settled by ATM-1155 and 1156), ATM-1017 (settled by ATM-1111), the stale reviews (ATM-1111 and ATM-747), and consent as proof (§6: no harness gives atm a consent it can check).
- §6, the rules only the harness holds, handed to ATM-977.
- §7's three questions, and §8's build tasks (proposed, not created).
