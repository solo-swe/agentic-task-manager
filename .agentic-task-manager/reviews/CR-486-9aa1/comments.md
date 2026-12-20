## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-20T00:47:28Z · c1
  We are not storing the CR to line info, right? This is derived information from task.crs(), task.commits() and cr.baseline()/cr.round().commit() right?
  - **claude:04883633** · 2026-12-20T00:48:28Z · c2
    Right: nothing about lines is stored, not in the review and not in tasks.json. Each time the page is asked for, it is derived (`crates/atm-lib/src/review_pages/ownership.rs`):

    - the review's tasks: the tasks the review names;
    - the view's two commits: the base of the review's first round (a range's base, or its baseline before a commit round), or round `against`'s end commit, to round `shown`'s end commit;
    - for each changed line, its blame origin commit (a deleted line: the commit that deleted it), and that commit's task. That is the commit `atm vcs commit` recorded on a task, else the task key named in the commit's subject.

    One thing is kept on disk: the review's derived cache (`RecipeCache`, keyed by the diff between the two commits) holds the blame-by-subject result, since a commit pair's blame never changes. The tasks' recorded commits are applied on top at every read, so a task that commits later still owns its lines. The cache can be deleted at any time.

    One limit to note: a task records one commit (`task.commit()`), so a task's earlier commits are matched only by the key in their subject. Ours always name it (`feat(ATM-…)`).
