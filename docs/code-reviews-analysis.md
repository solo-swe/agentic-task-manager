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
   it, an approval is lost on the way to done, and a review that has ended can't take a note. **Proposal:** a review
   belongs to its task. An approval counts until a new commit lands on the task, as GitHub's stale-approval rule does.
   Rules check facts: who decides, and what was committed since.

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
- **After a review ends, comments and replies stay open.** Decisions don't: an ended review can't be approved again,
  and a new decision needs a new round. A comment after approval doesn't reopen anything. If it asks for a change, the
  author answers with a new round, which makes the approval stale (§3.5).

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
  - validators on facts atm can check: a commit since the start, the review watch running, no commit since approval.
  - Harness hooks (`atm agents install`) stop the direct file reads and edits a skill only advises against.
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
- The Overview and Comments tabs become the threads panel and the decision bar. Every control says what it does.

**Risk.** Pinch to zoom may conflict with the browser's own zoom. ATM-978 already says to leave pinching out where it
conflicts.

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
| ATM-745 | Only the review page's split, in this sprint | `state.svelte.ts`, `http.ts` and the styles stay for later |
| ATM-974 | The design, with case 3 built first | Cases 2 and 5 designed, built with sidedb |
| ATM-1020 | The audit, plus two build cases now: comments on what the page shows, and after a review ends | |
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

- **ATM-1076, ATM-1077 and ATM-1078** prepare sidedb. ATM-1076's ADR records "rounds as recipes" (ATM-1071), so the
  two should agree on the snapshot commits proposed here before either is built.
- **ATM-1074 and ATM-1075** don't touch reviews. They are small, and fit between the larger tasks.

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
1. **New:** "A comment lands on any file the page shows, and on an ended review", split out of ATM-1020 as its build
   case. P0, before ATM-979.
2. **New:** "An approval counts until a new commit on the task", ATM-974's case 3, built ahead of its design. P0.
3. **New, or a first part of ATM-982:** "Find a review by its folder, not by reading every review". P1, small.
4. **ATM-1071:** add the snapshot commits for files and working rounds, and own commits from `atm vcs commit`'s record.
5. **ATM-1105:** keep as a stopgap, done first. Its e2e test stays when ATM-1071 replaces its fix.
6. **ATM-745:** narrow to the review page's split in this sprint. The rest goes to the backlog.
7. **Dependencies:**
   - ATM-980 and ATM-981 on ATM-745.
   - ATM-984, ATM-983 and ATM-978 on ATM-913.
   - ATM-628 on ATM-1071.
   - ATM-977 on ATM-974 (already there).
8. **ATM-748:** decided by Hakan at the start, so it is built or skipped early.

## 7. Questions for the review

1. **Snapshot commits for files rounds:** on top of `HEAD`, so a files round's tree is the whole project with those
   files as they are? This is the proposal. The other option is a commit of only those files, which keeps today's
   partial trees.
2. **Comments after a review ends:** comments and replies open, decisions closed. Is that right, or should an ended
   review take replies only?
3. **An approval made stale by any commit on the task,** or only by one that touches the reviewed files? GitHub's rule
   is any change to the diff.
4. **ATM-748:** strict, detection by process, or leave it?
5. **The new tasks in §6:** create them as proposed?
