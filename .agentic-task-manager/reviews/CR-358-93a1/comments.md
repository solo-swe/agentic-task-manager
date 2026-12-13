## docs/retrospectives/2026-12-simple-multi-user-ui-simplifications.md:122 · round 1 · t1
> | P1 | **Read the last CI run before starting a task.** `atm loop next` (or the skills) shows the branch's latest run, and a red one is fixed first. | A task (atm and the skills) |

- [ ] **Hakan Serce** · 2026-12-13T08:06:19Z · c1
  This would block everything, and slow us down. I think we should change it to create a P0 task in the current sprint to fix and then continue.
  - **claude:04883633** · 2026-12-13T08:06:40Z · c2
    Changed P1: a failed run becomes a P0 task in the current sprint, naming the run and its failing jobs (unless one already does), and the agent carries on. The P0 task is taken next by priority, so nothing is blocked.
