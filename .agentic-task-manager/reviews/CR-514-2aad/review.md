+++
id = "01a29339-5292-750f-882d-c3450f8b2aad"
number = 514
title = "A claim informs, never refuses: taking a task takes it over"
status = "approved"
tasks = ["ATM-1161"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T11:32:17Z
updated = 2026-12-20T11:33:14Z
+++

A claim informs, never refuses (ADR-017 §4, rules audit C1, C2, C3, C5, C6, from CR-512 c9).

**What changed**
- **Taking over** (`changes.rs`): a status change on a task another claims goes through. A start of a task in progress ends the attempt before it and starts the taker's (the claim moves to the taker); any other change ends the claim as it would one's own. Either way the task gets a "Taken over from …" note. People and agents alike.
- **The agent it was taken from** is told at its next command on it (exit code 4, ATM-900's path, kept) and takes nothing back.
- **A lease run out** never refuses its own agent: done, review, block or release takes the task back, then goes on.
- **Reviews** (`linking.rs`): opening a review of a task another agent claims takes it over, the same way.
- **Sprints** (`sprints.rs`): close, delete and `sprint move` take tasks in progress; claims are by task, so a carried task keeps its claim.
- **Still refused:** renewing another's claim (`claim heartbeat`, `claim hold`), and `atm loop next` still skips claimed tasks.
- **Docs and skills:** `docs/agent/claims.md`, `commands.md`, `reviews.md`; atm-loop-tasks takes tasks only from `loop next` (its `--pause` path too, so a race never takes over); atm-do-task says a named task another agent claims is taken over, and to tell the user whose it was.

**To check**
- The start of a task in progress, by someone who isn't its starter, now takes it over where it was refused before (the state machine's "in_progress, not todo"). It's on purpose (C1: people too), but it's the widest change.
- The skills changed: the agent sandbox is skipped this release (your call, 2026-12-20).
- No CHANGELOG entry yet: CHANGELOG.md holds ATM-1160's uncommitted 0.52.0 release edits, so the entry goes in with the release.

All suites pass: cargo nextest (3447), clippy, fmt, the CLI suite (only the known TODOs), the repository checks.
