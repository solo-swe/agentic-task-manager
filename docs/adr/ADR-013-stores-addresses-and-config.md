# ADR-013: A project's stores, its items' addresses, coordination, and AtmConfig

- **Status:** proposed, 2026-12-10 (ATM-918). §4's cross-machine coordination (the shared tier, its backends and
  C5) is replaced by [ADR-017](ADR-017-atm-on-sidedb.md) §4: a task's owner, worker and heartbeat, which never lock
- **Amends:** [ADR-003](ADR-003-workspaces.md) (a workspace's entries become locators, kept behind a store),
  [ADR-007](ADR-007-task-keys-uuids-and-dependencies-across-projects.md) and
  [ADR-008](ADR-008-other-projects-tasks-referenced-anywhere-loaded-when-needed.md) (a reference to another project's
  task becomes one kind of item address), [ADR-012](ADR-012-atm-changes-for-multi-user-workflows.md) §5.2 and §5.3
  (claims and the signal become coordination backends; `Sync` stays, per store; the signal's part is undone by
  ADR-017 §4 and ATM-1072: it is the `json-git` store's own)
- **Context:** ATM-918, "the unit tests": atm-api's `Source` traits copy atm-lib's `Workspaces`, `Workspace` and
  `Member` method by method so its routes can take a fake, and the app's commands, which make the same calls, can't be
  unit-tested at all. Looking for the real seam showed that atm has no type for what a project's data is kept in, nor
  for what one atm is wired with.

## Problem

Today:

| What | Kept in | As a type |
|---|---|---|
| **Workspaces** | `workspaces/<id>.json` in the state folder | atm-db's `FileRegistry` and free functions on a `home: &Path`; atm-lib's `Workspaces` holds the path |
| **Tasks** | `tasks.json` in the repository | `atm_db::Store`, one backend (`JsonGitStore`), chosen by `atm_db::open` from the project's `settings.json` (its `config` since ADR-013) |
| **Inbox** | `inbox.json` beside it | functions in atm-lib |
| **Reviews** | the reviews folder | atm-review's store (a memory backend exists) |
| **Documents** | the project folder, older revisions from git | atm-docs on version control; no store |
| **Claims** | the clone's git common dir, shared by its worktrees | atm-lib's claims functions |
| **What this atm is wired with** | `ATM_STATE_DIR`, `SystemClock`, git, decided wherever needed | none |

So:

- Above the files nothing can be unit-tested without them; atm-api added a fake one layer too high, and a test that
  reaches one of the scattered decisions works on the user's real state (ATM-918 found `atm agents`'s test writing the
  user's `agents.json`).
- A project's data can only live in its repository, and a workspace's projects only on this computer: a remote
  project (next), a JIRA or Trello project, reviews as GitHub pull requests or documents in Google Docs would each
  change every caller.
- Items point at each other in ad hoc forms: a dependency is a UUID or `<project id>:<UUID>` (ADR-007 §7), a review
  names tasks by key, a comment names a file and line, a note names a document by path.

## Decision

### 1. The model

```mermaid
erDiagram
  ATMCONFIG ||--|| WORKSPACE_STORE : "keeps workspaces in"
  ATMCONFIG ||--o{ BACKEND : "holds (connections, credentials)"
  WORKSPACE_STORE ||--o{ WORKSPACE : keeps
  WORKSPACE ||--o{ PROJECT_ENTRY : lists
  PROJECT_ENTRY ||--|| LOCATOR : "has"
  LOCATOR ||--|| PROJECT : "resolves to"
  PROJECT ||--|| TASK_STORE : "tasks in"
  PROJECT ||--|| INBOX_STORE : "inbox in"
  PROJECT ||--|| REVIEW_STORE : "reviews in"
  PROJECT ||--|| DOC_STORE : "documents in"
  PROJECT ||--|| COORDINATION_SERVICE : "claims through"
  PROJECT ||--o| WORKING_COPY : "code in (optional)"
  TASK_STORE }o--|| BACKEND : "a handle on"
  REVIEW_STORE }o--|| BACKEND : "a handle on"
  DOC_STORE }o--|| BACKEND : "a handle on"
```

- **A workspace** is a named group of projects with its look (ADR-003): data. Workspaces are kept in a
  **`WorkspaceStore`**: files (today's layout) or a database; one per atm.
- **A project** is an identity (§3), the locator its workspace entries reach it by (§2), its four stores, its
  **coordination service** (§4), and optionally a **working copy**: the code, under version control. Version control
  is not a store: it is what the git-backed stores are built on, and where agents change code.
- **The stores**, each a trait in atm-db (atm-review for reviews), each with a memory backend for tests:

  | Store | Holds | Backends (now, later) |
  |---|---|---|
  | `TaskStore` (today's `Store`) | tasks, sprints, the project's meta and vocabulary, its archive | `tasks.json` in git; a database, JIRA, GitHub Issues, Trello |
  | `InboxStore` | inbox items and their threads | on any `TaskStore` (§1.1); `inbox.json` today |
  | `ReviewStore` | reviews, rounds, comments, decisions | the reviews folder; a database, GitHub pull requests, Crux |
  | `DocStore` | documents and images, now and at a revision | the project folder and git; Google Docs, another store |

- **The coordination service** (`CoordinationService`, §4) is not a store: it keeps no item of the project, only who
  works on what now, and its work is deciding between contenders (a compare-and-set, leases that run out, a tier
  that overrules). Backends: the clone's common dir; a git signal ref, a shared atm, a database or a service.

- **A backend is shared, a store is a handle.** One JIRA site, one database or one GitHub organization serves many
  projects: `AtmConfig` (§5) holds the backend (its connection and credentials), and a project's store is a handle on
  it with the parameters that pick out its data (a JIRA project key, a repository, a row's project ID). A project may
  mix backends: tasks in JIRA, reviews as pull requests, documents in its repository.
- **Every store says**, beside its data: a **stamp** of each part (for `ETag`s and reloads, as today), a
  **subscription** to its changes (a file watcher, a server's stream, polling or a webhook behind one interface), and
  its **capabilities** (read-only; history, for the timeline; typed dependencies; sprints; claims exact or not), so
  the dashboard and agents adapt to a Trello project instead of failing on it.
- **Git-backed stores have branches** (each worktree its own `tasks.json`, merged by the driver); a database or a
  service has one current state. The traits don't assume either: which branch is a property of the backend's handle.
- **What belongs to the user, not to a project** (review drafts, inbox cursors, installed skills, what was opened
  last) stays in atm's state, through `AtmConfig`.

#### 1.1 The inbox on the task store

> Replaced by [ADR-019](ADR-019-the-inbox-as-a-collection-of-the-task-store.md): the inbox is a collection of the task
> store, with no `InboxStore` of its own.

`InboxStore` is its own trait, so the inbox's rules (a person's notes, threads, triage) don't leak into tasks, but it
needs no backend of its own: a generic implementation keeps items as issues of the project's `TaskStore` in a list of
their own (in JIRA a component, a board column or an issue type; in a database a table's kind). Today's `inbox.json`
stays the local backend until moving it into the task store is worth a migration.

### 2. Locators: how a workspace reaches a project

A workspace entry is a **locator**, no longer only a folder path:

| Locator | The project's stores | Its `ProjectConfig` (§5) from |
|---|---|---|
| `local(path)` | as its `ProjectConfig` names them | its repository's atm folder |
| `remote(atm, project id)` | one backend: that atm's API (`atm serve`'s routes), for every store | the remote atm |
| `service(kind, parameters)` | the service's, for those it has; the rest as configured | its workspace's section of `AtmConfig` |

Credentials are never in a locator, a workspace file or a repository: `AtmConfig` names them by reference (the OS
keychain, an environment variable). A remote or service locator adds a network entry point:
`docs/security-architecture.md` is updated with it.

### 3. Addresses: every item has a URI

Tasks point at documents and reviews; reviews at code, documents and tasks; comments at lines; inbox items at the
tasks they became. Every item of a project store has one address:

```
atm://p/<project id>/tasks/<key or UUID>
atm://p/<project id>/inbox/<item>
atm://p/<project id>/reviews/<ref>[/rounds/<n>][?comment=<c>]
atm://p/<project id>/docs/<path>[?at=<revision>]
atm://p/<project id>/code/<path>[?at=<revision>&lines=<from>-<to>]
```

- **The project's ID is its authority**, so an address means the same item on every computer and in every workspace.
  That needs a stored ID: today a project without `meta.id` is known by a hash of its path, different on each
  machine. Every project gets a stored `meta.id` (a UUID, as tasks got in ADR-007): a new one at `atm db init`, an
  existing one through `atm db migrate`, and keeps it.
- **Resolution:** `AtmConfig` resolves the project ID to a project (through the workspaces that list it), and the
  project's store resolves the rest. An address to a project atm doesn't know says so, rather than failing silently.
- **Within a project, short forms stay** and are relative addresses, resolved against the project they are written
  in: `ATM-918`, `CR-12`, `docs/x.md`, `src/a.rs:10-20`. ADR-007's `<project id>:<UUID>` is the short form of
  `atm://p/<project id>/tasks/<UUID>`, still read.
- **A service's own URL is kept beside the address**, not instead of it: a JIRA issue has `https://…/browse/WEB-12`,
  and its atm address is how atm items point at it; atm shows both.
- **Item addresses and the app's deep links share the scheme**, under different first segments: `atm://w/<w>/…`
  (ADR-003 §5) is a view in a workspace, `atm://p/<project id>/…` is an item, and the app opens an item in a
  workspace that lists its project.
- **Workspaces** are not items of a project and get no address beyond the deep links, for now: nothing points at a
  workspace but the UI.

### 4. Coordination

Two things are easy to confuse:

- **The record** (in the `TaskStore`): a task's status, assignee, sprint and owner. Durable, travels with the work
  (in git, through branches and merges), may be days old in another copy (ADR-012 §5).
- **Coordination** (through the `CoordinationService`): which agent works on what **now**: a claim, its holder (an agent session,
  with its person, machine and working copy), its lease, its renewals. Short-lived; losing it loses nothing but the
  knowledge of who is busy.

The record says whose a task is; a claim says which agent is working on it at this moment. **Claims are for agents;
people have assignment** (ADR-012 §3.2), in the record. A claim's resources are **tasks** and **working copies**.

> **Replaced** across machines (the table's shared backends and C5) by [ADR-017](ADR-017-atm-on-sidedb.md) §4: a
> task's owner, worker and heartbeat, which never lock. **The signal ref is no backend** (ATM-1072): it was never exact,
> and it belongs to one store, `json-git`, whose own sync writes and reads it and gives the rules what it learned as the
> tasks' workers ([ADR-012](ADR-012-atm-changes-for-multi-user-workflows.md) §5.2's note). The local tier (C1 to C4)
> stands.

Each backend has a **domain**: the set of contenders among whom it is exact. Claims are exact inside it (a claim is a
compare-and-set: one of two contenders wins, the other is told who holds it) and only eventual beyond it.

| Backend | Domain | Across it |
|---|---|---|
| the clone's git common dir (today) | the agents of one clone's worktrees, on one machine | nothing |
| a signal ref in git (ADR-012 §5.2) | none exact | eventual, minutes, when online |
| a shared atm (a remote locator, ATM-822's shared host) | everyone using that atm | exact, needs the network |
| a database or a coordination service | everyone using it | exact, needs the network |
| a task service's own fields (JIRA's assignee and status) | none exact (most APIs have no compare-and-set) | eventual, seconds |

Coordination is **tiered**: a claim is always taken locally first, so work never waits for a network (ADR-012 R3),
then published to the shared tier when there is one; the shared tier answering that someone else holds it ends the
local claim, and the agent is told at its next command (exit 4, as today). Offline, the shared tier is skipped with a
warning, and a collision is caught at the merge (ADR-012 §6).

#### 4.1 The cases

**C1. One project, one working copy, one agent.** No contender, but a claim still earns its place: its lease returns
a crashed or abandoned agent's task to `todo`, and it tells the person at the dashboard that an agent is on the task
before they edit it. Local tier only.

**C2. Several agents in one working copy.** The task claims would work, but the working copy doesn't: two agents
edit the same files, stage into one index, mix their changes in each other's commits, and run tests against each
other's half-done work. **Decision: a working copy is a resource held by one code-changing agent at a time.** A second
agent starting a task in a working copy another live agent holds is refused, and told to make a worktree of its own
(`atm worktree new`) or to wait. Agents that change no code (planning, triage, reviewing, answering a question) work
beside it, and a person at the machine always may. Today this is allowed and silently wrong.

**C3. One agent, several tasks interleaved.** An agent works a batch; a task goes to review (`async` review mode)
while it starts the next; review comments come back, and it returns to the first. Today's lease would return the
first task to `todo` while it waits on its review, and the working copy's branch carries both tasks' commits
interleaved. **Decision:**
- A lease covers **active work** only. A task waiting on its review, or blocked on a person, is held by the record
  (its status and assignee), not a lease, and can't expire; returning to it takes the claim again.
- The session has **one current task** in the coordination service: the one its commands and commits belong to, and
  the one renewed. Switching is explicit (`atm task state <id> in_progress`), so a commit never lands on the wrong
  task (`atm vcs commit` names its task, as today).
- Fixes for an earlier task are commits on the same branch, after the later task's; they stay separable because each
  commit names its task, and a review round's tree is its own.

**C4. Several agents on one machine, each in its own worktree.** Today's design, and the reason claims live in the
clone's common dir: each worktree has its own branch and its own `tasks.json`, which disagree until merged; the claims
are the one truth all of them read about who is on what. Exact, local tier only. What remains is the code overlap:
two worktrees changing the same component end in a hard merge (ADR-011 W2.6), which C6 takes up.

**C5. Several machines, several people and their agents.** A shared tier is needed, and the choice is between:
- **the signal in git** (ADR-012): no server, works with any remote that accepts custom refs, eventual (a start is
  seen by others within a minute or two); the window between two starts is caught at the merge;
- **a shared atm**: exact, renewals cheap; needs one machine everyone reaches (the remote locator of §2);
- **a database or service**: exact and always reachable, but it is infrastructure to run or pay for, and a new place
  credentials live;
- **the task service's own fields**, for a project whose tasks are in JIRA: the assignee and the status are the
  coordination, eventual.

The model doesn't pick one: each is a `CoordinationService` backend for the shared tier, chosen per project. The
default stays ADR-012's: the local tier and the signal in git, because it needs nothing beyond the repository.

**C6. People owning dedicated sprints, each on their own machine** (ADR-011 W2). Tasks rarely collide: a sprint's
tasks are its owner's (ADR-012 §2), so the record does the work and the claims stay local. Two things still need
coordinating:
- **The backlog, at planning:** two owners taking the same backlog task. Planning pulls the record first and pushes the
  plan at once (ADR-012 §5.4); a shared tier makes it exact.
- **The code:** two sprints changing the same component. That is coordination over **areas of code**, not tasks: a
  sprint's declared components are an advisory claim in the coordination service, checked when another sprint starts
  beside it (W2.6), never a lock that blocks work.

**C7. A person and an agent on the same task.** The person edits the task, takes it over, or answers its question
while the agent holds the claim. A person always may: their change of status ends the agent's claim, and the agent is
told at its next command (today's exit 4). A person working on a task by hand takes no claim: starting it assigns it
to them, and the assignment is what keeps their own agents and others' off it (ADR-012 §2).

**C8. A machine asleep, an agent crashed.** Leases expire overnight, tasks return to `todo` and another agent may take
them; the sleeping agent is told when it wakes. With a shared tier, a lease is measured by the tier's clock, not each
machine's, so a skewed clock can't keep or lose a claim.

**C9. An agent and its sub-agents.** A session runs sub-agents in parallel (a fan-out over tasks). Each is a holder of
its own, under its session's person, so their claims are exact among themselves and C2's rule applies to their
working copies: parallel sub-agents that change code each need a worktree.

**C10. Bots and CI.** A job that marks a task done when its pull request merges, a bot that files inbox items. They
make one change and leave: no lease, but a compare-and-set on the record (the store's stamp), refused if a claim is
held by someone else unless it is the job's to make (`atm vcs pushed`).

**C11. Reviews.** A reviewer's agent comments while the author's agent fixes. The review store's own rules apply
(rounds are immutable; a decision is a reviewer's, I23); what the coordination service adds is that a review being read
is not a claim on the task, and the author's fix ends no one's work.

**C12. Several projects.** Coordination is per project. A task waiting on another project's task (ADR-007) reads that
project's record and claims, and claims nothing there.

#### 4.2 The trait

```rust
/// Who works on what now, exact within its domain (§4).
pub trait CoordinationService {
    /// A task or a working copy taken for `holder`, for `lease`; who holds it when another does.
    fn claim(&self, resource: &Resource, holder: &Holder, lease: Duration) -> Result<Claim, HeldBy>;
    fn renew(&self, claim: &ClaimId) -> Result<Claim>;
    fn release(&self, claim: &ClaimId) -> Result<()>;
    /// The claims held now (expired ones left out), with the stamp they were read at.
    fn claims(&self) -> ClaimList;
    /// The session's current task (C3).
    fn current(&self, session: &SessionId) -> Option<Address>;
    /// Among whom it is exact, and how stale it may be beyond.
    fn domain(&self) -> Domain;
}
```

A tiered service is itself a `CoordinationService`: a local one and a shared one, combined by the rules above.

### 5. Configuration: AtmConfig and ProjectConfig

Two configurations, each kept where it belongs:

| | `AtmConfig` | `ProjectConfig` |
|---|---|---|
| **What** | one atm, on one machine: global settings, and each workspace's | one project, the same for everyone working on it |
| **Where** | a config file in the platform's config folder (`~/.config/atm/config` on Linux, its equivalents on macOS and Windows) | its repository's atm folder (`.agentic-task-manager/config`, which `atm db migrate` writes with the defaults when there is none; the unused `settings.json` it replaces is no longer read); a project without a repository, its workspace's section of `AtmConfig` |
| **Holds** | the state folder; the `WorkspaceStore`; the backends (connections, credential references); per workspace, its own overrides | which backend each of its stores uses and the parameters that pick out its data; its version control; its coordination's shared tier |

- **The format is a plain file of `key = value` lines with dotted, hierarchical keys**, the same for both, so a person
  reads and edits it without a schema:

  ```
  state.dir = ~/atm-state
  workspaces.store = files
  backend.acme-jira.kind = jira
  backend.acme-jira.url = https://acme.atlassian.net
  backend.acme-jira.token = keychain:acme-jira
  workspace.work.coordination.shared = acme-db
  ```

  A credential is only ever a reference (`keychain:…`, `env:…`), never its value.
- **Resolved for a real run** from, the first that says wins: the program's parameters (the CLI's options, the
  app's), environment variables (`ATM_STATE_DIR`, `ATM_HOME`, and a key's own), the config file, and the defaults.
  `ProjectConfig` is read from the project, and `AtmConfig`'s workspace section may override what is the machine's
  to decide (a credential, a local cache), never what is the project's (where its tasks are). With no file at all it
  is today's atm: files in the state folder, projects in their repositories, git.
- **`AtmConfig` is only configuration** (decided in review, 10): what was resolved, as values. What one running atm
  *has* is its **`AtmRuntime`**: its `AtmConfig`, its `WorkspaceStore`, its clock and environment, and its
  **`ProjectSchemes`**. A front end builds the runtime from the config (`AtmRuntime::load`); a test builds it from
  parts.
- **Resolving a project is an extension point of its own** (decided in review, 10): a workspace entry is a reference
  to a project, a `ProjectAddress` (a URI: `file:///home/me/app`, `memory:app`; a plain path is a `file` address, so
  the workspace files written so far keep working). A `ProjectScheme` opens the addresses of one scheme into a
  `Project`, and `ProjectSchemes` is the registry of them, by scheme, fixed in code: a workspace file can name only a
  scheme atm has, any other is refused. The `file` scheme opens the folder as its `ProjectConfig` says (§2's
  `local`); the `memory` scheme opens the projects a test built from memory stores, one shared project per address,
  so every workspace listing it opens the same tasks, claims and reviews. §2's `remote` and `service` locators are
  schemes to come.
- **Built programmatically**, each part given: a test's memory workspace store, memory task, review and document
  stores, a memory coordination service, `FixedClock`, `FakeEnvironment`, `MockVersionControl`.
- **An opened project keeps its `ProjectConfig` and only the parts of `AtmConfig` it uses** (its clock, its
  environment, the stores of what atm keeps for its user, how to open the projects it references), not the whole, so
  what a project depends on is visible and a test builds only that.
- **What atm keeps for its user is a store, never a path in the state folder (ATM-959)**: the workspaces, the
  customization, the drafts on reviews, the review watches' and the dashboard server's record are each an atm-db store
  named for what it keeps, with a file backend and a memory one, and a part of the runtime (`AtmRuntime::new` opens
  the file backends in the state folder; `MemoryRuntime` gives memory ones). Neither a project nor its
  `ProjectRuntime` gives the state folder; only the configuration does, read where there is no store to speak of
  (the runtime opening the file backends, the skills' copies, the server's identity and its process; the list is in
  `docs/layered-architecture.md` §1 and its check in `tests/checks/state-folder.test.ts`).
- **Each front end builds its `AtmRuntime` where it starts and hands it down**: the CLI's `WorkingFolder`, `atm serve`'s router
  state, the app's `AppState`. Below them nothing calls `state_dir()`, `Workspaces::open()`, `atm_db::open` or
  `SystemClock` itself.
- **atm-api's `Source` traits and `AtmLib` are removed**: the routes take atm-lib's types, and the few lines of
  `AtmLib` that are more than a call move into atm-lib. The routes, the app's commands and the CLI's commands are
  unit-tested on an `AtmRuntime` built from memory parts, through the real atm-lib.

## Consequences

- Every front end is unit-tested on the real atm-lib, never on the user's state; no trait exists only for a test.
- A new backend (a database, a service, a remote atm) is an implementation and a config entry; callers don't change.
  Only the local backends and the memory ones are built now: the rest is room in the traits, checked against the cases
  above, not code.
- Items reference each other by one address form, readable across projects and machines.
- Coordination is decided per case by one rule (tiered, exact within a domain) instead of per workflow; ADR-012's
  defaults are its first configuration.
- Two behaviors change: a second code-changing agent in a held working copy is refused (C2), and a task waiting on its
  review no longer loses its claim to a lease (C3).
- The work goes in slices, each green: the `WorkspaceStore` with its two backends; `AtmConfig`, with `Workspaces` and
  project opening on it; atm-api without `Source`; the app; the CLI. Then, as their own tasks: `DocStore`,
  `InboxStore` over the task store, addresses, the coordination changes (C2, C3).

## Decided in review

1. Configuration lives by platform convention, in a plain `key = value` file with dotted keys (§5).
2. Two configurations: `ProjectConfig` in the project's repository, `AtmConfig` for the machine, globally and per
   workspace; a project keeps only the parts of `AtmConfig` it uses (§5).
3. Workspaces get no address beyond the app's deep links, for now (§3).
4. Every project gets a stored `meta.id`: at `atm db init`, and through `atm db migrate` for existing ones (§3).
5. C2's refusal goes by the whole working copy: the index, commits and test runs are shared whatever files a task
   names.
6. Claims are for agents; people have assignment (§4, C7).
7. C6's code areas are both declared (a sprint's components) and worked out (the files its tasks name, for the overlap
   the components miss).
8. The project's atm folder stays `.agentic-task-manager/`.
9. Every key can be set by an environment variable: `ATM_`, then the key in capitals with `_` for `.` and `-`
   (`workspace.work.coordination.shared` is `ATM_WORKSPACE_WORK_COORDINATION_SHARED`). Today's `ATM_STATE_DIR` is
   `state.dir`'s.
10. `AtmConfig` is configuration only; the running atm is `AtmRuntime`, built from it or from parts. Workspaces hold
    `ProjectAddress`es, which the runtime's `ProjectSchemes`, a registry of handlers by URI scheme, resolve into
    projects (§5). It comes before the routes' slice, so their unit tests run on a memory workspace listing memory
    projects.
