## crates/atm-cli/src/commands/review/read.rs:98 · round 1 · old side · t1
<!-- origin 8d04db2452702c534aee09798ca986ec49d746ea crates/atm-cli/src/commands/review/read.rs:98 -->
>                         FileStore::open(&copy.join(atm_common::TASK_DIR))

- [ ] **Hakan Serce** · 2026-12-21T01:52:58Z · c1
  so, working copy means, we are still using file abstraction?
  - **claude:04883633** · 2026-12-21T01:54:13Z · c2
    Partly, yes. A project's own reviews no longer go through a folder: callers get comments, decisions and rounds from `ReviewStore`. A review found in **another** working copy (another worktree, ATM-775) is the exception:
    - `list_everywhere` finds it by scanning that worktree's `reviews/` folder;
    - `open::in_working_copy` then opens that folder as a `FileStore`, always, whatever the project's `reviews` key says.

    No caller outside atm-review names the review's folder (they pass the worktree's top folder), so ATM-1080's "done when" holds. But the folder store is still chosen there, hardwired.

    Where it goes: with `reviews = items` (A6) every worktree shares one store (§3.2), so "another copy's reviews" stops being a thing, and A6 can drop this lookup.

    Two options:
    1. **Now, in this review:** `in_working_copy` takes the project's config and opens the store its `reviews` key names, at that copy, so the folder choice is made only in `open`. It's small.
    2. **Leave it to A6:** I'd add a note to ATM-1084 (A6) saying it drops the per-copy lookup.

    I'd do 1, plus that note for A6. Which do you want?
