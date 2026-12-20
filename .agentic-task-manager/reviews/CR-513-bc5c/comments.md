## docs/agent-enforcement-design.md:59-60 · round 1 · t1
> **F3. An agent never decides a task it worked on.** `atm task review approve|request-changes|reject <id>` and the
> same through `atm task state`, run by an agent that started the task (`started_by`), holds its claim or worker, or

- [x] **Hakan Serce** · 2026-12-20T11:03:53Z · c1
  This doesn't mean that agents has to stick with atms loop order, right? Because we actually need to start on some specific task sometimes
  - **claude:04883633** · 2026-12-20T11:04:18Z · c2
    Right, it doesn't. F3 is about a review's decision (approve, request changes, reject): an agent can't decide a task it worked on. Which task an agent works on is never a rule: it starts any task it is given (`atm task state <id> in_progress`, `atm loop next --tasks …`), in any order, as today. Only dependencies being done still holds. Round 2 says this under F3, and in the rules left out ("`in_progress` only through `atm loop next`, or in its order").
