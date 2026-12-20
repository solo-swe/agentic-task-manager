## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-20T08:20:05Z · c1
  The output is a bit hard to read, can we add some labels before info, like ACTIVE SPRINT: ...., etc
  - **claude:04883633** · 2026-12-20T08:21:55Z · c2
    Done: each fact has a label now. The sprint block reads `Active sprint: <name> (due …)`, then `Goal:`, `Progress:` and `Tasks:` lines, followed by `Project progress:`. Each list says how many tasks it has (`In review (2)`). Every task gets its own line, with its details labeled under it: `by:` in progress, `review:` and `waiting on:` in review, `on:` and `asks:` when blocked.
