# Design: a task store on its own git ref (ATM-1061)

- **Status:** draft for review with Hakan, 2026-12-15
- **From:** ATM-IN-56. A second task store, kept in git but never in the working tree. If it works well, it becomes
  the default for new projects.
- **Builds on:** [ADR-013](adr/ADR-013-stores-addresses-and-config.md), where a project is its parts, opened by its
  scheme from its `ProjectConfig`, and the store is one of them. This is a design inside that architecture, not a new
  decision about it. [ADR-012](adr/ADR-012-atm-changes-for-multi-user-workflows.md) §5–6 covers sync, its merge
  rules and the signal ref. [ADR-009](adr/ADR-009-task-keys-plain-from-creation.md) covers numbers that clash in a merge.

## 1. Summary

The project's task data (tasks, sprints, releases, meta and vocabularies, the archive, the inbox) lives as a tree of
small JSON files on one git ref, `refs/atm/data` by default. Nothing about it is in the working tree or the index.

- **Reads:** atm reads the data from the ref's commit.
- **Writes:** a change writes new blobs and trees, and a commit whose parent is the old one. The ref moves only if
  it still points at what was read (a compare-and-set).
- **Sharing:** the ref is pushed and fetched on its own. Two replicas that both moved it are merged by atm, task by
  task, with the merge rules atm already has, into a merge commit.

What it changes for users:
- The task file leaves the code's commits, pull requests and merges.
- A status change is the same in every branch and worktree at once.
- Sharing it with others is a push of one ref: no branch, no PR and no CI run.

What it costs:
- The record no longer travels with the work (ADR-012 §5.2's first channel).
- A remote has to accept the ref.
- About a dozen places in atm assume a `tasks.json` file. §7 lists them, which was this task's other purpose: the
  first real test of ADR-013's claim that a store is pluggable.

```mermaid
flowchart LR
  subgraph clone["A clone (every worktree shares its refs)"]
    WT1[worktree: main] --- R[(refs/atm/data)]
    WT2[worktree: feature] --- R
    C[(common dir: claims, lock)]
  end
  R -- "git push origin refs/atm/data" --> O[(origin: refs/atm/data)]
  O -- "git fetch into refs/atm/remotes/origin/data" --> M{atm merges task by task}
  M --> R
```

## 2. The store

### 2.1 Its scheme and config

It is a second `StoreKind`, `git-ref`, next to `json-git`, named in the project's config file
(`.agentic-task-manager/config`, ADR-013 §5):

```
store = git-ref
store.ref = refs/atm/data          # optional; the default
store.remote = origin              # optional; the remote it syncs with, else the branch's upstream remote
vcs = git
reviews = folder
```

- **The project's folder stays.** `.agentic-task-manager/` still holds the `config`, the reviews folder, the README
  and the logo. Finding a project (walking up to that folder, a linked worktree's main copy) works as it does now, and
  `folder_config` reads `store = git-ref` before anything is opened.
- **No working-tree files for tasks:** no `tasks.json`, `tasks-archive.json`, `inbox.json` or `inbox-archive.json`,
  and no `.gitattributes` merge entries for them.

### 2.2 Which ref

Recommended: **`refs/atm/data`, a ref outside `refs/heads/`**, configurable.

| | A custom ref (`refs/atm/data`) | A branch (`refs/heads/atm-data`) |
|---|---|---|
| CI | not run; workflows trigger on branches and tags | runs on every push, here (ADR-015) and wherever CI runs on every branch, unless every workflow excludes it |
| Pull requests and protection rules | none apply | branch rules with wildcards (`*`) apply; a PR could be opened against it by mistake |
| Fetched by a plain `git fetch` | no: atm fetches it explicitly (§3.1) | yes |
| Seen on GitHub | no | yes: the JSON can be read in the browser |
| Hosts that refuse it | some (Gerrit-style hosts restrict `refs/*`; ADR-012 met the same for `refs/atm/people/*`) | none |
| Protecting it from a force-push | not with GitHub's rulesets, which target branches and tags | a ruleset can |

ADR-012 already chose `refs/atm/people/*` for its signal, for the first two rows. The ref store follows it, and
`store.ref` lets a project pick a branch when its host refuses custom refs.

### 2.3 Reading

- **One snapshot per command,** as today. atm resolves the ref once (`git rev-parse refs/atm/data`), and everything
  the command reads comes from that commit's tree.
- **The tree is read in one process,** `git cat-file --batch`: the meta, then every task file, or only what's asked
  for. A command that needs one task reads one blob.
- **atm runs git as a process everywhere** (atm-fs's `Git`), and has no git library. The ref store does the same, so
  it adds no dependency and works with the user's git and its config. If the process cost shows on Windows, gix (a
  git implementation in Rust) can take over reading and writing behind the same store, measured first (§8, open
  question 4).

### 2.4 Writing

A change runs as `Store::change` does now:

1. Take the clone's **data lock**, a lock file in git's common dir (`.git/atm/data.lock`, beside the claims store), so
   the clone's processes write one at a time, as the task folder's lock does today.
2. Read the ref under the lock. If it moved since the command's snapshot, read again.
3. Run the change (atm-lib's rules, on `ChangeData`, unchanged).
4. Write only what changed:
   - one blob per changed file (`git hash-object -w --stdin`, batched);
   - the changed trees (`git mktree`);
   - one commit with the old commit as its parent (`git commit-tree`). Its message says what the command was
     (`atm task state ATM-12 done`) and who ran it (§2.6).
5. Move the ref only if it still points at the old commit: `git update-ref refs/atm/data <new> <old>`. git does this
   atomically. If it fails (a process that didn't take the lock, or a writer from another clone through a shared
   folder), atm reads the ref again and reruns the change, at most three times, then fails saying why.
6. Release the lock.

That's four or five git processes per write, against one file write today. A change that changes nothing writes
nothing, as now: no commit and no ref move.

**A commit makes the whole change atomic.** Today's ordering rules (DM-5.2: the archive is written before
`tasks.json`, the inbox's archive before the inbox, so a crash leaves a task in both and never in neither) aren't
needed. Archiving moves files between two folders of one tree in one commit. `ChangeData`'s `archive_first` flags
stay for the JSON store and are ignored here.

### 2.5 The format: a tree of JSON files

```
refs/atm/data
└── tree
    ├── meta.json               the project's meta: id, key, vocabularies, workflow, components, …
    ├── sprints.json            the sprints, in order
    ├── releases.json           the releases
    ├── order.json              the working tasks' order (§2.5.1)
    ├── tasks/<uuid>.json       one file per working task
    ├── archive/<uuid>.json     one file per archived task
    ├── inbox/<n>.json          one file per open inbox item, plus inbox/meta.json (its next number)
    └── inbox-archive/<n>.json
```

- **Each file is what `tasks.json` holds for that part today**, serialized as atm serializes it (`to_json`). The
  record atm-lib works on (`ProjectRecord`) is assembled from the tree and split back into it. The model, the schemas
  and atm-lib's rules don't change.
- **Why files and not one document:**
  - git compares trees file by file, so two replicas that changed different tasks never conflict, and atm only has to
    merge a task both changed;
  - `git log -p refs/atm/data -- tasks/<uuid>.json` is a task's whole history, and
    `git show refs/atm/data:tasks/<uuid>.json` reads it without atm;
  - a change that touches one task writes one blob, not a 2 MB file. On 10,000 tasks that's ATM-986's 200 ms
    serialize-and-write, gone.
- **Reading everything is the cost:** 10,000 small blobs through one `cat-file --batch`. It has to be measured
  against today's one parse (`cargo make bench` gets a git-ref case). The archive keeps working tasks few, as it does
  now.

#### 2.5.1 Order

`tasks.json` is a list, and its order is the "working tasks, in their order" that `Store::list_tasks` promises. Files
have no order, so `order.json` lists the working tasks' UUIDs. Two replicas that both added tasks both appended to
it: the merge takes the base's order, then each side's new UUIDs by their `created_at` (§3.2). A UUID in `order.json`
with no file, or a file not in it, is repaired on the next write, with the task kept and placed by `created_at`.

#### 2.5.2 Loro, weighed

Loro is a CRDT library in Rust: crate `loro`, 1.x (1.21.1 on docs.rs), MIT. It has maps, lists, movable lists, text,
trees and counters, and concurrent edits merge by design. Its map is last-writer-wins: concurrent changes to one key
are put in a total order by Lamport clock and peer ID. Documents are exported as a snapshot, a shallow snapshot
(history before a version dropped, "like a shallow clone") or updates, and `get_deep_value` gives a JSON view of the
current state. (From docs.rs and its README; loro.dev itself refused the fetch, so its pages on shallow snapshots and
on map conflicts are unread.)

| | A tree of JSON files (recommended) | A Loro document in the tree |
|---|---|---|
| Two replicas both changed one task | atm's merge rules (ADR-012 §6): fields merge, rules resolve, a person decides the rest, nothing silently lost | merged by the CRDT: the same field changed on both sides keeps one value, by clock and peer ID. ADR-012's "needs a person" class has nowhere to come from without reading Loro's history |
| Two people editing one description | a conflict for a person (ADR-012 §6) | merged character by character: Loro's real strength |
| `git log`, `git diff`, `git show` | readable, per task | one binary file changes every time; atm has to decode it |
| Debugging and recovery | any text tool; a bad file is fixed by hand | atm only; a corrupt document needs Loro to read it |
| Size over time | git's own deltas, per file | the document carries its history; it needs shallow snapshots, which drop the history git would keep anyway |
| Format stability | ours | the crate's encoding; the pages read don't state a compatibility promise |
| A new dependency | none | `loro` and its dependencies, through `cargo deny` |

So: JSON files now. The merge happens in atm with the rules atm already has, and everything stays readable. Loro is
worth coming back to for one field, a task's description edited by two people at once, if that turns out to happen.
It could be held as a Loro text inside the task's JSON, without the rest moving.

### 2.6 Who wrote a commit

A data commit's author is the person atm runs for (ADR-012 §4: `git config user.name` and `user.email`), and its
message names the agent session (`claude:04883633`), as `updated_by` does now. Its date is the clock atm runs on.
That makes `git log refs/atm/data` an audit trail of every change, with nothing extra kept.

The commit message carries the command, never task text. Task text is anyone's who can write the ref (§5), and a
message is shown by `git log`.

## 3. Several people, several machines

### 3.1 Pushing and fetching

- **Fetch:** `git fetch <remote> +refs/atm/data:refs/atm/remotes/<remote>/data`. The remote's ref is copied beside
  the local one and never over it.
- **Push:** `git push <remote> refs/atm/data:refs/atm/data`, never forced. A rejection means the remote moved:
  fetch, merge (§3.2), push again, at most three times.
- **When:** ADR-012 §5.4's table already says when the record is pulled and pushed, by who could collide. Planning
  pulls first and pushes at once; a start on a shared task pulls first; finishing pushes. With the record on its own
  ref, every row can push the record itself. The signal (`refs/atm/people/*`) exists because the record could only
  travel with a branch, so it's no longer needed: the data ref, pushed on start, is the signal (§8, open question 2).
- **Behind ADR-012's `Sync` trait** (§5.3: `status`, `pull`, `push`), implemented by this store. `atm sync` (status,
  pull, push) is the one command the skills name, for both stores (§6).
- **Offline:** everything works on the local ref. Push and fetch are skipped with a warning, and the next sync merges.

### 3.2 Merging

When both refs moved since their merge base, atm (never git's merge machinery) merges the trees:

1. **Per file, three ways** (base, ours, theirs), with the file's rule:
   - a task changed on one side only takes that side;
   - a task changed on both sides is merged field by field, with atm's rules. Today's merge driver has them
     (`jsongit::merge`), and ADR-012 §6 sorts them into merges, resolved by a rule, and needs a person (kept beside,
     as `conflicts`);
   - a task added on both sides with the same number is renumbered on the side that isn't the remote's (ADR-009).
     Today's driver asks the base branch which side was there first; here it is the remote's ref;
   - an archived-and-changed task keeps the change, in the archive;
   - the inbox, item by item, as `inbox_merge` does;
   - `meta.json`, `sprints.json` and `releases.json`, by their entries, as the driver does now.
2. **One merge commit** with both parents, written under the data lock and moved by compare-and-set as in §2.4.

**Why this could work better than a file in the branch:**
- **No merge driver to register.** Today a clone that never ran `atm db init` (a fresh CI checkout, a colleague's
  first clone) has no `merge.atm` config, and git writes conflict markers into `tasks.json`. Here, atm itself does the
  merge, always.
- **No branch merge to wait for.** The record merges when it syncs, not when someone merges a PR days later.
- **A conflict is per task, with the task's history beside it,** not a 2 MB file.
- **No dirty tree:** pulls, rebases and checkouts are never blocked by a task file atm just changed. Today `atm vcs
  commit` records a commit's SHA after the commit, so `tasks.json` is dirty until the next one.

### 3.3 Branches and worktrees

Every worktree of a clone shares its refs, so **all worktrees see one task state**:

- The board's per-worktree view (T-179: each task shown from the worktree where it got furthest) and the coordination
  records shared across worktrees (completed, waiting, resolved) have nothing to reconcile. `Store::copy_tasks` and
  `copy_store` return nothing for this store, as their documentation already allows.
- **A task's status no longer follows its branch.** Done on a feature branch is done everywhere at once, even if the
  branch is never merged. That is ADR-012 §5.2's first channel given up. The PR records (`atm vcs pushed`, a merged
  PR completing a release, SR-3.7) still say when the work reached the base branch, and the release's "done" can go
  by those rather than by the status (§8, open question 1).

### 3.4 Coordination stays where it is

Claims, leases and the current task stay in the clone's common dir, through today's claims store (ADR-013 §4's local
tier). It isn't task data, and a lease renewed every few minutes doesn't belong in git history. Its record of what
other worktrees have done isn't needed any more (§3.3), and drops out as that code moves behind the JSON store.

## 4. Migration

- **To the ref:** `atm db convert --to git-ref`. Under both locks, it reads the JSON store and writes the tree as the
  ref's first commit (the message names the commit it came from). It sets `store = git-ref` in the config, removes
  the four task files from the index and the tree (`git rm`), removes their merge entries from `.gitattributes`, and
  commits that (`chore: tasks move to refs/atm/data`). Then it pushes the ref, and says the commit is for the user to
  push.
  - Another clone still on `json-git` pulls that commit and finds `store = git-ref` and no task file. atm then fetches
    the ref and goes on, saying once that the project moved.
  - Changes a clone made to its `tasks.json` and never pushed are merged in once: atm reads the file at its last
    commit before the move as the base, and the local file as "ours".
- **Back:** `atm db convert --to json-git` writes the ref's tree as the four files, restores `store` and the merge
  entries, and commits. The ref stays on the remote until someone deletes it, so going back loses nothing.
- **A new project:** `atm db init` writes the first commit of the ref when the config says `git-ref`.
- **`atm db migrate`'s old moves** (a `docs/tasks.json` into the folder, phases to sprints, keys) stay the JSON
  store's. `convert` refuses a project that needs them, and says to run `atm db migrate` first.

## 5. Security

`docs/security-architecture.md` gets the ref:

- **A new place task data comes from:** the remote's ref, written by anyone with push rights. That is the same trust
  as `tasks.json` arriving through a merge today ("task text is data, not commands"; the skills' rules don't change),
  but now without a PR anyone reviews. The threat model's row for the task file covers it.
- **A force-pushed or deleted remote ref** (custom refs can't be protected on GitHub, §2.2): atm never takes a
  remote ref that isn't a descendant of what it last merged. It merges, says the remote's history was rewritten, and
  pushes the merge, so a rewritten ref is repaired by the next replica that syncs. A deleted one is pushed back.
- **The commit message carries no task text** (§2.6).
- **No merge driver, and no `.gitattributes` entry** for the task files, so one less piece of git config atm writes
  into a clone.
- **CI:** the ref triggers nothing. `ci.yml`'s exception for pushes that change only `.agentic-task-manager/` stays
  for the reviews.

## 6. What changes for users and agents

| Today (`json-git`) | With `git-ref` |
|---|---|
| `tasks.json` changes in every task's commit and every PR's diff | nothing of tasks in commits or PRs |
| `atm vcs commit` adds `tasks.json` and the inbox to the commit | it commits the named files only, and records the commit on the task on the ref at once |
| a status follows its branch until merged | one status in every branch and worktree |
| the skills commit `tasks.json` (`git commit -- .agentic-task-manager/tasks.json`) after planning, triage, closing a sprint, and around each task on a shared branch | the skills run `atm sync push`, whatever the store; the JSON store implements it as that commit and a push |
| a shared branch pulls and pushes the branch around every task (`docs/agent/shared.md`) | `atm sync` pulls and pushes the ref; the branch is the work's alone |
| archiving rewrites two big files | it moves files in one commit |
| the dashboard's worktree view shows each worktree's copy | the view lists worktrees without task differences |
| a task's history: its notes and timestamps | the same, and the data ref's log for every change, by whom |

The words "tasks.json" in atm's output, the dashboard and the skills become the store's own name for its data (the
store says it: "tasks.json", "refs/atm/data"), or "the task data" where it doesn't matter which.

## 7. Where atm is wired to the JSON store

This was the other half of the task. Every place outside the JSON store's own module that assumes task files,
grouped by what each needs.

### 7.1 Already pluggable

- `atm_db::Store`, `StoreKind`, `open_store` and `folder_config`: a new kind is a new arm.
- The model, the vocabularies, the change rules (`ChangeData` and atm-lib's rules), the timeline (built from the
  tasks' own timestamps, not git), the REST routes and the app's commands: they all read through the store.
- `MemoryStore`, so every front end's tests already run on a store that isn't JSON in git.

### 7.2 The `Store` trait, where it says files

| Method | Assumes | Becomes |
|---|---|---|
| `sizes()` | `(tasks.json bytes, archive bytes)` for the archive hint | the data's size, however the store counts it (the sum of its blobs) |
| `stamp()` | a revision per file, `copies` per worktree, `.git/HEAD` | the ref's tree IDs per part (`tasks/`, `archive/`, the inbox): exact and cheap, so `ETag`s move only with their part |
| `subscribe()` | a watcher on the task folders | a watcher on the ref (its loose ref file and `packed-refs` in the common dir) |
| `working_copies()` | listed by the store | a working copy is version control's (ADR-013 §1), and the review store uses the list too: it moves to the project's VCS; the store keeps `copy_tasks` and `copy_store` for its per-copy data |
| `read_coordination()` | the claims store, inside the JSON store's module | the claims store moves out (§7.3), and every store uses it until ADR-013's `CoordinationService` takes over |
| `raw()` | "the task document" as one JSON value | assembled from the tree, for `atm doctor` |

### 7.3 atm-lib reaching into `atm_db::jsongit`

Eleven atm-lib files call into the JSON store's module directly. Three kinds:

| What | Where | Becomes |
|---|---|---|
| **The project folder**, not task data: finding the root and the main worktree, the README, the logo, legacy files, the reviews' merge driver | `actor.rs`, `project/folder.rs`, `workspaces/membership.rs`, `settings/logo.rs`, `check.rs` (README warning), `maintenance.rs`, `reviews/commands.rs` | its own atm-db module (`project_folder`), shared by both stores; the reviews still need git's merge driver for their files in the tree |
| **Rules over the model**, kept there for history: the suggested key, phases to sprints, keys migration, the merge's kind rank and field rules, the inbox merge | `settings/init.rs`, `sprints/views.rs`, `worktrees.rs`, `maintenance.rs` | atm-lib's (or atm-common's), on `ProjectRecord`, as ADR-012 §5.3 already says of the merge rules; both stores' merges call them |
| **Truly the JSON store's:** the task folder's lock (`_lock-test`), the merge driver entry point (`atm db merge-driver`), registering it, the old moves (`migrate`) | `maintenance.rs` | behind the store: a `Store::set_up()` that does and says what the store needs (`atm db init` and `migrate` call it), and the merge-driver command refuses a project not on `json-git` |

### 7.4 atm-lib naming the files

| Where | Assumes | Becomes |
|---|---|---|
| `code/commit.rs` (`atm vcs commit`) | adds `tasks.json` and the inbox files to every commit | asks the store which of its files travel with a code commit: the JSON store's three, none for the ref |
| `review_keys.rs` (which task a moved key meant, ADR-009) | reads `tasks.json` at a round's commit | `Store::record_at(time)`: the JSON store reads its file at a commit, the ref store the ref's last commit before the round |
| `maintenance.rs` (`tasks_on_base_branch`) | reads `tasks.json` and the archive on `origin/<base>` to renumber clashes | the ref store's merge asks its remote ref (§3.2); stays the JSON driver's |
| `review_listen/watch.rs` and `work.rs` | watches `tasks.json` and diffs the task folder in code commits to see what an agent took or finished | `Store::subscribe`, and a store question: "which tasks changed between these two stamps" |
| `workspaces/membership.rs` | a project exists when `tasks.json` is a file | `folder_config` and `Store::exists()` |

### 7.5 Below atm-lib

- **atm-vcs** (`commit.rs`, `files.rs` and the fake): the task folder is never committed with `--dir`, and is left out
  of file listings. That stays, since the reviews and the config live there. Only the message's "tasks.json goes
  with every commit" becomes the store's.
- **atm-review** (`rounds.rs`): rounds leave the task folder out of their diffs. That stays, for the same reason.

### 7.6 Front ends and words

- **The CLI:** `atm db` (`init`, `migrate`, `archive`, `unarchive`, `merge-driver`), `atm check`, `atm vcs commit`
  and `atm task --derived` name `tasks.json` in their help and output. These become the store's name for its data.
- **The dashboard:** seven user-facing strings name `tasks.json` (the refresh menu, the header, the load error,
  settings, the footer's archive notice, a missing project's note and card). They take the store's name from the API.
  The worktree view (`worktrees.ts`) assumes each worktree has a copy.
- **The skills and `docs/agent/`:** seven skills and `shared.md` tell agents to commit `tasks.json`. They become
  `atm sync push` (§6). Changing them needs the agent sandbox run before the release PR (AGENTS.md, Security).

### 7.7 What this says about ADR-013

The architecture held where it was built: the store trait, the config's `store` key and the memory store mean
**nothing above atm-lib changes** for a second store, apart from words. What leaks is inside atm-lib:
- convenience calls into `jsongit` for things that were never task data (the project folder) or are model rules;
- three operations the trait doesn't have yet: which files travel with a commit, the record at a past time, and what
  changed between two stamps;
- `working_copies` on the store rather than on version control.

None of them needs a new decision. Fixing them is §9's first task, and it makes the JSON store cleaner even if the ref
store is never built.

## 8. Open questions for review

1. **Status and branches (§3.3):** is "done everywhere at once" what you want, with merged PRs telling when work
   reached the base branch? Or should a task finished on an unmerged branch read as *done on `<branch>`* until the
   branch merges (a field the ref store records with the status)?
2. **The signal ref (ADR-012 §5.2):** retire it for projects on `git-ref`, since the data ref pushed on every start
   does its job? I'd say yes.
3. **The ref:** `refs/atm/data`, or a branch by default for the hosts that refuse custom refs?
4. **Process cost:** four or five git processes per write is perhaps 150 ms on Windows, against one file write today.
   Accept it, measured (`cargo make bench` with a git-ref case), or plan gix from the start?
5. **The default (§10):** what has to be true before new projects get `git-ref`?

## 9. Implementation tasks

Proposed, in order, each green on its own. They go into the backlog through `/atm-create-tasks` once this design is
approved:

1. **The JSON store's leaks closed** (§7.2–7.4): the project folder out of `jsongit`, the model rules into atm-lib,
   the trait's three new operations, `working_copies` to version control, `Store::set_up`. No behavior changes; the
   JSON store keeps every test.
2. **The words:** the store names its data, for the CLI's output, the dashboard's strings and the API's project list.
3. **`git-ref`, read and written** (§2): the store, its lock and compare-and-set, the format, `StoreKind::GitRef`,
   `atm db init` for it; its unit tests on version control's fake, and its integration tests on real git (two processes
   racing, a crash between blob and ref).
4. **The merge** (§3.2): three-way on trees with atm-lib's rules, renumbering, the inbox, the merge commit; tests by
   table of cases.
5. **`atm sync`** (§3.1): ADR-012 §5.3's trait for both stores, fetch and push with retries, offline, a rewritten
   remote; and the skills moved to it (the agent sandbox run before the release PR).
6. **`atm db convert`** (§4), both ways, and a stale clone meeting a converted project.
7. **The dashboard:** the worktree view without per-copy tasks, and the sync line (ADR-012 §5.5).
8. **Security and docs:** `docs/security-architecture.md` (§5), `docs/agent/`, help.
9. **Measured:** `cargo make bench` with 1k and 10k tasks on the ref store, against the JSON store's numbers.

## 10. If it works well: the default

New projects get `git-ref` (`atm db init`'s default `store`) once:
- it has run on this repository for a sprint, alongside its JSON store: converted, used, converted back with nothing
  lost;
- `cargo make bench` shows reads and writes on 10k tasks no slower than the JSON store's, on all three platforms;
- the merge has met real concurrent changes (two machines, the remote e2e harness) without a lost change;
- GitHub, GitLab and a plain SSH remote accept the ref, and atm falls back with a clear message where one doesn't;
- the skills work with `atm sync` on both stores (the agent sandbox run).

Existing projects stay on `json-git` until someone runs `atm db convert`. atm never converts a project by itself.
