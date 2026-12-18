## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-18T08:10:35Z · c1
  can we go through the reported problems inthe analysis document (the table at the end) and make sure these test detect all of them.

  I don't see some basic stuff like flicker, moving diff view, lost comments, or not being ablet to create a review for files changed in a submodule here.
  - **claude:04883633** · 2026-12-18T08:39:34Z · c6
    You were right. Going through §8 row by row turned up real gaps: the submodule cases (§3.1's own check list names them, and I hadn't written them), your `--file` case from c2, and the page moving under the reader. Round 2 adds them. Each new test fails today and says why, as `#[ignore = "…"]` in Rust and `test.fail` with a `problem` annotation in Playwright, so it runs and flags the day it starts passing.

    **New in round 2**

    | Reported problem | Test that finds it | What it shows today |
    |---|---|---|
    | "not being able to create a review for files changed in a submodule" (ATM-1020) | `a_range_that_moves_a_submodule_lists_the_files_it_changed`, `a_change_to_the_project_and_a_submodule_is_one_round`, `a_submodule_moved_again_shows_what_changed_since_the_round_before` | the round lists `lib` (its pointer), never `lib/x.md`; files from the project and a submodule are refused together |
    | your c2: an existing file added by `--file` all green | `a_file_head_has_added_by_file_in_round_two_shows_only_its_changed_lines`, `a_first_round_by_file_of_a_changed_file_shows_its_change` | `guide.md` is `A` with every line added, where it should be `M` with one |
    | (found on the way) "all rounds" after a files round | `a_files_round_after_a_range_keeps_the_ranges_files_in_the_view_from_the_base` | the range's code is missing from the view from the base |
    | "flickers", a moving diff view (ATM-IN-43) | e2e `a new round arriving while round 3 is read keeps round 3…` | the page jumps to round 4 under the reader, with a file added above and no offer |

    I also fixed my own wrong expectation: `files_rounds_follow_a_document_through_its_edits` expected a file the base has to show as added.

    **Already found in round 1:** interleaved work (ATM-IN-43's "mixes other ones": three scenarios), binary files (ATM-IN-44: four), a comment on an earlier round's file, and an old-side comment.

    **Already tested elsewhere, now passing**
    - Comments on an ended review, a comment refused as "isn't one of round N's files", reopening, approving with open comments, and skipping from review: ATM-1111's rules tests (`rules::tests::table`, `rules::tests::comments`), the lifecycle tests and the CLI suite.
    - Drafts and the scroll through a reply or a live review's update: ATM-866's and ATM-687's e2e tests.

    **Where the tests still fall short. I'm saying it rather than hiding it:**
    - **Lost drafts.** The new e2e test checks the half-written comment too, and in this case the draft survived the jump to round 4. So the trigger behind the drafts you lose isn't found yet. It is ATM-980's first step, on ATM-1114's simulated updates, which can play the orders and timings this one can't: a poll answer arriving after a send, a draft on a file the next round drops.
    - **Renames.** atm-vcs's fake repository can't detect a rename, so a rename scenario would only find the fake's limit. It needs the fake taught renames, or an integration test on real git. Shall I add one of those to ATM-1071?
    - **Slowness** (Resolve and Approve taking a second or two; ⌘ Enter): budgets, not scenarios. ATM-982 adds a timed e2e test for each action.
    - The rows about zoom, colors, tabs, skills and rules are other tasks' and get their own tests there, not here.

    The e2e fixture gained one helper, `setReviewRound`. It answers an ask that names a round with that round's page, as atm does, so a test can show what really happens when a new round arrives. The ATM-866 test passed only because the fixture never did that.
    - **Hakan Serce** · 2026-12-18T08:50:50Z · c7
      Actually we made a change in 0.51.0 that fixed the lost drafts issue, but what happens now is draft disappears from the diff side, you need to go to comments tab to see it orphaned there.

      add fake renames.

      no do not leave any test anywhere it is hard to track separatley, if it is one of the issues we analyzed in the document it's test goes here.
      - **claude:04883633** · 2026-12-18T08:59:01Z · c11
        Done in round 3, all in this task:
        - **The draft that leaves the diff**: `review_pages/tests/view.rs`, `a_draft_on_the_round_before_stays_on_its_lines_in_the_view_since_it`, ignored with its cause. It is placed correctly, on its line in round 2, but `in_view` is false: a view "since round 1", the one a new round opens on, counts nothing made on round 1 as in it (`rounds::in_view`). So the page lists the draft as being on another round, orphaned in the Comments tab, even though its line didn't change.
        - **Renames**: the fake repository now finds them as `git diff -M` does (paired at 50% alike, git's rename headers, `R` with `from`, applied back, binary files included), with tests of its own. Four scenarios:
          - a range that renames a file (passes);
          - a rename between rounds (passes);
          - a rename among the task's own commits with other work between (passes);
          - a comment on a file renamed in a later round: **it drifts**. `place` diffs the two trees on the comment's old path only and reads that path in the later round, where the file no longer is. Ignored with that cause.
        - Nothing went elsewhere. That is 11 problems now; the list in the outcome gains these two.

## (the review) · round 1 · t2
- [ ] **Hakan Serce** · 2026-12-18T08:30:27Z · c2
  Another issue, I just face. An existing file with a few lines of changed added in round 2 showed as if the whole thing is just added (all lines highlighted green), and when asked the agents says because I added that with --file.

  What is the issue here? Should we not allow adding with --file, or what is the correct fix?
  - **claude:04883633** · 2026-12-18T08:32:38Z · c3
    `--file` should stay. Reviewing a document whole, before it is committed, is what it is for. The bug is in what a files round compares the file with.

    **The issue.** A files round's patch is `git diff` of the named files against nothing (`diff_files`). Its tree is then rebuilt from the empty tree and that patch (`tree()`, `RoundKind::Files => tree_after(None, …)`). So the round doesn't know the file existed before. Every line is "added", and the page paints the whole file green, though only a few lines changed. ATM-979's own scenario got this wrong too: `files_rounds_follow_a_document_through_its_edits` expects a file the base already has to show as added (`A`). I'm fixing that expectation in the next round.

    **The fix** is §3.1's snapshot commit (ATM-1071). A files round becomes a commit atm makes on top of `HEAD`, with those files as they are. Its tree is then the whole project, and its old side is the file as `HEAD` had it. The file you hit would show as changed, with only its changed lines marked. A file that is new would still show as added, and an unchanged document reviewed whole would show whole, with nothing marked. The same commit fixes the files round's images and binary files, and a range after a files round.

    In the next round, ATM-979 gets this case as a failing scenario: an existing file changed a few lines, reviewed by `--file` after a range round. It must show as `M`, with only those lines changed, both since the round before and from the base.
    - **Hakan Serce** · 2026-12-18T08:35:56Z · c4
      Again let's make sure we are grounded. How does other/existing review tools do this? Let's not reinvent the wheel.
      - **claude:04883633** · 2026-12-18T08:37:23Z · c5
        I checked the public docs. The fix is the existing tools' model, not a new one:

        - **Gerrit:** every upload, a *patch set*, is a git commit ("These iterations of a commit are referred to as patch sets"). By default a patch set is compared with its parent commit ("Base"), and "you can diff between other patch sets by selecting a patch set number from the Diff Against drop-down list". ([patch sets](https://gerrit-review.googlesource.com/Documentation/concept-patch-sets.html), [review UI](https://gerrit-review.googlesource.com/Documentation/user-review-ui.html))
        - **Phabricator (`arc diff`):** it sends the branch's commits from the merge base. "If there are uncommitted changes in the working copy then Arcanist will ask you to create a commit from them" first. ([arc diff](https://secure.phabricator.com/book/phabricator/article/arcanist_diff/))
        - **Critique** keeps each upload as a snapshot and diffs any two of them (analysis §3.1).
        - **Crit** is the closest to atm's `--file`. `crit plan.md` shows the named file whole, and later rounds show "a split or unified diff of what changed", with "each new round load[ing] the latest files". ([README](https://github.com/tomasz-tomczyk/crit))

        What they share: **every upload is a whole state of the project, as a commit or a snapshot, compared with its parent or with an earlier upload.** None of them rebuilds an upload from only the files it names, and none compares an existing file with nothing. atm does both today, which is why your file was all green.

        So the fix is Gerrit's and arc's model, already proposed in §3.1 (ATM-1071). `--file` makes what arc asks you to make: a commit of the files as they are, on top of `HEAD`, on no branch. That commit's parent is the base, so a file `HEAD` has shows only its changed lines. Comparing rounds then means comparing two commits, like Gerrit's Diff Against. As in Crit, a document reviewed whole can still be read whole: the rendered and full-file views show it all, with only the real change marked.

        The scenarios for this are in the next round of CR-443. They fail as you saw it: the guide shows as `A`, the whole file, where it should be `M` with one line.
        - **Hakan Serce** · 2026-12-18T08:53:35Z · c8
          I am thinking we should simplify it to require every change to be a commit range, nothing else. If this is a change you don't want to commit to X branch yet, then create a local Y branch in a worktree, do your commit there and use that. No shortcuts, no edge cases. Thoughts?
          - **claude:04883633** · 2026-12-18T08:54:09Z · c9
            I agree: one kind of round, a commit range, is the right simplification. It is what Gerrit (every patch set is a commit) and GitHub (a PR is a branch) do, and most of the 9 problems in this review come from the other kinds:
            - c2 and the empty-tree views: files rounds are built from the empty tree. A range has real trees on both sides.
            - Binary files: git stores the blobs, so nothing needs to go through a text patch.
            - Submodules: a gitlink is part of the commit, so a range carries it.
            - Views between rounds become `git diff head(n)..head(m)`, with nothing to rebuild.

            What it would take, so nothing we rely on breaks:
            1. **Keep each round's head alive.** Store it under `refs/atm/reviews/CR-N/<round>`, as Gerrit's `refs/changes/…` does, so a rebase or a deleted Y branch never loses a round's commits.
            2. **`--file` becomes a view, not a round.** "Show this file whole" on a range (a document reviewed whole), with the range as its source.
            3. **Live reviews.** Today they are working-copy rounds. With ranges only, either atm makes the commit itself (its working tree to a commit on a hidden ref, `refs/atm/live/…`, with no branch moved), or the agent commits to its worktree branch Y on every checkpoint. I would let atm do it, because a live review is meant to need nothing from the author. If you would rather live reviews go, that is simpler still.
            4. **Interleaved work on a shared branch.** `base..head` there includes other tasks' commits (ATM-IN-43). With a Y branch per task, the problem disappears. Without one, we keep "own commits", which is still a list of commits, not a new kind. I would make the Y branch the rule, as you say, and refuse a range whose commits aren't all the task's.
            5. **Old reviews.** Existing files and working rounds stay readable; only new rounds must be ranges.

            This replaces ATM-1071's snapshot-commit plan (§3.1) rather than adding to it. In ATM-979, the scenarios for files and working rounds would be rewritten as ranges, with only the binary and submodule cases kept.

            Two questions for you: should live reviews stay (atm commits to a hidden ref), and shall I rewrite ATM-1071 as "every round is a commit range" with the five points above?
            - **Hakan Serce** · 2026-12-18T08:58:10Z · c10
              Good. 

              So, live reviews are different, we should work on that separately, but general idea is this: there is no round there, it shows the live diff of the working tree (selected working tree) against a selected branch/commit (default HEAD). I know it is not implemented that clearly right now, we should fix that as well. with this model it is super simple.
              - **claude:04883633** · 2026-12-18T08:59:35Z · c12
                Agreed: a live review has no rounds. It is the live diff of the chosen working tree against a chosen branch or commit, `HEAD` by default.

                I rewrote ATM-1071 for this:
                - every round is a commit range, the task's own commits, on a branch of its own when it shouldn't land on the shared one yet;
                - `--file` becomes a view, not a round;
                - each round's head is kept under `refs/atm/rounds/…`;
                - old rounds stay readable;
                - live reviews are noted as separate work.

                For live reviews, shall I add a task to this sprint: **"A live review is the working tree's diff, no rounds"**? It would cover:
                - picking the working tree and the branch or commit it is compared with (`HEAD` by default);
                - comments anchored to that live diff;
                - what approving one means, now that there is no round (today's live approval checks the round's patch);
                - dropping today's working-copy rounds and checkpoints.
                - **Hakan Serce** · 2026-12-18T10:02:51Z · c13
                  let's do that
                  - **claude:04883633** · 2026-12-18T10:03:20Z · c14
                    Added as **ATM-1123**, "A live review is the working tree's diff, no rounds", P1 in this sprint, related to ATM-1071 and ATM-979. It covers the four points above: picking the working tree and what it is compared with (`HEAD` by default), comments anchored to the live diff, what approving one means without a round, and dropping the working-copy rounds and checkpoints (old live reviews stay readable).
