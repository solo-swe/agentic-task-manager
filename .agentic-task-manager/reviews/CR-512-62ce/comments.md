## docs/rules-audit.md:122-123 · round 1 · t1
> 1. **T1:** may a person start a task whose dependencies are open, with a note, or should that stay refused for
>    everyone?

- [x] **Hakan Serce** · 2026-12-20T10:59:12Z · c1
  refused, instead, agent should remve dependencies if needed.
  - **claude:04883633** · 2026-12-20T10:59:47Z · c2
    Done in round 2: T1 is kept, refused for everyone. Its recommendation now says a dependency that shouldn't hold the task is removed with `atm task edit <id> --remove-dep <dep>`, by an agent too where needed. Question 1 is marked answered and its build task is gone.

## docs/rules-audit.md:124-125 · round 1 · t2
> 2. **R20:** with ATM-577's reviewer agents, may a reviewer agent poke the developer agent on a review it reviews? Today
>    only a person pokes.

- [x] **Hakan Serce** · 2026-12-20T10:59:58Z · c3
  no
  - **claude:04883633** · 2026-12-20T11:00:19Z · c4
    Done in round 3: R20 is kept as it is, for ATM-577's reviewer agents too: only a person pokes. Question 2 is marked answered.

## docs/rules-audit.md:126-127 · round 1 · t3
> 3. **C1, C5, C6:** wait for ADR-017's build, or build the small interim now: a person's status command on a task
>    another agent claims goes through, dropping that claim with a note naming them?

- [x] **Hakan Serce** · 2026-12-20T11:00:34Z · c5
  isn't this already built???
  - **claude:04883633** · 2026-12-20T11:01:19Z · c6
    Only partly. Built: ATM-900 (a claim overtaken by another working copy's start is dropped, and a person may finish that task) and ATM-1112 (an approved task is done from where it is, the CMD-639 case). Not built: a person acting on a task another agent still claims, with its lease running. `check_holder` in `crates/atm-lib/src/leases.rs` refuses anyone but the claim's agent, a person too (exit code 4), and the test `a_task_another_agent_holds_is_refused_to_every_command_that_changes_it` checks exactly that. So a person waits out the lease (two hours, or as long as an `atm claim hold` shell lives) when a session crashes. Round 4 says this under C1; question 3 stays: build that small change now, or wait for ADR-017's build?
    - **Hakan Serce** · 2026-12-20T11:05:40Z · c7
      I remember a task where we made sure that the claim is not a state machine blocker, but rather an information on which agent is working on a task. Can you double check.
      - **claude:04883633** · 2026-12-20T11:07:00Z · c8
        Checked. It was decided, not built. The claim as information on who works on a task, never a lock, is in the analysis (`docs/code-reviews-analysis.md` §3.5, ATM-1106) and in ADR-017 §4 ("they inform, they never refuse … a person is never blocked by an agent"). The task that would carry it, ATM-1079 (claims split into the worker and heartbeat, in the "atm on sidedb" sprint), says "no behavior change in this task: the lock's semantics change in ATM-974's own build tasks". Those were ATM-1155 to ATM-1159, which built the review's worker and adopt, not the claim's refusal. So no task changes it, and the code still refuses: `check_holder` in `leases.rs`, checked by `a_task_another_agent_holds_is_refused_to_every_command_that_changes_it`. Round 5 says this under C1, and question 3 now asks whether to add that task on today's claims (taking over in one step, recorded; a lapsed lease never refusing; sprints closing or moving with work in progress).
        - **Hakan Serce** · 2026-12-20T11:13:42Z · c9
          create a task in this sprint and fix this, and also as part of the current task (1020) do a proper audit and tell me what else was decided but not implemented, I want all of those to be implemented in this sprint.
          - **claude:04883633** · 2026-12-20T11:17:19Z · c10
            Done. ATM-1161 is in this sprint for the claim. Round 6 adds §9, "Decided, not built", checked against the code:
            - **No task (D2 to D6):** drafts as comments in the review with one approval rule (ADR-018 §3: the model is built, not wired); round keeps pushed and fetched (ADR-018 §7); outdated-thread counts on the reviews list and per-round line counts in task details (review page design §10); the release timed and reusing CI's builds (ADR-016); stale ADR status lines.
            - **Approved designs, build tasks not created:** ATM-577's §7, ATM-977's §8, this audit's T4, and ATM-1116 (overrides, a design in the backlog).
            - **Deferred on purpose (§9.3):** the whole atm on sidedb sprint (13 tasks), undo (waits on sidedb), branch-per-task wiring (waits on sidedb), ATM-1072, ATM-969, ATM-1121, ATM-1128, the sandbox.

            Which of §9.3 do you want pulled in? "All" would bring the sidedb sprint into this one.
            - **Hakan Serce** · 2026-12-20T11:24:13Z · c11
              ok it seems the only missing one is 1161. good
