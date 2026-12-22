## crates/atm-cli/src/commands/review/read.rs:98 · round 1 · old side · t1
<!-- origin 8d04db2452702c534aee09798ca986ec49d746ea crates/atm-cli/src/commands/review/read.rs:98 -->
>                         FileStore::open(&copy.join(atm_common::TASK_DIR))

- [x] **Hakan Serce** · 2026-12-21T01:52:58Z · c1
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
            - **Hakan Serce** · 2026-12-21T02:58:33Z · c8
              1. It should stay with CR, but header is a UI term. Let's call this something like ReviewData 
              2. review is done as part of a single task, right? Or can review cover multiple tasks? I assume some of those tasks are just references. We should separate them if so. Covered Tasks and Referenced Tasks, the first is used for attribution calculation (so core review logic), the second is just information.
              3. For old reviews, let's see how we can convert them to new review format. We can extend the model the "unpreferably" support diffs insted of commits. In these cases, diff can be displayed, but no attribution is calculated, and the anchor should be on the diff, or what other options do we have? I don't want to go back to a leaky design, if we can formulate a clean, elegant abstraction with including optional diffs, I can live with it.
              4. same as 3, consider together. An elegant abstraciton would be great, if we can find one.
              5. fine
              6. again let's try to convert, if not find an elegant abstraction.

              Show me your new class diagram before moving on with the abstration
              - **claude:04883633** · 2026-12-21T03:01:21Z · c9
                Here is the diagram, before any code. I checked this repo's 523 reviews first, so each choice rests on what is actually there.

                ```mermaid
                classDiagram
                  direction LR
                  class ReviewStore {
                    <<trait>>
                    list(ReviewFilter) Vec~ReviewEntry~
                    code_review(ReviewRef) CodeReview
                    live_review(ReviewRef) LiveReview
                    open_code_review(ReviewData, covers, baseline, note) ReviewRef
                    open_live_review(ReviewData, baseline) ReviewRef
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
                  class ReviewData {
                    title
                    summary: Markdown
                    status: Status
                    author: Actor
                    worker: Option~Takeover~
                    reviewers: Vec~Actor~
                    created, updated: Instant
                  }
                  class CodeReview {
                    reference: ReviewRef
                    data: ReviewData
                    covers: Vec~TaskKey~
                    references: Vec~TaskKey~
                    baseline: CommitId
                    rounds: Vec~Round~
                    snapshots: Vec~Snapshot~
                    chains: Vec~Chain~
                    approval()
                  }
                  class LiveReview {
                    reference: ReviewRef
                    data: ReviewData
                    baseline: CommitId
                    chains: Vec~Chain~
                  }
                  class Round {
                    number: RoundNumber
                    version: CodeVersion
                    note: Markdown
                    at: Instant
                  }
                  class CodeVersion {
                    <<enum>>
                    Commit(CommitId)
                    Snapshot(RoundNumber)
                  }
                  class Snapshot {
                    round: RoundNumber
                    files: Vec~SnapshotFile~
                  }
                  class FileVersion {
                    version: CodeVersion
                    path: ProjectPath
                  }
                  class Anchor {
                    <<enum>>
                    Line(FileVersion, LineRange)
                    File(FileVersion)
                    Live(LivePosition)
                    Review
                  }
                  class Chain {
                    id: ChainId
                    anchor: Anchor
                    made_in: RoundNumber
                    snippet: Option~Snippet~
                    first: Comment
                    replies: Vec~Comment~
                    resolution: Option~Resolution~
                  }
                  class Comment {
                    id: CommentId
                    kind: Remark | Poke
                    author: Actor
                    at: Instant
                    body: Markdown
                    state: Draft | Published
                  }
                  class Resolution {
                    by: Actor
                    at: Instant
                  }
                  ReviewStore ..> CodeReview
                  ReviewStore ..> LiveReview
                  CodeReview *-- ReviewData
                  LiveReview *-- ReviewData
                  CodeReview *-- Round
                  CodeReview *-- Snapshot
                  CodeReview *-- Chain
                  LiveReview *-- Chain
                  Round --> CodeVersion
                  FileVersion --> CodeVersion
                  Anchor --> FileVersion
                  Chain --> Anchor
                  Chain *-- Comment
                  Chain --> Resolution
                ```

                **The idea in one paragraph.** A round is a version of the code: a commit, as ADR-018 has it, or, for an old round that names no commit, a **snapshot** of the round's files as they were. An anchor points at a file at a version, never at a diff. Every diff is then derived the same way: from the version before to this one, whatever each version is. VersionControl reads a commit's files, and the review reads its own snapshots. Attribution (LineOwner, annotate) runs only on commits: a snapshot has no history to blame. New rounds are always commits, so only converted reviews ever hold a snapshot. Nothing in the model is a stored diff, and nothing above the store knows a folder. Old reviews are **converted once** to this format (`atm db migrate`, the folder store's own converter), so the store reads one format and has no legacy branches.

                **Your six points:**
                1. **`ReviewData`**: title, summary, status, author, worker, reviewers, created, updated. Both review kinds hold it.
                2. **`covers` and `references`.**
                   - `covers` lists the tasks the review decides. Attribution and approval use them. A round's commits name their task, so a line is attributed to the task of its own commit.
                   - `references` is information only.
                   - It is a list because one review here covers two tasks: CR-340, ATM-964 and ATM-905, done in one range. CR-348 (an analysis to talk over) covers none.
                   - Every old `tasks` entry becomes a covered task: each was put in review by its review. So `references` starts empty.
                3. **Old rounds, converted:**
                   - **Range** (most rounds) and **commit**: the round becomes `Commit(head)`. This is exact.
                   - **Commit list** (about 60 rounds), **files** (documents, a few dozen) and **working copy** (CR-24 and CR-74, old live reviews): the converter rebuilds each file as it was from the stored diff and its base commit, and hashes it.
                     - When a commit holds exactly those files (`git log --find-object`), the round becomes that commit. This is likely for a document that was committed afterwards.
                     - Otherwise the round becomes a `Snapshot`.
                   - **One visible change:** an old range round after the first shows the change since the round before, as new rounds do. The whole range is still there under *Everything in the range* (ADR-018's view).
                4. **Old anchors, converted exactly, with no special kind:**
                   - A comment on the new side of round N is on `FileVersion(round N's version, path)` at its line.
                   - On the old side, it is on the round's base commit.
                   - That holds because each old round's sides are a commit or a rebuilt file. The `<!-- origin -->` comments.md already has gives the same answer.
                5. **Pokes**: a comment of kind `Poke`, on a chain anchored on the whole review (`Anchor::Review`). As you said, fine.
                6. **Old resolutions** are a checked box, with no who or when.
                   - The converter takes both from git: the commit that checked the box (blame of that line) gives its author and its time.
                   - That time is when the box was committed, usually minutes after the click.
                   - A box never committed takes the review file's last commit.

                **Drafts (step 4)**: comments with `state: Draft`, in the review, seen only by their author until `publish`. The machine-local DraftStore goes.

                **Order, one commit each, all green:**
                1. The model types above, in atm-review's `code_review`.
                2. The converter, with tests on copies of real old reviews: each round kind, each anchor side, resolutions.
                3. FolderReviews reads and writes the new format.
                4. atm-lib and the front ends map the model onto today's REST and JSON shapes, with no change except point 3's diff.
                5. Drafts.
                6. The old types removed.

                Your call before I start: the one-time conversion that rewrites the committed review folders (I recommend it), or a converter that runs every time a review is read. I won't run the migration in this repo myself.
                - **Hakan Serce** · 2026-12-21T03:04:26Z · c10
                  Can we turn Round into a trait and have CommitRound and DiffRound as implementations of that, so CodeReview stays clean?
                  - **claude:04883633** · 2026-12-21T03:04:53Z · c11
                    Yes. It's cleaner than my diagram. `CodeReview.snapshots` goes, and the old data lives inside its own kind of round:

                    ```mermaid
                    classDiagram
                      class Round {
                        <<interface>>
                        number() RoundNumber
                        note() Markdown
                        at() Instant
                        version() CodeVersion
                        file(ProjectPath, FileReader) Option~FileContent~
                        commit() Option~CommitId~
                      }
                      class CommitRound {
                        number, note, at
                        commit: CommitId
                      }
                      class DiffRound {
                        number, note, at
                        base: CommitId
                        diff: Patch
                      }
                      class CodeReview {
                        reference, data: ReviewData
                        covers, references
                        baseline: CommitId
                        rounds: Vec~Round~
                        chains: Vec~Chain~
                      }
                      Round <|.. CommitRound
                      Round <|.. DiffRound
                      CodeReview *-- Round
                    ```

                    **What each kind does:**
                    - **`CommitRound`**: reads a file at its commit through VersionControl. `commit()` gives the commit, so attribution and annotate run on it. Every new round is one.
                    - **`DiffRound`**: an old round that names no commit. It keeps its stored diff and the commit it was taken against, and rebuilds a file as it was (base file plus diff) when asked. `commit()` is `None`, so no attribution.
                      - This also makes conversion simpler: the old `.diff` file stays as the round's data. Nothing has to be rebuilt and hashed when converting, and the `git log --find-object` upgrade to a commit becomes an option rather than a must.
                    - **Diffs are still derived one way**: `round.file(path)` against the round before's, whatever kind each is.
                    - **Anchors** still point at `FileVersion { version: CodeVersion, path }`, where `CodeVersion` is only an identifier: `Commit(id)`, or `Round(n)` for a diff round's files. `CodeReview` asks the round for the content.

                    **One Rust point to decide.** The set is closed: two kinds, and only atm makes rounds. In Rust a closed set is usually an enum of the two structs, with the shared methods on the enum:

                    ```rust
                    enum Round { Commit(CommitRound), Diff(DiffRound) }
                    ```

                    - `CodeReview` stays just as clean (`rounds: Vec<Round>`).
                    - The rounds keep `Clone`, `PartialEq` and serde, and a `match` makes the compiler check that each kind is handled.
                    - A trait gives `Vec<Box<dyn Round>>`, with cloning, comparing and storing written by hand. It is the better fit only if more kinds are expected; the Rust guide picks traits for open sets.

                    I recommend the enum of `CommitRound` and `DiffRound`, which keeps your split exactly. If you'd rather have the trait, say so and I'll use it.
                    - **claude:04883633** · 2026-12-21T03:05:04Z · c12
                      A correction to c11: our Rust guide says nothing about enums versus traits. That reason is general Rust practice (an enum for a closed set, a trait for an open one), not a rule of ours. The recommendation stands on the other reasons: Clone, PartialEq and serde come for free, and the compiler checks each kind is handled.
                      - **Hakan Serce** · 2026-12-21T03:08:06Z · c13
                        Actually looking at this diagram, I think, we should keep Round untouched as well, and make CodeVersion handle this. We can have CodeVersion be the trait, and CommitCodeVersion and DiffCodeVersion could be the separation, this way we don't need to repeat stuff like note, at, number. Makes sense?
                        - **claude:04883633** · 2026-12-21T03:08:25Z · c14
                          Yes, it makes sense, and it's better: number, note and at stay once, on `Round`, and only what differs is split.

                          ```mermaid
                          classDiagram
                            class Round {
                              number: RoundNumber
                              note: Markdown
                              at: Instant
                              version: CodeVersion
                            }
                            class CodeVersion {
                              <<interface>>
                              file(ProjectPath, FileReader) Option~FileContent~
                              commit() Option~CommitId~
                            }
                            class CommitCodeVersion {
                              commit: CommitId
                            }
                            class DiffCodeVersion {
                              base: CommitId
                              diff: Patch
                            }
                            class FileVersion {
                              at: VersionRef
                              path: ProjectPath
                            }
                            class VersionRef {
                              <<enum>>
                              Commit(CommitId)
                              Round(RoundNumber)
                            }
                            Round --> CodeVersion
                            CodeVersion <|.. CommitCodeVersion
                            CodeVersion <|.. DiffCodeVersion
                            FileVersion --> VersionRef
                          ```

                          - **`CommitCodeVersion`**: every new round's. Files are read through VersionControl, and attribution runs.
                          - **`DiffCodeVersion`**: an old round that named no commit. It keeps the stored diff and its base, rebuilds a file when asked, and has no attribution.
                          - **One small addition, `VersionRef`.** An anchor names a version without holding it, so a comment on a diff round doesn't carry a copy of the diff. A comment on a commit names the commit. A comment on a diff round names the round, and the review gives that round's version.
                          - **Enum or trait** (c11's point): it holds here unchanged. I'll build CodeVersion the way you choose. With no answer, I'll use a trait, as you've written it twice.

                          Still open from c9: convert old reviews **once**, rewriting the committed review folders (my recommendation), or convert each time one is read.
                          - **Hakan Serce** · 2026-12-21T03:10:44Z · c15
                            good, convert once as part of db migrate
                            - **claude:04883633** · 2026-12-21T03:11:22Z · c16
                              Going: convert once in `atm db migrate`, and `CodeVersion` a trait.

                              **A correction to my diagrams (c9, c14).** I drew a line anchor as `Line(FileVersion, LineRange)`. ADR-018's, already in the code, is `Line(LineOrigin)`: the first line's blame origin (commit, path, line), found again in any later commit by following it forward. Blame needs a commit, so here is how old anchors convert, with **no new kind of anchor**:
                              - **On a commit round** (new side), or **on any round's old side** (always a commit, the base): the converter blames the line and anchors to its origin. This is exactly what a new comment gets.
                              - **On a diff round's new side** (a line that was in no commit): this is what `Anchor::Live(LivePosition)` already is, "a line not committed, found by its text in the commit that takes it in". So it becomes `Live { path, line, content }`, placed in later rounds as a live comment is.

                              So `FileVersion` keeps `commit` (whole-file anchors are on commits). `VersionRef` from c14 is no longer needed: nothing anchors to a diff round's version. The rest of c14 stands: `Round { number, note, at, version: CodeVersion }`, `CommitCodeVersion`, `DiffCodeVersion`.

                              The order stays as in c9, one commit each, all green. First up: `ReviewData`, `covers` and `references`, and the comment kind (remark or poke) in the model.
                              - **Hakan Serce** · 2026-12-21T03:15:00Z · c17
                                ok, let's go
                                - **claude:04883633** · 2026-12-21T03:25:00Z · c18
                                  Step 1b is in (c04797b): `Round { number, version, note, at }`, `CodeVersion` a trait with `CommitCodeVersion` and `DiffCodeVersion`. A version gives its files as a git object: its commit, or the tree its stored diff makes on its base. Every diff and attribution now runs between those, so a diff round's diff is derived like any other. Nothing is attributed in a diff round, which has no history. Workspace tests and clippy are green.

                                  Two things the old rounds have that the agreed model doesn't. I'm going ahead as below unless you say otherwise:

                                  1. **Who made a round (`by`).** Every old round records it, and the review page's round picker shows it (`RoundRange.svelte`). Since today's REST shapes stay, I'm keeping it on `Round`, beside `number`, `note` and `at`, as one more thing every round has. The alternative is dropping it from the picker.
                                  2. **A review of a submodule's commits.** `atm review create` run inside a submodule records the submodule's folder on each round, and atm already refuses to compare rounds of two repositories. So it's really a property of the review: its commits are in that submodule's repository. I'm putting it on `CodeReview` as `repository: Option<SubmoduleFolder>` (none: the project's), filled from the old rounds' `submodule` when converting. A review whose old rounds name two repositories would be refused by the converter, and `atm doctor` would name it. There are none in this repository.

                                  Next: the converter in `atm db migrate`.
                                  - **claude:1e915263** · 2026-12-22T06:54:57Z · c19
                                    Steps 3 and the converter's hookup are in (`466b8c4`, pushed), all green: the folder store reads and writes the new format, and `atm db migrate` converts an older atm's folders once. Before step 4 changes the store's interface, here is how I mean to do it, as you asked before each change of the abstractions.

                                    **Done in step 3 (decisions for you to check):**
                                    - The folder store reads the new format only. A folder an older atm wrote is refused with "written by an older atm: run `atm db migrate`"; a header that's just broken gets its own error.
                                    - A live review is marked `kind = "live"` in its header, so a closed live review stays live (its status no longer tells).
                                    - The merge driver merges the new format, keeps the old path for folders not converted yet, and refuses to merge one of each ("run `atm db migrate` on it first").
                                    - A round in another repository than the review's is refused when it's recorded; a round's commit must be a full ID when it's recorded.
                                    - `atm db migrate` names each review it converted or left (and why), and exits 1 when it left one. The store's part is `ReviewStore::convert_older`.
                                    - **A question carried over:** converted rounds of picked commits (the old "own commits" kind, about 60 here) are now whole diffs on their base. They read as "uncommitted, on <base>" in the CLI, and their task approval no longer counts, since they hold no commit. Is that acceptable, or do you want another label or approval rule?

                                    **Step 4, the plan:**

                                    ```mermaid
                                    classDiagram
                                      direction LR
                                      class ReviewStore {
                                        <<trait, atm-review>>
                                        list(ReviewFilter) Vec~ListedReview~
                                        review(ReviewRef) KeptReview
                                        open_code_review(...) ReviewRef
                                        open_live_review(...) ReviewRef
                                        add_round(ReviewRef, Round)
                                        add_chain(ReviewRef, Chain)
                                        reply(ReviewRef, ChainId, Comment)
                                        resolve(ReviewRef, ChainId, Option~Resolution~)
                                        set_data(ReviewRef, ReviewData)
                                        record_rewrite(Rewrite)
                                        subscribe(OnChange)
                                        convert_older(Vcs)
                                      }
                                      class KeptReview {
                                        reference: ReviewRef
                                        id: ReviewId
                                        review: CodeReview | LiveReview
                                      }
                                      class Reviews {
                                        <<rules, atm-review>>
                                        store: ReviewStore
                                        vcs: Option~Vcs~
                                        who may, and when
                                      }
                                      class ProjectReviews {
                                        <<atm-lib>>
                                        the project's store and vcs
                                        review(ref) wire Review
                                        rules() Reviews
                                      }
                                      class wire {
                                        <<atm-review, pure>>
                                        review(KeptReview, vcs) Review
                                      }
                                      ReviewStore ..> KeptReview
                                      Reviews --> ReviewStore
                                      Reviews ..> wire
                                      ProjectReviews --> ReviewStore
                                      ProjectReviews ..> wire
                                      ProjectReviews ..> Reviews
                                    ```

                                    - **The store speaks the model only.** It returns `KeptReview` (the review's reference, its ID and its `CodeReview` or `LiveReview`) and takes model values to write. What a store can't read stays the store's business: the folder store's hand-typed lines move off the record into its own problems list (`atm doctor`), so `KeptReview` is the same for every store.
                                    - **The wire shapes come from one pure function** (`wire::review`, which exists): the model plus a commit round's files read from the version control. `RepositoryReviews`, the wrapper that derives those files today, goes.
                                    - **The rules (`Reviews`)** keep deciding on what the page shows, so they read through `wire::review`, given the project's version control (the anchor check needs a commit round's files). Moving the rules themselves onto the model is not in this step.
                                    - **atm-lib's `ProjectReviews`** (what `reviews::store(project)` returns) is the project's store and version control: the front ends read wire reviews from it, and write through its rules. No front end touches the trait.
                                    - **Size:** about 150 reads in atm-review (the rules, the store contract, most tests) and 60 in atm-lib and the front ends, plus the writes and the tests that mock the store with wire reviews. I'd do it as reads, then writes, then listing, each green.

                                    **Your call:** this shape, or should the rules move onto the model too in this task (they decide on statuses, authors and anchors, all of which the model has)? That's the bigger change, but it leaves no wire type below atm-lib.
                                    - **Hakan Serce** · 2026-12-22T07:18:13Z · c20
                                      tell me more, what is a KeptReview, and also what are the differences of the current implementation compared to what we discussed above.
                                      - **claude:1e915263** · 2026-12-22T07:20:26Z · c21
                                        **What a KeptReview is.** It was my name for what the store would hand back on a read: the review in the model (a `CodeReview` or a `LiveReview`), plus two things the model doesn't hold:
                                        - its **ID** (`ReviewId`): the identity that never changes. The REST shapes, the events and the watch carry it.
                                        - its **reference** as the store gives it now (`CR-7`, or `CR-7.1` while two reviews share a number after a merge).

                                        On reflection the name isn't needed. Both kinds already hold their reference, and the enum of the two exists already (`ReviewModel { Code, Live }`, today in the folder code). So I'd rather put the ID on the model, next to the reference, and have the store return that enum, renamed `ReviewKind`, or whatever you prefer. No extra wrapper.

                                        It's one read and not c9's `code_review(ref)` / `live_review(ref)` because most callers don't know the kind before reading (`atm review show CR-7`, the page). `code_review(ref)` can still exist as a shortcut that refuses a live review.

                                        **The model as it is in the code, against c9 to c18:**

                                        ```mermaid
                                        classDiagram
                                          direction LR
                                          class ReviewData {
                                            title, summary, status
                                            author: Option~Actor~
                                            worker: Option~Takeover~
                                            reviewers, created, updated
                                          }
                                          class CodeReview {
                                            reference: ReviewRef
                                            data: ReviewData
                                            covers: Vec~TaskHandle~
                                            references: Vec~TaskHandle~
                                            submodule: Option~ProjectPath~
                                            baseline: CodeVersion
                                            rounds: Vec~Round~
                                            chains: Vec~Chain~
                                          }
                                          class LiveReview {
                                            reference, data
                                            baseline: CommitId
                                            chains: Vec~Chain~
                                          }
                                          class Round {
                                            number, note, by, at
                                            version: CodeVersion
                                          }
                                          class CodeVersion {
                                            <<trait>>
                                            tree(vcs) VersionTree
                                            commit() Option~CommitId~
                                            history_point() Option~CommitId~
                                          }
                                          class CommitCodeVersion { commit: CommitId }
                                          class DiffCodeVersion {
                                            base: Option~CommitId~
                                            patch: Patch
                                          }
                                          class Anchor {
                                            <<enum>>
                                            Line(LineOrigin)
                                            Live(LivePosition)
                                            File(FileVersion)
                                            Review
                                          }
                                          class Chain {
                                            id, anchor, made_in, snippet
                                            first, replies: Comment
                                            resolution: Option~Resolution~
                                          }
                                          class Comment {
                                            id, author, at, body
                                            kind: Remark | Poke
                                            state: Draft | Published
                                          }
                                          CodeReview *-- ReviewData
                                          LiveReview *-- ReviewData
                                          CodeReview *-- Round
                                          CodeReview *-- Chain
                                          LiveReview *-- Chain
                                          Round --> CodeVersion
                                          CodeVersion <|.. CommitCodeVersion
                                          CodeVersion <|.. DiffCodeVersion
                                          Chain --> Anchor
                                          Chain *-- Comment
                                        ```

                                        **Where it follows what we agreed:** `ReviewData` (c8 point 1), covers apart from references (point 2), pokes as a comment kind (point 5), `Round` kept whole with `CodeVersion` a trait (c13), anchors with no new kind (c16), `Resolution { by, at }` taken from git when converting (c9 point 6), `by` on rounds and the submodule on the review (c18), and the one-time conversion in `atm db migrate` (c15).

                                        **Where it differs, each for a reason found while building it:**
                                        1. **`covers` and `references` hold `TaskHandle`, not `TaskKey`:** a key, or an ID in a project whose tasks have no keys. atm supports those projects.
                                        2. **`ReviewData.author` is optional.** A live review a person opens has no author until the first round names one. That rule (`Reviews::add_round`) was already there.
                                        3. **`CodeReview.baseline` is a `CodeVersion`, not a `CommitId`.** An old review of documents reviewed whole starts at no files, which no commit is. Every review atm opens now still starts at a commit (`CodeReview::new` takes a `CommitId`).
                                        4. **`DiffCodeVersion.base` is optional**, for the same reason: a documents round was taken on no files.
                                        5. **`CodeVersion`'s methods aren't c14's `file(path)`.** A version gives its files as one git object, `tree(vcs)`: its commit, or the tree its patch makes on its base. Every diff and attribution then runs between two trees with git's own diff, rather than file by file. `history_point()` is the commit a later round must come after.
                                        6. **The trait carries plumbing an enum wouldn't** (`boxed`, `same_as`, `as_any`), so a round can still be cloned and compared. That's the cost c11 mentioned; it's hidden from callers.
                                        7. **`submodule` is a `ProjectPath`**, where c18 said `SubmoduleFolder`. That type doesn't exist; I can add it if you want the name.

                                        **What isn't there yet (the steps left):**
                                        - **The store's interface still speaks the old shapes** (`Review`, `ReviewHeader`, `NewRound`, the old chains). Both stores hold the model inside and convert at the boundary, so the trait still has methods c9's doesn't: `set_status`, `set_tasks`, `set_author`, `take_over`, `set_baseline`, `edit_summary`, `edit_comment`, `list_comments`, `get_comment`, `first_round`, `round_diff`, `set_origin`. Moving the trait onto the model is the step c19 asked about.
                                        - **The folder store keeps two things beside the model:** the ID and number, and the lines of `comments.md` it couldn't read, which are written back where they were. c19 moves the second into the store's problems (`atm doctor`), so what a read returns is the same for every store.
                                        - **Drafts are still in atm-db's DraftStore**, though the model already has `Draft` comments. `round_diff` and the old chain types are still there too.

                                        **So the question from c19, made concrete:** the trait as c9 has it, returning the model with the ID on it (no `KeptReview`), with atm-lib mapping it to the REST shapes. And either (a) the rules (`Reviews`: who may do what, the anchor check) keep reading the old shapes through that mapping for now, or (b) they move onto the model in this task too. I recommend (b) now that I've looked at what they read: statuses, authors, reviewers and anchors, all of which the model has. Then no old shape is left below atm-lib.
                                        - **Hakan Serce** · 2026-12-22T07:22:26Z · c22
                                          b
                                          - **claude:1e915263** · 2026-12-22T07:48:34Z · c23
                                            Steps 4a and 4b are in and pushed, all green:
                                            - **4a** (`f2c22c8`): a review's ID sits on the model beside its number and reference (`ReviewIdentity`), and the store reads a review in the model: `review(ref)` gives `ReviewModel { Code, Live }`.
                                            - **4b** (`e14d5dd`): the rules decide on the model. Who may (`is_author`, `answers`, `decides`) reads `ReviewData`; the anchor check, the review table and the lifecycle read `ReviewModel`.

                                            Next is 4c, writes in model values, as in c19: `add_round(ref, Round)`, `add_chain(ref, Chain)`, `reply(ref, ChainId, Comment)`, `resolve(ref, ChainId, Option<Resolution>)`, `set_data(ref, ReviewData)`. Three things c19 didn't settle; here is what I'd do:

                                            1. **Time.** A round, a comment and a resolution carry `at`. Today the store stamps them with the runtime's clock. If the store keeps model values as given, whoever builds them needs the clock. **I'd give it to the rules:** `Reviews::new(store, clock)`, with atm-lib passing the runtime's clock and tests a fixed one. The store would stamp only the review's `updated`.
                                            2. **IDs.** A new round, chain and comment carry a number or ID. Today the store gives them under its lock. **I'd have the rules number them from the review they read** (one past the highest). The store, under its lock, keeps the value as given, unless two writers raced and the number was taken in between: then it gives the next free one and returns the ID it kept. That is what happens today, which never refuses a comment for a race. The alternative is to refuse with a conflict and have the rules read again and retry.
                                            3. **Writes outside c19's five.** Editing a comment's text, moving a chain's anchor (a rewrite, or a live comment's line committed), the tasks a review covers, and a live review's baseline. **I'd add** `edit_comment(ref, CommentId, Markdown)`, `set_anchor(ref, ChainId, Anchor)`, `set_covers(ref, Vec<TaskHandle>)` and `set_baseline(ref, CommitId)`. `set_data` covers the rest: status, title, summary, author, worker and reviewers.

                                            Meanwhile I'm doing 4d, the listing and reads, which doesn't depend on these:
                                            - `get_review`, `list_comments`, `get_comment`, `first_round` and `reviews` leave the trait.
                                            - atm-lib maps the model to the REST shapes, and `RepositoryReviews` goes.
                                            - The folder's hand-typed lines join the store's problems.

                                            c19's question on the converted own-commit rounds is still open too.
                                            - **Hakan Serce** · 2026-12-22T16:45:29Z · c24
                                              Where are we on this?
                                              - **claude:1e915263** · 2026-12-22T16:46:07Z · c25
                                                **4d is done and pushed.** Every read now goes through the model, in five commits:
                                                - `7a3e3d93`: every reader takes the review model, and the store's wire reads are gone (`get_review`, `list_comments`, `get_comment`, `first_round`, `reviews`).
                                                - `8620fb8d`: the store lists reviews in the model (`list`, `listed`), and atm-lib's helpers take it. atm-lib maps the model to the REST shapes, and `RepositoryReviews` is gone.
                                                - `6ccb3020`: the watch judges reviews in the model.
                                                - `b3c59d56`: round diffs are read from the model, and `round_diff` is gone.
                                                - `1685c5eb`: approvals and line annotations read the model.

                                                The folder's hand-typed lines are now the store's `problems()`, which `atm doctor` reports. So the trait's reads are `list`, `listed` and `review(ref) -> ReviewModel`. No old shape is read below atm-lib.

                                                **What's left is 4c: writes in model values.** I haven't started it, because it waits on the three choices in c23:
                                                1. **Time:** the rules get the clock (`Reviews::new(store, clock)`), and the store stamps only `updated`.
                                                2. **IDs:** the rules number new rounds, chains and comments from the review they read. The store keeps the number, or takes the next free one if another writer took it first, and returns the one it kept. That matches today, where a race never refuses a comment.
                                                3. **The extra writes:** `edit_comment`, `set_anchor`, `set_covers` and `set_baseline`, beside c19's five (`add_round`, `add_chain`, `reply`, `resolve`, `set_data`).

                                                c19's question on how the converted own-commit rounds should read is still open too.

                                                Say "as proposed", or change any of the three, and I'll do 4c. It's the last step: after it, `create_review` and the other writes take `CodeReview`, `Round`, `Chain` and `Comment`, and the old `Review`, `ReviewHeader` and `NewRound` types go.
                                                - **Hakan Serce** · 2026-12-22T16:57:56Z · c26
                                                  Can we give clock to store while creating it so Reviews dont have to deal with clocks? Other than that let's continue and finish
                                                  - **claude:1e915263** · 2026-12-22T16:58:22Z · c27
                                                    Yes. The store gets the clock when it is opened, like the runtime's other parts: `FileStore::open(dir, clock)`, `MemoryStore::new(clock)`, and the items store the same when A6 comes. The store stamps the time on each round, comment and resolution it keeps, and the review's `updated`. `Reviews` holds no clock, and the values it hands the store carry no time. atm-lib passes the runtime's clock when it opens the store, and tests pass a fixed one.

                                                    IDs and the extra writes go ahead as proposed in c25. For c19's converted own-commit rounds, I'll keep them reading as they do today. Tell me if you want that changed.

                                                    I'll start 4c as soon as the current round of CR-527 is in. I'll reply here when it's done.
                                                    - **Hakan Serce** · 2026-12-22T16:59:58Z · c28
                                                      Ok
                                                      - **claude:1e915263** · 2026-12-22T17:01:55Z · c29
                                                        Before I change the trait, here is 4c exactly. You've asked to see each change to the abstractions first, and one point needs your call.

                                                        ```mermaid
                                                        classDiagram
                                                          direction LR
                                                          class ReviewStore {
                                                            <<trait, atm-review>>
                                                            list(ReviewFilter) Vec~ReviewModel~
                                                            listed(ReviewFilter) Vec~ReviewEntry~
                                                            review(ReviewRef) ReviewModel
                                                            create(ReviewModel) ReviewModel
                                                            add_round(ReviewRef, Round) RoundRevision
                                                            add_chain(ReviewRef, Chain) ChainRevision
                                                            reply(ReviewRef, ChainId, Comment) ChainRevision
                                                            edit_comment(ReviewRef, CommentId, Markdown) ChainRevision
                                                            resolve(ReviewRef, ChainId, Option~Resolution~) ChainRevision
                                                            set_anchor(ReviewRef, ChainId, Anchor) ChainRevision
                                                            set_data(ReviewRef, ReviewData) ReviewRevision
                                                            set_covers(ReviewRef, Vec~TaskHandle~) ReviewRevision
                                                            set_baseline(ReviewRef, CommitId) ReviewRevision
                                                            now() Instant
                                                            record_rewrite, rewrites, subscribe, revision, convert_older
                                                          }
                                                          class Reviews {
                                                            <<rules>>
                                                            store: ReviewStore
                                                            builds Round, Chain, Comment, Resolution, ReviewData
                                                            numbers them from the review it read
                                                          }
                                                          Reviews --> ReviewStore
                                                        ```

                                                        - **Removed:** `create_review` and `create_live_review` (replaced by `create`); `set_status`, `edit_summary`, `set_author` and `take_over` (all `set_data` now); `add_comment` and `add_poke` (a `Chain` whose first comment is a remark or a poke); `set_origin` (`set_anchor`); `set_tasks` (`set_covers`).
                                                        - **Removed from atm-common's review module:** `NewReview`, `NewLiveReview`, `NewRound` and `ReviewHeader`. `HeaderRevision` becomes `ReviewRevision`: the review's data and version.
                                                        - **IDs:** as agreed in c25. If another writer took a number first, the store gives the next free one, and the revision it returns names the one it kept.
                                                        - **`create`:** the store gives the review its ID, number and reference, and returns it as kept.

                                                        **The point for you: time.** `Round`, `Comment` and `Resolution` each carry `at`. The store has the clock (it already holds one today), but whoever builds a value needs a time to put in it. Two ways:

                                                        1. **(I'd do this)** The values stay whole model values, as in c19. `Reviews` takes the time from the store (`store.now()`), the store's clock, when it builds them. `Reviews` holds no clock and never chooses a time, and tests fix the time on the store, as they do now.
                                                        2. The store stamps the time itself. The writes then take values without `at`, which needs three more types beside the model (a round, a comment and a resolution, each without its time), or a model value whose `at` the store overwrites.

                                                        With 1, the model has one type per thing and the trait takes exactly those. 1 or 2?
                                                        - **Hakan Serce** · 2026-12-22T17:55:49Z · c30
                                                          2
                                                          - **claude:1e915263** · 2026-12-22T17:56:24Z · c31
                                                            Option 2 it is: the store stamps the time. This is how I'd shape it, without three loose types beside the model:

                                                            - **A round:** `Round { content: RoundContent, at }`. `RoundContent` is everything a round says (its version, author and note), with no time. `add_round(ref, RoundContent)` takes it, and the store wraps it with its clock's `at`.
                                                            - **A comment:** `Comment { content: CommentContent, at }` the same way. `add_chain` and `reply` take a `CommentContent`.
                                                            - **A resolution:** `resolve(ref, ChainId, Option<Actor>)`. The store makes the `Resolution { by, at }`, so no new type is needed.

                                                            So each model value is its content plus the time the store gave it. Reads still return whole `Round`, `Comment` and `Resolution` values, and `Reviews` never sees a clock or a time.

                                                            I'm finishing ATM-1170's current step first, then 4c follows on this. Say if you'd rather have the store overwrite `at` on a whole value instead.
                                                            - **claude:1e915263** · 2026-12-22T19:07:58Z · c32
                                                              4c is done, as c31 said: the store stamps the time.

                                                              **The writes** (`ReviewStore`, every one by `&ReviewId`):
                                                              - `create_code(CodeReview, RoundContent)` and `create_live(LiveReview)`
                                                              - `add_round(RoundContent) -> RoundRevision`
                                                              - `add_chain(ChainId, ChainPlace, CommentContent)` and `reply(&ChainId, CommentContent)`, each returning a `ChainRevision`
                                                              - `edit_comment(&CommentId, Markdown)`
                                                              - `resolve(&ChainId, Option<Actor>)`
                                                              - `set_anchor(&ChainId, Anchor)`
                                                              - `set_data(ReviewData) -> HeaderRevision`, `set_covers(Vec<TaskHandle>)` and `set_baseline(CommitId)`

                                                              **Gone:** `create_review`, `create_live_review`, `set_status`, `edit_summary`, `set_tasks`, `set_author`, `take_over`, `add_comment`, `add_poke` and `set_origin`.

                                                              **The model:** `Round { content: RoundContent, at }` and `Comment { content: CommentContent, at }`. A chain's anchor, the round it was made in and its snippet are now one value, `ChainPlace`, so `add_chain` takes the chain's ID, place and first comment. The store wraps what it is given with its clock's time, and stamps the review's `updated`. `Reviews` holds no clock. The contract tests check that a review's `created` and `updated`, and each round's, comment's and resolution's `at`, are the store's even when the caller gives other times.

                                                              **IDs:** the rules number from the review they read (`next_chain_id`, `next_comment_id`, the next round). If another writer took one first, the store keeps the next free one and returns it. The contract tests cover this for a chain, a comment, a reply and a round.

                                                              **Where this differs from c29, so you can check it:**
                                                              1. **Two creates, not one `create(ReviewModel)`.** A code review is kept with its first round beside it (`create_code(CodeReview, RoundContent)`), because a round only gets its time from the store. A live review has no rounds. A review given with rounds or chains of its own is refused.
                                                              2. **The ID is the opener's.** `records::opening(ReviewId::new(), &new)` makes the `CodeReview`, and the store gives its number and reference. The store ignores `created` and `updated` if they are given.
                                                              3. **The old `NewReview`, `NewRound`, `ReviewHeader` and the `*Revision` types are still there.** The rules and atm-lib still take a `NewReview` and turn it into the model in one place (`records::opening`, `round_content`). Removing them, and renaming `HeaderRevision` to `ReviewRevision`, is step 4e, so this step doesn't touch every front end too.
                                                              4. **`set_data` replaces the whole `ReviewData`.** Two writers changing different fields at the same time: the last write wins. The old `set_status` and `set_author` had the same race.
                                                              5. **Shared helpers.** The rules and atm-lib use the same small writers in `records`: `start_chain` (a chain at the page's anchor, under the next IDs), `reply_to` (finds the chain that holds the comment being answered), `change_data` and `record` (a resolved chain recording a decision). atm-lib no longer builds any of these itself.
                                                              6. **The rules take references** (`create(&NewReview)`, `create_live(&NewLiveReview)`, `add_round(&ref, &NewRound)` and `comment(&ref, &Anchor, …)`), since they no longer hand ownership to the store.

                                                              **Checks:** all 3664 Rust tests, clippy, fmt, the CLI suite (1089 pass, 0 fail) and the repository checks pass. The new round names the commit.
