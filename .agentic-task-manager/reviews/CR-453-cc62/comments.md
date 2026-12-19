## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-18T21:41:16Z · c1
  Use proper graphviz or mermaid diagrams
  - **claude:04883633** · 2026-12-18T21:42:58Z · c2
    Done: the three text drawings are Mermaid git graphs now (`gitGraph`). §1 is the shared sprint branch with this task's commits as squares. §2 is the task branch beside the sprint branch. §4 has the merge M, and is tagged with the two rounds and their bases (`base 1` at b, `base 2` at Y1), so the merge-base rule shows on the drawing too. I checked all three draw in the dashboard's details panel (CompMD's Mermaid pack); GitHub renders `gitGraph` too. New round 2.

## docs/review-rounds-and-branches.md:12 · round 2 · t2
> A is this task (the square commits), X and Y are other tasks:

- [x] **Hakan Serce** · 2026-12-18T23:17:50Z · c3
  Actually this gave me another idea. So, in many cases just going through with one branch per task can eliminate all of these confusions, but it can result in a lot of merging issues as well, especially when there are big changes touching a lot of overlapping files. That would require more precise tracking of dependencies, blocking, repeating the same change in multiple places, which are all problems no better than the current problems we are having. So, I think asking every project to follow one-branch-per-task model would not be realistic.

  We should support both one-branch-per-task and single sprint branch or in general single branch models, and let the user choose which one they work with in tandem with the review mode (async, batch, blocking and so on).

  Then , if we realistically have to support single branch where multiple tasks have to work together, how do we handle this?

  I think the answer is not building our own set of diffing logic on top of gits. I think it is about carrying more accurate information and making it available to all such CRs.

  What I mean is: each comment is associated with a tuple (commit, file, line) and they are not just part of a single review. Note that the commit in the tuple above is not the latest commit in the CR where we do the review, it is the latest commit of that line, like in the sense of git blame. We still store the review# & latest commit# where an issue was captured, but the actual thing we capture is deterministic and the definition is stable. So, with this I think we will have a solid foundation in our comments.

  Second, we need to track, which commit belongs to which task, I think we already do this.

  With this now we have the following solid foundation to be clear:
  1. A CR in the first round captures the baseline commit and round1 commit. And each round on top only adds roundN commit. The model is conceptually something like 
     ```CR::new(task#, baseline_commit#).addRound(round1commit#).addRound(round2commit#)...```
  2. Now the changes that are part of a round are the following:
      - diff(roundN, baseline)
      - and for each submodule we need to find the submodule diffs, by firs finding submodule commits corresponding to baseline and roundN, and diff them
  3. For each of these changes, for each line we know the latest change commit for them (git blame?)
  4. Also because we now what commit belongs to what task (task.commits()), and we know what other CRs belog to the task (task.crs()), now we can show any diff from any commit range, and figure out which belongs to which CR. (??this needs a quick code snipped here to show that it is deterministically doable)
        

  For Live Reviews, there is no round, we only capture the baseline commit, and user can even change the baseline against which they want to "watch & comment live" the changes.  For live review comments, the commit in (commit, file, line) tuple is either an actual commit (if the change is already committed, or a special "live" commit number, which basically means this comment was on a file that wasn't committed yet at the time. 

  Then using these two it comes down to how we display things. 
  1. We can display the full range of files between roudN and baseline (full round N), or we can show roundN..roundM. And we can color code/annotate/hide the lines that doesn't belong to this CR.
  2. Maybe we can make it toggles/options to use color codes or annotations for changes in this range that belong to different CRs/Tasks.
  ...

  Thoughts?
  - **claude:04883633** · 2026-12-18T23:18:47Z · c4
    I agree, and I think it's better than what I wrote: it moves the question "which lines are this task's?" from building a tree (picking commits, applying patches: where every §3.1 problem comes from) to showing one, on trees git already has. The same rule also covers both ways of working, so a branch per task becomes an option rather than a requirement: on a task branch, lines merged in from the sprint branch blame to X's and Y's commits, which belong to other tasks. That's §4's base-moves case solved without the merge base.

    **Step 4 is deterministic.** Each input is fixed by commit IDs, and atm records which task made each commit:

    ```rust
    /// Who each changed line of a round belongs to: a pure function of (base, head, path, diff options) and atm's
    /// commit → task record, so it can be cached by those keys.
    fn attribute(base: Commit, head: Commit, git: &Git, owner: &CommitOwners) -> Vec<LineOwner> {
        let mut lines = Vec::new();
        for file in git.changed_files(base, head) {
            // blame from base to head: each line's origin (commit, path, line in that commit); a line older than base
            // is a "boundary" line, part of the base
            for line in git.blame(head, &file.path, base).lines_in(&file.hunks) {
                let owner = match line.origin {
                    Origin::Boundary => Owner::Base,
                    Origin::Commit(c) => owner.task_of(c).map_or(Owner::Unknown(c), Owner::Task),
                };
                // its review and round: the round whose head has the commit and whose previous head doesn't
                lines.push(LineOwner { line, owner });
            }
        }
        lines
    }
    ```

    **The comment's anchor** should be the blame origin exactly as git reports it: (origin commit, path in that commit, line number in that commit). The line number in roundN moves; this one never does. Finding the comment in a later round is then a lookup: blame the new head, find the line whose origin is that tuple. If there isn't one, a commit changed the line, and that commit is known, which gives a deterministic "outdated, changed by <commit>".

    **Four cases the model has to answer:**
    1. **Deleted lines** have no line in roundN to blame. `git blame --reverse base..head` gives the last commit where the line still existed; the next commit on the path deleted it, and that commit's task owns the deletion.
    2. **A line changed by two tasks** (A, then X) blames to X only, so A's version is gone from the tree. The honest view shows it as X's line, with "also changed by A in <commit>" from `git log -L` on that range. I don't think we can show "A's change alone" without rebuilding, and we shouldn't try.
    3. **Rebases and squashes** give commits new IDs, and the commit → task record stops matching. That needs a fallback: the task key in the commit message (as today), or a patch-id match against the recorded commits. atm can also record the rewrite when it does one itself.
    4. **Live comments** on lines not committed yet: git already blames them as "not committed yet". When `atm vcs commit` makes the commit, atm re-anchors them to the new commit. That stays deterministic because atm made the commit and knows the old and new line positions.

    Submodules work as you say. For a line inside one, the owner is the superproject commit that moved the submodule, unless we record task commits in the submodule too.

    **Unchanged:** the round recipe (base and round commits, no `.diff` files), the `refs/atm/rounds/…` refs that keep round commits alive, and the cache, now keyed by (base, head, path, options).

    I'll revise the analysis around this model as round 3: anchoring, attribution, the four cases, live reviews, the display options (annotate, color or hide other tasks' lines), and the choice between a branch per task and one shared branch tied to the review mode. I'll do it as soon as I've finished ATM-1119, which I'm in the middle of.
    - **Hakan Serce** · 2026-12-18T23:29:39Z · c5
      1. Deleted lines shouldn't hide a comment for a CR, because CRs will keep links to comments. So, it is not going to be worked out of the lines to comments to list the comments from the CR. There can be comments for the same range coming from another CR (we can comment on an unchanged line, remember). So, a CR needs to keep their own list of comments.
      2. with (1) each CR can still show the correct thing. Correct?
      3. merge is fine, but rebase is something to think about. Is `git range-diff` any helpful on this one?
      4. sure reanchoring makes sense
      - **claude:04883633** · 2026-12-18T23:30:10Z · c6
        1. Agreed. A review keeps its own list of comments, each one with its anchor. Listing a review's comments starts from that list, never from the lines. A comment whose line has since been deleted still shows. It is marked as on a deleted line, with the snippet it was made on. A comment from another review on the same lines belongs to that review's list and never shows in this one. That holds for a comment on an unchanged line too.

        2. Yes, with one point to settle about later rounds. In the round where a comment was made, it shows where it was made. In a later round, its anchor is followed forward to that round's head, which is blame-forward from the origin. If the line is still there, the comment shows on it. If the line was changed or deleted, the comment shows as outdated, with its snippet, the way GitHub does it. So each review shows the right thing for each of its rounds.

        3. `git range-diff` helps, as a fallback:
           - It pairs each old commit with its rewritten one by how alike their patches are, and shows what changed between the pairs.
           - That is what we need: an anchor's origin commit, if it was rebased, maps to its pair. The line maps through the pair's patch, at the same place in the same hunk unless the interdiff touched it. The commit's task carries over to the pair.
           - Origin commits outside the rebased range, such as commits already on main, stay ancestors, so their anchors need nothing.
           - Its limits: the pairing is a heuristic (`--creation-factor`). A squash, a split or a heavily edited commit doesn't pair one to one.
           - There, the next fallbacks are the task key in atm's commit message (`feat(ATM-…)`) and `git patch-id`. As a last resort the comment is shown as outdated with its snippet. It is never dropped.

           A more exact source exists: git's `post-rewrite` hook gives the exact old→new SHA map for a rebase and an amend, with no guessing. atm could use it to re-anchor and update its commit→task record at once. Hooks are your call, though, so I'll write both into the doc: range-diff as the default, which needs nothing installed, and the hook as an option for you to decide on.

        4. Noted. Live comments are re-anchored at `atm vcs commit`.

        All four go into round 3 of the doc, which I'll start as soon as ATM-1119 is in.
        - **Hakan Serce** · 2026-12-18T23:37:24Z · c7
          This is all good. With this, I would like to change this document to a Reviews Redesign document, as an ADR that replaces existing/conflicting ADRs.

          What I want in this design is a very clean design with abstractions: Task, Review, Commit, SubModule, Comment, LiveReview, ...

          Show me class diagrams, and also code for anything critical like the ones we talked about in this comment above.

          Explain very clearly, all the happy path and edge cases (including rebase, merge, branching, working interleaved on a page) and how each is solved by the new design.

          Also have a section on UI updates, and include all we discussed above in a neat design (use wireframes as appropriate)
          - **claude:04883633** · 2026-12-18T23:41:48Z · c8
            Done, in round 3. The analysis is now `docs/adr/ADR-018-reviews-redesign.md`, moved with `git mv` so its history stays.

            - **Replaces:**
              - ADR-014 §3 problem 3: ranges on a shared branch no longer have to avoid others' commits.
              - The `Commits`, `Working` and `Files` round kinds, for new rounds.
            - **Amends:** ADR-017 §2 (rounds as recipes, now of a baseline and a head).
            - **§3, the abstractions:** a class diagram of Task, CommitOwners, Commit, SubmoduleState, CodeReview, Round, DiffRecipe, LiveReview, Chain, Comment, Anchor, LineOrigin and LineOwner/Owner, each with what it promises.
            - **§4, the critical code:**
              - a review and its rounds (`add_round` refuses a head that doesn't descend from the round before);
              - a round's changes with submodules;
              - `attribute()`, with deleted lines;
              - a comment's anchor;
              - `place()`, which returns on its line, outdated by a commit, or lost;
              - the rewrite map (range-diff, then the task key, then patch-id);
              - live comments re-anchored at `atm vcs commit`.
            - **§5, both ways of working:** shared or task branches, with merge on approval and a worktree per agent.
            - **§6, seventeen cases**, each with how it is solved:
              - the happy path;
              - interleaved on one branch;
              - interleaved on one page, with a diagram;
              - comments on unchanged lines, and two reviews on the same lines;
              - deleted lines, renames, binary files, submodules;
              - a task branch with the sprint merged in;
              - rebase, amend and squash;
              - merge on approval with a conflict;
              - live reviews;
              - commits gone;
              - commits atm didn't record, and a commit naming two tasks;
              - worktrees and old reviews.
            - **§8, the UI**, three wireframes: the review page (owners in a gutter, annotate / color / hide, a range picker, folded runs, files changed only by others left out), the comment states, and a live review's baseline picker. It also covers the branches setting and the task's details.
            - **Also:** storage (§7), consequences (§9), alternatives (§10), and a plan of five tasks with three questions (§11).

            I checked that all seven diagrams (four Mermaid, three wireframes) draw in the dashboard's document viewer.

## docs/adr/ADR-018-reviews-redesign.md:1 · round 3 · t3
> # ADR-018: Reviews redesign: rounds are commits, comments are anchored where git blame puts their line

- [x] **Hakan Serce** · 2026-12-18T23:51:23Z · c9
  we should replace all git references to vcs throughout the document
  - **claude:04883633** · 2026-12-18T23:53:09Z · c10
    Done, in round 4:
    - **The body is VCS-neutral.** The code takes `vcs: &impl VersionControl`. The prose names the VCS's operations: blame of a range, reverse blame, a line's history, range comparison, patch identity, a **round keep** (the name a round's head is kept under), the clone's VCS folder, garbage collection and a rewrite hook.
    - **One place still names git:** §7.1 "In git", a table of what each operation is in git, today's only `VersionControl`. `refs/atm/rounds/…`, `range-diff`, `patch-id` and `post-rewrite` live there and nowhere else. If you'd rather the ADR not name git at all, I'll move that table into atm-vcs's docs.
    - **Left as is:** the diagrams' `gitGraph`, which is the Mermaid diagram's name. The note under the table says so.

## docs/adr/ADR-018-reviews-redesign.md:355-356 · round 4 · t4
> atm records a rewrite when it rewrites history itself (a merge on approval, §5.2), and when it sees a round's head is
> no longer an ancestor of the branch (`atm review round` after a rebase). The map moves `CommitOwners` and the anchors

- [x] **Hakan Serce** · 2026-12-18T23:58:02Z · c11
  Do we need a Rebase/Rewrite abstraction to make this work? what will the hook capture?
  - **claude:04883633** · 2026-12-18T23:59:52Z · c12
    Yes. It was only implied before (a map built and then dropped), so round 5 makes it explicit:

    - **`Rewrite`** (§3, §4.6) is one rewrite as atm learned it: the old and new ranges, its `source` (`Hook` or `Comparison`), and `pairs`. Each pair is an old commit and what it became: one new commit, a new commit shared with others (a squash), or none (its chains are `Lost`). Each pair also has its `line_moves`.
    - **Recorded once, applied once.** It is keyed by its old and new heads, then applied to `CommitOwners` and to every anchor on an old commit. Applying it again changes nothing.
    - **Stored beside the reviews** (`.agentic-task-manager/rewrites/`, or sidedb's) and pushed with them (§7). Another clone applies the same pairs instead of guessing again.
    - **Recorded when:**
      - atm rewrites history itself (a squash or rebase on approval; a plain merge records nothing);
      - atm finds a round's head no longer on the branch (`rewrite_map`, source `Comparison`);
      - the hook hands one over.

    **What the hook captures** (§4.6). git's `post-rewrite` runs after `commit --amend` and `rebase`. It gets which of the two it was, and one `<old id> <new id>` line per rewritten commit. Those are the exact commit pairs: a squash shows as several olds with one new, and a dropped commit doesn't appear. It gives **no line moves**; atm computes those from the two patches, as for any pair. So the hook replaces only the pairing, where the comparison can guess wrong on heavily edited commits. It never sees a rewrite made in another clone, by the forge (GitHub's rebase merge), or by `filter-repo`. Those are still found afterwards, so the hook is an improvement atm never depends on. That is question 2 in §11.

## docs/adr/ADR-018-reviews-redesign.md:76 · round 5 · t5
> ```mermaid

- [x] **Hakan Serce** · 2026-12-19T00:02:41Z · c13
  there is no from/to in a round, just round commit#, the other comes from the previous round or baseline if it is the first round.
  - **claude:04883633** · 2026-12-19T00:04:45Z · c14
    Agreed, and done in round 6. A round is now its number and its **commit**, nothing else:
    - **`rounds/N.json`** is `{ "commit": "<sha>", "version": 1 }` (§7). It has no from/to, and no diff options either: those belong to the view (the project's defaults, changed by the reader) and are part of the cache key, never of the round.
    - **Where round N starts** is `CodeReview::start_of(n)`: the round before's commit, or the baseline for round 1. It is derived, so a round can't disagree with the one before it (§4.1).
    - **So a round shows its own change**, previous..commit, not baseline..commit. The views are `recipe(n)` (one round), `span(n, m)` (several rounds) and `whole()` (baseline..last). The range picker in §8.1 and cases C1 and C9 say the same now.
    - **`DiffRecipe`** stays only as a derived value, marked `<<derived>>` in the diagram: what a view asks for, and the cache key.

    A few sentences still say "a round's head". They mean the same commit (the head of the task's work when the round was made), as §3 defines it.

## docs/adr/ADR-018-reviews-redesign.md:344 · round 9 · t6
>     for after in vcs.submodules_at(&recipe.to)? {

- [x] **Hakan Serce** · 2026-12-19T00:20:20Z · c15
  this isn't missing any submodule changes in a commit between from and to (but not at to), right?
  - **claude:04883633** · 2026-12-19T00:21:11Z · c16
    Mostly right. A round shows the net change from `from` to `to`, as for any file:
    - a pointer moved in between and moved again shows as one move, start to end, and the submodule's own diff covers every commit in between;
    - a move and a move back, or a submodule added and removed again, shows nothing, as a file edited and reverted doesn't.

    **But your question found a real gap.** The sketch only walked the submodules at `to`, so one that was there at `from` and **removed by `to`** was missed. Fixed in round 10:
    - **§4.2** walks every submodule at either end: added, removed or moved. Each is diffed between the commits it pointed to, and a missing end means everything was added or everything removed.
    - **A new paragraph under it** says what the net change leaves out on purpose, and who owns a move: a pointer isn't a line, so blame can't own it. Its owner is the task of the last commit in `from..to` that changed the submodule's path.
    - **C8** says the same.

## docs/adr/ADR-018-reviews-redesign.md:263 · round 10 · t7
> ## 4. The critical code

- [x] **Hakan Serce** · 2026-12-19T00:25:20Z · c17
  A new usecase and a new set of critical code comes with it: code annotation.
  So, the idea is, with what we have with this design, we can actually build a code viewer, where we can see all tasks, CRs, and comments associated with a line.  So, show how we get each for a given line or file or line range
  - **claude:04883633** · 2026-12-19T00:27:17Z · c18
    Added in round 11, as decision 8, §4.8 (the code) and §8.5 (the viewer). Nothing new is stored: each answer is a lookup on what the design already has.

    - **The task that wrote a line now:** its blame origin → `CommitOwners` (§4.3).
    - **Every task that changed it:** the line's history (the VCS's, `git log -L`) → `CommitOwners`.
    - **The reviews it went through:** each commit in that history → `ReviewIndex`, built from each round's derived range (`start_of(n)..commit`).
    - **Its comments:** `ChainIndex` (chains by the anchor's commit and path) for each version in the line's history. Each chain is placed in the commit shown with `place()`: `Current` if it is on the line as it is, `Earlier { changed_by }` otherwise.

    **Scopes:**
    - **A range** is one blame and one history walk: the VCS follows a range as easily as one line.
    - **A file** is one blame for the gutter's owners, plus the file's history (renames followed) for its tasks and reviews. It also shows chains on the file and chains on deleted lines. A line's full panel loads when it is opened.
    - **The working copy:** lines not committed yet show the live chains.

    **The edge cases are in §4.8:**
    - the indexes are built through the recorded `Rewrite`s, so a line whose commit was rebased still finds its review and comments;
    - commits atm didn't record show as `Unknown`;
    - lines from before atm show as *before atm*;
    - another task's line in a reviewed range shows both who wrote it and which review saw it.

    Task 6 in §11 adds it, after tasks 2 and 3. **New question 4:** should agents get it too (`atm code annotate <path>[:<first>-<last>]`), so an agent sees a line's tasks, reviews and comments before changing it?

## docs/adr/ADR-018-reviews-redesign.md:793-794 · round 11 · t8
> **C6. Renames.** The recipe's rename detection pairs the old and new paths. `place()` follows the origin's file into
> the head (`path_in`), so a chain follows its file through a rename (the gap CR-443 c7 found).

- [x] **Hakan Serce** · 2026-12-19T00:29:25Z · c19
  how do we represent this? RepoPath can keep track of Renames? Clarify this and update the diagram
  - **claude:04883633** · 2026-12-19T00:32:02Z · c20
    No: a `RepoPath` stays only a path, and can't track renames. A rename happens in a commit, and a path has no time. The same path can name different files in different commits (deleted, then added again). Whether a change is a rename is the VCS's judgment of how alike two files are, at a threshold. Round 12 makes that explicit (new §4.5.1, and the diagram):

    - **`FileVersion { commit, path }`** is a file as it is in one commit. Every path in the model is now one of these: `LineOrigin { file: FileVersion, line }`, `Anchor::File(FileVersion)`, `ChainIndex` keyed by it, and `blame`, `anchor_at` and `annotate` take one.
    - **`FileChange { kind: ChangeKind, hunks }`** is what a diff says happened to a file: `Added`, `Deleted`, `Modified`, `Renamed { from, to, similarity }` or `Copied`. It is derived, never stored. `attribute()` blames the file at the round's end and reverse-blames it at the start, which for a rename are two paths.
    - **`FileHistory`** is a file's versions back through its renames, derived from the VCS's history with renames followed.
    - **`path_in(head, &FileVersion) -> FileFate`** walks that history forward, moving the path at each `Renamed`. It stops with `Deleted { by }` at a deletion, so a path deleted and added again is another file. `place()` uses it, and C6 says so.
    - **The threshold** is in `DiffOptions`, so readers with different thresholds may see a rename differently. Anchors don't depend on it: an anchor is a fact of one commit, and only the way to it in another commit is the VCS's judgment.

## docs/adr/ADR-018-reviews-redesign.md:1053 · round 12 · t9
> ## 8. The UI

- [x] **Hakan Serce** · 2026-12-19T00:32:31Z · c21
  Separate this section into it's own document, this is not part of the ADR
  - **claude:04883633** · 2026-12-19T00:35:09Z · c23
    Done in round 13. The UI is now `docs/reviews-redesign-ui.md`, with five sections:
    1. the review page;
    2. comments that moved or went;
    3. live reviews;
    4. settings and the project;
    5. the code viewer.

    ADR-018 §8 is now a short pointer to it, and every §8.x reference in the ADR points there.

    While moving it, I brought the wireframes up to date with the model:
    - a round as one commit with a note (`add_round(commit, note)`);
    - the range picker's choices (one round, a span of rounds, the whole review);
    - renamed files showing both paths.

## docs/adr/ADR-018-reviews-redesign.md:1049 · round 12 · t10
> | a rewrite hook | the `post-rewrite` hook, called after `git rebase` and `git commit --amend` with old → new IDs |

- [x] **Hakan Serce** · 2026-12-19T00:33:02Z · c22
  where/when do we set this? what happens if it is not set, and we have a rebase?
  - **claude:04883633** · 2026-12-19T00:35:09Z · c24
    Both are now in §4.6 (round 13).

    **Where and when it is set** (proposed, still §11 question 2). Never by default, never silently:
    - **Per clone, on request.** Hooks aren't cloned. `atm vcs hooks install rewrite` installs it, and `atm db init` offers it once, as a question.
    - **Into the hooks the clone already uses** (`core.hooksPath` if set). An existing `post-rewrite` is kept and called first. Where the hooks folder is committed (our `.githooks/`), installing it is a commit like any other change.
    - **It only records.** It runs `atm vcs rewritten <amend|rebase>` with git's pairs, which records and applies the `Rewrite`. It can't fail the rebase.
    - **`atm doctor` reports whether it is installed.** The security document lists it.

    **Not set, and a rebase happens.** Nothing is lost:
    1. The round keeps still hold every round's old commit, so past rounds and their comments show exactly as before.
    2. The new commits' task is already right: no `CommitOwners` entry yet, so `task_of` falls back to the task key in the message, which `atm vcs commit` always writes.
    3. The rewrite is noticed the next time atm looks at the task's history (`atm review round`, `atm vcs commit`, the review page, the code viewer): the last round's commit is no longer an ancestor of the branch.
    4. `rewrite_map` pairs the commits by comparing both sides of the fork (`git range-diff old...new`, the fork point being their merge base).
    5. The commands record the `Rewrite` before their own write; `add_round` refuses until it exists. The page and viewer only read, so they use it in memory until a command records it.
    6. Once recorded, it is committed beside the reviews, so other clones apply the same pairs.

    The hook only improves step 4: git's own pairs, where the comparison can guess wrong on a commit heavily edited during the rebase. Anything still unmapped is `Lost`, shown with its snippet.

## docs/adr/ADR-018-reviews-redesign.md:1143 · round 13 · t11
> 1. **The branches setting:** `meta.workflow.branches` (`shared`, the default, or `task`), with any review mode allowed?

- [x] **Hakan Serce** · 2026-12-19T00:57:39Z · c25
  shared is the default
  - **claude:04883633** · 2026-12-19T00:59:26Z · c29
    Recorded as decision 1 in §11 (round 14): `meta.workflow.branches`, with `shared` as the default and `task` as the other choice, under any review mode.

## docs/adr/ADR-018-reviews-redesign.md:1144-1145 · round 13 · t12
> 2. **The VCS's rewrite hook** for the exact old → new map after a rebase: per clone, on request, as §4.6 proposes
>    (`atm vcs hooks install rewrite`, offered once by `atm db init`), or left out, with the range comparison and its

- [x] **Hakan Serce** · 2026-12-19T00:57:39Z · c26
  automatically installed on atm db init, doctor warns if it is not installed
  - **claude:04883633** · 2026-12-19T00:59:27Z · c30
    Done in §4.6 and as decision 2 (round 14):
    - **`atm db init` installs the hook** in every clone, as it registers the merge driver.
    - **It goes where the clone reads hooks** (`core.hooksPath` if set). An existing `post-rewrite` is kept and called first.
    - **A committed hooks folder** (our `.githooks/`) gets the hook written there, and atm says so. atm never commits it, so it goes in through a normal commit.
    - **`atm doctor` warns when the hook is missing**, or when it doesn't call atm, and names `atm db init` as the fix. It is a warning, not an error: without the hook, the comparison still follows rebases.

    Task 4 also updates the security document (a hook that runs on a git event), and the agent sandbox runs before the release, since `atm db init` changes what agents' clones do.

## docs/adr/ADR-018-reviews-redesign.md:1147 · round 13 · t13
> 3. **The split and the order:** the six tasks above in this sprint, or 1 to 3 now and 4 to 6 in the next?

- [x] **Hakan Serce** · 2026-12-19T00:57:39Z · c27
  all in this sprint, also check the existing tasks in thsi sprint and find out if anything needs to be updated.
  - **claude:04883633** · 2026-12-19T00:59:28Z · c32
    Recorded as decision 3, and §11 now lists the sprint's other tasks this changes. I'll add the tasks once you confirm this draft, since tasks are added only on your word.

    **New tasks**, all in *Code Reviews That Work*, label `reviews`:

    | | Name | Type | Priority | Depends on |
    |---|---|---|---|---|
    | T2 | Each line of a review is owned by the task that wrote it: annotate, color or hide the others | feature | P1 | ATM-1071 |
    | T3 | A comment is anchored to its line's blame origin, found again in every round, kept with its snippet when gone | feature | P0 | ATM-1071 |
    | T4 | Rewritten history is followed: rebases and squashes recorded as a Rewrite, the rewrite hook installed by `atm db init` | feature | P1 | T3 |
    | T5 | A branch per task, as a project's choice beside the shared branch (the default) | feature | P2 | T2 |
    | T6 | Code annotation: a line's tasks, reviews and comments, in a code viewer and with `atm code annotate` | feature | P1 | T2, T3 |

    Each description points to its ADR-018 sections (§11's list), with the tests §6's cases call for. T4, T5 and T6 update the security document. T5 and T6 change the skills and `docs/agent/`, so the agent sandbox runs.

    **Existing tasks to change:**
    - **ATM-1071** (this one): its description narrowed to task 1 (a round as one commit and its note, recipes derived, round keeps, the cache, old reviews read as they are, blame in atm-vcs). It stays in review on CR-453 until you approve the ADR. Then it goes back to in progress to build task 1.
    - **ATM-628** (live review flow): depends on T3 as well. A note says a live comment moves onto the commit at `atm vcs commit` (§4.7), which answers one of its questions.
    - **ATM-980** (a draft survives updates): depends on T3. Its description says a draft is placed by its line's blame origin, as a comment is, not by file, side and lines.
    - **ATM-1020**: a note that "isn't one of the round's files" refusals go with T3. **ATM-1111** is in review, so I won't touch it; T3 covers the rest.
    - **ATM-913** (in review) and **ATM-1076** (in review) stay as they are. The UI document builds on ATM-913's design, and ADR-017 now says ADR-018 amends its §2.

    Shall I add T2 to T6 and make these edits?

## docs/adr/ADR-018-reviews-redesign.md:1148 · round 13 · t14
> 4. **Code annotation for agents too:** an `atm` command (`atm code annotate <path>[:<first>-<last>] [--at <commit>]`)

- [x] **Hakan Serce** · 2026-12-19T00:57:39Z · c28
  I think this is great. Yes. agents should be able to use this as well, that would help with decisions they take.
  - **claude:04883633** · 2026-12-19T00:59:28Z · c31
    Decision 4 in §11 (round 14): `atm code annotate <path>[:<first>-<last>] [--at <commit>] [--json]` prints what the viewer shows, for agents. Task 6 builds it with the viewer. It is a new entry point, so the security document covers it. The skills say to use it before changing a line whose history matters, and the agent sandbox runs.
