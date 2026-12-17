---
md:
  version: 1
  import:
    - from: "@comp-markdown/chart@1"
      names: [chart]
title: "Code Reviews That Work: the analysis"
timings:
  - {review: "CR-400 (1 round, 7 KB)", ms: 138}
  - {review: "CR-439 (1 round, 68 KB)", ms: 159}
  - {review: "CR-359 (3 rounds, 30 KB)", ms: 212}
  - {review: "CR-422 (13 rounds, 116 KB)", ms: 597}
---

# Code Reviews That Work: the analysis

ATM-1106, 2026-12-17. The sprint's first task: every task in the sprint read in detail, the causes found in the code
where they are bugs, four other review tools compared, and one plan for all of it. Nothing is built here and no task is
changed: §6 proposes the changes to the sprint's tasks, for the review.

## 1. Executive summary

Most of what goes wrong with atm's reviews comes from four causes, and each needs one change rather than a fix per
symptom:

1. **A round is not a commit.** A round stores a diff, and its tree is rebuilt from that diff when it is shown. A round
   of files reviewed whole is rebuilt from an empty tree, so it holds only the files it names: its images, its other
   files and its binary files are missing (ATM-1105, ATM-IN-44). A range's own commits are told from other work by the
   words in their commit messages (ATM-IN-43). **Proposal:** every round names commits, and a round of files or of the
   working copy gets a snapshot commit of its own, made on top of `HEAD`. The diff is computed from the commits and
   cached, never stored (ATM-1071, with ATM-979's tests first).
2. **The page anchors what you do to the wrong thing.** A new comment is anchored to the round the page shows, but the
   page often shows a view across several rounds, so atm refuses a comment on a file the reviewer is looking at. A
   draft's place is kept as an index into the diff's current blocks, so an update that changes the blocks moves or
   drops it. **Proposal:** a comment carries the view it was made in, and a draft is placed by file, side and lines.
3. **Every action reads every review, then the page reloads everything.** A change to one review first reads all 439
   review folders in this project, then the page reloads the whole review and recomputes its diff. That is 140 to
   600 ms on this machine before anything else happens (§3.4). **Proposal:** look a review up by its folder, have an
   action answer with the changed review, and apply that answer on the page in place.
4. **Who may do what is tied to sessions and states, not to facts.** A review belongs to the agent session that opened
   it, an approval is lost on the way to done, a claim locks people out, skipping or blocking a task in review takes a
   decision first, and a review that has ended can't take a note. **Proposal:** a review belongs to its task. An
   approval counts until a new commit lands on the task, as GitHub's stale-approval rule does. Who works on a task
   informs and never locks. A person's decision on a task (skip, block, done) is one step from any status. Rules check
   facts: who decides, and what was committed since. A person keeps an override, behind a confirmation, for what the
   rules don't foresee.

§8 traces every issue reported in the sprint's tasks, inbox items and reviews, word for word, to the part of this
proposal that fixes it.

Then the page itself gets simpler (ATM-913): the diff first, the threads beside it, collapsible, and a rendered page of
a fixed size that zooms.

### The changes

| # | Problem | Change | Tasks | Size |
|---|---|---|---|---|
| 1 | A files round's tree holds only its own files: images 404, binary files show as deleted | A snapshot commit for each files or working round, on top of `HEAD` | ATM-1105 now, ATM-1071 for good | S, then L |
| 2 | Rounds store diffs (42 MB here), trees rebuilt from patches, other work told apart by commit messages | Rounds are recipes: commits and diff options, the diff computed and cached; own commits are the ones `atm vcs commit` recorded on the task | ATM-979, ATM-1071 | L |
| 3 | A comment on a file the page shows is refused | The comment carries its view (round and start), and any file in that view takes one | ATM-1020 (its build part) | S |
| 4 | Nothing can be posted on an ended review | Comments and replies stay open after approval or closing; decisions don't | ATM-1020 | S |
| 5 | Every review read scans every review folder | Find a review by its folder name, without reading the others | ATM-982 | S |
| 6 | Every action reloads the review and recomputes its diff | An action answers with the changed review; views cached by their rounds' recipes | ATM-982 | M |
| 7 | A draft is lost or moves when the page updates | A draft is placed by file, side and lines; the page merges an update in place | ATM-980, ATM-981, after ATM-745 | M |
| 8 | An approval is lost on the way to done; a review dies with its agent's session | A review belongs to its task; an approval counts until a new task commit | ATM-974 (case 3 first, case 1 next) | M |
| 9 | A waiting review can only be closed from the CLI; a decided task leaves its review waiting | Close from the page; a review follows its task's decision | ATM-747, ATM-1020 | S |
| 10 | A live review offers Approve with nothing to approve | Hakan's flow: saved on its first comment, tied to a task, then decided | ATM-628 (with Hakan) | M |
| 11 | Rules are advice an agent can skip | Rules as conditions (who) and validators (facts), checked by atm | ATM-977, ATM-748 | M |
| 12 | The page is clunky, its rendered page squishes, threads take the room | One page: diff first, threads beside it, collapsible; a fixed page that zooms | ATM-913, then ATM-984, ATM-983, ATM-978 | M |
| 13 | Agents as reviewers have no rules | An agent comments and may advise; its verdict never counts as a decision | ATM-577 | S |
| 14 | Skipping a task in review takes a rejection first, and an agent asks you to run a command | Skip is a decision on the task, in one step, from the review page or by a person's command | ATM-1020 | S |
| 15 | Approving needs every comment resolved, even when the task is decided | Approve with open comments, which stay open as notes | ATM-1020 | S |
| 16 | An ended review can't be reopened | A new round on an ended review reopens it | ATM-1020 | S |
| 17 | No one is told when nothing listens to a review | Status, the agent's nudge and the dashboard name reviews with no listening worker | ATM-974 | S |
| 18 | A person is stuck behind business rules when something odd happens | Person-only override commands that warn, need `--dangerous-confirm` and are recorded; never for agents | ATM-974, ATM-1020 | S |
| 19 | Agents don't find the skills, and skip them | A resume skill, docs that lead with skills, triggers on situations, and hooks `atm agents install` writes | ATM-976 (pull in), ATM-977 | M |
| 20 | A submodule's files aren't listed, and a changed picture shows as deleted | Rounds as commits list a submodule's changes and binary files; an image shows old and new side by side | ATM-1071 | M |

Four of the sprint's tasks are outside its theme: ATM-1076 to ATM-1078 prepare sidedb, which takes the reviews' storage
too, and ATM-1074 and ATM-1075 are small fixes elsewhere in the dashboard. §5.7 says how they fit.

## 2. How a review works today

A review is a folder under `.agentic-task-manager/reviews/` (`crates/atm-review/src/folder.rs`): `review.md` (its
header and summary), `comments.md` (its chains), and one `rounds/N.json` with its `rounds/N.diff` for each round.

```mermaid
flowchart LR
  subgraph made["A round is made from"]
    R["a commit range<br/>--range A..B"]
    F["files as they are<br/>--file"]
    W["the working copy<br/>--uncommitted, a live checkpoint"]
  end
  R --> D["its diff<br/>rounds/N.diff"]
  F --> D
  W --> D
  D --> T{"its tree, when shown"}
  T -->|range| C["the head commit's tree"]
  T -->|files| E["the empty tree + the diff<br/>(only the named files)"]
  T -->|working| B["the base + the diff"]
  T -->|own commits| P["the round before's tree<br/>+ its diff, recursively"]
  C --> V["a view: round N since the base or round M<br/>= diff of two trees"]
  E --> V
  B --> V
  P --> V
```

The review's states (`crates/atm-review/src/rules/table.rs`) and the task's, as they meet today:

```mermaid
stateDiagram-v2
  direction LR
  state "Review" as R {
    [*] --> draft
    [*] --> waiting
    [*] --> live
    draft --> waiting: ask for review
    live --> waiting: a round
    waiting --> changes_requested: request changes
    changes_requested --> waiting: a round (author only)
    waiting --> approved: approve
    waiting --> closed: close
    approved --> [*]
    closed --> [*]
  }
  state "Task" as T {
    in_progress --> in_review: atm review create
    in_review --> done: approved
    in_review --> in_progress: changes requested
    in_review --> todo: rejected
  }
```

After every action the review tab reloads the whole review (`change()` then `load()` in
`dashboard/src/lib/shell/ReviewsTab.svelte`), and while the tab is open it reloads every 10 seconds. A reload replaces
the page's data whenever its JSON text differs.

## 3. The issues

### 3.1 Rounds don't record what changed (ATM-979, ATM-1071, ATM-1105)

**What happens.**
- Round 3 of CR-359 shows none of its 11 screenshots, on the web page and in the app, local and remote. Reproduced here:
  every image is a 404 at revision `0670854c`.
- CR-400 in CompMD: a changed binary file was recorded as 0 files, or as deleted between rounds (ATM-IN-44).
- Rounds mix in other tasks' commits made on the same branch (ATM-IN-43), and the diff between rounds is sometimes
  wrong (ATM-979).
- CR-422's rounds added about 700 lines of diff each to the repository. The review folders here hold 42 MB, most of it
  stored diffs.

**Causes, in `crates/atm-review/src/rounds.rs`.**
- `tree()` rebuilds a files round from the empty tree and its diff, `tree_after(None, patch, binary)`. The tree holds
  only the files the round names: `0670854c` has exactly `report.md` and `compmd-components.comp.md`. Everything else
  a document refers to is missing from it.
- A diff carries no binary content. A files round's binary file is "left as it was" in the empty tree, so it isn't in
  the round's tree at all, and the view between rounds shows it as gone. Rounds of own commits re-add binary files
  from each commit (`with_binaries`, ATM-1027), which works only when every commit is still there.
- `as_increment()` tells the review's own commits from other work by whether a commit's message names one of the
  review's tasks (ATM-786). A commit that names no task counts as the review's, and one naming two tasks is guessed.
- A range round after a files round has no commit to start from, so it is kept whole, and a view across the two
  compares a partial tree with a full commit, limited to some paths (the `only` list in `between()`).
- Rebuilding a tree depends on every stored patch still applying in order. A round whose patch doesn't apply breaks
  every later view.

**What the other tools do.**
- **Critique** keeps each upload as a **snapshot** and diffs **any two** of them.
- **Crit** loads the latest files each round and diffs round to round. Comments move to their new lines at the next round.
- **GitHub** keeps every pushed commit. A review is of the pull request's commits, and approvals are tied to the diff
  as pushed.

None of them rebuilds a version from stored diffs.

**Proposal.** ATM-1071's recipe, with one addition: a snapshot commit for files and working rounds.
- **A range round** names the task's own commits. The ones `atm vcs commit` recorded on the task, not the ones whose
  message mentions it, so interleaved work never shows. Its diff options (renames, algorithm, context, binary files)
  are named under a recipe version.
- **A files round or a working round** gets a commit made by atm on top of `HEAD` with those files as they are, on
  no branch, as `git stash` does. Its tree is then the whole project at that moment: images, data files and binary
  files are all there. ATM-1105 is fixed for good by this, and its stopgap is no longer needed.
- **The commits stay reachable** under `refs/atm/rounds/<CR>/<N>`, pushed with the review.
- **The diff of a round, and between two rounds,** is `git diff` of two commits, cached in `.git/atm/` by recipe. No
  tree is rebuilt.
- **Binary files are files like the others.** A round lists every file its commits change, binary ones included
  (ATM-IN-44's rounds 2 and 3 each list their PNG), and a files round's snapshot holds them as they are. The viewer
  shows a changed binary file as changed, and an image old and new side by side, as GitHub's image diff does. A file
  is shown as deleted only when the later commit doesn't have it.
- **A submodule's changes are listed.** A commit that moves a submodule records the submodule's old and new commits.
  The round lists the files changed between the two, from the submodule's own repository, under the submodule's path
  (ATM-1020's submodule case). A clone without the submodule checked out says so for those files, and lists the rest.
- **The checks:** ATM-979's scenario tables, written first:
  - several rounds by range, by `--file` and mixed: added, changed, deleted, renamed, changed back, nothing new;
  - other tasks' commits between and inside rounds, a merge from the base, a rebase, and a range that starts before the
    last round's end;
  - binary files added, changed, deleted and changed again, alone and beside text;
  - a submodule moved between rounds.

  Each case must pass on recipe rounds.

```mermaid
flowchart TB
  A["atm review create / round"] --> K{"what kind"}
  K -->|range| O["the task's recorded commits"]
  K -->|files or working| S["a snapshot commit on top of HEAD"]
  O --> Ref["refs/atm/rounds/CR/N"]
  S --> Ref
  Ref --> J["rounds/N.json: the commits + diff options<br/>(no .diff)"]
  J --> Show["shown: git diff of two commits"]
  Show --> Cache[(".git/atm/ cache, by recipe")]
```

**Risks.**
- A clone that hasn't fetched `refs/atm/rounds/*` can't show those rounds. It should say so and offer the fetch.
- A rebase or squash drops commits unless the ref holds them, so the ref must be written before the round is.
- Old rounds keep reading their `.diff` files (ATM-1071's fallback), so two paths live on until old reviews age out.
- ATM-979's scenario tests come first, so each of these problems is a failing test before the change, and passes after.

### 3.2 Comments that don't land (ATM-1020's two build cases)

**What happens.**
- "Not saved: `<file>` isn't one of the round N's files in CR-x", on a file the page shows.
- No comment, reply, edit or resolve on a review once it is approved or closed.

**Causes.**
- The page anchors a new comment to `page.view.round` (`ReviewsTab.svelte`, `oncomment`). But the page shows a
  **view**: round N since the base or since round M, which adds up several rounds. `Reviews::comment`
  (`crates/atm-review/src/rules.rs`) accepts only a file **round N itself** changed. A file changed in round 2 and shown
  in "round 3 since the base" is refused. The same goes for a file on the old side of a comparison, and for the
  rendered view of a document only an earlier round changed.
- `not_ended()` refuses every comment once a review has ended, and `docs/code-review-design.md` gives no reason.

**What the other tools do.**
- **GitHub** anchors a comment to a line of the diff the reviewer sees. Older ones are shown as outdated, never
  refused.
- **Critique** lets anyone comment, at any time ("drive-by review").
- **Crit** anchors to lines and moves the comments at the next round.

**Proposal.**
- **The anchor names its view:** the round, the start (base or round M), the side and the lines. atm accepts any file in
  that view's diff, and places the comment where the page showed it. `in_view` and `place` already know how to
  follow a comment from one round to another.
- **After a review ends, comments and replies stay open:** posting, replying, editing one's own, resolving and poking,
  everything `not_ended()` refuses today. Decisions don't: an ended review can't be approved again,
  and a new decision needs a new round. A comment after approval doesn't reopen anything. If it asks for a change, the
  author answers with a new round, which makes the approval stale (§3.5).
- **A new round reopens an ended review.** Whoever works on its task now (§3.5) adds the round, and the review is
  waiting again, with its history and comments. There is no separate "reopen": the round is the reason to look again.
  A closed review whose task was skipped stays closed.

**Risk.** A comment on an old side, or on an earlier round, must still be placed on later rounds. ATM-979's tests
should include that case.

### 3.3 The page loses typing and flickers (ATM-980, ATM-981, ATM-745)

**What happens.** A comment being typed is sometimes lost when the page updates, and the page flickers (ATM-IN-43).

**Causes found in the code** (to be confirmed by ATM-980's tests):
- **A reload replaces the page's data whole.** `load()` sets `shown` to a new object whenever any of its JSON text
  changed: a timestamp, another person's reply, an unread mark. Everything derived from it is computed again, and
  the rendered documents are drawn again.
- **A draft is placed by index.** `DiffView.svelte` keeps the lines being commented as `picked = { block, from, to }`:
  indices into the diff's current `blocks`. When an update changes the blocks (a fold opened, a new round, a view
  recomputed), the composer moves to other lines, or isn't drawn at all.
- **A draft comes back only once.** It is resumed from the autosaved copy once per file (`resumed === path`), so a
  second re-creation of the box doesn't bring it back.
- **Rows are keyed by where a segment starts** (`${b}-${segment.first}`). A new chain cuts a segment in two, so the
  rows after it are made again.
- `ReviewPage.svelte` is 2,432 lines, and its state is spread through it. That makes each of these hard to change alone,
  which is ATM-745's point.

**What the other tools do.**
- **GitHub** keeps pending comments on the server, visible only to their author, until the review is submitted. They
  are never part of what reloads.
- **Critique** keeps comments as drafts until they are published, all at once.
- **Crit** autosaves drafts, and says a live reload keeps "your place and any comment you're writing".

**Proposal.**
- Split `ReviewPage.svelte` first (ATM-745's review-page part only), so that drafts, threads and the file tree each
  own their state.
- **Place a draft by what it comments:** file, side, lines and quote, the same as a comment's anchor. The composer is
  drawn wherever those lines are, after any update.
- **Merge an update in place:** chains by ID, rounds by number, the review's header by field. Only what changed is
  drawn again, with stable keys (a chain's ID; a row's file, side and line).
- **Every kind of update keeps a draft:** a new round, another comment or reply, a resolve, a decision, the task
  changing, the review's files reloading, the drafts store's own writes, and the 10-second poll. The draft keeps its
  text, its caret and its lines. A new round moves it with its lines, as a comment moves.
- **Nothing else moves either:** the file list, the open diff, the open threads and the scroll position stay as they
  were. An update that changes nothing changes nothing on the page.

```mermaid
sequenceDiagram
  participant U as Reviewer
  participant P as Review page
  participant A as atm
  U->>P: types a comment on lines 40-42
  P->>A: autosave draft (file, side, lines, text)
  A-->>P: saved
  Note over P: another update arrives:<br/>a reply, a new round, the 10 s poll
  A-->>P: the review, changed
  P->>P: merge by ID, keep the draft's place by file+side+lines
  P-->>U: same box, same text, same caret
```

**Risks.**
- A merge in place must not keep stale data, such as a chain resolved elsewhere. The merge needs tests per kind of
  change, which is ATM-980's table.
- If a draft's lines change in a new round, it follows them the way a comment does, and is marked if it drifted.

### 3.4 Slow actions (ATM-982)

**What happens.** Resolving or approving takes a second or two (ATM-IN-43), and sending a comment lags (ATM-IN-40).

**Measured** (this machine, the review route the page reloads after every action, three times each, uncached):

:: chart[The time to load one review, by review: from 138 ms for a one-round review to 597 ms for CR-422's 13 rounds] {type=bar rows=(md.doc.timings) x=review y=ms ylabel="ms to load the review"}

**Causes.**
- **Every lookup reads every review.** `FolderStore::find` calls `read_all()`, which reads `review.md`, `comments.md`
  and every round's JSON of **all 439 review folders** to find one. A resolve does it at least twice: once for the
  rule check, once in `change()`. Then the reload does it again. This is why even a one-round review takes 138 ms,
  and it grows with every review the project ever had.
- **Every reload recomputes the view.** `between()` rebuilds the rounds' trees from their patches and diffs them in
  git, every time, so CR-422's 13 rounds take four times as long.
- **The page waits for the reload.** `change()` awaits the action, then a full `load()`. Only resolve is optimistic
  (ATM-787).

On a Mac or Windows machine, and over a remote project's connection, each of these costs more.

**What the other tools do.** Critique prefetches everything, so switching between snapshots is quick. GitHub batches a
review's comments into one submission.

**Proposal.**
- **Find a review by its folder** (the folder name holds the number), and read only that one. The list and the
  dashboard's summaries keep their cached full read (ATM-606).
- **An action answers with the changed review**, and the page applies it without reloading. Comment, reply, resolve
  and approve show at once, and are confirmed when atm answers.
- **Cache a view by its two rounds' recipes** (§3.1). A view whose rounds haven't changed is never recomputed.
- **Measured first, per action** (comment with ⌘ Enter, reply, resolve, approve): the request, atm's own work (the
  lookup, the lock, the files written, any git), the page's drawing, and any wait for the next poll. The fixes above
  are checked against that breakdown.
- A timed e2e per action, against the interaction budget, as ATM-982 asks.

**Risk.** An optimistic page must put a change back, saying why, when atm refuses it, as resolve already does.

### 3.5 Who owns a review, and when an approval counts (ATM-974, ATM-1020, ATM-747)

**What happens.**
- A review belongs to the agent session that opened it. A new session ignores it, and no one is told it is orphaned
  (CR-413, CR-415).
- Only the review's author may add a round, so a task handed to another agent, or a new session after a crash, can't
  go on.
- An approved task loses its approval on the way to done. The CMD-639 case took five steps, and CMD-697 is the same
  (ATM-974 case 3).
- Blocking a task in review on something outside it (ATM-1017) took a review decision and two state changes.
- Reviews whose tasks were decided elsewhere stay waiting (CR-159, CR-205, …), can't be discarded, and can be closed
  only from the CLI (ATM-747).

**Causes.** The review's author is an actor, which is a session's name, and the rules key on it. A task's approval lives
in the task's review state, and every state change that isn't the review's decision drops it.

**What the other tools do.**
- **GitHub:** an approval counts until a new push makes it stale, if the rule is on. It is tied to the diff, not to a
  session. Anyone with write access may dismiss a blocking review. "Last push approval" requires the latest push to be
  approved by someone other than its pusher.
- **Critique:** the **attention set** says whose turn it is, and comments are soft requirements the author clears.
- **Jira:** a status has a category (To Do, In Progress, Done). **Conditions** say who may make a transition, and
  **validators** check facts before it.

**Proposal.**
- **A review belongs to its task.** Whoever works on the task now may add a round. The handover is recorded in the
  review's history, as ATM-974's `adopt` proposes, but it happens on its own when the task is taken.
- **An approval counts until a new commit lands on the task** (GitHub's stale-approval rule). `done` is accepted from
  any status while the task's latest review is approved and nothing was committed since. The note names the review.
  This is ATM-974's case 3, the most urgent, and it can be built first.
- **A review follows its task's decision.** A task rejected or done elsewhere ends its review the same way, with a
  note, and the page offers Close on a waiting review (ATM-747).
- **Blocking a task in review** doesn't touch its review: the review stays as it is, and the block is the task's.
  A person blocks it from in review in one step, as from any other status.
- **A decision moves its task at once.** Request changes puts the task in progress, as Approve lets it be done, in the
  same write. A task never stays in review after its review asked for changes (the CR-359 case in ATM-1017).
- **Done straight from approved.** An approved task with nothing left is marked done from where it is, never taken
  back to in progress first. When what is left belongs to another task, the agent moves it there and marks this one
  done (ATM-IN-45's second way out). The skills say so.
- **Skipping a task in review is one step.** Skip is a decision on the task, so it is a person's:
  - the review page offers **Skip task**, with a reason, beside Request changes and Approve;
  - `atm task state X skipped --reason '…'` by a person works from in review too;
  - either one skips the task and closes its review with the reason. There is no rejection first.

  When a person writes "skip it" in a comment instead, the agent doesn't hand them a command. It replies that the page
  has Skip task, and leaves the task as it is.
- **Approve with open comments.** Approving no longer needs every comment resolved. Open comments stay open as notes
  for the author, as Crit's "approved with comments" and Critique's soft requirements do. So a review whose task is
  already decided can be ended in one step (CR-205).
- **No lock on a task** (ATM-974 case 5, CR-422 c37). Who works on a task is information, never a refusal:
  - a person is never blocked by an agent's claim;
  - a new session or another agent takes the task over in one step, recorded in its history, and the old worker is told;
  - an agent can let go of its own task without moving it to to do.

  This removes ATM-IN-46's steps 3 to 6.
- **Someone is always listening, or everyone knows no one is.** The task's current worker listens to its review, and
  the reminder fires for the reviews of tasks one works on, not only those one authored. When no worker's watch is
  running for an open review, `atm project status`, the agent's stderr nudge and the dashboard say so:
  "CR-415 has no one listening". So you know before you approve that nothing will act on it. Taking a task adopts its
  open review, and the watch catches up on what went unread.
- **A person's override, as the last resort** (ATM-IN-46, Hakan's second point). The rules above remove the cases met so
  far. For what they don't foresee, a person has surgical commands that set a task's or review's state directly
  (`atm task force` and `atm review force`):
  - they warn, say what they skip, and run only with `--dangerous-confirm`;
  - they are refused to agents;
  - each use is recorded in the history with its reason.

  Each use is also a sign that a rule is missing.
- **Several people** (ATM-974 case 2):
  - A decision is a write to the review, which travels like the task data: the shared branch's pull today, and
    sidedb's sync later.
  - The first machine's watch tells its agent when the decision arrives.
  - Whose decision counts is the person's who made it, whatever machine they made it on.
  - Owner and worker replace the claim across clones, so no lease has to cross machines.
- **User-defined workflows later** (ATM-974 case 4). Every rule here is a condition or a validator on a transition
  (§3.7). That is the shape a project-defined workflow takes, as in Jira, so nothing here stands in its way.

```mermaid
stateDiagram-v2
  direction TB
  [*] --> in_review: review opened
  in_review --> approved_task: review approved
  approved_task --> done: done (no commit since)
  approved_task --> in_progress: more work
  in_progress --> done: done, no commit since approval
  in_progress --> in_review: a commit since approval, new round
  in_review --> blocked: blocked on something outside (review unchanged)
  blocked --> in_review: unblocked
```

**Risks.**
- I23 holds throughout: only a person decides, and an agent's own approval never counts.
- ATM-974's cases 2 and 5 (several people, owner and worker instead of claims) belong with sidedb (ATM-1076). The
  design should cover them, but their build waits for the store.

### 3.6 A live review (ATM-628)

**What happens.** A live review offers Approve at once, though there is nothing yet to approve and no task the approval
would reach.

**What the other tools do.**
- **GitHub's draft pull requests** can't be merged until marked ready.
- **Crit's** `live` mode proxies a running app and sends comments to the agent as they are made.

**Proposal.** Hakan's flow, as ATM-628 sets it out:
- A live view saves nothing until its first comment.
- Once saved, it is tied to a task or discarded.
- It can be approved only once tied, and its rounds become snapshot commits (§3.1) as comments are made.

The open questions in ATM-628 (the address, which task, what discard keeps) are for the session with Hakan.

### 3.7 Rules and agents (ATM-977, ATM-748, ATM-577)

**What happens.**
- Skills are advice, and an agent can skip them (ATM-IN-48).
- Cursor's and Copilot's agents set no marker, so atm takes them for the person whose git name they use (ATM-748).
- Nothing says what an agent reviewer may do (ATM-577).

**What the other tools do.**
- **Jira** splits a transition's rules into **conditions** (who may: assignee, group, permission) and **validators**
  (facts: a field set, code committed).
- **GitHub** shows Copilot's approval, but it never counts toward the merge rules.
- **Critique's analyzers** post findings as chips, and a reviewer's "Please fix" turns one into a comment.

**Proposal.**
- ATM-977 writes atm's rules in Jira's two kinds:
  - conditions on who: a person decides, an agent proposes;
  - validators on facts atm can check:
    - claiming a task as an agent needs its review watch running (atm knows it from the watch's lease);
    - `done` needs a commit since the task started, or a note saying why there is none;
    - no commit since the approval.
  - A refusal names the skill and the step to take, not only the command.
  - Harness rules that `atm agents install` writes stop the direct reads and edits of `.agentic-task-manager/*.json`
    that a skill only advises against: deny rules or PreToolUse hooks, for each harness that has them. The same install
    adds the hook that starts the review watch with a session (ATM-IN-49).
  - **An MCP server** is weighed in ATM-977 as an option: typed arguments and one process per session, against its
    context cost and a fourth front end.
  - A skill marker set by the agent is left out: the agent asserts it itself, so it enforces nothing.
- **Agents find the skills** (ATM-IN-48 items 2 to 4, ATM-976). This sprint should pull ATM-976 in, since ATM-977's
  rules point agents at skills that must be found:
  - an `atm-resume` skill for "where are we", "take over" and "continue": the status, adopting the previous session's
    work, and starting the watch;
  - `atm docs` and the AGENTS.md text atm suggests lead each workflow with its skill;
  - skill descriptions trigger on situations too: "before running `atm task state` yourself", "when a review of your
    task is decided".
- **A person's consent as proof** (ATM-1020). An agent may do what only a person may only where atm can see the
  person's consent, and atm can't see a harness's permission prompt. So consent stays a person's own act: a button on
  the dashboard, or a command in their terminal. The review page's one-step decisions (Skip task, Close, Approve with
  open comments) remove the cases that made this come up.
- **Agents as reviewers** (ATM-577) comment, and may give an advisory verdict. The verdict is shown, the way a
  Critique analyzer chip is, and never counts. A person's decision is always needed (I23).
- **ATM-748** needs Hakan's decision first: strict, detect by process, or leave it. §3.5's rule (an approval tied to
  commits and decided only by a person) doesn't help here: an agent taken for a person could still approve its own
  work. So leaving it keeps that gap open, and the real choice is between strict and detection.

### 3.8 Reading a review (ATM-913, ATM-984, ATM-983, ATM-978)

**What happens.**
- The page is clunky, and it isn't clear what its buttons do (Ebru, CR-279).
- Long threads take the room (ATM-IN-39).
- A rendered page squishes and reflows when the window narrows (ATM-IN-42).
- There is no zoom (ATM-IN-47, ATM-IN-37).

**What the other tools do.**
- **GitHub:** the files and their diffs are the page. Threads are inline and resolve to one line. "Viewed" boxes clear
  when a file changes.
- **Critique:** a scoring panel shows who has approved, what is still needed, and how many comments are unresolved.
  Reviewers can mark a file reviewed, and the mark clears for everyone on a new snapshot.
- **Crit:** one page, with the document rendered and comments in the margin.

**Proposal.** One page, diff first, for ATM-913 to design and Hakan to review:

```wireframe {alt="The review page as proposed: a status bar with the decision on top, the files on the left, the diff or rendered page in the middle, the threads on the right, collapsible"}
window "CR-359 · Test: chart, data table, Spotify and YouTube" device=desktop:
  header:
    row justify=between:
      text "Round 3 of 3 · since round 2" bold
      row:
        text "2 open · 5 resolved · waiting on you" muted
        button "Request changes"
        button "Approve" primary id=approve
  row:
    col 220:
      section "Files" badge="3":
        tree:
          node "docs/test-reports/ATM-1017/report.md" selected
          node "docs/tests/compmd-components.comp.md"
          node "docs/security-architecture.md"
    col fill:
      row justify=between:
        tabs:
          tab "Rendered" active
          tab "Diff"
        row:
          button "-" id=zoom
          text "100%"
          button "+"
          checkbox "Viewed"
      panel id=page:
        text "The page, a fixed width, scrolling sideways when narrower"
        image label="The report as it renders" height=180
    col 300:
      section "Threads" badge="7":
        row justify=between:
          button "Collapse all"
          button "Open only"
        list id=threads:
          item "Hakan · c16 · Summary of new observations?" chevron
          item "Resolved · c3 · Block this task until…" chevron
          item "Resolved · c8 · No guards on top of CompMD" chevron
annotation "One decision bar: who has decided, what is open, whose turn it is" target="approve" position=bottom
annotation "Zoom scales the fixed page; the keys work only here" target="zoom" position=top
annotation "A thread collapses to its first line by a click; resolved ones start collapsed" target="threads" position=left
```

- ATM-984 (collapsing threads), ATM-983 (a fixed page) and ATM-978 (zoom) are parts of that page. Build them after
  the design, so they aren't done twice.
- The Overview and Comments tabs become the threads panel and the decision bar. Every control says what it does, in
  its label and its tooltip. Which controls stay, move behind a menu or go is ATM-913's to settle. The agent's side, the
  review's files and commands, doesn't change.
- **Threads collapse:**
  - a click on a thread's header collapses it to one line, and again expands it; clicks on links, buttons and the reply
    box don't;
  - resolved threads start collapsed and open ones expanded, with **Collapse all** and **Expand all** at the top;
  - a collapsed thread shows its reply count and whether it waits on you;
  - the choice is kept for the review while the page is open;
  - Enter or Space on the header toggles it, with `aria-expanded`.
- **The rendered page has a fixed size,** like a sheet of paper. It never reflows when the window narrows: the viewer
  scrolls sideways instead. This holds in the document viewer, in the diff's rendered view (side by side and alone),
  and in split view.
- **Zoom**, in the diff viewer and the document viewer only:
  - The rendered view scales the fixed page as a whole, like a PDF; its text keeps its size relative to the page. The
    raw view changes the text size.
  - ⌘+, ⌘= and ⌘− zoom and ⌘0 resets (Ctrl elsewhere), only while a viewer is open.
  - The header has zoom out, the level (a click resets it) and zoom in.
  - The level is remembered per viewer and view.
  - A two-finger pinch zooms the page shown, and two fingers pan it, where it doesn't fight the browser's own zoom
    (Chromium, WebKit, and the app on each system). It is left out, and the outcome says so, where it does.
  - Zoom elsewhere in the app (ATM-IN-37's "other parts") stays the browser's own.

**Risk.** Pinch to zoom may conflict with the browser's own zoom. ATM-978 already says to leave pinching out where it
conflicts.

### 3.9 The sprint's other tasks (ATM-745, ATM-1076 to ATM-1078, ATM-1074, ATM-1075)

- **ATM-745, the rest of the split:**
  - `state.svelte.ts` loses its saved view, app update, project cache and loader to modules of their own.
  - A `request<T>` in `api/http.ts` serves the six fetch wrappers, mapping `{error}` the same way.
  - Component styles move out of `app.css`, and the hand-made popovers and the listbox become Bits UI pieces.

  Done after the review page's split, one piece per commit, no behavior change. What `ipcFetch` should do with `init`
  (D14) is asked first, as the task says.
- **ATM-1076, ATM-1077 and ATM-1078** prepare sidedb:
  - The ADR records rounds as recipes **with the snapshot commits** proposed here (§3.1), and owner, worker and
    heartbeat without a lock (§3.5).
  - The Store trait loses its file methods, and atm-lib stops reaching into `atm_db::jsongit`, with no behavior change.
  - Projects then choose a store for tasks and one for reviews, the review folder staying an option (CR-422 c15).
- **ATM-1074:** each project remembers the tab it was last on, and an address naming a tab still wins. It is kept in the
  dashboard's preferences.
- **ATM-1075:** the palette is measured per theme in OKLab, and made of 8 to 12 colors told apart in every theme, with a
  check that fails on two colors too close.

## 4. What atm should take from each tool, and what not

| | Rounds | Comment anchors | Drafts | Approval | Rendered documents | Agents |
|---|---|---|---|---|---|---|
| **CRUX** (Amazon) | Revisions, each a new commit pushed | Lines | (not public) | Approvals plus per-package rules ("CRUX rules") that gate merging | (not public) | Rules and coverage checks can be required |
| **Crit** | Latest files each round, diffed round to round | Lines; moved at the next round | Autosaved; a reload keeps them | Finish: approved, changes requested or commented | Markdown, HTML and Mermaid; remote images on click | Its own CLI, skills and a blocking `crit` process |
| **GitHub PRs** | Every pushed commit | A diff line; outdated after a push | Pending until Submit review | Comment, Approve or Request changes; stale approvals dismissed; code owners; last-push approval | Rich diff for some files | Copilot reviews, never counts |
| **Critique** (Google) | Snapshots, any two diffed | Lines; drafts published at once | Drafts until published | LGTM and Approval, with an attention set | n/a | Analyzers as chips; "Please fix" |
| **Jira** | n/a | n/a | n/a | Conditions (who) and validators (facts) on each transition | n/a | Automation moves an item on a PR's merge |

Public material on **CRUX** is thin: an internal overview and a few accounts, no official documentation. What is
known (per-package rules that gate a merge, revisions per review) is close to GitHub's required reviews.

**Take:**
- **Snapshots, diffed any two** (Critique), as commits (§3.1).
- **Approvals tied to commits, made stale by a new one** (GitHub; §3.5).
- **Drafts kept apart from what reloads** (GitHub, Critique, Crit; §3.3).
- **Comments that are never refused, only shown as outdated** (GitHub; §3.2).
- **"Viewed" marks that clear when a file changes** (GitHub, Critique). atm has them per round now. They should
  clear only for the files that changed.
- **Whose turn it is** (Critique's attention set). atm's "waiting on you" goes there.
- **Conditions and validators** (Jira; §3.7).
- **An agent's verdict as advice** (GitHub's Copilot, Critique's analyzers; §3.7).

**Leave:**
- **Required approver counts and code owners:** atm has one person deciding, and multi-user work is ATM-974's case 2,
  with sidedb.
- **Suggested changes committed from the page:** the agent makes the change, and the review shows it.
- **Crit's `--dangerously-skip-permissions` for sending to an agent:** atm's review watch sends comments to an agent
  that keeps its own permissions.
- **Reviews kept outside the project** (Crit): atm keeps them with the project, which is its point.

## 5. The tasks, one by one

| Task | What it becomes | Notes |
|---|---|---|
| ATM-1106 | This document | |
| ATM-1105 | A stopgap now: a files round's other files from the working copy | Small, user-visible. Its e2e test carries on under ATM-1071 |
| ATM-979 | Scenario tests first, as written. Add the cases from §3.1 and §3.2 | Including a comment on an earlier round's file, and a files round with an image |
| ATM-1071 | Rounds as recipes, **plus snapshot commits** for files and working rounds | Own commits from `atm vcs commit`'s record, not from commit messages |
| ATM-980, ATM-981 | Drafts placed by file, side and lines; updates merged in place | After ATM-745's review-page split |
| ATM-982 | Find a review by its folder; actions answer with the review; views cached | The first part is small and could go first |
| ATM-745 | The review page's split first, then the rest (§3.9) | The review page's part comes before ATM-980 and ATM-981 |
| ATM-974 | The design, with case 3 built first (§3.5) | Cases 2 and 5 designed now, built with sidedb |
| ATM-1020 | The audit, plus a build task now for its cases (§3.2, §3.5): comments on what the page shows and after a review ends, reopening by a round, skipping from review, approving with open comments, a review following its task | |
| ATM-976 | Pulled in: a resume skill, docs that lead with skills, situation triggers (§3.7) | Not in the sprint today |
| ATM-747 | Close from the page, and a review follows its task's decision | |
| ATM-628 | With Hakan, after §3.1's snapshot commits | |
| ATM-913 | The page design (§3.8) | Before ATM-984, ATM-983 and ATM-978 |
| ATM-984, ATM-983, ATM-978 | Built as parts of ATM-913's page | |
| ATM-577 | A short design: advice, never a decision | |
| ATM-977 | Conditions and validators | After ATM-974 |
| ATM-748 | Hakan's decision first | |
| ATM-1076, ATM-1077, ATM-1078 | sidedb groundwork, as planned | ATM-1076's ADR should record rounds as recipes and snapshot commits |
| ATM-1074, ATM-1075 | Small fixes, as planned | Filler between larger tasks |

### 5.7 The tasks outside the theme

§3.9 has their solutions. ATM-1076's ADR records "rounds as recipes" (ATM-1071), so the two should agree on the
snapshot commits proposed here before either is built. ATM-1074 and ATM-1075 don't touch reviews: they are small, and
fit between the larger tasks.

## 6. The order to build in, and the changes to the sprint's tasks

```mermaid
flowchart TB
  subgraph W1["First: quick fixes people feel"]
    A1["ATM-1105 stopgap"]
    A2["Comments land on what the page shows,<br/>and after a review ends (from ATM-1020)"]
    A3["An approval counts until a new commit<br/>(ATM-974 case 3)"]
    A4["Find a review by its folder<br/>(from ATM-982)"]
  end
  subgraph W2["Then: the foundations"]
    B1["ATM-979 scenario tests"] --> B2["ATM-1071 rounds as recipes<br/>+ snapshot commits"]
    B3["ATM-745 split the review page"]
  end
  subgraph W3["Then: the page that keeps up"]
    C1["ATM-980 drafts survive"]
    C2["ATM-981 no flicker"]
    C3["ATM-982 actions answer at once"]
  end
  subgraph W4["Designs with Hakan, in parallel"]
    D1["ATM-974 ownership"] --> D2["ATM-977 rules on facts"]
    D3["ATM-1020 audit"]
    D4["ATM-913 the page"]
    D5["ATM-628 live reviews"]
    D6["ATM-577 agents as reviewers"]
    D7["ATM-748 decision"]
    D8["ATM-1076 ADR"]
  end
  subgraph W5["Last"]
    E1["ATM-984, ATM-983, ATM-978 as ATM-913's page"]
    E2["ATM-747 close from the page"]
    E3["ATM-1077, ATM-1078"]
    E4["ATM-1074, ATM-1075"]
  end
  W1 --> W2
  B3 --> W3
  B2 --> C3
  D4 --> E1
  D8 --> E3
```

**Proposed changes to the sprint's tasks**, for the review (none is made before it):
1. **New:** "Review rules that just work", split out of ATM-1020 as its build task, P0, before ATM-979:
   - a comment lands on any file the page shows, and on an ended review;
   - a round reopens an ended review;
   - Skip task from review in one step;
   - approve with open comments;
   - a review follows its task's decision.
2. **New:** "An approval counts until a new commit on the task", ATM-974's case 3, built ahead of its design. P0.
3. **New, or a first part of ATM-982:** "Find a review by its folder, not by reading every review". P1, small.
4. **ATM-1071:** add the snapshot commits for files and working rounds, and own commits from `atm vcs commit`'s record.
5. **ATM-1105:** keep as a stopgap, done first. Its e2e test stays when ATM-1071 replaces its fix.
6. **ATM-745:** the review page's split first, the rest after it (§3.9).
7. **Pull in ATM-976**, so the skills ATM-977's refusals point to can be found (§3.7).
8. **ATM-974's build** adds the person-only override commands, the "no one listening" signal, and the lock-free
   worker (§3.5).
9. **Dependencies:**
   - ATM-980 and ATM-981 on ATM-745.
   - ATM-984, ATM-983 and ATM-978 on ATM-913.
   - ATM-628 on ATM-1071.
   - ATM-977 on ATM-974 (already there).
10. **ATM-748:** decided by Hakan at the start, so it is built or skipped early.

## 7. Questions for the review

1. **Snapshot commits for files rounds:** on top of `HEAD`, so a files round's tree is the whole project with those
   files as they are? This is the proposal. The other option is a commit of only those files, which keeps today's
   partial trees.
2. **Comments after a review ends:** comments and replies open, decisions closed. Is that right, or should an ended
   review take replies only?
3. **An approval made stale by any commit on the task,** or only by one that touches the reviewed files? GitHub's rule
   is any change to the diff.
4. **ATM-748:** strict, detection by process, or leave it?
5. **The new tasks in §6:** create them as proposed, and pull in ATM-976?
6. **The person-only override commands** (§3.5): `atm task force` and `atm review force`, behind `--dangerous-confirm`.
   Built now, or only once a case the rules don't foresee comes up?

## 8. Traceability: every reported issue, and what fixes it

Each issue as it was reported, word for word (long reports shortened with "…"), where it was reported, and the part of
the proposal that fixes it.

| Reported issue (verbatim) | Fixed by |
|---|---|
| "It doesn't show the correct diff (mixes other ones if there is paralell work in place)" (Hakan, inbox ATM-IN-43) | §3.1: a range round names the task's own commits, as `atm vcs commit` recorded them, never commits picked by their messages. ATM-979's interleaved-work scenarios check it |
| "flickers" (Hakan, inbox ATM-IN-43) | §3.3: an update is merged in place with stable keys, and only what changed is drawn again. The scroll position, open diff and threads stay |
| "looses draft comments being entered every now and then when there is an update" (Hakan, inbox ATM-IN-43) | §3.3: a draft is placed by file, side and lines, not by an index into the diff. Every kind of update keeps its text, caret and lines |
| "Also it doesn't feel fat, Resolve still takes a second or two, Approve is the same." (Hakan, inbox ATM-IN-43) | §3.4: one review read instead of all 439; actions answer with the changed review and show at once; views cached by recipe; a timed e2e per action |
| "latency when using cmd enter to comment on a code review" (Ebru, inbox ATM-IN-40) | §3.4, as above, with ⌘ Enter measured and timed on its own |
| "Rounds are the review feature's biggest problem, and not only for binary files: in general, a round often doesn't record what changed, and the diff between rounds is wrong." (ATM-979) | §3.1: every round is a commit and every diff is `git diff` of two commits, so there is no tree to rebuild wrongly; ATM-979's scenarios must all pass on it |
| "Bug: a review round doesn't record changed binary files, and the viewer then shows them as deleted" (CMD's agent, inbox ATM-IN-44) | §3.1: rounds are commits, so a round lists every file its commits change, binary ones included, and a file is deleted only when the later commit lacks it |
| "`--file` records a binary file as it is: round 4 would have held the four PNGs." (inbox ATM-IN-44) | §3.1: a files round is a snapshot commit on top of `HEAD`, holding its files as they are, binary ones included |
| "The viewer shows a changed binary file as changed (old and new side by side for an image, or at least "binary file changed"), never as deleted." (inbox ATM-IN-44) | §3.1: a changed image shows old and new side by side, other binary files as changed |
| "Bug: taking an approved task back to in progress loses its approval, and finishing it then takes a new review or a hand-off of the claim" (CMD's agent, inbox ATM-IN-45) | §3.5: an approval counts until a new commit lands on the task; `done` is accepted from any status meanwhile, naming the review |
| "or let the agent mark done from "approved" without passing through in progress, so that taking it back is never needed when what is left belongs to another task." (inbox ATM-IN-45) | §3.5: done straight from approved; leftover work moves to its own task |
| "with the claim released by putting the task back to to do, the maintainer's `atm task state CMD-639 done` is refused too … So the maintainer has to start the task (`in_progress`) and then mark it done." (CMD's agent, inbox ATM-IN-46) | §3.5: no lock on a task. A person is never blocked by an agent's worker, and an approved task is done from where it is |
| "1- we shouldn't run into this problem (a task already approval shouldn't have to be taken back to progress in the first place if there is no additional work)." (Hakan, inbox ATM-IN-46) | §3.5: done straight from approved, and the skills stop sending an approved task back to in progress |
| "2- I want surgical commands that will let me bypass the business rules, when I as a user actually need to do something. These shouldn't be available to agents, and even for a users run it should warn and ask for a --dangerous-confirm flag." (Hakan, inbox ATM-IN-46) | §3.5: `atm task force` and `atm review force`, person-only, warning, behind `--dangerous-confirm`, recorded in the history (question 6 in §7) |
| "Authorship dies with the session." … "starting a task should adopt its open review automatically." (Hakan, inbox ATM-IN-49) | §3.5: a review belongs to its task; whoever works on the task may add rounds, and taking the task adopts its review with its unread position |
| "Nobody is told a review is orphaned." (Hakan, inbox ATM-IN-49) | §3.5: status, the agent's stderr nudge and the dashboard name each open review no watch listens to |
| "Starting the watch depends on the agent remembering." … "I saw no sign that hook is installed here." (Hakan, inbox ATM-IN-49) | §3.5: the reminder covers reviews of tasks one works on. §3.7: `atm agents install` installs the hook that starts the watch, and claiming a task as an agent needs the watch running |
| "An agent today moved on to using atm cli (and incorrectly sometimes, missing watch command, and not actually doing a task but just changing state to in-progress, ...) without even noticing the skills." (Hakan, inbox ATM-IN-48) | §3.7: validators on facts (the watch running to claim, a commit or a reason to finish), refusals that name the skill and its step, and ATM-976's skills that are found |
| "A session skill for the missing case. Add an atm-resume skill triggered by "where are we", "take over", "continue" and "status"." (inbox ATM-IN-48, item 2) | §3.7: the `atm-resume` skill, by pulling in ATM-976 |
| "Docs that point at skills." (inbox ATM-IN-48, item 3) | §3.7: `atm docs` and the suggested AGENTS.md lead each workflow with its skill (ATM-976) |
| "Triggers on situations." (inbox ATM-IN-48, item 4) | §3.7: skill descriptions trigger on situations (ATM-976) |
| "The CLI refuses an agent's workflow commands outside a skill (the definite fix)." with a skill marker (inbox ATM-IN-48, item 1) | §3.7: enforced on facts instead; a marker the agent sets itself enforces nothing, as decided when the item became ATM-977 |
| "allow zoom in and out with cmd + cmd -. in cr diff view but could apply to other parts as well" (Ebru, inbox ATM-IN-37) | §3.8: zoom with the keys and header controls in the diff and document viewers; the rest of the app keeps the browser's own zoom |
| "for rendered view it should not chnage font size relative to the page, but it should zoom into the page and out., for raw/text view it should make fonts larger/smaller. It should work with Cmd+/-/= , have zoom controls on the header and also support two-finger zoom/pan gestures." (Hakan, inbox ATM-IN-47) | §3.8: the rendered page scales whole, raw text resizes, the keys and header controls, and pinch and pan wherever they don't fight the browser's zoom |
| "Page size needs to stay constant as if it is a physical page, so if screen is narrower than the page can fit into, we should show scrollbars instead of squishing the page rectangle in weird ways." (Hakan, inbox ATM-IN-42) | §3.8: a fixed page that scrolls sideways, in the document viewer, the diff's rendered view and split view |
| "in code review, should be able to expand/condense a comment by clicking on it. otherwise long comment threads take up too much space on the side" (Ebru, inbox ATM-IN-39) | §3.8: a click on a thread's header collapses it; resolved ones start collapsed; collapse and expand all |
| "currently i find the CR page pretty clunky. we could take inspiration from amazon's CRUX to fix this. its not intuitive for me what the buttons do and i feel like most people wouldnt need all that." ([Ebru, CR-279 c13](../.agentic-task-manager/reviews/CR-279-f8c9/comments.md)) | §3.8: one page, diff first, a decision bar, every control labeled, the rest behind a menu (ATM-913's design). §4: what CRUX's public material shows |
| "We should be able to define the diff in terms of the commits it is involved with, so instead of storing the actual diff, we can simply store how to deterministically calculate the diff" ([Hakan, CR-422 c15](../.agentic-task-manager/reviews/CR-422-3f6e/comments.md)) | §3.1: rounds as recipes, the diff computed and cached, never stored |
| "Projects can define which store they want to use for each of tasks and reviews separately, so if folks prefer keeping folder/files in the repo they can keep using the current db implementation for reviews" ([Hakan, CR-422 c15](../.agentic-task-manager/reviews/CR-422-3f6e/comments.md)) | §3.9: ATM-1076's ADR and ATM-1077/ATM-1078 make the store a project's choice, for tasks and reviews apart |
| "I am starting to question the whole claim and coordinationservice abstraction. … Maybe in this case we need a human task owner and an agent task worker?" ([Hakan, CR-422 c35](../.agentic-task-manager/reviews/CR-422-3f6e/comments.md)) | §3.5: owner, worker and heartbeat as the task's own fields (ATM-974 case 5, recorded by ATM-1076) |
| "This aspect of claims has been hurting us a lot, as we had to go through multiple repeated steps on the workflow to be able to get a task back to a working state when there is a handover or a claude restart." ([Hakan, CR-422 c37](../.agentic-task-manager/reviews/CR-422-3f6e/comments.md)) | §3.5: no lock; a takeover is one step, recorded, and the old worker is told |
| "only a review's first author can add a round: a task handed to another agent, or a new session after a crash, can't go on" (Hakan, ATM-1020) | §3.5: a review belongs to its task, and whoever works on it may add a round |
| "a task in review has to be rejected before it can be skipped, which is only extra work for the user" (Hakan, ATM-1020) | §3.5: Skip task from review in one step, on the page or by a person's command |
| "a task is in review and I decide to skip it, so I Send a comment or Request Changes with a comment and say we should skip it. Then agent runs into issues, and tells me "use ... command to reject the task or else I cannot skip"" (Hakan, 2026-12-17, during ATM-1106) | §3.5: Skip task on the review page skips the task and closes its review; an agent answers a "skip it" comment by pointing to that button, never with a command to run |
| "what only a user may do could be allowed with the user's consent as proof, where a harness shows it (which harnesses do)" (Hakan, ATM-1020) | §3.7: atm can't see a harness's permission prompt, so consent stays a person's own act; the page's one-step decisions remove the cases that needed it |
| "a diff can't list a submodule's files" (Hakan, ATM-1020) | §3.1: a round lists the files changed between a submodule's old and new commits, under its path |
| "a review of a task in review can't take new comments or be reopened" (Hakan, ATM-1020) | §3.2: comments and replies stay open after a review ends, and a new round reopens it |
| "the CMD-697 case: an approved task handed back by `atm loop next` lost its approval, and `done` was refused" (Hakan, ATM-1020) | §3.5: an approval counts until a new commit; `done` is accepted meanwhile |
| "Blocking a task on something outside it took a review decision first, though nothing about the review had changed." (Hakan, ATM-1020, the ATM-1017 case) | §3.5: a person blocks a task in review in one step, and its review stays as it is |
| "Then, after Hakan requested changes on CR-359, the task still stayed in review: it had to be moved to in progress by hand before atm would block it, so one block took a review decision and two state changes" (Hakan, ATM-1020, the ATM-1017 case) | §3.5: a decision moves its task in the same write; Request changes puts it in progress |
| "a review can't be deleted or discarded, only closed with a reason or approved; the dashboard closes only a **live** review … and approving CR-205 needs every comment in it resolved first, though its task is already approved." (Hakan, ATM-1020, the stale reviews case) | §3.5: a review follows its task's decision, and Approve works with open comments. ATM-747: Close on a waiting review's page |
| "a comment on a file the review page shows is sometimes refused, "Not saved.: <file> isn't one of the round <N>'s files in <CR>"" (Hakan, ATM-1020) | §3.2: a comment carries the view it was made in, and any file in that view takes one |
| "a comment can't be posted on an approved (or closed) review. `not_ended` in `crates/atm-review/src/rules.rs` refuses every comment, reply, edit, resolve and poke once a review has ended" (Hakan, ATM-1020) | §3.2: posting, replying, editing, resolving and poking stay open after a review ends; only decisions close |
| "The review page shows **Close** only on a live review, though atm lets the author or a reviewer close any open review" (ATM-747) | §3.8: the decision bar has Close for whoever `can` says may close, with its reason box (ATM-747, built on ATM-913's page) |
| "Rules without a real reason make edge cases hard: a session ends, a computer restarts, a task changes hands, and atm refuses what should just work." (Hakan, ATM-1020) | §3.5 and §3.7: rules on facts, as conditions and validators, and ATM-1020's audit of each one |
| "Getting a reviewed task to done keeps getting stuck. The user has had to work around it 3 to 5 times in a few days" (Hakan, ATM-974) | §3.5 as a whole: approvals tied to commits, done from approved, no lock, reviews owned by tasks |
| "Several people. A task goes into review on one machine and is pushed. Another person pulls, reviews it and pushes. Whose decision is it, how does it reach the first machine's agent" (Hakan, ATM-974 case 2) | §3.5: the decision travels with the review's data and is the deciding person's; the first machine's watch tells its agent |
| "User-defined workflows (later, food for thought)." (Hakan, ATM-974 case 4) | §3.5 and §3.7: every rule is a condition or validator on a transition, the shape a project-defined workflow takes |
| "images don't show neither on webapp or tauri app on macos(remote project on linux)" (Hakan, 2026-12-17, checking CR-359) | §3.1: a files round's snapshot commit holds the whole project, images included; ATM-1105's stopgap until then |
| "A document's other files (data files and imports, `withDocumentFiles`) are read the same way through `load` and fail the same way." (ATM-1105) | §3.1: the same snapshot holds them; ATM-1105 loads them from the working copy until then |
| "A rebase, a squash or `git gc` can drop the commits a recipe names." (ATM-1071) | §3.1: the commits stay reachable under `refs/atm/rounds/<CR>/<N>`, pushed with the review; a clone without them says so and offers the fetch |
| "a live review … offers **Approve** right away, which means nothing: there is nothing yet to approve, and no task the approval would reach." (Hakan, ATM-628) | §3.6: saved on its first comment, tied to a task or discarded, approved only once tied |
| "agents that review, approve sometimes and only comment other times; rules at the project, sprint or task level on what an agent reviewer may do; whether a person's approval is needed besides an agent's" ([code-review-design.md §5, open issue 1](code-review-design.md#:~:text=Agents%20as%20reviewers), ATM-577) | §3.7: an agent reviewer comments and gives an advisory verdict, which never counts; a person always decides |
| "Cursor's and Copilot's agents set none, as far as is known, so they still run as the person whose git name they use, and can finish a `blocker` task with no review." ([the audit's L2](codebase-audit-2026-11.md#l2-high-security-the-review-gate-rests-on-the-actors-name-starting-with-claude-checked-in-part), ATM-748) | §3.7: Hakan's decision between strict and detection (question 4) |
| "`ReviewPage.svelte` (about 1,850 lines)" … "`state.svelte.ts` (about 1,150 lines)" ([the audit's §7](codebase-audit-2026-11.md#repetition-and-abstractions-reported-4), ATM-745) | §3.3: the review page split first, so drafts, threads and files own their state. §3.9: the rest of the split |
| "CR-422's rounds added 700 lines each. About 600 diffs take 41 MB in this repository." (ATM-1071) | §3.1: no diff stored; the review folder holds only the recipe |
| "Every project on the sidebar should keep it's own tab selection. One could be on Inbox, while another on Kanban and yet another on Dependencies. Currently it applies the selection to all." (Hakan, inbox ATM-IN-60) | §3.9: each project remembers its own tab |
| "in omniboard the colors we can choose for projects needs to be more diverse, currently there are 3 of one and 2 of the other same colors in the list." (Hakan, inbox ATM-IN-59) | §3.9: 8 to 12 colors told apart in every theme, with a check |
