+++
id = "01a23448-ec56-705f-8df8-6d87b47ee0fb"
number = 241
title = "Design: multi-user atm workflows"
status = "open"
tasks = ["ATM-838"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T01:05:24Z
updated = 2026-12-03T00:37:42Z
+++

The design for several people, each with their own agents, on one project. Someone who never names a second person sees no change.

## The main proposals
- **People:** listed once in `meta.people` and matched by git email. Every agent works for the person at its machine, recorded once per session, so `claude:0f56` shows as *Hakan's agent*. Old records stay as they are (§3).
- **Assignment:** a loop takes unassigned tasks and its own person's, never someone else's, and starting a task assigns it (§4).
- **"The user" becomes a person**, in `with`, `--on`, questions and *waiting on*. `user` stays valid, meaning the assignee, else anyone (§4.3).
- **Claims:** they stay per clone, and the assignment is the signal between machines. The merge driver flags two people starting one task. A shared host (ATM-822) gives exact claims (§5).
- **Reviews:** they ask named people, with per-component defaults and an optional "another person must approve" rule (§6).
- ***My work*:** a page with what waits on me, my tasks, and my agents now, plus a *Person* filter and initials on cards. There are two wireframes (§7).
- **Security:** atm identifies but doesn't authenticate, so the git host stays the gate. The agent limits are spelled out (§8).

## Your calls
§10 has 7 questions: identity and where the roster lives, the loop rule, claims, the meaning of `user`, reviews, roles, and scope. §11 proposes 9 implementation tasks; I'll create them once you've answered.
