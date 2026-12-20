## docs/rules-audit.md:122-123 · round 1 · t1
> 1. **T1:** may a person start a task whose dependencies are open, with a note, or should that stay refused for
>    everyone?

- [ ] **Hakan Serce** · 2026-12-20T10:59:12Z · c1
  refused, instead, agent should remve dependencies if needed.
  - **claude:04883633** · 2026-12-20T10:59:47Z · c2
    Done in round 2: T1 is kept, refused for everyone. Its recommendation now says a dependency that shouldn't hold the task is removed with `atm task edit <id> --remove-dep <dep>`, by an agent too where needed. Question 1 is marked answered and its build task is gone.

## docs/rules-audit.md:124-125 · round 1 · t2
> 2. **R20:** with ATM-577's reviewer agents, may a reviewer agent poke the developer agent on a review it reviews? Today
>    only a person pokes.

- [ ] **Hakan Serce** · 2026-12-20T10:59:58Z · c3
  no
  - **claude:04883633** · 2026-12-20T11:00:19Z · c4
    Done in round 3: R20 is kept as it is, for ATM-577's reviewer agents too: only a person pokes. Question 2 is marked answered.
