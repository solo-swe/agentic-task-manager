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
