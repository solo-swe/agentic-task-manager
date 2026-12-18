# Live reviews without rounds (ATM-1123)

Agreed on CR-443 (t2, c10 to c13): a live review has **no rounds**. It is the diff of a chosen working tree against a
chosen branch or commit, as it is now. This replaces [code-review-design.md §3.5](code-review-design.md#35-live-reviews)'s
checkpoints. Review rounds of commits are ATM-1071's ([ADR-018, the reviews redesign](adr/ADR-018-reviews-redesign.md)).
This design is independent of the choices that analysis asks for, whichever way they go.

Four things the task leaves open decide the build: what *against* means once the agent commits (§2), how a comment
follows the tree with no round (§3), what an approval keeps (§4), and what a live review becomes when it ends
unapproved (§5).

## 1. Today

`atm review live [--base <commit>]` opens a review whose status is `live` and whose first round is the working tree
against the base (`RoundKind::Working`). Before each comment or approval by a person, atm records a **checkpoint**: one
more `working` round, the diff as it was then (`live.rs` `checkpoint_now`), so a comment is anchored to a round and
followed through the rounds after it like any other (§3.6). An approval is of the last checkpoint. `done` checks that
the working tree against the base is still that checkpoint's patch (`live_approval_for`, `approval_of`).

So a review watched for an afternoon gathers dozens of rounds nobody asked for, each a full copy of the diff, and the
page's round picker fills with them.

## 2. What is compared

A live review records **where** and **against what**, and nothing else about the change:

```json
"live": { "worktree": ".", "against": { "commit": "9f2c…" } }
"live": { "worktree": "../atm-agent-2", "against": { "branch": "main" } }
```

- **`worktree`**: the project's own working tree (`.`) or one of its worktrees (`git worktree list`, as atm lists them
  for its worktrees), named by its path from the project's root as git lists it. On a machine where that folder isn't a
  worktree of the project (a clone elsewhere), the page says so and shows the review's comments without a diff.
- **`against`**, picked when it is opened:
  - **a commit**: `HEAD` by default, **resolved to its commit when the review is opened** and kept. Read live, `HEAD`
    would move with every commit the agent makes, and the diff would empty itself each time. Kept, it is today's base:
    the change since the review began, committed or not.
  - **a branch** (`main`, the sprint's branch): the working tree against **its merge base with the worktree's `HEAD`**,
    worked out at each look, as GitHub compares a pull request. Then commits on that branch made meanwhile aren't in
    the diff, and a merge of it into the worktree drops out of it.

The page shows that diff **as it is now**, every file the working tree changes (atm's task folder never, as today),
and follows it: the store's subscription watches **that worktree's** folder (`subscribe_working_copy`, today the
project's root).

## 3. Comments follow the text, not a round

A live comment's anchor has **no round** (`round: 0`, written as no `round`). It keeps what it has today: the file,
the side, the lines and the quoted text.

At each look, atm places it in the diff as it is now (`place` for live reviews, beside the rounds' `place`):

1. its lines still hold its quote: there;
2. else the quote found again in the file, the occurrence nearest its lines (`find_quote`, as rounds find a moved
   quote): there, the lines it was made on kept as they were written;
3. else (the file gone, the quote changed): **outdated**, listed under its file with its quote, as a drifted chain is
   today.

Rounds follow a comment through the hunks between two trees first, the quote after that. A live review has no earlier
tree to diff from: the comment's quote is all that says where it was. So a comment on a line no longer unique (a lone
`}`) can land on the nearest copy. That is the price of no rounds. A whole-file comment (no lines) and a whole-review
one place as today.

The old side is the *against* commit's text. For a commit it never changes; for a branch its merge base can. An old-side
comment is placed the same way, in that text.

## 4. What an approval keeps

An approval is of the diff **as the approver saw it**, kept in the review folder:

- `approved.diff`: the patch at the moment of approving, the working tree against the *against* commit then resolved;
- in `review.md`'s `live` record: `"approved": { "against": "<commit>", "sha256": "<the patch's>" }`.

`done` (and the board's "approved, unchanged") compares the task's worktree against that **commit** with the patch's
SHA-256, as `live_approval_for` compares patches today. The agent commits its work before `done` (rule 4). Committed, the
diff against the same commit is the same, so the approval holds. Any change since, committed or not, makes it stale,
as today.

A **hidden ref** (`refs/atm/live/CR-9`, a commit of the working tree, as `git stash create` makes one) was the other
way. It would keep the tree, not just its diff, but a ref isn't pushed or fetched unless asked for. The review folder
is committed and pushed, so a reviewer on another machine, or the board, has `approved.diff`. The patch is all `done`
needs, and the page shows it as *What was approved*.

## 5. Ending one

- **Approved:** as today, every top-level comment resolved. The review is `approved` and keeps no live diff. The page
  shows `approved.diff`, the comments placed in it (§3).
- **Not approved when the task is finished:** the agent asks for a round as always (`atm review round CR-9`, a commit
  range under ATM-1071). The round is round 1 and the review is `waiting`. Its live comments are placed in round 1's new
  side by the same rule (§3). From then on, a chain stays where that placed it, or outdated, and follows the rounds as
  any chain does.
- **Closed:** as today.

## 6. What goes, what stays

- **Goes:** checkpoints. A comment or an approval on a live review writes no round. `checkpoint_now`, `working_now`
  and the rule table's checkpoint row go.
- **Stays readable:** live reviews already written with `working` rounds. They show as they do today, rounds and all.
  Only a review with a `live` record and no rounds is read the new way.
- **The page:** a live review's header picks the worktree and *against* (a branch or a commit, `HEAD` by default). It
  has no round picker. An approved one shows *What was approved*.
- **The CLI:** `atm review live [--worktree <path>] [--against <branch or commit>]` (`--base` stays as another name for
  a commit). `atm review show` prints the *against* and the worktree. `atm review comments` prints a live chain's lines
  as placed now, or *outdated*.

## 7. Tests

- Unit (atm-review, atm-lib, on `FakeRepository` and the memory store):
  - *against* a commit and a branch, its merge base moved;
  - each placement: kept, found again, outdated, the file gone, old side;
  - an approval written then checked: unchanged, committed unchanged, changed, changed back;
  - a round ending a live review, its chains placed.
- CLI suite: `atm review live` with each option, `show` and `comments` on a live review.
- e2e: picking the worktree and *against* on the page, a comment following an edit, *What was approved*.

## Questions

1. **A branch's merge base worked out at each look (§2), or kept when the review is opened?** At each look is how
   pull requests behave, and what a sprint branch moving under a long review wants. Kept is simpler, but a merge of the
   branch into the worktree then shows in the diff. I propose at each look.
2. **Approving keeps the patch (§4), not a hidden ref?** I propose the patch: it travels with the review folder.
3. **An unapproved live review becomes round 1 of an ordinary review (§5), its chains placed there?** The other way
   is for the agent to open a new review, which drops the conversation. I propose round 1.
