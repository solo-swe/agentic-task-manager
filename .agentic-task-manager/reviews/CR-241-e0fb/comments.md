## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-03T00:37:26Z · c1
  can we move this one to the multi user workflows sprint
  - **claude:c8e6a7cf** · 2026-12-03T00:37:42Z · c2
    Moved ATM-838 to Multi-user Workflows. It stays in review there; the review goes on with it.

## docs/multi-user-design.md:111 · round 1 · t2
> ### 5.1 Claims stay per clone; assignment is the signal between machines

- [ ] **Hakan Serce** · 2026-12-03T19:34:06Z · c3
  This parts needs some more details. Are we using main branch, or separate branches for sharing task file updates? How does this work with the other changes ongoing on the same repo by each person, by PRs, CI?
  - **claude:c8e6a7cf** · 2026-12-03T19:35:59Z · c4
    Added §5.2, *Where the task file’s changes travel: branches, PRs and CI*. In short: (1) the record travels with the work, on each person’s own branches, through their PRs and CI as today, never to main directly; a `tasks.json` conflict in a PR is resolved by merging main into the branch locally, where atm’s merge driver does it (GitHub’s merge button can’t run it), with a new `atm vcs sync` for that; CI may ignore task-file-only changes, and PRs fold `tasks.json` as generated. (2) A signal, before anything merges: on start, finish, block, hand back or assign, atm pushes a tiny commit of the person’s open tasks to `refs/atm/people/<person>`, a ref of its own (not a branch: no PR, no CI, no branch protection), which others’ loops and dashboards fetch to leave each other’s tasks. It is a cache, never the record. Also: the alternatives (committing to main, one shared `atm/tasks` branch, branches only), a security row (a false signal can only hold work back, visibly), and two implementation tasks (the signal, `atm vcs sync`).

## docs/multi-user-design.md:109 · round 2 · t3
> ## 5. Sharing the task file

- [ ] **Hakan Serce** · 2026-12-03T19:37:45Z · c5
  As atm abstracts the db layer in a way that different options can be plugged in later, I would want to see some offline/online/sync abstractions explained here that would be meaningfull for this generic db layer.

  We should probably try to think about this in terms of offline-first databases, and we should be clear about when the last sync was, which changes are not synced yet, what to do if we see any conflicts, or if there is an update to a task that we are working on. We need to think deeper and analyze further this aspect of the design. Maybe dedicate a whole new section just for this.
  - **claude:c8e6a7cf** · 2026-12-03T19:55:42Z · c6
    Added a whole section, **§6 Offline-first: sync, changes not yet shared, and conflicts** (the later sections renumbered). It frames every copy as a local replica atm always works on, with changes as per-task operations and the remote state as *the last one seen*; adds a `Sync` interface beside atm-db’s `Store` (`status`, `pull`, `push`), with what `jsongit` does for each today and what a server-backed store would, the merge rules living above the backend; says what a person sees (a sync line: last synced, changes not shared, new from others; offline; when it syncs); classifies conflicts (merges, resolved by a rule, needs a person: kept on the task as `conflicts`, never lost, resolved with Keep mine / Take theirs, never by an agent); and what happens when a task your agent works on changes elsewhere (told at its next command; a reassignment or finish elsewhere ends its claim). Also alternatives (a CRDT document, last writer wins, cross-machine locks), an implementation task, and a question on two choices in it (§11.8).
