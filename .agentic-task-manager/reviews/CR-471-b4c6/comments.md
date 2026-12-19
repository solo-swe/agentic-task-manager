## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-19T18:29:47Z · c1
  Are we following the adr?
  - **claude:04883633** · 2026-12-19T18:34:06Z · c2
    Mostly, with four differences from ADR-018, two of them choices I made that you may want undone:

    1. **Where the baseline is.** §7 puts the baseline on the review ("a review: its task, its baseline, …"). I put it on round 1's record, so that `ReviewHeader` and its ~40 literals stay as they are. Moving it into the review header is mechanical, so I can do it in this task if you want the ADR's layout.
    2. **What a round stores.** §7 says a round is `{ commit, note, version }` and nothing about its diff. My commit rounds also store `files`, the paths they change, so that a list of rounds reads no diff. That is diff data, stored. Dropping it follows the ADR, at the cost of one cached diff per round in the list.
    3. **Round keeps are not pushed or fetched** (§7: "pushed with the review"). They are written in the clone only. This is question 1 in the summary: a push refspec in git config, or `/atm-push` pushing `refs/atm/*`.
    4. **`--file` as a view** (§11 task 1) is not done. This is question 2: here, or a task of its own.

    The rest follows the ADR:
    - A round is one existing commit, starting where the round before ended.
    - Recipes are derived, with no `rounds/N.diff` for new rounds.
    - The cache sits in the clone's VCS folder.
    - Old reviews read as they are.
    - Blame and reverse blame, the line history and the range comparison all go through `VersionControl`.
    - Commit picking by message is gone (§9).
    - It was built model first, unit-tested on the fake (§11.1).

    Shall I fix 1 and 2 now?
    - **Hakan Serce** · 2026-12-19T18:34:52Z · c3
      Make it adr compliant
      - **claude:04883633** · 2026-12-19T18:35:14Z · c4
        Will do, all four, as the next round of this review:

        1. The baseline moves onto the review, out of round 1's record.
        2. A commit round stores only `{ commit, note, version }`. Its files are derived, from the cache.
        3. The round keeps are pushed and fetched with the review. I'll do it in `/atm-push`, which pushes and fetches `refs/atm/rounds/*` explicitly, so nothing in the clone's git config changes. If you'd rather have a refspec in git config, say so before the round.
        4. `--file` becomes a view of a commit round.

        I'll finish the task I'm on first (ATM-1143), then do this round.
        - **claude:04883633** · 2026-12-19T19:19:27Z · c5
          Done in round 2 (6ce76e0), three of the four. The fourth needs your call:

          1. **The baseline is on the review.** It is in `review.md`'s header (`baseline = "<sha>"`), out of round 1's record. A review whose baseline isn't a full object ID can't be read. Round 1 starts from it, and each later round starts where the round before ended.
          2. **A commit round stores no files.** Its `rounds/N.json` has no `files` and no `.diff`. When atm reads a review, it derives each commit round's files from its commits through the cache in `.git/atm/cache/`. A submodule is listed by its folder, beside the files it changed in it (§4.2).
          3. **Round keeps travel with the review.** `/atm-push` fetches, then pushes, `refs/atm/rounds/*` to `origin`, never forced. A keep refused on either side is reported and left as it is. No git config changes. `docs/agent/reviews.md` and the security document's I32 say so. It is a skill change, so the agent sandbox runs before the release PR.
          4. **`--file` as a view: not done.** ADR-018 doesn't say what the view is. My proposal is in the round's note. Please choose there.

          The round JSON keeps `by` and `at` beside `{commit, note, version}`. That is who made the round and when, not diff data. The note asks whether you want those gone too.
          - **claude:04883633** · 2026-12-19T19:19:52Z · c6
            **Round 2's note** (the installed atm's `round` has no note option yet). ADR-018 compliance (c3, c4). This round's own commit is 6ce76e0. The installed atm recorded round 2 from where round 1 ended, so it also shows the other tasks' commits from meanwhile. The code in this round does that with attribution (ATM-1071's commit rounds).

            ## What changed
            - **The baseline is on the review.** `ReviewHeader` and `NewReview` have `baseline`, written in `review.md`'s header. `RoundKind::Commit` is `{ commit, version }`. A range gives the new review its baseline (`RangeRound`). `atm review round --range` passes its base only to record the increment.
            - **A commit round's files are derived, not stored.** The folder store writes a commit round's JSON without `files`. `RepositoryReviews` (atm-review) wraps the project's store in `reviews::store`: each review read through it gets its commit rounds' files from `with_commit_files`. Each round runs from the round before's end, or from the baseline for round 1, to its commit. If neither exists, the round is its commit alone. The changes come from `RecipeCache`, without atm's task folder, and with each changed submodule's own entry. A round this clone can't read keeps what it has.
            - **The round keeps are pushed and fetched.** `/atm-push` Step 3 runs `git fetch` and `git push origin 'refs/atm/rounds/*:refs/atm/rounds/*'`, never forced. `docs/agent/reviews.md` and I32 in the security document cover it.

            ## Tests
            - Unit tests:
              - `with_commit_files`: each start; rounds out of order; no baseline; a round after a files round; a round this clone can't read; submodules, walked and not; the cache.
              - `RepositoryReviews`: every read derived, every write passed through.
              - The baseline's `review.md` round trip and refusal.
              - The folder store writes no `files` for a commit round.
            - The workspace: 3,256 tests pass. The CLI suite: 1,053 pass. Clippy and the repository checks are clean.
            - The CLI suite's submodule test now expects `lib/b.txt` beside `lib`. That is the ADR's listing, as the page already shows it.

            ## For you to decide
            1. **`--file` as a view (§11 task 1).** My proposal: `--file docs/x.md` makes a commit round at `HEAD`, refused while the file has uncommitted changes. The review keeps the files it names, and the page's first view shows them whole at that commit, not as a diff. Later rounds show what changed since the round before, as any commit round does. Shall I build that, here or as a task of its own?
            2. **`by` and `at` on a round.** `rounds/N.json` keeps who made the round and when, beside `{commit, note, version}`. They aren't diff data, and the page shows them. Keep them, or drop them as the ADR literally says?

            ATM-1123 and ATM-1146 are blocked on task edits waiting for your go-ahead. Their questions are on the tasks.
            - **Hakan Serce** · 2026-12-19T20:24:47Z · c7
              Get rid of --file
              - **claude:04883633** · 2026-12-19T20:25:13Z · c8
                Will do, as round 3 of this review:

                - `--file` goes from `atm review create` (and from any other review command that takes it). A review is always a range of commits.
                - A draft reviewed with you is reviewed as the commit that adds it (`--range <before>..<that commit>`). The page already shows a new file whole, as its diff.
                - The skills and `docs/agent/reviews.md` lose the `--file` way and say the range way instead. That is a skill change, so the agent sandbox runs before the release PR.
                - Reviews made with `--file` before this still read as they are, as ADR-018 says of old reviews.

                `by` and `at` stay on a round until you say otherwise (question 2).

                I'll finish ATM-1144, which is nearly ready for review, then do this round.
