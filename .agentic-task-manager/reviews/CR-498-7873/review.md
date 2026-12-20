+++
id = "01a29263-aa4a-7544-b532-6da8644f7873"
number = 498
title = "A person finishes a blocked task in one step"
status = "approved"
tasks = ["ATM-1150"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T07:38:54Z
updated = 2026-12-20T07:39:41Z
+++

A person can now finish a blocked task in one step: `atm task state X done --note '…'`. Skipping a blocked task already worked.

- **The rule** (`atm-lib/src/state.rs`): `done` now also moves from blocked, but only for a person. An agent is refused, told to wait for the answer (`todo --answer`), and nothing is written. Nobody named counts as not a person.
- **The block is settled:** its time is kept in the task's history (`blocks`), and who it waited on, its questions and when it was blocked are cleared, as skip already did. Skip and done now share one task method for that (`Task::stop_waiting`). The `--note` is the task's outcome.
- **`atm docs states`** (agents read it) lists the new move and says it is a person's only.

**Tests:** the transition table gains blocked to done. A new unit test covers a person (done, block ended, questions gone, outcome noted), an agent (refused, nothing changed) and nobody named. Two CLI scenarios: a person finishing (with its dependent now ready) and an agent refused with nothing written.

Agents read `docs/agent/` and it changed here, so the agent sandbox has to run before the release PR.

To try it on ATM-1141 once this is in your atm: `atm task state ATM-1141 done`.
