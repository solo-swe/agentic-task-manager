# ADR-018: Reviews redesign: rounds are commits, comments are anchored where the VCS's blame puts their line

- **Status:** accepted, 2026-12-20 (Hakan; proposed 2026-12-18 in ATM-1071, reviewed in CR-453)
- **Replaces:**
  - [ADR-014](ADR-014-simple-multi-user.md) §3, problem 3: a review of a range on a shared branch no longer has to
    avoid other people's commits. They are shown, attributed (§4.3).
  - The round kinds of the review folders: `RoundKind::Commits` (commits picked by message and rebuilt into a tree,
    ATM-786), `Working` and `Files` for new rounds. Old rounds stay readable (§9).
- **Amends:** [ADR-017](ADR-017-atm-on-sidedb.md) §2, *review rounds are recipes*: a round is one commit, and its
  diff is derived: from the round before's commit (the review's baseline for round 1) to its own, with each line
  attributed to its task. It is no longer a range picked for the task.
- **Context:** ATM-1071 began as "store how to compute a round's diff, never the diff". CR-443 (c8) asked that every
  round be a commit range. Then round 1 of CR-453 argued that a branch per task makes ranges work. Hakan answered
  (c3, c5 and c7) that a branch per task brings merge problems of its own, so atm must work on one shared branch too.
  He proposed what this ADR decides: comments anchored where the VCS's blame puts their line, and lines attributed to tasks
  by atm's commit → task record. This document grew out of that analysis, `docs/review-rounds-and-branches.md`, which
  it replaces.

## 1. The problem

A review compares **states of one change**. On a shared branch, a task's change is not a state: its commits sit among
other tasks' commits. A is the task under review (square commits); X and Y are other tasks:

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

No commit there is "A's change and nothing else", so atm **builds** one today. It picks commits by their message
(`as_increment()`, ATM-786) and applies their patches to the round before's tree (`own_commits_applied()`). Building
is where the reviews' known problems come from (`docs/code-reviews-analysis.md` §3.1):
- patches that don't apply alone;
- binary files a patch doesn't carry;
- submodules;
- trees holding only some files;
- comments placed against trees nobody committed.

And each round writes its diff into the review folder: about 600 diffs take 41 MB in this repository.

Two answers were weighed and both fall short:
- **A branch per task** makes the change a state, but it costs merging and dependency tracking that projects with
  overlapping work can't pay (CR-453 c3).
- **Picking more cleverly** (atm's records rather than messages) still builds trees.

## 2. Decision

1. **atm never builds a tree.** A round is a commit that exists: the head of the task's work when the round was made.
   A round stores that commit and its author's note, nothing about its diff. What it shows is its own change, from the round before's commit (the baseline
   for round 1) to its own; the whole review is the baseline to the last round's commit. All on trees the VCS already
   has.
2. **Every changed line has an owner**, deterministically: its blame origin (the commit that last changed it) mapped to
   a task by atm's commit → task record. Other tasks' lines in a range are **told apart**, never taken out.
3. **A comment's anchor is its line's blame origin**: the file as it was in the origin commit (a `FileVersion`: that
   commit and the path the file had there) and the line in it. It doesn't move when
   later commits shift the line. Each review keeps **its own list** of comments.
4. **Live reviews** have a baseline commit and no rounds, no task and no approval; they end by being closed. A comment on a line not committed yet is anchored to *live*, and
   re-anchored when `atm vcs commit` commits that line.
5. **Both ways of working are supported**: one shared branch, or a branch per task. The project chooses, beside its
   review mode (§5).
6. **A round stores its commit and its note**, never a diff, nor where it starts. Diffs are computed when shown, cached
   in the clone's VCS folder, and the VCS keeps the rounds' commits reachable under names of atm's, the **round
   keeps** (§7).
7. **Rewritten history** (rebase, amend, squash) is followed by the VCS's **range comparison** (old and new commits
   paired by how alike their patches are), then the task key in the commit message, then the patches' **identity**.
   A comment that can't be followed is shown outdated with its snippet. It is never dropped (§6, C10).
8. **Code annotation comes with it** (CR-453 c17). For any line, range or file at any commit, atm answers which tasks
   wrote it, which reviews it went through and which comments were made on it, from what is already there: blame, the
   line's history, `CommitOwners`, the rounds and the anchors. The review page shows it behind a toggle, and agents
   read it with `atm code annotate` (§4.8; [UI](../review-page-design.md) §6).

Everything here goes through atm's `VersionControl` trait (atm-vcs), never a VCS directly. Where this document names
an operation (blame, reverse blame, a line's history, range comparison, patch identity, a round keep, a rewrite hook),
§7.1 says what it is in git, today's only implementation.

## 3. The abstractions

```mermaid
classDiagram
  direction TB

  %% Tasks and the commits they made
  class Task {
    key: TaskKey
    reviews() Vec~ReviewRef~
  }
  class CommitOwners {
    task_of(CommitId) Option~TaskKey~
    record(CommitId, TaskKey)
  }
  class Commit {
    id: CommitId
    parents: Vec~CommitId~
    submodules() Vec~SubmoduleState~
  }
  class SubmoduleState {
    path: RepoPath
    commit: CommitId
  }

  %% Reviews: a round is one commit; where it starts is derived
  class CodeReview {
    reference: ReviewRef
    task: TaskKey
    baseline: CommitId
    rounds: Vec~Round~
    chains: Vec~Chain~
    add_round(CommitId, note) Round
    start_of(n) CommitId
    recipe(n) DiffRecipe
    span(n, m) DiffRecipe
    whole() DiffRecipe
    approval() Result
  }
  class Round {
    number: RoundNumber
    commit: CommitId
    note: Markdown
    at: Instant
  }
  class DiffRecipe {
    <<derived>>
    from: CommitId
    to: CommitId
    options: DiffOptions
    version: RecipeVersion
  }
  class LiveReview {
    baseline: CommitId
    chains: Vec~Chain~
    close(note)
  }

  %% Comments and where they point
  class Chain {
    id: ChainId
    anchor: Anchor
    made_in: RoundNumber
    snippet: Snippet
    comments: Vec~Comment~
    resolution: Option~Resolution~
  }
  class Comment {
    id: CommentId
    author: Actor
    at: Instant
    body: Markdown
    state: CommentState
  }
  class CommentState {
    <<enumeration>>
    Draft
    Published
  }
  class Resolution {
    by: Actor
    at: Instant
  }
  class Anchor {
    <<enumeration>>
    Line(LineOrigin)
    Live(LivePosition)
    File(FileVersion)
    Review
  }
  class LineOrigin {
    file: FileVersion
    line: LineNumber
  }

  %% Files: a path is only a path; a file is a path in a commit, and renames are what a diff or a history says
  class RepoPath {
    <<newtype>>
  }
  class FileVersion {
    commit: CommitId
    path: RepoPath
  }
  class FileChange {
    <<derived>>
    kind: ChangeKind
    hunks: Vec~Hunk~
  }
  class ChangeKind {
    <<enumeration>>
    Added(RepoPath)
    Deleted(RepoPath)
    Modified(RepoPath)
    Renamed(from, to, Similarity)
    Copied(from, to, Similarity)
  }
  class FileHistory {
    <<derived>>
    versions: Vec~FileVersionChange~
    path_in(CommitId) FileFate
  }

  %% Whose line is it: derived, never stored
  class LineOwner {
    <<derived>>
    line: LineNumber
    origin: LineOrigin
    owner: Owner
  }
  class Owner {
    <<enumeration>>
    Baseline
    Task(TaskKey)
    Unknown(CommitId)
  }

  %% Rewritten history
  class Rewrite {
    old: CommitRange
    new: CommitRange
    source: RewriteSource
    pairs: Vec~CommitPair~
    apply(CommitOwners, anchors)
  }
  class CommitPair {
    old: CommitId
    new: Option~CommitId~
    line_moves: LineMoves
  }
  class RewriteSource {
    <<enumeration>>
    Hook
    Comparison
  }

  Task "1" --> "*" CodeReview : reviewed in
  CommitOwners "*" --> "1" Task : owner
  CommitOwners "*" --> "1" Commit : of
  Commit "1" *-- "*" SubmoduleState

  CodeReview "1" *-- "1..*" Round
  Round --> Commit : its commit
  CodeReview ..> DiffRecipe : derives
  CodeReview "1" *-- "*" Chain
  LiveReview "1" *-- "*" Chain

  Chain "1" *-- "1..*" Comment
  Comment --> CommentState
  Chain "1" *-- "0..1" Resolution
  Chain --> Anchor
  Anchor --> LineOrigin
  Anchor --> FileVersion
  LineOrigin --> FileVersion : in
  FileVersion --> Commit : at
  FileVersion --> RepoPath : path
  DiffRecipe ..> FileChange : yields
  FileChange --> ChangeKind
  FileHistory "1" *-- "*" FileVersion : renames followed

  LineOwner --> LineOrigin
  LineOwner --> Owner
  Owner ..> CommitOwners : via

  Rewrite "1" *-- "*" CommitPair
  Rewrite --> RewriteSource
  Rewrite ..> CommitOwners : moves
  Rewrite ..> LineOrigin : moves
```

What each one is, and what it promises:

- **Task:** what atm already has. Its **commits** are the ones `atm vcs commit` recorded on it. Its **reviews** are the
  code reviews about it.
- **CommitOwners:** the commit → task record, the one source of "whose commit is this". It is written by
  `atm vcs commit`, and moved by a **Rewrite** when history is rewritten (§4.6, C10).
- **Commit** and **SubmoduleState:** the VCS's, read through the `VersionControl` trait (atm-vcs). A submodule's state at a
  commit is the commit its path points to.
- **CodeReview:** a task, a **baseline** (the commit the task's work starts from, set when the review opens) and its
  rounds. It is append-only: a round, once added, never changes.
- **Round:** a number, a **commit** (the head of the task's work when the round was made) and its author's **note**
  (Markdown: what this round changed and what to look at, ATM-1115). Round 1's note is the review's description, the
  summary it was opened with. Each later round's note shows in the description part with it, newest first ([UI](../review-page-design.md) §3).
  Nothing about its diff is stored: no `from`, no `to`. Where it starts is the round before's commit, or the baseline
  for round 1, so what it shows is its own change (§4.1).
- **DiffRecipe:** derived, never stored: the deterministic description of a diff a view asks for (a round, the whole
  review, a span of rounds). Two commits, the options that change the output (rename detection, the algorithm, context
  lines, binary files) and a version. It is the cache key.
- **LiveReview:** the current working tree against a baseline commit the reviewer may change. It has no rounds, no
  task and no approval: it ends by being closed ([live reviews](../live-reviews-design.md), CR-453 d30 to d45).
- **Chain:** a thread of comments at one **Anchor**. It also keeps the round it was made in and the **snippet** of the
  lines it was made on, so it can still be shown when its lines are gone. Its **Resolution**, once it has one, says
  who resolved it and when; an open chain has none (not a `resolved: bool`).
- **Comment** and **CommentState:** a comment in a chain, a reply or the chain's first. A **draft** is a comment like
  any other, kept in the review with the rest, its state `Draft`: shown to its author only, until they publish it
  (`Published`). There is no separate store of drafts, so whatever asks the review (the page, a rule, a command) sees
  one list of chains and needs nothing joined in from elsewhere (CR-467 c9). A state, not an `is_draft: bool`.
- **Anchor:** where a chain points.
  - `Line`: a blame origin.
  - `Live`: a position in an uncommitted file.
  - `File`: a whole file, as a `FileVersion`.
- **RepoPath**, **FileVersion**, **FileChange** and **FileHistory:** a `RepoPath` is only a path, with no knowledge of
  renames. A `FileVersion` is a file as it is in one commit (the commit and the path it has there); every path in the
  model is one of these. A `FileChange` is what a diff says happened to a file, a rename included (`Renamed`, from and
  to, with how alike). A `FileHistory` is a file's versions back through its renames. The last two are derived from
  the VCS, never stored (§4.5.1).
  - `Review`: the whole review.
- **LineOwner** and **Owner:** the answer to "whose is this line", derived and cached, never stored.
- **LineAnnotation**, **ReviewIndex** and **ChainIndex:** the annotations' answer for a line (its owner, its history
  of changes and their tasks, its review rounds, its comments) and the two derived indexes that find its rounds and
  comments, never stored (§4.8).
- **Rewrite**, **CommitPair** and **RewriteSource:** one history rewrite (rebase, amend, squash) as atm learned it: the
  old and new ranges, each old commit and what it became, and whether the VCS's hook said so or atm found it by
  comparing. Recorded once, keyed by its old and new heads, and applied to `CommitOwners` and the anchors; applying it
  again changes nothing (§4.6).

The names keep the repository's rule (AGENTS.md, *Naming and types*): concrete nouns, and enums for outcomes. Every
value is strongly typed (the [Rust guide](../guides/rust.md), *Strongly typed*): numbers and strings with a meaning
are newtypes (`RoundNumber`, `LineNumber`, `LineRange`, `Snippet`, `RecipeVersion`), text in a format is its type
(`Markdown`, `RepoPath`), and a time is atm-common's `Instant`.

## 4. The critical code

Sketches in atm's Rust. Each is a pure function of commit IDs and atm's records, so its answer is cached by its inputs.

### 4.1 A review and its rounds

```rust
impl CodeReview {
    /// Opens the review of `task` from `baseline`: the parent of the task's first commit, unless the author names
    /// another (`atm review create --base`).
    pub fn new(reference: ReviewRef, task: TaskKey, baseline: CommitId) -> Self {
        Self { reference, task, baseline, rounds: Vec::new(), chains: Vec::new() }
    }

    /// Adds a round at `commit`, with its author's note (`--summary-file`). Refused when the commit is where the round
    /// starts (a round with nothing in it), or doesn't descend from it (a rewrite is recorded first, §4.6), so every
    /// round is a range of real history with something in it.
    pub fn add_round(&mut self, commit: CommitId, note: Markdown, at: Instant, vcs: &impl VersionControl) -> Result<&Round> {
        let number = self.next_round();
        let start = self.start_of(number);
        if &commit == start {
            return Err(Error::NothingNew { start: start.clone() });
        }
        if !vcs.is_ancestor(start, &commit)? {
            return Err(Error::NotAfter { commit, start: start.clone() });
        }
        self.rounds.push(Round { number, commit, note, at });
        Ok(self.rounds.last().expect("just pushed"))
    }

    fn next_round(&self) -> RoundNumber {
        self.rounds.last().map_or(RoundNumber::FIRST, |r| r.number.next())
    }

    /// The round numbered `n`. Rounds are numbered from 1 with no gaps, so `n` is its place in the list plus one.
    fn round(&self, n: RoundNumber) -> &Round {
        &self.rounds[n.index()]
    }

    /// Where round `n` starts: the round before's commit, or the baseline for round 1. Never stored: derived from the
    /// rounds, so a round can't disagree with the one before it.
    fn start_of(&self, n: RoundNumber) -> &CommitId {
        match n.previous() {
            None => &self.baseline,
            Some(before) => &self.round(before).commit,
        }
    }

    /// Round `n`'s own change: start_of(n)..its commit.
    pub fn recipe(&self, n: RoundNumber, options: DiffOptions) -> DiffRecipe {
        DiffRecipe::new(self.start_of(n), &self.round(n).commit, options)
    }

    /// The whole review so far: baseline..the last round's commit (the review page's "all rounds").
    pub fn whole(&self, options: DiffOptions) -> DiffRecipe {
        DiffRecipe::new(&self.baseline, &self.rounds.last().expect("a review has a round").commit, options)
    }

    /// Rounds `n` to `m` together: start_of(n)..round m's commit.
    pub fn span(&self, n: RoundNumber, m: RoundNumber, options: DiffOptions) -> DiffRecipe {
        DiffRecipe::new(self.start_of(n), &self.round(m).commit, options)
    }

    /// Whether `reader` may approve it: refused while a chain they can see is open, one of their own drafts included
    /// (ATM-1135). A draft is a comment in the review (§3), so the rule is this one check, with nothing joined in from
    /// elsewhere; the page, the CLI and the REST route all ask it.
    pub fn approval(&self, reader: &Actor) -> Result<(), Refusal> {
        let open: Vec<ChainId> = self
            .chains
            .iter()
            .filter(|chain| chain.resolution.is_none() && chain.visible_to(reader))
            .map(|chain| chain.id.clone())
            .collect();
        if open.is_empty() { Ok(()) } else { Err(Refusal::OpenChains(open)) }
    }
}

impl Chain {
    /// Every published chain, and a chain begun by a draft only to that draft's author.
    fn visible_to(&self, reader: &Actor) -> bool {
        let first = self.comments.first().expect("a chain has a comment");
        first.state == CommentState::Published || &first.author == reader
    }
}

/// A round's number: 1 for the first, one more for each after it. Never 0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoundNumber(NonZeroU32);

impl RoundNumber {
    pub const FIRST: Self = Self(NonZeroU32::MIN);
    pub fn next(self) -> Self { Self(self.0.checked_add(1).expect("fewer than 4 billion rounds")) }
    pub fn previous(self) -> Option<Self> { NonZeroU32::new(self.0.get() - 1).map(Self) }
    fn index(self) -> usize { self.0.get() as usize - 1 }
}
```

A `DiffRecipe` is derived, never stored: it is what a view asks for, and the cache's key.

### 4.2 A round's changes, submodules included

```rust
/// The files a recipe changes, each submodule's own changes listed under its path: the net change from `from` to `to`,
/// as for any file.
fn changes(recipe: &DiffRecipe, vcs: &impl VersionControl) -> Result<Vec<FileChange>> {
    let mut files = vcs.diff(&recipe.from, &recipe.to, &recipe.options)?;
    // Every submodule at either end: one added (only at `to`), removed (only at `from`) or moved (at both)
    let pointers = SubmodulePointers::between(vcs.submodules_at(&recipe.from)?, vcs.submodules_at(&recipe.to)?);
    for SubmodulePointer { path, before, after } in pointers.changed() {
        match vcs.submodule(&path) {
            // its own diff between the commits it pointed to (none: everything added, or everything removed), under
            // its path
            Some(sub) => files.extend(sub.diff(before.as_ref(), after.as_ref(), &recipe.options)?.under(&path)),
            // not checked out in this clone: the pointer's change only, and the view says so
            None => files.push(FileChange::submodule_pointer(&path, before, after)),
        }
    }
    Ok(files)
}
```

**What the net change leaves out, on purpose.** A round, like any diff, shows where its range ends, not how it got
there:
- a submodule's pointer moved by a commit between `from` and `to` and moved again later shows as one move, from where
  it was at `from` to where it is at `to`; its own diff covers every commit in between;
- a pointer moved and moved back, or a submodule added and removed again, shows nothing, as a file edited and reverted
  doesn't;
- a submodule removed by `to` shows as removed: every file in it, at the commit it pointed to at `from`.

Who made the move is still known. A pointer is not a line, so blame can't own it. Attribution (§4.3) takes the last
commit in `from..to` that changed the submodule's path (the path's history in the superproject), and the move is that
commit's task's. The lines inside the submodule go with it, as C8 says. A reviewer who wants each step picks the
rounds in between ([UI](../review-page-design.md) §3).

### 4.3 Whose each line is

```rust
/// Who each changed line of a recipe belongs to. Lines older than `from` are boundary lines: the baseline's.
fn attribute(recipe: &DiffRecipe, vcs: &impl VersionControl, owners: &CommitOwners) -> Result<Vec<FileOwners>> {
    let mut files = Vec::new();
    for file in changes(recipe, vcs)? {
        // the file at each end: none at `to` when deleted, none at `from` when added; a rename has both, at two paths
        let after = file.kind.path_after().map(|path| FileVersion { commit: recipe.to.clone(), path });
        let before = file.kind.path_before().map(|path| FileVersion { commit: recipe.from.clone(), path });
        let lines = match &after {
            Some(after) => vcs
                .blame(after, &recipe.from)? // the blame of the range from..to, renames followed
                .lines_in(&file.hunks)
                .map(|line| LineOwner {
                    line: line.number,
                    owner: match &line.origin {
                        None => Owner::Baseline,
                        Some(origin) => owners
                            .task_of(&origin.file.commit)
                            .map_or_else(|| Owner::Unknown(origin.file.commit.clone()), Owner::Task),
                    },
                    origin: line.origin.unwrap_or_else(|| LineOrigin::boundary(after, line.number)),
                })
                .collect(),
            None => Vec::new(),
        };
        // deleted lines: the last commit that still had each, then the next commit on the path deleted it (C5)
        let deleted = match &before {
            Some(before) => vcs.blame_reverse(before, &recipe.to)?.deleted_by(vcs, owners)?,
            None => Vec::new(),
        };
        files.push(FileOwners { change: file.kind, lines, deleted });
    }
    Ok(files)
}
```

`task_of` reads `CommitOwners`. For a commit atm didn't record (made outside atm), it falls back to the task key in the
commit message (`feat(ATM-1071): …`), as atm does today. With neither, the owner is `Unknown(commit)`, shown as such
(§6, C14).

### 4.4 A comment's anchor

```rust
/// The anchor of a comment made on `lines` of a file as shown (a round's commit, its path there): the first line's
/// blame origin.
/// The snippet is kept with it, to show when the lines are gone.
fn anchor_at(shown: &FileVersion, lines: LineRange, vcs: &impl VersionControl) -> Result<(Anchor, Snippet)> {
    // the origin of the first line, whatever commit last changed it: a FileVersion (that commit, the path the file had
    // there, renames followed back) and the line's number in it
    let origin: LineOrigin = vcs.blame_line(shown, lines.first())?;
    let snippet = Snippet::from(vcs.lines(shown, lines)?);
    Ok((Anchor::Line(origin), snippet))
}
```

The anchor names the line where its last change put it, not where round N shows it. So it doesn't depend on which
review, round or branch the comment was made in. A comment on a line nobody changed in the range is anchored the same
way, to a commit older than the baseline.

### 4.5 Finding a comment in a round

```rust
pub enum Placement {
    /// The anchored line is in this head, at `line`.
    On { path: RepoPath, line: LineNumber },
    /// A later commit changed or deleted it: shown outdated, with the chain's snippet, naming that commit.
    Outdated { by: CommitId },
    /// The anchor's commit is gone and no rewrite maps it (§6, C10): shown outdated, with the snippet.
    Lost,
}

/// Where a line-anchored chain shows in `head`: blame `head` and find the line whose origin is the anchor.
fn place(anchor: &LineOrigin, head: &CommitId, vcs: &impl VersionControl, rewrites: &Rewrites) -> Result<Placement> {
    let Some(origin) = rewrites.follow(anchor, vcs)? else { return Ok(Placement::Lost) };
    // the origin's file as it is in head, renames followed (§4.5.1)
    let file = match path_in(head, &origin.file, vcs)? {
        FileFate::At(file) => file,
        FileFate::Deleted { by } => return Ok(Placement::Outdated { by }),
    };
    let blame = vcs.blame(&file, &origin.file.commit)?;
    Ok(match blame.line_with_origin(&origin) {
        Some(line) => Placement::On { path: file.path, line },
        None => Placement::Outdated { by: vcs.changed_by(&origin, head)? }, // the line's history: the first commit after it
    })
}
```

#### 4.5.1 Files across renames

A `RepoPath` is a path and nothing more: `src/a.rs`. It doesn't know about renames, and can't. A rename happens in a
commit, and a path has no time: the same path can name one file in one commit, and another file in a later commit
(deleted, then added again). And whether a change is a rename is the VCS's judgment, made from how alike the two
files are, with a threshold the diff options set. So it isn't a fact a path could carry. Three types say what is
there instead:

- **`FileVersion`**: a file as it is in one commit, `(commit, path)`. Paths in the model are always paired with the
  commit they are true in. A `LineOrigin` is a `FileVersion` and a line.
- **`FileChange`**: what a diff says happened to a file between two commits: added, deleted, modified, or **renamed**
  (or copied) from an old path, with how alike the two were. It is derived from the diff, never stored.
- **`FileHistory`**: a file's versions back through time, renames followed: each `FileVersion` it had, newest first.
  It is derived from the VCS's history of the path (`--follow`), and cached by commit and path.

```rust
/// A file as it is in one commit. A path alone says nothing about which file it is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FileVersion {
    pub commit: CommitId,
    pub path: RepoPath,
}

/// What a diff between two commits did to one file.
pub struct FileChange {
    pub kind: ChangeKind,
    /// Its own changes (hunks), empty for a binary file or a pure rename
    pub hunks: Vec<Hunk>,
}

pub enum ChangeKind {
    Added { path: RepoPath },
    Deleted { path: RepoPath },
    Modified { path: RepoPath },
    /// The VCS paired a deleted path with an added one, `similarity` alike, at or above the recipe's threshold
    Renamed { from: RepoPath, to: RepoPath, similarity: Similarity },
    Copied { from: RepoPath, to: RepoPath, similarity: Similarity },
}

/// How alike two files are, as the VCS's rename detection measures it: 0 to 100 percent.
pub struct Similarity(Percent);

/// A file's versions, newest first, renames followed: what `path_in` and the annotations (§4.8) walk.
pub struct FileHistory {
    pub versions: Vec<FileVersionChange>,
}

/// One version of the file, and how the commit that made it changed it (`Renamed` where its path changed).
pub struct FileVersionChange {
    pub version: FileVersion,
    pub kind: ChangeKind,
}

/// What became of a file version by `head`: still there, at the path it has now, or deleted by a commit.
pub enum FileFate {
    At(FileVersion),
    Deleted { by: CommitId },
}

/// Where `file` is in `head`: its history walked forward from `file.commit` to `head`, each `Renamed` change moving
/// the path. A path deleted and later added again is another file: its history stops at the deletion.
fn path_in(head: &CommitId, file: &FileVersion, vcs: &impl VersionControl) -> Result<FileFate> {
    let mut path = file.path.clone();
    for change in vcs.changes_to(&path, &file.commit, head)? {
        // the commits after `file.commit` up to `head` that changed the file, oldest first, renames followed
        match change.kind {
            ChangeKind::Renamed { to, .. } => path = to,
            ChangeKind::Deleted { .. } => return Ok(FileFate::Deleted { by: change.version.commit }),
            _ => {}
        }
    }
    Ok(FileFate::At(FileVersion { commit: head.clone(), path }))
}
```

The rename threshold is in `DiffOptions` (the recipe's, so the cache knows it). Two readers with different thresholds
can see a rename differently. The anchors don't depend on it: an anchor is a `FileVersion` and a line, both facts of
one commit, and only the way to it in another commit is the VCS's judgment.

### 4.6 Rewritten history

A rewrite is a thing atm records, not only a function it runs: a **Rewrite** says which old commits became which new
ones, where that came from, and how each line moved. It is recorded once, then applied to `CommitOwners` and to every
anchor that names an old commit, so each review, and each later view, follows the same answer.

```rust
/// One history rewrite (a rebase, an amend, a squash), as atm learned it. Recorded in the clone's VCS folder by its
/// `id` (the old and new heads), so applying it twice changes nothing.
struct Rewrite {
    old: CommitRange,
    new: CommitRange,
    source: RewriteSource,
    /// Each old commit, and what it became: one new commit (rebased, amended), the same new commit as other old ones
    /// (squashed into it), or none (dropped, or nothing matched: its chains are `Lost`)
    pairs: Vec<CommitPair>,
}

enum RewriteSource {
    /// The VCS said so as it rewrote (its rewrite hook): the exact old → new pairs
    Hook,
    /// atm found it afterwards: a round's head no longer on the branch, paired by `rewrite_map`
    Comparison,
}

struct CommitPair {
    old: CommitId,
    new: Option<CommitId>,
    /// How the old commit's lines moved into the new one: computed from the two commits' patches, whatever the source
    line_moves: LineMoves,
}

impl Rewrite {
    /// Moves owners and anchors through the pairs: `CommitOwners` gives each new commit its old one's task, and every
    /// `LineOrigin` on an old commit is rewritten to the new commit and line (or kept, as `Lost`, with its snippet)
    fn apply(&self, owners: &mut CommitOwners, anchors: &mut impl AnchorStore) -> Result<()>;
}
```

```rust
/// A rewrite atm found afterwards: old commit → new commit and how each line moved, from the strongest source
/// available.
fn rewrite_map(old: &CommitRange, new: &CommitRange, vcs: &impl VersionControl, owners: &CommitOwners) -> Result<Rewrite> {
    let mut rewrite = Rewrite::found(old, new); // source: Comparison
    // 1. the range comparison: commits paired by patch similarity, each pair's interdiff giving how lines moved
    for pair in vcs.compare_ranges(old, new)? {
        rewrite.pair(pair.old, Some(pair.new), pair.line_moves);
    }
    // 2. what the comparison couldn't pair one to one (squashed, split, heavily edited): by the task key in the message,
    //    then by patch identity; the lines of a squash map through the squashed commit's patch
    for commit in old.commits().filter(|c| !rewrite.has(c)) {
        match vcs.by_patch_id(commit, new)?.or(vcs.by_task_key(commit, new, owners)?) {
            Some(to) => rewrite.pair(commit.clone(), Some(to.clone()), vcs.line_moves(commit, &to)?),
            // 3. what is left maps to nothing: its chains show as Lost, with their snippets, never dropped
            None => rewrite.pair(commit.clone(), None, LineMoves::none()),
        }
    }
    Ok(rewrite)
}
```

A hook's `Rewrite` (source `Hook`) has its pairs from the VCS; only each pair's `line_moves` are computed, with
`vcs.line_moves(old, new)`.

**When a Rewrite is recorded:**
- **atm rewrites history itself:** a squash or rebase on approval (§5.2), when the project merges that way. A plain
  merge keeps every ID and records nothing.
- **atm sees one afterwards:** a round's head is no longer an ancestor of the branch. `atm review round` and the review
  page check this, build the `Rewrite` with `rewrite_map`, and record it before anything else (C10).
- **The VCS's rewrite hook ran** (if installed, §11 question 2): it hands the `Rewrite` over as it happens, source
  `Hook`.

**What the hook captures.** In git, `post-rewrite` is called after `git commit --amend` and `git rebase` with which of
the two it was, and on its input one line per rewritten commit: `<old id> <new id>`. That is the commit pairs only,
exactly: a squash shows as several old IDs with the same new one, a dropped commit doesn't show. It gives no line
moves: atm computes those from the two commits' patches, as for any pair. So the hook replaces only the *pairing*
(steps 1 and 2 of `rewrite_map`), where the comparison can guess wrong on heavily edited commits. It never sees a
rewrite made elsewhere: in another clone, by the forge (a rebase merge on GitHub), or by a tool that bypasses the hook
(`filter-repo`). Those are found afterwards, as above, so the hook is an improvement, never something atm depends on.

**Where and when the hook is set** (decided, CR-453 c26):
- **`atm db init` installs it**, in every clone it runs in, as it registers the merge driver today. A hook isn't
  cloned, so each clone gets it when `atm db init` runs there. `atm vcs hooks install rewrite` installs it again, on
  its own.
- **Into the hooks the clone already uses.** It goes where the VCS reads hooks (in git, `core.hooksPath` if set, else
  the clone's hooks folder). An existing `post-rewrite` is kept and called first, never replaced. Where the hooks
  folder is committed (this repository's `.githooks/`), `atm db init` writes the hook there and says so; it never
  commits it, so the change goes through a commit like any other.
- **It only records.** The hook runs `atm vcs rewritten <amend|rebase>` with the VCS's pairs on its input. That command
  records the `Rewrite` (source `Hook`) beside the reviews and applies it. It fetches nothing, runs nothing else, and
  can't fail the rebase: an error is printed and the rebase stands.
- **`atm doctor` warns when it is missing** (or when the hook there doesn't call atm), naming `atm db init` as the fix.
  It is a warning, not an error: atm works without it (below). The security document lists the hook and its command,
  since it runs on a VCS event, and the agent sandbox runs before the release, as `atm db init` changes what agents'
  clones do.

**Without the hook, after a rebase.** Nothing is lost, and nothing is wrong for long:
1. **Right after the rebase**, the old commits are still there: the round keeps hold every round's commit (§7). So
   every round already taken shows exactly as before, with its comments where they were.
2. **Whose the new commits are** is already right: they have no `CommitOwners` entry yet, so `task_of` falls back to
   the task key in their messages (C14), which every `atm vcs commit` writes.
3. **The rewrite is found** the next time atm looks at the task's history: `atm review round`, `atm vcs commit` on
   the task, the review page or `atm code annotate`. Each one notices that the last round's commit (or the task's last
   recorded commit) is no longer an ancestor of the branch.
4. **It is paired** by `rewrite_map` (§4.6), comparing the two sides of the fork: the old range is the fork point to
   the old commit, the new range the fork point to the branch's head. The fork point is the newest commit both still
   share (in git, `git merge-base`; the pairing is §7.1's range comparison).
5. **Then it is recorded and applied.** The two commands record it at once, before their own write: `atm review round`
   needs the round before's commit mapped, or `add_round` refuses (§4.1). The review page and `atm code annotate` only
   read, so they use the derived `Rewrite` in memory, cached like any recipe, until a command records it.
6. **Once recorded**, it is committed beside the reviews (§7), so every other clone applies the same pairs rather than
   comparing again.

The difference the hook makes is only in step 4: its pairs are the VCS's own, where the comparison can guess wrong on
a commit edited heavily during the rebase. A chain that no pair maps is `Lost`, shown with its snippet (C10).

### 4.7 Live comments

```rust
/// At `atm vcs commit`: each live chain on a file the commit holds gets the line's anchor in the new commit. atm made
/// the commit, so it knows where each working-tree line went.
fn reanchor_live(review: &mut LiveReview, commit: &CommitId, vcs: &impl VersionControl) -> Result<()> {
    for chain in review.chains.iter_mut() {
        if let Anchor::Live(at) = &chain.anchor {
            if let Some(line) = vcs.line_in_commit(commit, &at.path, at.line, &at.content)? {
                let file = FileVersion { commit: commit.clone(), path: at.path.clone() };
                chain.anchor = Anchor::Line(LineOrigin { file, line });
            }
        }
    }
    Ok(())
}
```

### 4.8 Code annotation: what is behind a line

The model gives a use case of its own (CR-453 c17): **line annotations**. For any line, range of lines or whole file,
at any commit (or the working copy): the tasks that wrote it, the reviews it went through, and the comments made on
it. The review page shows them when asked (a toggle, then per-line buttons: [UI](../review-page-design.md) §6), and
agents read them with `atm code annotate` (§11, decision 4). A repository view built on them, a file browser beside the
tasks, is a capability of its own, designed later (CR-453 d49). Nothing new is stored. Each answer is a lookup on what the design already has: the
VCS's blame and line history, `CommitOwners`, the reviews' rounds, and the chains' anchors.

| Asked for a line | Answered by | From |
|---|---|---|
| the task that wrote it now | its blame origin → `CommitOwners` | §4.3 |
| every task that ever changed it | its history (each commit that changed it, back to the one that added it) → `CommitOwners` | the VCS |
| the reviews it went through | each commit in its history → the review rounds whose range holds that commit | `ReviewIndex` |
| the comments on it | chains anchored to an origin in its history, placed in the commit shown | `ChainIndex`, §4.5 |

Two indexes make the last two lookups fast. Both are **derived** from the reviews and cached, keyed by the reviews'
versions, so a new round or comment updates them and deleting them costs only time:

```rust
/// Which review rounds hold a commit: each round's range, start_of(n)..its commit (§4.1), walked once.
struct ReviewIndex {
    rounds_of: HashMap<CommitId, Vec<RoundRef>>,
}

/// A round of a review: what a line's reviews are listed as.
struct RoundRef {
    review: ReviewRef,
    round: RoundNumber,
}

impl ReviewIndex {
    fn build(reviews: &[CodeReview], vcs: &impl VersionControl, rewrites: &Rewrites) -> Result<Self> {
        let mut rounds_of = HashMap::<CommitId, Vec<RoundRef>>::new();
        for review in reviews {
            for round in &review.rounds {
                for commit in vcs.commits(review.start_of(round.number), &round.commit)? {
                    let at = RoundRef { review: review.reference.clone(), round: round.number };
                    // under the commit's ID, and under what each recorded rewrite made of it since
                    for id in rewrites.ids_of(&commit) {
                        rounds_of.entry(id).or_default().push(at.clone());
                    }
                }
            }
        }
        Ok(Self { rounds_of })
    }
}

/// Which chains are anchored to a version of a file: by the anchor's commit and path. Live chains by their path.
struct ChainIndex {
    anchored_at: HashMap<FileVersion, Vec<ChainRef>>,
    live: HashMap<RepoPath, Vec<ChainRef>>,
}

/// A chain, in a code review or a live review.
struct ChainRef {
    review: ReviewRef,
    chain: ChainId,
}
```

The answer for one line, then for a range and for a file:

```rust
/// Everything behind one line, as the review page's annotations and `atm code annotate` show it.
struct LineAnnotation {
    line: LineNumber,
    /// The task that wrote the line as it is now (its blame origin's owner)
    owner: Owner,
    /// Every change to the line, newest first: what the hover lists
    history: Vec<LineChange>,
    /// The review rounds those changes went through, newest first
    reviews: Vec<RoundRef>,
    /// The comments on it: on it as it is, or on an earlier version of it
    chains: Vec<LineChain>,
}

/// One commit that changed the line, and whose it was.
struct LineChange {
    commit: CommitId,
    owner: Owner,
    at: Instant,
}

/// A chain on the line, and whether it was made on the line as shown or on an earlier version of it.
struct LineChain {
    chain: ChainRef,
    version: LineVersion,
}

enum LineVersion {
    /// Anchored to the line's origin: made on it as it is now
    Current,
    /// Anchored to an earlier version, which `changed_by` changed since (shown as the UI's outdated comments, its §2)
    Earlier { changed_by: CommitId },
}

/// The annotation of `lines` of a file as it is in one commit. A range is one blame and one history walk: the VCS
/// follows a range of lines as easily as one.
fn annotate(shown: &FileVersion, lines: LineRange, ctx: &Annotator) -> Result<Vec<LineAnnotation>> {
    let at = &shown.commit;
    let blame = ctx.vcs.blame_range(shown, lines)?;
    let mut annotations = Vec::new();
    for line in blame.lines() {
        // the line's history: its origin, then each earlier version, back to the commit that added it, each a
        // FileVersion (renames followed: the path it had then) and a line; rewrites followed (§4.6), so a rebased
        // commit still finds its task and its review
        let history = ctx.vcs.line_history(shown, line.number)?;
        let changes: Vec<LineChange> = history
            .iter()
            .map(|version| LineChange {
                commit: version.file.commit.clone(),
                owner: ctx.owners.owner_of(&version.file.commit),
                at: version.at,
            })
            .collect();
        let reviews = changes.iter().flat_map(|change| ctx.reviews.rounds_of(&change.commit)).cloned().collect();
        // chains anchored to any version of the line, each placed in `at` to say whether it is on the line as it is
        let mut chains = Vec::new();
        for version in &history {
            for chain in ctx.chains.anchored_at(&version.file) {
                let anchor = ctx.anchor_of(chain);
                if !version.holds(&anchor) {
                    continue; // anchored to another line of that version of the file
                }
                chains.push(LineChain {
                    chain: chain.clone(),
                    version: match place(&anchor, at, &ctx.vcs, &ctx.rewrites)? {
                        Placement::On { line: placed, .. } if placed == line.number => LineVersion::Current,
                        _ => LineVersion::Earlier { changed_by: version.changed_by.clone() },
                    },
                });
            }
        }
        annotations.push(LineAnnotation { line: line.number, owner: ctx.owners.owner_of(&line.origin.file.commit), history: changes, reviews, chains });
    }
    Ok(annotations)
}

/// A whole file: the range of all its lines, plus what is on the file and not on a line of it now.
fn annotate_file(shown: &FileVersion, ctx: &Annotator) -> Result<FileAnnotation> {
    let lines = annotate(shown, ctx.vcs.all_lines(shown)?, ctx)?;
    // the file's own history (§4.5.1, renames followed): its tasks and reviews, also those whose lines are all gone
    let history: FileHistory = ctx.vcs.file_history(shown)?;
    let commits = || history.versions.iter().map(|v| &v.version.commit);
    Ok(FileAnnotation {
        tasks: commits().map(|commit| ctx.owners.owner_of(commit)).collect::<OwnerSet>(),
        reviews: commits().flat_map(|commit| ctx.reviews.rounds_of(commit)).cloned().collect(),
        // chains on the file as a whole, and chains whose lines were deleted (shown as in the UI's §2, with their snippets),
        // under every path the file had
        file_chains: ctx.chains.on_file(&history),
        lines,
    })
}

/// What `annotate` reads: the project's version control, its records and the derived indexes.
struct Annotator<'a, V: VersionControl> {
    vcs: &'a V,
    owners: &'a CommitOwners,
    reviews: &'a ReviewIndex,
    chains: &'a ChainIndex,
    rewrites: &'a Rewrites,
}
```

**What each scope costs.**
- **A line or a range** is one blame of the range and one history walk. The history is the expensive call. It runs
  when the reader hovers a line or selects a range, and is cached by commit, path and range.
- **A file** is one blame of the whole file, which gives each line's owner at once, for the gutter. The full history,
  the reviews and the comments of each line are asked for when the reader opens that line.
- **The working copy:** a line not committed yet has no origin. It shows as *not committed*, with the live chains on
  it (`ChainIndex::live`). Its other lines are annotated against `HEAD`, as a live review's are (§4.7).

**The cases that meet here.**
- **Rewritten commits** (C10): a line's history names today's commits, while a round taken before a rebase holds the
  old ones. The indexes are built through the recorded `Rewrite`s: a round's old commit is indexed under its new ID
  too, and so is a chain's anchor. So a line still finds the review and the comments made before its commit was
  rewritten. Its task is found the same way, since a `Rewrite` already moved `CommitOwners`.
- **A commit atm didn't record** (C14): its changes show as `Unknown`, with its author and subject.
- **A line from before atm**, or from before the project's first review: its history ends with no task, shown as
  *before atm*.
- **Another task's line in a reviewed range** (C2): its review lists it under that review, but its owner is the other
  task. The viewer shows both: who wrote it, and which review saw it.

## 5. Two ways of working

### 5.1 The choice

| | One shared branch | A branch per task |
|---|---|---|
| A task's change | its commits among others' | its branch's commits |
| Merging | none: each commit lands on the shared branch | each task branch merged back, with conflicts where tasks overlap |
| Tasks that overlap | work on each other's latest code | need dependencies tracked exactly, or the same change made twice |
| A round's range | holds other tasks' lines, attributed (§4.3) | holds sprint work merged in, attributed the same way |
| Suits | big, overlapping changes; `none`, `async`, `batch` | independent tasks reviewed before they land; `blocker` |

The project sets it beside its workflow: `meta.workflow.branches`, either `shared` (the default, today's way) or `task`.
Any review mode works with either (§11, question 1). Everything in §3 and §4 is the same under both. Only where commits
land differs.

**A branch per task needs a task store that keeps its tasks outside the working copy** (ATM-1132, Hakan, 2026-12-20).
The store says which it can keep (`Store::task_branches`). The JSON store (`.agentic-task-manager/`, committed with
the work) keeps the shared branch only: each task branch would carry statuses of its own, and a claim switching between
them would meet a task file that differs. So `atm project workflow set --branches task` refuses it there, naming why,
and writes nothing. A store kept outside the working copy (sidedb) keeps both. The claim, round and merge wiring waits
for such a store.

### 5.2 With a branch per task

- `atm loop next --claim` creates or switches to `atm/<KEY>`, made from the shared branch, in the agent's worktree.
  `atm vcs commit` commits there.
- **Merged on approval.** Dependents wait for the review either way, so merging earlier buys nothing, and the shared
  branch keeps approved work only. Approval merges the task branch. A conflict is handed back to the agent, who merges
  the shared branch into the task branch and opens a round; that round's lines from the shared branch are other tasks'
  (C9), so it shows only the resolution as this task's.
- **A worktree per agent**, reused across its tasks, so the build cost is paid once. Claims are already shared across a
  clone's worktrees, and the board shows each task from the worktree where it got furthest (T-204). The reviews and the
  round keeps live in the clone's common VCS data, which every worktree sees.

## 6. The cases, and how each is solved

Each case below says what happens and which part of the design answers it.

**C1. One task, alone on its branch (the happy path).** The review opens at baseline `b`. Round 1 is at A2, round 2 at
A3; each stores only that commit. Round 1 shows `b..A2`, every line A's. Round 2 starts where round 1 ended, so it
shows `A2..A3`, what changed since. The whole review shows `b..A3`. A comment made in round 1 is placed in round 2 by
its origin (§4.5).

**C2. Interleaved on a shared branch.** The diagram in §1. Round 1 at A2 shows `b..A2`, which holds X1's lines too.
`attribute()` (§4.3) marks them as X's: annotated, colored or folded away (§8). No commit is picked and no tree is
built. A2's tree is the one shown.

**C3. Working interleaved on one page.** A and X edit the same file on the shared branch, even the same lines:

```mermaid
%%{init: {'gitGraph': {'mainBranchName': 'sprint'}}}%%
gitGraph
  commit id: "b"
  commit id: "A1: page.md lines 10-20" type: HIGHLIGHT
  commit id: "X1: page.md lines 15-30"
  commit id: "A2: page.md lines 40-45" type: HIGHLIGHT
```

Blame at A2 gives lines 10–14 to A1 (A), lines 15–30 to X1 (X) and lines 40–45 to A2 (A). Lines 15–20, which both
changed, are **X's**, because X changed them last. A's version of those lines isn't in any tree. The view shows them as
X's, with "also changed by A in A1", found from the line's history over the range. A comment A's reviewer made on line 17 in an
earlier round is anchored to A1's origin; in A2 that line's origin is X1, so it shows **outdated, changed by X1 (X)**,
with its snippet. That is the honest picture: X rewrote the line under the comment.

**C4. Comments on unchanged lines, and two reviews on the same lines.** A comment on line 3, which nobody changed since
long before `b`, is anchored to that old origin and placed the same way. A's review and X's review may both have chains
on lines 15–20. Each review lists **its own** chains only (§2.3), so neither shows the other's.

**C5. Deleted lines.** A deletion has no line in the head to blame. The reverse blame of `from..to` gives the last commit
that still had each deleted line. The next commit on that path deleted it, and that commit's task owns the deletion.
A chain on a line later deleted still shows in its review, as **on a deleted line**, with its snippet. It is found
from the review's own list, not from the lines.

**C6. Renames.** A path never tracks renames: a `RepoPath` is only a path, and a path is always paired with its commit
as a `FileVersion` (§4.5.1). A round's diff reports a rename as a `FileChange` of kind `Renamed`, from the recipe's
rename detection. `place()` follows the anchor's file into the head with `path_in`, walking the file's history
forward one rename at a time. So a chain follows its file through a rename (the gap CR-443 c7 found), and a path
deleted and added again is another file, whose chains show as outdated, deleted by that commit.

**C7. Binary files.** They are files like the others. A round lists every file its range changes, and the viewer
shows an image old and new side by side. There is nothing to attribute line by line, so the file's owner is the task
of the last commit that changed it in the range.

**C8. Submodules.** A round lists a submodule's own changes under its path (§4.2): added, removed or moved, the net
change from where it pointed at the round's start to where it points at its end. A clone without it checked out
lists the pointer's change and says so. A line inside one is owned by the superproject commit that moved the submodule,
unless atm also records the task's commits in the submodule (`atm vcs commit` run there).

**C9. A branch per task, with the shared branch merged in.**

```mermaid
%%{init: {'gitGraph': {'mainBranchName': 'sprint'}}}%%
gitGraph
  commit id: "b" tag: "baseline"
  branch task-A
  commit id: "A1"
  commit id: "A2" tag: "round 1"
  checkout sprint
  commit id: "X1"
  commit id: "Y1"
  checkout task-A
  merge sprint id: "M"
  commit id: "A3" tag: "round 2"
```

Round 2 shows `A2..A3`, which holds X1's and Y1's lines, brought in by M. Blame gives them to X1 and Y1, which belong
to X and Y, so they show as other tasks' lines, and A3's as A's. No merge base is needed. The whole review, `b..A3`,
tells them apart the same way. A conflict resolution made in M itself is owned by M. M is a merge commit that
atm recorded on A (`atm vcs commit` of the resolution), so it shows as A's.

**C10. Rebases, amends and squashes.** The commits get new IDs, so neither the anchors nor `CommitOwners` match them
any more.
- *Merge* keeps every ID: nothing to do.
- *Rebase or amend:* the range comparison pairs old and new commits, and the anchors and owners move through the
  pairs (§4.6). Commits that weren't rewritten (those already on the target) are still ancestors and need nothing.
- *Squash or split:* the comparison doesn't pair one to one. The task key in the message, then patch identity, map
  what they can. Lines map through the squashed commit's patch.
- *Nothing maps:* the chain is `Lost`, shown outdated with its snippet. It is never dropped.
- `add_round` refuses a head that doesn't descend from the round before until the rewrite is recorded. So
  `atm review round` after a rebase records it first, then adds the round.

**C11. A branch per task merged on approval, with a conflict.** Approval merges `atm/<KEY>` into the shared branch.
On a conflict, nothing is merged. The task goes back to the agent with the conflicting files named. The agent merges
the shared branch in, resolves, commits, and opens a round, which shows the resolution as A's (C9). The reviewer
approves again.

**C12. A live review.** The current working tree against a baseline commit: `HEAD` by default, which the user may
change to any commit (a branch picked is resolved to its commit). Changing it changes what's shown, never the anchors.
It has no task and is never approved; it ends by being closed. A comment on a committed line is anchored by origin. A comment on an
uncommitted line is `Live`: its path, line and the line's content. At `atm vcs commit`, `reanchor_live` (§4.7) gives it
the new commit's origin. A live comment whose line is discarded, never committed, stays in the live review's list,
outdated, with its snippet.

**C13. Commits gone.** A deleted branch or the VCS's garbage collection would drop a round's head. A round keep holds
each head reachable, and is pushed with the review. A clone that hasn't fetched the keeps says so and offers the fetch. If
a commit is gone anyway, the round says which, and its chains show with their snippets.

**C14. A commit atm didn't record.** Made by hand or by another tool, it has no entry in `CommitOwners`. `task_of`
falls back to a task key in its message. With none, its lines are `Unknown(commit)`, shown with the commit's author
and subject, never guessed.

**C15. A commit naming two tasks.** `atm vcs commit` commits for one task, so its commits have one owner. A commit made
by hand whose message names several tasks is owned by all of them, and each one's review shows its lines as its own,
marked as shared.

**C16. Worktrees.** Reviews, round keeps, the cache and `CommitOwners` live in the clone's common data, so any
worktree shows any review the same. A round's head can be on any worktree's branch.

**C17. Old reviews.** Rounds already stored as `.diff` files, and `Commits`, `Working` and `Files` rounds, keep reading
as they are. Their chains keep their old anchors (round, side, lines). New chains on them are anchored by origin where
the round's commits still exist, and by the old way otherwise.

## 7. Storage

- **A review:** its task, its baseline, its rounds' commits and notes, its chains (each with its anchor, the round it was made in
  and its snippet; their drafts among their comments, §3) and its decisions. In the review folder (`review.md`, `comments.md`, `rounds/N.json`) or in sidedb
  (ADR-017): the same data, without `rounds/N.diff`.
- **A round** is `rounds/N.json`: `{ "commit": "<sha>", "note": "<Markdown>", "version": 1 }`, the note as
  ATM-1115 keeps it today (round 1's is the review's description). Nothing about its diff: where it starts comes from
  the round before or the baseline, and the diff options are the view's (the project's defaults, changed by the reader),
  part of the recipe a view derives and of the cache key, never of the round.
- **The diffs, blames and attributions** are cached in the clone's VCS folder (`atm/cache/` in it), keyed by recipe
  (and by commit and path for a blame). Deleting the cache costs only time.
- **A round keep** for each round's head: a name of atm's the VCS keeps the commit under, outside the branches, so CI
  and branch rules ignore it. It is pushed with the review.
- **`CommitOwners`** is the task's recorded commits, as today (`commit` and the commits list on the task). It is moved
  by a Rewrite (§4.6).
- **The Rewrites** atm recorded, beside the reviews (`.agentic-task-manager/rewrites/`, or sidedb's, ADR-017), one
  file each keyed by its old and new heads. They are committed and pushed like the reviews, so another clone applies
  the same pairs rather than guessing again, and a hook's exact pairs reach everyone.
- **Security** (`docs/security-architecture.md`): the round keeps are pushed and fetched like the review. Commit IDs
  read from a review file are checked as full object IDs before they reach the VCS, as `RoundKind::check` does today
  (ATM-659), and so are a Rewrite file's. A Rewrite is a new task-folder file, so its task updates the security
  document. A snippet is review text: data, shown, never run.

### 7.1 In git

git is the only `VersionControl` today (atm-vcs). The operations this document names are, in it:

| The VCS's | In git |
|---|---|
| blame of a range | `git blame from..to -- <path>` (`-M -C` as the recipe's rename detection says) |
| reverse blame | `git blame --reverse from..to -- <path>` |
| a line's history | `git log -L <line>,<line>:<path> from..to` (a range: `-L <first>,<last>:<path>`) |
| a file's history | `git log --follow -- <path>` |
| the commits of a range | `git rev-list from..to` |
| range comparison | atm's own pairing over the two ranges' commits (`git log`) and their patch IDs: the same patch ID is the same commit (changed when its message differs), then the same subject is the same commit, changed; the rest dropped or added (ATM-1071: `git range-diff` marks a commit changed when only its hunk header's function moved, and pairs an amended commit or not by patch sizes and `--creation-factor`, too loose to follow a comment by) |
| patch identity | `git log -p` fed to `git patch-id --stable` |
| a round keep | `refs/atm/rounds/<CR>/<N>`, outside `refs/heads/` (Gerrit's `refs/changes/…`) |
| the clone's VCS folder | the common git directory: `.git/atm/cache/` |
| garbage collection | `git gc` |
| a rewrite hook | the `post-rewrite` hook, called after `git rebase` and `git commit --amend` with old → new IDs; set per clone, on request (§4.6) |
| the fork point of a rewrite | `git merge-base <old commit> <new head>` |

The diagrams in this document are Mermaid's `gitGraph`: that is the diagram's name in Mermaid, not a choice of VCS.

## 8. The UI

The screens are designed in [the review page design](../review-page-design.md), one design for the whole page
(ATM-1146): the page and its files (§3 there), the threads and where each stands (§5), line annotations (§6), live
reviews (§9), and settings and the project (§10). This ADR decides the model they show; that document can change
without a new ADR.

## 9. Consequences

- **What goes:** picking commits by message for new rounds (`as_increment()`), rebuilding trees
  (`own_commits_applied()`, `with_binaries`), the `Commits`, `Working` and `Files` round kinds for new rounds, and
  `rounds/N.diff`. About 41 MB of stored diffs stop growing.
- **What comes:** blame, reverse blame, a line's history and range comparison through the `VersionControl` trait
  (atm-vcs). The cache in the clone's VCS folder, the round keeps, and recorded Rewrites that move owners and anchors
  together.
- **Cost:** a blame per changed file per view, cached by recipe. Blame is the expensive call. The warm-cache budget is
  ATM-1071's: as fast as today on the largest rounds here (about 290 KB).
- **Honesty over completeness:** a line changed by two tasks shows as the last one's (C3). "A's change alone" isn't
  shown, because it never existed as a tree.
- **Comments survive** every rewrite atm can see, and are shown with their snippets when it can't map them.
- **Both ways of working** are first-class. ADR-014's warning about ranges on a shared branch is withdrawn.
- **Old reviews** read as they are. There is no migration.

## 10. Alternatives considered

- **Keep building trees, picking by atm's records** (ATM-1071's first draft). Rejected: picking better leaves every
  rebuilding problem in place (§1).
- **Require a branch per task** (CR-453 round 1). Rejected: overlapping work pays in merges and dependency tracking
  (CR-453 c3). It stays available as a choice (§5).
- **A round's base as the merge base with the target**, GitHub's three-dot diff. It handles a branch with the target
  merged in, but not interleaved work on one branch. Attribution handles both (C2, C9).
- **Gerrit's rebase edits** (diffing two patch sets' parents too). It answers a rebase between patch sets, but it
  needs a patch set to be one commit. Attribution with the range comparison covers rebases without that.
- **Anchoring by round and line** (today). Rejected: the line number moves with every commit above it, and is only
  meaningful in one round of one review.

## 11. Plan and decisions

**Tasks**, all in the sprint *Code Reviews That Work* (CR-453 c27), in this order:
1. **ATM-1071, narrowed:** a round as one commit, each starting where the one before ended (the baseline for round
   1), recipes derived by the views instead of `.diff` files, the
   round keeps, the cache, `--file` as a view, old reviews read as they are, and blame and reverse blame
   in atm-vcs.
2. **Lines attributed to tasks:** `attribute()` (§4.3), cached, with deleted lines and the lines' history; the review
   page's file tree toggle (this review, or everything in the range) and its optional coloring of this review's lines
   (UI §1); `atm review show` too.
3. **Comments anchored by blame origin:** the anchor (§4.4), each review's own list, `place()` (§4.5), the comment
   states (UI §2), and live comments re-anchored at `atm vcs commit` (§4.7, UI §3). Drafts move into the review as
   comments in the `Draft` state (§3), and `CodeReview::approval` (§4.1) replaces ATM-1135's joined rule.
4. **Rewritten history:** the `Rewrite` (§4.6), recorded and applied, built by `rewrite_map` through the range
   comparison, the task key and patch identity at `atm review round` after a rebase, and from the rewrite hook, which
   `atm db init` installs and `atm doctor` warns about when missing (§4.6).
5. **A branch per task, as a project's choice:** the setting (§5.1, UI §4), the loop's branch, merge on approval and
   its conflict round (§5.2). The skills and `docs/agent/` say so, and the agent sandbox runs.
6. **Line annotations and `atm code annotate`:** `ReviewIndex`, `ChainIndex` and `annotate()` (§4.8), a route for a
   line, a range and a file, the review page's Annotations toggle with its per-line CR, Task and Comment buttons and
   popups (UI §1), and the command agents use. After 2 and 3, which it reads.
   The route and the command are new entry points, so the security document is updated with them; the skills say when
   an agent asks before changing a line, and the agent sandbox runs.

**Decisions** (CR-453 c25 to c28):
1. **The branches setting:** `meta.workflow.branches`, `shared` (the default) or `task`, with any review mode.
2. **The rewrite hook:** installed by `atm db init` in every clone, into the hooks the clone uses, an existing hook kept;
   `atm doctor` warns when it is missing (§4.6).
3. **The split:** all six tasks in this sprint.
4. **Code annotation for agents:** yes. `atm code annotate <path>[:<first>-<last>] [--at <commit>] [--json]` prints
   the same answer as the review page's annotations, so an agent sees a line's tasks, reviews and comments before it
   decides to change it. The skills point to it.
5. **The review page stays simple** (CR-453 d47): files, diff and comments; annotations only when toggled on.
6. **A live review** (CR-453 d30 to d45) is the current working tree against a baseline commit, with no task and no
   approval, and ends by being closed ([live reviews](../live-reviews-design.md)).
7. **The repository view** (a file browser beside the tasks, CR-453 d49) is not part of this redesign: a backlog task.
8. **The model is tested in and out by unit tests** (Hakan, 2026-12-19): below.

### 11.1 Testing the model

The model of §3 and the code of §4 are built and tested **first**, before any store, route or page uses them. Each task
above starts with its part of the model and its unit tests, and only then wires it in.

- **A layer with no I/O.** Every abstraction of §3 and every function of §4 takes what it works on (a
  `VersionControl`, the `CommitOwners`, the review, the recorded rewrites, a clock) and returns its answer. None of
  them starts git, reads a file, asks the clock or touches the UI itself, so all of it runs in a unit test.
- **No git, no UI, no files, everything faked.**
  - The VCS is atm-vcs's `FakeRepository`: an in-memory repository answering as git would. ATM-1071 teaches it blame,
    reverse blame, a line's history, range comparison and submodule pointers, answered from the commits it holds.
  - mockall's `MockVersionControl` stands in where a test needs a call's exact arguments, or a failure: a commit gone,
    a timeout, a refusal.
  - Time is `FixedClock`; owners, reviews, chains and rewrites are held in memory.
  - That the fake answers as git does is atm-vcs's own integration tests' job, run on throwaway repositories. They are
    the only tests of this redesign that start git.
- **100% of the model's lines** (the crates' floors are already 100%, `tests/coverage/floors.json`), and none of its
  files is an adapter. The number is the guardrail. **What is tested is every case:** the happy path, each refusal,
  each class of input (empty, one, many; at and past each limit) and each pair of cases that meet. Cases sharing one
  rule are a table of cases in a single test, each named after its §6 case where it has one.
- **Each task's review lists its cases**, a line per case, so the reviewer checks the cases, not the coverage figure.

The cases, at the least:

| Abstraction | Cases |
|---|---|
| `RoundNumber`, `CodeReview`, `Round` (§4.1) | the first round from the baseline; the next from the round before; a commit that isn't a descendant of the round's start refused; a round at its start's own commit (nothing in it) refused, for round 1 (the baseline) and later ones; `start_of` for round 1, round n, and a round the review hasn't; a note empty, long, Markdown kept as written; `RoundNumber` zero unrepresentable |
| `CommentState`, `CodeReview::approval` (§4.1) | no chains; all resolved; one open, published; one open, begun by the reader's draft; one begun by another person's draft (not seen, not counted); a resolved chain with a draft reply; a draft published, then counted as any comment; every open chain named in the refusal |
| `DiffRecipe`: `recipe`, `span`, `whole` | the same inputs giving the same recipe, every time; each option changing it; the recipe version changing the cache key; `span(n, n)`, `span(n, m)` with n < m, and n > m refused; `whole()` with one round and many |
| Submodule pointers (§4.2) | added, removed, moved, unchanged; moved twice in one range, owned by the last commit to move it; a submodule inside a renamed folder; a commit in it the clone hasn't |
| `attribute()`, `LineOwner`, `Owner` (§4.3) | C1 to C3, C9, C14; lines deleted (reverse blame) and added; a file added, deleted, emptied; a binary file; a line changed by two tasks, owned by the last; a commit atm never recorded (`Unknown`); a line from before atm |
| `FileVersion`, `RepoPath`, `FileChange`, `FileHistory`, `path_in`, `FileFate` (§4.5.1) | each `ChangeKind`; a rename with and without changes; at the similarity limit and just under; renamed twice; renamed then deleted; deleted then added again at the same path; copied; two files swapping names |
| `Anchor`, `anchor_at`, `Snippet` (§4.4) | each variant (`Line`, `Live`, `File`, `Review`); a range at the file's first and last lines; one line and many; a range spanning lines of two commits; a line not committed (`Live`); a selection outside the file refused |
| `place()` (§4.5) | C4 to C6, C10 to C13; on its line; moved by lines above it; outdated, naming the commit and task; on a deleted line; in a renamed file; lost after a rewrite, its snippet kept; every round and span it is asked in |
| `Rewrite`, `CommitPair`, `rewrite_map`, `apply` (§4.6) | C15 to C17; an amend; a rebase that reorders; a squash of many into one; a commit dropped (lost); matched by range comparison, by task key, by patch identity, and by none; two candidates for one commit; applied twice the same as once; the hook's map and the comparison's agreeing and disagreeing |
| `LiveReview`, `reanchor_live` (§4.7) | the baseline changed, anchors untouched; a live line committed whole, in part, and discarded; a commit holding lines of two live chains |
| `ReviewIndex`, `ChainIndex`, `annotate`, `LineAnnotation` (§4.8) | a line, a range, a whole file; at a commit and in the working copy; through a rename and a rewrite; a line with no task; one commit in many reviews; a chain on an earlier version (`Earlier`) and on the current one |
| The branches setting (§5.1) | absent (shared, the default); `shared`; `task`; malformed (read as absent; `atm doctor` says so) |

**The sprint's other tasks this changes:**
- **ATM-628** (the live review flow): settled differently on CR-453 (d36 to d45). A live review has no task and no
  approval, and ends by being closed ([live reviews](../live-reviews-design.md) §4, §5), so tying one to a task and
  approving it go. What is left of it is saving a live view once commented on, and the build of the updated design.
- **ATM-1127** (drafts stranded by one refusal): with anchors by origin, a draft on any line the page shows is taken.
- **ATM-1135** (approval refused while a comment or a draft is open): once a draft is a comment in the review (§3),
  `CodeReview::approval` (§4.1) is the rule, and what ATM-1135 joins in today goes: the drafts read from the state
  folder beside the review, and the rule restated in the e2e fixture (CR-467 c3 to c11). Task 3 (comments anchored by
  blame origin) moves the drafts into the review.
- **ATM-980** (a draft survives updates): a draft is placed as a comment is, by its line's blame origin (§4.4), so a
  new round moves it with its line.
- **ATM-1020 and ATM-1111** (commenting on any file the page shows): with anchors by origin, a comment is taken on any
  line of any file the page shows, in any round or span; the refusal "isn't one of the round's files" goes.
- **ATM-913** (a simpler review page): the UI document builds on its design.
- **ATM-1076** (ADR-017): its §2, review rounds as recipes, is amended here; ADR-017 says so.
