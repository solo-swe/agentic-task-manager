# Live reviews without rounds (ATM-1123)

Agreed on CR-443 (t2, c10 to c13): a live review has **no rounds**. It is the diff of the working tree against a
**baseline commit** the reviewer picks, as it is now. This replaces [code-review-design.md §3.5](code-review-design.md#35-live-reviews)'s
checkpoints. Review rounds of commits are ATM-1071's ([ADR-018, the reviews redesign](adr/ADR-018-reviews-redesign.md)),
whose anchors live comments share (§3).

Hakan settled the rest on CR-453 (d30 to d45, 2026-12-19): a live review looks at the current working tree only, has
no task, is never approved, and ends by being closed. It is a place to look at work as it is made and talk about it,
not a gate.

## 1. Today

`atm review live [--base <commit>]` opens a review whose status is `live` and whose first round is the working tree
against the base (`RoundKind::Working`). Before each comment or approval by a person, atm records a **checkpoint**: one
more `working` round, the diff as it was then (`live.rs` `checkpoint_now`), so a comment is anchored to a round and
followed through the rounds after it like any other (§3.6). An approval is of the last checkpoint. `done` checks that
the working tree against the base is still that checkpoint's patch (`live_approval_for`, `approval_of`).

So a review watched for an afternoon gathers dozens of rounds nobody asked for, each a full copy of the diff, and the
page's round picker fills with them. And its approval stands in for a code review, though it approves no task's
commits.

## 2. What is compared

The working tree the review was opened in, against one **baseline commit**:

```json
"live": { "baseline": "9f2c…" }
```

- **The working tree** is the current one: the folder the review was opened from. There is no choice of another
  worktree. A review of another worktree's work is opened in that worktree.
- **The baseline** is a commit. It is `HEAD` when the review is opened, resolved to its commit and kept, so the agent's
  commits don't empty the diff. The reviewer can change it at any time, on the page or with `atm review live
  --baseline <commit>`. A branch name picked there is resolved to its commit then, and kept as a commit too.
- **The diff** is the working tree against the baseline, every file it changes (atm's task folder never, as today).

The page follows the working tree as it changes, by the rule every review page keeps (ATM-981): **nothing moves while
the reader reads.** A change shows as a toast counting what came ("3 files changed · Show"), and Show applies it in
place, the reader's place kept. No scroll, no flicker, no reflow.

## 3. Comments follow their lines

That a comment follows its text, not a round, holds for every review, not only live ones: it is ADR-018's anchor
(§2, decision 3). A live review uses the same two anchors:

- **A line that is committed** (its text the same in `HEAD` as in the working tree) is anchored by its blame origin,
  `LineOrigin`: the file as it was in the commit that last changed the line, and the line in it. Found again with
  `place()` (ADR-018 §4.5), like any review's comment.
- **A line not committed yet** is anchored `Live`: its path, its line in the working tree and the line's text. When
  `atm vcs commit` commits that line, the anchor becomes the new commit's origin (ADR-018 §4.7). Until then, it is
  found by its text, nearest its line, or shown as outdated with its snippet when the text is gone.

A whole-file comment anchors to the file, and a whole-review one to the review, as today.

## 4. No approval

A live review has no task, so there is nothing for an approval to reach: no Approve, no Request changes. Its decisions
are **Comment** and **Close**. A task's code review is a commit review (ADR-018), and a live review never stands in for
one: `done` no longer looks for an approved live review (`live_approval_for` and `approval_of` go).

## 5. Ending one

**Closed**, by the person who opened it or a reviewer, with an optional note. Its comments stay, readable on its page
and in `atm review comments`. Nothing else ends it, and it never becomes a commit review. A conversation that should
carry into a task's review is linked from there.

## 6. What goes, what stays

- **Goes:** checkpoints (`checkpoint_now`, `working_now`, the rule table's checkpoint row); approving and requesting
  changes on a live review; `approved.diff`; `done`'s live approval; the choice of worktree and of a branch's merge
  base.
- **Stays readable:** live reviews already written with `working` rounds, and approved ones. They show as they do
  today, rounds and all. Only a review with a `live` record and no rounds is read the new way.
- **The page:** a live review's header has the baseline picker (`HEAD`, a branch, a commit: each resolved to a commit),
  **Close**, and nothing else; no round picker, no Approve.
- **The CLI:** `atm review live [--baseline <commit>]` opens one, or with an open one, moves its baseline (`--base`
  stays as another name). `atm review show` prints the baseline. `atm review comments` prints a live chain's lines as
  placed now, or *outdated*.
- **The skills and `docs/agent/`:** an approved live review no longer finishes a task. The do-task and loop skills say
  so, and the agent sandbox runs.

## 7. Tests

- Unit (atm-review, atm-lib, on `FakeRepository` and the memory store):
  - the baseline: `HEAD` resolved and kept, changed by the reviewer, a branch resolved to its commit;
  - each anchor: a committed line by origin, an uncommitted line live, re-anchored at `atm vcs commit`, found by its
    text, outdated;
  - the decisions: Comment and Close only; Approve and Request changes refused on a live review;
  - `done` no longer accepts a live review's approval.
- CLI suite: `atm review live` opening one and moving its baseline, `show` and `comments` on a live review.
- e2e: changing the baseline on the page; a change to the working tree held behind the toast, nothing moving; a
  comment following an edit; Close.
