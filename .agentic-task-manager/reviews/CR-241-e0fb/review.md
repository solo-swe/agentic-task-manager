+++
id = "01a23448-ec56-705f-8df8-6d87b47ee0fb"
number = 241
title = "Design: multi-user atm workflows"
status = "open"
tasks = ["ATM-838"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-02T01:05:24Z
updated = 2026-12-06T05:32:53Z
+++

The design is now two ADRs, as asked. They replace `docs/multi-user-design.md`, which is removed.

**ADR-011: Supported multi-user workflows** (scenarios and requirements, no design)
- The three workflows from your comment:
  - **W1:** team-owned sprint, with tasks assigned at planning;
  - **W2:** individual-owned sprints, several active at once;
  - **W3:** pod-owned sprints.
- Four more, from research:
  - **W4:** pull from a shared sprint, Kanban-style: starting a task makes it yours, with an optional limit on how many you hold;
  - **W5:** swarming on one task, with an assignee and helpers;
  - **W6:** maintainers and contributors (InnerSource);
  - **W7:** hand-over (leave, time zones).
- Each workflow has a diagram and numbered requirements.
- Nine requirements every workflow shares (R1–R9): one person unchanged, one agent per person, offline first, nothing lost, *mine* and everyone, a person named, reviews, identify not authenticate, and one model.
- A matrix of which workflow needs what.

**ADR-012: atm's changes** (one model for all of them)
- **Five optional additions:** people, pods, sessions, a sprint's owner, and a task's assignee and helpers.
- **One rule, "what is mine":**
  - a task assigned to me, or I help on it;
  - or it is unassigned in a sprint owned by me, by my pod, or by the team.
  
  The loop, the *Mine* view and notifications all use it. A table shows how each workflow falls out of it.
- **Several active sprints,** one per owner. A loop's default is my active sprints.
- **The rest of the design:**
  - assignment, and "the user" becoming a person;
  - hand-over;
  - identity through the `Vcs`;
  - offline operation and sync: replicas, the record with the work, the signal ref, the `Sync` interface, with a sequence diagram;
  - conflicts, now covering sprints and owners too;
  - reviews, the dashboard (with a wireframe), and security.
- Alternatives considered (a per-project workflow setting among them), the open questions, and the implementation tasks.

**Please check:**
- whether the workflow list is right, and whether anything is missing;
- the "what is mine" rule and the several-active-sprints rule;
- ADR-012's open questions.
