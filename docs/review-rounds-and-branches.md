# Review rounds and task branches: why the branch, and what follows (ATM-1071)

Hakan asked in CR-443 (c8) that every round be a commit range, with work not ready for the shared branch committed on a
branch of its own. My question afterward, whether to refuse a range holding another task's commit and when to merge the
task branch, missed what the branch is for. This analysis starts from that.

## 1. What goes wrong today, at the root

A round has to be **one state of one change**, so that two rounds compare. On a shared, linear sprint branch, a task's
change is **not** one state. Its commits sit between other tasks' commits:

A is this task (the square commits), X and Y are other tasks:

```mermaid
%%{init: {'gitGraph': {'mainBranchName': 'sprint'}}}%%
gitGraph
  commit id: "b"
  commit id: "A1" type: HIGHLIGHT
  commit id: "X1"
  commit id: "A2" type: HIGHLIGHT
  commit id: "Y1"
  commit id: "A3" type: HIGHLIGHT
```

No commit on that branch is "A's change and nothing else". A2's tree has X1 in it, and A3's has X1 and Y1. So every
representation of A's change has to **pick** commits and **rebuild** a tree that was never committed:

- today, `as_increment()` picks by commit message (ATM-786) and `own_commits_applied()` applies the picked commits'
  patches to the round before's tree;
- the first draft of ATM-1071 picked by atm's records instead. It still rebuilt, by cherry-picking those commits.

Rebuilding is where §3.1's problems come from (`docs/code-reviews-analysis.md`): patches that don't apply alone, binary
files a patch doesn't carry (`with_binaries`), submodules, and trees that hold only some files. Picking more cleverly
leaves all of that in place.

## 2. What the branch does

With a branch per task, the change **exists as commits**:

```mermaid
%%{init: {'gitGraph': {'mainBranchName': 'sprint'}}}%%
gitGraph
  commit id: "b"
  branch task-A
  commit id: "A1"
  commit id: "A2"
  commit id: "A3"
  checkout sprint
  commit id: "X1"
  commit id: "Y1"
```

A3's tree is exactly "b plus A's change". git already holds it, so atm has nothing to pick or rebuild. A round is a
commit, the task branch's head when the round was made, and its diff is `git diff base..head`. Binary files, renames and
submodules are git's own business.

So the branch isn't there to make a refusal pass. It removes the need to pick at all. The refusal I asked about would
only ever fire when someone didn't use a branch. It is a guard with a message, not part of the model.

## 3. Merging the task branch doesn't touch its rounds

Merging A into the sprint branch writes a merge commit **on the sprint branch**. The task branch's commits stay as they
were, and so do its rounds. That is why "merged at once" or "merged on approval" makes no difference to the rounds. The
choice is about what the sprint branch means (§6).

## 4. The real hard case: the base moves

The branch doesn't settle one case. Sometimes the task branch needs newer sprint work: a conflict, a fix it builds on,
or a long review. Merging the sprint branch into A (or rebasing A) brings X1 and Y1 into A's history:

M merges the sprint branch into task A. The tags are the rounds of §4's fix: round 1 made at A2, round 2 at A3, each with
its base, the merge base with the sprint branch then:

```mermaid
%%{init: {'gitGraph': {'mainBranchName': 'sprint'}}}%%
gitGraph
  commit id: "b" tag: "base 1"
  branch task-A
  commit id: "A1"
  commit id: "A2" tag: "round 1"
  checkout sprint
  commit id: "X1"
  commit id: "Y1" tag: "base 2"
  checkout task-A
  merge sprint id: "M"
  commit id: "A3" tag: "round 2"
```

A recorded range `b..A3` now holds X1 and Y1. This is ATM-IN-43 again, by another road. How the other tools handle it:

- **GitHub** shows a pull request's change from the **merge base** of its head and its target (the three-dot diff). Base
  work merged into the branch falls into the base, so the PR's diff never shows it.
- **Gerrit** compares two patch sets whose parents differ by diffing the parents too. "Gerrit also identifies parts of
  the diff that were modified due to rebase". These **rebase edits** are "highlighted with different colors", and a file
  whose only edits are rebase edits is left out of the file list
  ([review UI, Normal and Rebase Edits](https://gerrit-review.googlesource.com/Documentation/user-review-ui.html)).
- **git range-diff** compares two versions of a series commit by commit, matching commits "by patch similarity".

The fix follows them, and it needs no picking:

- **A round records its head and its base, where the base is the merge base** of the head and the target branch (the
  sprint branch) when the round is made. The round's diff is `base..head`. Work merged in from the sprint branch is in
  the base, so it never shows in the round, however it got in (merge or rebase).
- **Between two rounds**, the view is `head₁..head₂`. Where the bases differ, the hunks that `base₁..base₂` also makes
  are **from the base**: marked as Gerrit does, and a file changed only by the base is left out. The recipe is the four
  commits (base₁, head₁, base₂, head₂) plus the diff options, so it stays deterministic and cacheable.
- **A comment** still follows its lines from head₁ to head₂ as today (`place`), on real trees.

## 5. Worktrees: per agent, not per task

A branch per task doesn't need a worktree per task. A worktree is only needed so that several agents can each have a
branch checked out at once. In this repository a fresh worktree costs a full Rust build (`target/`, several GB) and a
`pnpm install`. One worktree **per agent**, reused across its tasks and switching to each task's branch, pays that once.
Its builds stay incremental, because the task branches all start near the sprint branch's head.

What atm already does for worktrees (T-204, `crates/atm-lib/src/worktrees.rs` and `changes/worktrees.rs`):
- claims are shared by every worktree of a clone;
- each worktree keeps its own task file, and the board shows each task from the worktree where it got furthest;
- a decision made in one worktree applies to the task waiting in another.

So the task data needs no new home for this. The review folders and the rounds' `refs/atm/rounds/…` refs live in the
clone's common git data, which every worktree sees.

## 6. When the task branch reaches the sprint branch

Under either choice the rounds are the same (§3). What differs:

| | Merged as soon as committed | Merged on approval |
|---|---|---|
| The sprint branch holds | work in review too | approved work only |
| Dependents | wait for the review anyway (atm keeps a task's dependents waiting until its review passes) | the same |
| CI | runs on the sprint branch's push | runs on the task branch's push (CI runs on every branch, ADR-015) |
| A change asked for in review | a fix commit, merged again | a fix commit on the task branch, nothing merged yet |
| Approval means | nothing more to do | atm merges the task branch: approval is the merge, as on GitHub |
| A conflict | at each merge | once, at approval: the agent merges the sprint branch in, and that new round shows only the resolution (§4) |

Merging at once buys nothing that dependents could use, because they wait for the review either way, and the sprint
branch ends up holding unreviewed work. **My recommendation is to merge on approval.**

## 7. What this changes

**In ATM-1071:**
- A new round is `--range` or nothing named, meaning the task branch's head. Its **base is the merge base** with the
  target branch. Commits are never picked by message or by record, and nothing is rebuilt. `RoundKind::Commits` and
  `as_increment()`'s picking go for new rounds; old rounds stay readable.
- The view between rounds marks the hunks that came from the base (§4), and the recipe holds both bases.
- The only refusal: a round whose head is already on the target branch, while other work sits in its range. It says to
  work on a task branch.
- The rest stands as written: the recipe instead of `.diff` files, the `refs/atm/rounds/…` refs, the cache, `--file` as
  a view, and old reviews read as they are.

**New task (proposed, to be confirmed):** "A task's work on a branch of its own, merged on approval".
- `atm loop next --claim` creates or switches to `atm/<KEY>` from the sprint branch, in the agent's worktree.
- `atm vcs commit` commits there.
- Approval merges the branch into the sprint branch, or reports the conflict for the agent to resolve as a new round.
- The skills and `docs/agent/` say so (the agent sandbox runs).

**Questions for you:**
1. Merge on approval (recommended), or as soon as committed?
2. A worktree per agent, reused across tasks (recommended), or per task?
3. The target branch a round's base is measured against: the sprint branch by default. Is that right, or should it be
   the branch the task branch was made from, whatever it is?
