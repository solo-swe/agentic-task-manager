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
    - **Hakan Serce** · 2026-12-21T01:57:05Z · c3
      We should fix this here. And also, just to be clear, where we need to be when we get to the end of this is the abstractions in the new review ADR, and nothing else. Meaning. Before making any changes, tell me in detail with a class diagram and a quick paragraph here, what you understand from this.
      - **claude:04883633** · 2026-12-21T01:59:04Z · c4
        I won't change anything until you confirm. Here is what I understand.

        **My understanding.** When the review work is done, everything outside the store (atm-lib, the CLI, the routes, the app) sees only ADR-018's model, and nothing about how or where reviews are kept:
        - A project opens **one** review store, the one its config's `reviews` key names: `folder` today, `items` once ATM-1084 is done.
        - The store keeps and returns exactly ADR-018 §3/§7's stored entities: `CodeReview` and `LiveReview` with their `Round`s, `Chain`s (anchor, made-in round, snippet), `Comment`s (drafts as `CommentState::Draft`, in the review), `Resolution`s and decisions, plus the `Rewrite`s.
        - Everything marked *derived* (`DiffRecipe`, `FileChange`, `FileHistory`, `LineOwner`, the indexes and annotations) is computed by atm-review from `VersionControl` and `CommitOwners`. `CommitOwners` is the task store's record of each task's commits. None of it is stored or served by the review store.
        - No caller ever sees a folder, a file, a working copy, a file time or a stored diff.
        - Worktrees are the folder store's own business: its `reviews/` folder is checked out in each one, so the store looks in all of them itself and gives callers one list. With `items` there is one shared store anyway (§3.2).

        ```mermaid
        classDiagram
          direction LR
          class ProjectConfig {
            reviews: folder | items
          }
          class ReviewStore {
            <<trait>>
            list(ReviewFilter) Vec~ReviewEntry~
            code_review(ReviewRef) CodeReview
            live_review(ReviewRef) LiveReview
            open_code_review(TaskKey, baseline, note) ReviewRef
            open_live_review(baseline) ReviewRef
            add_round(ReviewRef, CommitId, note) Round
            add_chain(ReviewRef, Chain)
            reply(ReviewRef, ChainId, Comment)
            publish(ReviewRef, CommentId)
            resolve(ReviewRef, ChainId, Resolution)
            decide(ReviewRef, Decision)
            close(ReviewRef, note)
            record_rewrite(Rewrite)
            rewrites() Vec~Rewrite~
            subscribe(OnChange) Subscription
          }
          class FolderReviews {
            every worktree's reviews/, internally
          }
          class ItemReviews {
            sidedb, ATM-1084
          }
          ProjectConfig ..> ReviewStore : names
          ReviewStore <|.. FolderReviews
          ReviewStore <|.. ItemReviews
          ReviewStore --> CodeReview
          ReviewStore --> LiveReview
          ReviewStore --> Rewrite
          CodeReview *-- Round
          CodeReview *-- Chain
          LiveReview *-- Chain
          Chain *-- Comment
          Chain *-- Resolution
          Chain --> Anchor
          class Derived {
            <<atm-review, from VersionControl and CommitOwners>>
            DiffRecipe, FileChange, FileHistory
            LineOwner, place(), annotate()
          }
          Derived ..> CodeReview : reads
        ```

        **Where the code is today.** Measured against that, ReviewStore still has five things the ADR doesn't:
        1. **Folder leaks** (ATM-1080's scope):
           - `working_copy()`, `commit_adding(vcs, header)`, `stamp()` as a file time, and `UnreadableReview.location`;
           - `ReviewLocation.working_copy`, `WorkingCopyFolder`, `list_everywhere` and `open::in_working_copy`: the per-worktree lookup you asked about.
        2. **The old model:** the store speaks atm-common's `Review`/`ReviewHeader`/`Round`, with `RoundKind` (`Range`, `Commits`, `Working`, `Files`, `Commit`) and a `files` list, rather than `code_review::{CodeReview, LiveReview, Round}`. Those types exist in atm-review but aren't what the store returns.
        3. **Stored diffs:** `round_diff() -> Patch` reads `rounds/N.diff`. The ADR has diffs derived only; old reviews keep "read as they are" (§9).
        4. **Drafts in a separate store:** `DraftStore` in atm-db, per machine. The ADR puts them in the review as `Draft` comments.
        5. **Two sets of chain types:** atm-common's `Chain`/`Comment`/`Anchor` beside `code_review`'s.

        Some things the store keeps today are on no diagram: the title, author, worker (ATM-1155), reviewers, status, and pokes. §7 mentions decisions; the rest only exist in later designs.

        **What I'd do.**
        - **In CR-520:** all of point 1. Worktrees move inside the folder store; the trait loses `working_copy`, `commit_adding`, the file-time stamp and `location`; the callers lose the working-copy paths.
        - **Points 2 to 5** are bigger than this task. I'd propose tasks for them, before or as part of ATM-1084, but I won't create anything without your word.

        Two questions:
        - Is this the end state you mean?
        - Should "nothing else" also drop the title, author, worker, reviewers and pokes? Or should ADR-018's diagram be amended to show them?
        - **Hakan Serce** · 2026-12-21T02:03:19Z · c5
          yes, this is the end state, and I don't mean to tdorp title/author/worker/pokes, I meant folder, working folder, etc the leaking stuff.

          But this cannot wait for other tasks. We will finish aal 5 steps here in this task, go.
          - **claude:04883633** · 2026-12-21T02:05:52Z · c6
            Going. All five steps in this review: the folder and working-copy leaks, the store speaking ADR-018 types, diffs derived only (old rounds still readable), drafts as Draft comments in the review, and one set of chain types. Title, author, worker, reviewers and pokes stay. ATM-1168 is parked (its slice committed). I will open a round when it is all done and green.
          - **claude:04883633** · 2026-12-21T02:25:06Z · c7
            Step 1 is in, f4e8546 (pushed):
            - The trait has no `working_copy`, `commit_adding`, file-time `stamp` or `location` any more.
            - Worktrees are the folder store's own business. It lists every worktree's reviews itself (`listed()`, one list, each with its branch) and reads a review from whichever worktree holds it.
            - `ReviewLocation`, `WorkingCopyFolder`, `list_everywhere` and `in_working_copy` are gone.
            - The store's change mark is an opaque `Revision`. The commit that added a review is `added_in(header)`, with no folder or vcs passed in.
            - The shared-branch watch read the folder's files at a fetched commit through `atm_review::folder::as_committed`. That is now the store's `as_committed`.
            - The REST shapes are unchanged. Full Rust suite: 3475 passed.

            Before steps 2 to 5, some decisions. ADR-018's types don't cover data reviews already hold, and "old reviews read as they are" (§9) means each has to go somewhere. My recommendation for each:

            1. **Where the title, status, author, worker, reviewers and times live:** a header part of `CodeReview` and `LiveReview`, as today, minus what the ADR's own fields hold (the baseline).
            2. **Tasks:** the ADR's `CodeReview.task` is one `TaskKey`. Reviews today name several (`tasks`, `--task` repeated, `set_tasks`). I'd keep a list and amend the ADR's diagram.
            3. **Old rounds without one commit** (`Commits`, `Working` and `Files` kinds, read from their stored `.diff`): a round would be `Commit(CommitId)` or `Recorded`, the second read-only. Only a recorded round's diff comes from the store. Every new round is a commit, and its diff is derived. So `round_diff` survives for old rounds only.
            4. **Old chains anchored by round and line, with no blame origin:** a read-only `Anchor::Recorded { round, path, side, lines }`, placed as today. New comments never get it.
            5. **Pokes:** a `Comment` would be a comment or a poke (an enum). A poke stays a chain on the whole review (`Anchor::Review`).
            6. **Old resolutions** hold `resolved: true` with no who or when: `Resolution` would be `By { by, at }` for new ones and `Recorded` for old ones. Nothing is made up.

            The ADR's diagram would gain 2 to 6 as notes on its types. That's all; nothing else is added.

            Size, so you know what "here" means: about 100 files use the old round and header model, about 60 the old chain types, and the drafts store spans atm-db, atm-lib and the routes. Every REST and JSON shape has to stay. It's several days of work. I'd do it as one commit per step, each green, and open one round at the end.

            While you decide, I'll run step 1's CLI suite and pick up ATM-1168's remaining slice, so nothing waits.
