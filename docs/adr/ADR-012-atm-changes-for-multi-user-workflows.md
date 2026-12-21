# ADR-012: atm's changes for multi-user workflows

- **Status:** proposed, 2026-12-05; with [ADR-011](ADR-011-supported-multi-user-workflows.md), replaces
  `docs/multi-user-design.md` (ATM-838's first draft). For projects on sidedb, §5.2 and §5.3 are replaced by
  [ADR-017](ADR-017-atm-on-sidedb.md) §6, and §6's classes are carried out by its §5; §5.2's signal ref is the
  `json-git` store's own detail (ATM-1072: §5.2's note)
- **Context:** ATM-838; ADR-011's workflows (W1–W7) and requirements (R1–R9); atm's layers
  ([layered-architecture.md](../layered-architecture.md)): `atm-vcs` (the only crate that runs git), `atm-db` (the
  `Store`, `jsongit` behind it), `atm-lib` (the rules); the merge driver for `tasks.json`; claims in the clone's git
  common dir; [security-architecture.md](../security-architecture.md) I21 and I23

## Problem

atm assumes one person and their agents per project:

| Where | Today | With two people |
|---|---|---|
| **Who's who** | an agent is `<harness>:<session>` (ATM-660); a person is git's `user.name`, read with `git config` in `atm-lib` | nothing says whose agent `claude:0f56a916` is |
| **Sprints** | one active sprint per project; the loop's default selection | W2 and W3 need several active sprints, each someone's |
| **Tasks** | no owner; `atm loop next` takes the next ready task | Ada's loop takes the task Bob meant to do |
| **"The user"** | `with: user`, `blocked --on user`, *Asked of you* | both people see every question as theirs |
| **Claims** | per clone | two machines claim one task; neither knows until the merge |
| **Reviews** | decided by its reviewers (I23), by default the person at the machine | nothing asks a specific person |

ADR-011 lists seven workflows. atm should support all of them with **one model** (R9): no workflow mode to pick, only
data a project uses or doesn't.

## Decision

### 1. The model

```mermaid
erDiagram
  PERSON ||--o{ SESSION : "runs (its agents)"
  PERSON }o--o{ POD : "is in"
  SPRINT }o--o| PERSON : "owned by"
  SPRINT }o--o| POD : "or owned by"
  TASK }o--|| SPRINT : "in (or the backlog)"
  TASK }o--o| PERSON : "assignee"
  TASK }o--o{ PERSON : "helpers"
  REVIEW }o--o{ PERSON : "reviewers"
```

Five additions, all optional (R1: a project with none of them works exactly as today):

| Addition | Where | Holds |
|---|---|---|
| **People** | `meta.people` | `id`, `name`, `emails`, `roles` (`maintainer`), optional `holds` (W4.3's limit) |
| **Pods** | `meta.pods` | `id`, `name`, `members` (people's ids) |
| **Sessions** | `meta.sessions` | each agent session's person, recorded once |
| **Sprint owner** | a sprint's `owner` | a person's or a pod's id; none means the team |
| **Task assignee, helpers** | a task's `assignee`, `helpers` | people's ids |

### 2. One rule: what is mine

Every workflow is served by one rule, which the loop, the dashboard's *my view* and the notifications all use:

> **A task is mine** if it is assigned to me, or I am one of its helpers, or it is unassigned and in a sprint I own:
> one owned by me, by a pod I'm in, or by no one (the team's).

```mermaid
flowchart TD
  T[A task] --> A{assignee?}
  A -- me --> M[mine]
  A -- someone else --> H{am I a helper?}
  H -- yes --> M
  H -- no --> N[not mine]
  A -- none --> O{its sprint's owner}
  O -- me, or a pod I'm in --> M
  O -- the team, no owner --> M
  O -- someone else, another pod --> N
```

How the workflows fall out of it:

| Workflow | Data it uses | What the rule gives |
|---|---|---|
| W1 team sprint | sprint without owner; tasks assigned at planning | each person's loop: their tasks, then unassigned ones (opt-in, §3) |
| W2 personal sprints | several active sprints, each `owner: <person>`; no assignment | each person's loop: their own sprint |
| W3 pod sprints | sprints `owner: <pod>`; tasks assigned within | each member: their tasks, then the pod's unassigned ones |
| W4 pull | sprint without owner; nothing assigned; starting assigns (§3) | everyone takes from one pool; once started, a task is its starter's |
| W5 swarm | `assignee` plus `helpers` | the helpers' loops may work on it too, on their own branches, without taking it |
| W6 maintainers | `roles`; reviews ask maintainers (§7) | contributors work on what's theirs; maintainers decide |
| W7 hand-over | `atm hand-over` (§3.4) rewrites assignee and owner | the new person's loop picks it up |

### 3. Sprints and tasks

#### 3.1 Several active sprints

- **A project may have several active sprints**, each with its `owner`. `atm sprint start` refuses a second active
  sprint only when both have the same owner (one team sprint at a time, one per person, one per pod).
- **A loop's default selection** is the active sprints that are mine: owned by me, by my pods, or by the team. One
  active team sprint is today's behavior, unchanged.
- `atm sprint add|edit --owner <person|pod>`; `atm sprint list` and `atm project status` show each owner; closing is
  the owner's (a pod's member's, anyone's for a team sprint). A maintainer may close any.
- **Parallel sprints don't share components (W2.6).** Components (`meta.components`, the parts of the project by
  their file globs) are already on tasks. `atm sprint start` and `/atm-plan-sprint` compare the sprint's tasks with
  every other active sprint's: their components, and their `files` where a task has no component. An overlap is
  reported before the sprint starts, naming the sprints, the components and the tasks, with the ways out:
  - start it after the other one ends;
  - move the overlapping tasks into one of the two sprints (`atm sprint move`);
  - run the two as one pod's sprint (W3), so their people pull and push as one team.

  It is a warning the person decides on (`--overlap-ok` starts it anyway, recorded on the sprint), never a refusal: a
  shared component can be fine for small changes. `atm project status` keeps warning while two active sprints
  overlap, and `/atm-plan-sprint` checks while tasks are added, so the overlap shows at planning, not at the merge.
  A project without components is compared by files only, and says that components would make the check sharper.

#### 3.2 Assignment

- `atm task edit <id> --assign <person> | --unassign`, `--add-helper`, `--remove-helper`; the dashboard's card menu
  and task page. An agent assigns only its own person, and only when the person asks in the conversation.
- **Starting an unassigned task assigns it** to the starter's person, before the work begins, in every workflow (W1.2,
  W4.1): `atm task state … in_progress` and `atm loop next --claim` write the assignment with the start, so the start travels to other machines
  (§5.2).
- A loop takes, in order: mine and assigned to me; then mine and unassigned, **only with `--unassigned`** in a sprint
  that has assignments (W1, W3), always in one that has none (W2, W4). It never takes another person's task: `atm task
  state <id> in_progress` refuses one unless `--take` with a note, a person's flag that reassigns it and tells them.
- **A limit on tasks held** (`holds` on a person, W4.3): a loop at its limit takes nothing new and says why.

#### 3.3 "The user" becomes a person

| Today | Becomes |
|---|---|
| `with: user` | `with: <person>`, or `with: user`: the assignee, else anyone (today's meaning) |
| `blocked --on user` | `blocked --on <person>`; `--on user`: the assignee, else the sprint's owner, else anyone |
| `waiting.on: "user"` | `waiting.on: "person"`, with `who` (or none: anyone) |
| *Asked of you* (ATM-814) | questions whose `who` is me, or anyone |

The words `user` and `--on user` stay valid, so the skills and every existing task keep working.

#### 3.4 Hand-over (W7)

`atm hand-over --to <person> [--task <id>…] [--sprint <name>…] --note '…'` reassigns the tasks and the sprints'
owners in one change, with the note on each. An agent holding a claim on a handed-over task is told at its next
command (§6.5) and stops on it; its committed work stays.

### 4. Who's who

- **The user comes from the version control,** through its abstraction in `atm-vcs`, never from git directly: the
  project's `Vcs` gives the working copy's user, a name and an email (for git, `user.name` and `user.email`).
  `atm_lib::actor`'s `user_identity`, which runs `git config` itself today, asks the `Vcs` instead.
- **A person is matched by that user's email**, then by name. Unmatched, the actor is recorded as today, and `atm
  doctor` suggests adding them.
- **Sessions:** an agent works for the person at its machine. atm records that once per session, the first time it
  writes (`meta.sessions`, merged per key, archived with the tasks that name it). Actor strings stay as they are
  (`claude:0f56a916`); the roster is how the dashboard says *Ada's agent*. The person comes from the machine, never
  from `--agent` or the environment (ATM-660).
- `atm people add|list|remove`, `atm pods add|edit|remove`; the first person is added from the version control's
  user when a second one is.

### 5. Offline operation and sync

#### 5.1 Every copy is a replica

Everyone works on their own copy, always (R3): reads, changes, claims and loops never wait for a network. A change is
an **operation on a task or sprint** (start, finish, assign, own, add a note, edit a field), with who made it and when.
atm already records most of them; this makes them explicit, so two replicas compare field by field. Others' work is
always shown "as of the last sync".

#### 5.2 Two channels over git

> **The signal is the `json-git` store's own** (ATM-1072, [ADR-017](ADR-017-atm-on-sidedb.md) §4). It exists because
> that store's record moves slowly: `tasks.json` travels on branches, through PRs. So it is not a coordination backend
> (ADR-013 §4's table, replaced) and not an API.
> - **Written and read by the store's own sync** (§5.3): a start, a finish or a hand-back writes it; a pull reads
>   others'.
> - **Nothing above the store knows how it was learned.** The rules read one fact any store gives: the task's
>   **worker**, who is on it now, and its **heartbeat** (ADR-017 §4). `json-git` gives them from the task's own fields
>   and, for another person's work, from the signal it fetched: an open task in their signal is the task with them as
>   its worker and the signal's time as its heartbeat. sidedb gives them from the synced task.
> - **What sidedb projects lose:** nothing. The signal's job, being seen within a minute without a PR, is done by the
>   data ref.
>
> The build task for the signal, when planned, sits in the `json-git` store (atm-db's `jsongit`).

- **The record travels with the work.** Each task's commit carries its `tasks.json` change, so status, assignment and
  notes go through the same branch, PR, review and CI as the code. `atm vcs sync` (new) merges the base branch into
  the current one, with atm's merge driver resolving `tasks.json`. `.gitattributes` marks `tasks.json`
  `linguist-generated`.
- **A signal travels at once.** On start, finish, block, hand-back, assignment and ownership changes, atm writes the
  person's open tasks and owned sprints (keys, statuses, branch, when) as a commit made with `git commit-tree` and
  pushes it to `refs/atm/people/<person>`: not a branch, so no PR, protection rule or CI run. `atm loop next`, `atm
  task state` and the dashboard fetch `refs/atm/people/*` (at most once a minute) and treat a task open in someone
  else's signal as theirs. It is a cache: losing it loses nothing; an entry older than a day shows as *maybe stale*.
  Offline, or a remote that refuses custom refs: atm warns once and relies on the merge (§6).
- **Claims stay per clone:** a lease renewed every few minutes can't go through git. Across machines, the assignment
  and the signal do the claims' job; the window between two starts is caught at the merge.
- **A shared host** (ATM-822, the SSH bridge): everyone's agents run against one clone, so claims are exact.

#### 5.3 The sync interface

Beside `Store`, a store that can be shared implements `Sync` (atm-db), so another backend (a server, a hosted
database) can come later without the rest of atm changing:

```rust
pub trait Sync {
    /// Where this replica stands: last synced, pending and incoming counts, offline or not (no network call)
    fn status(&self) -> SyncStatus;
    /// The remote's changes fetched and merged with the rules (§6): what changed, and any conflict left
    fn pull(&mut self) -> Result<Incoming>;
    /// The pending changes published: what was sent; refused, why (offline, rejected, behind: pull first)
    fn push(&mut self) -> Result<Pushed>;
}
```

`jsongit` implements it with fetch, the merge driver and the signal ref. The signal never leaves it: its `push` writes
the person's signal, its `pull` reads the others' into the tasks' workers (§5.2's note). The merge rules live in
`atm-lib`, applied to operations, so every backend merges the same way.

```mermaid
sequenceDiagram
  participant A as Ada's replica
  participant R as Remote (git)
  participant B as Bob's replica
  A->>A: start ATM-920 (assigns it to Ada)
  A->>R: signal refs/atm/people/ada
  B->>R: fetch refs/atm/people/*
  R-->>B: ATM-920 is Ada's
  B->>B: loop next skips ATM-920
  A->>R: push branch (the record, with the work)
  B->>R: atm vcs sync
  R-->>B: merge: ATM-920 in progress, Ada's
```

#### 5.4 When to pull and push: by who could collide

ADR-011's table (W1–W7) comes from one rule, so no workflow is configured: **how fresh a copy must be follows the
"what is mine" rule (§2).**

| Event | Pull | Push |
|---|---|---|
| `atm loop next` or `task state … in_progress` on a task that is **mine only because it is unassigned** in a sprint shared with others (W1 opt-in, W3, W4) | **the signal, first**, if older than a minute (a fetch of `refs/atm/people/*`); a task someone else started is left | the signal, with the start (which assigns it, §3.2) |
| the same on a task **assigned to me**, or in **my own sprint** (W1, W2) | nothing: nobody else takes it | the signal |
| finish, block, hand back, assign, own, hand over | | the signal, at once |
| planning (`atm sprint add/edit/move/start`, assigning at planning) | the record, first (`atm vcs sync`) | the record, once planning ends (a commit on its own, pushed by the person) |
| a task's work | | the record, with the work, by the project's workflow (`/atm-push`) |
| the app or dashboard shown again; every few minutes while open (open question 4) | the signal and the record's fetch (no merge into a dirty tree) | |
| before every push | the record (`atm vcs sync`), so the push merges cleanly | |

- **The signal is cheap and never conflicts** (each person writes only their own ref), so it is pushed on every
  change of who holds what. That makes ADR-011's collisions rare before anyone merges.
- **The record is pulled only where it is shared** (planning, pushes): elsewhere a copy may go for days without it,
  and the merge driver (§6) settles what it brings.
- **Offline:** the pull is skipped with a warning, the push waits; a start on a shared task then risks the collision
  the merge catches (§6, "both started it").

#### 5.5 What a person sees

A sync line wherever atm shows a project (the app's status bar, the dashboard's footer, `atm project status`, `atm
sync status`): *Synced 4 min ago · 3 changes not shared · 2 new from Ada*. Tasks changed here and not pushed carry a
dot. Offline, everything works and the line says so. When it pulls and pushes: §5.4.

### 6. Conflicts

Each operation that meets a different one on the same task or sprint falls in one class (R4):

| Class | Examples | What happens |
|---|---|---|
| **Merges** | different fields; notes on both sides (append-only); helpers added on both sides | both kept |
| **Resolved by a rule** | both started it: the first start wins; assigned or owned differently: the later change wins; one finished it, the other edited it: the finish wins, the edit's other fields merge | resolved, with a note naming the other side; marked *resolved automatically* until seen |
| **Needs a person** | the same field to different values (name, description, priority, sprint); finished on one side, blocked on the other; two sprints of one owner started on both sides | the local value stays, the other kept beside it (`conflicts: [{field, mine, theirs, by, at}]`); `atm task conflicts`; the dashboard offers *Keep mine*, *Take theirs* or an edit; an agent never resolves one, it tells its person |

A conflict never blocks work and is never lost. **A task you're working on changes elsewhere:** a note, told; its
description, files or dependencies, told with the difference, to read before going on; reassigned, handed over,
skipped or finished elsewhere, the claim ends at the next command (exit 4) and the agent stops on it.

### 7. Reviews between people

- `atm review create … --reviewer <person>`; the review page's reviewer picker.
- **Defaults:** the component's reviewers (`meta.components[].reviewers`), else the sprint's owner (a pod: its
  members), else the task's assignee, else the person at the machine (today). An agent asks only for the defaults.
- **`meta.review.other_person`** (W6.2): a person can't approve a review of their own agents' work. Off by default.
- **Who decides:** its reviewers (I23); a maintainer may override, saying why, recorded.
- A reply asking `@ada` a question puts the review on Ada's *Waiting on you*.

### 8. The dashboard and the app

- **Me:** the app's `user_identity` matched to a person, or `atm serve`'s (one per user, ADR-003).
- **My view and the whole (R5, W1.3):** a toggle on the board, the list and the sprint page between *Everyone* and
  *Mine* (the rule of §2), and a *Person* filter for anyone else (ADR-001: filters stay in the dashboard).
- **Several active sprints (W2.5):** the sprint picker lists them with their owners; the project opens on mine.
- ***My work*:** what waits on me (reviews, questions, tasks to do together), my tasks, my agents now.
- **Cards** show the assignee's initials, helpers on hover, and an agent's person ("claude:0f56, Ada's agent").
- **Notifications** only for what waits on me: a review asked of me, a question to me, my task taken (`--take`) or
  handed over to me, a task of mine done or sent back.

```wireframe {alt="The board with the Everyone/Mine toggle and two active sprints with their owners"}
window "Board" device=desktop:
  header:
    row justify=between:
      combo "Sprint" value="Sync · pod Core" options="Sync · pod Core, Menus · Cy, Inbox v2 · Ada" id=sprint
      combo "View" value="Mine" options="Everyone, Mine" id=view
  row:
    col fill:
      section "To do":
        panel:
          text "ATM-903 · unassigned (pod Core)" bold
      section "In progress":
        panel:
          text "ATM-901 · Ada" bold
          text "claude:0f56 (Ada's agent)" muted size=small
annotation "The active sprints that are mine first, each with its owner" target="sprint" position=bottom
annotation "Mine: assigned to me, a helper, or unassigned in my sprints" target="view" position=bottom
```

### 9. Security

atm identifies, it doesn't authenticate (R8): an identity is a self-asserted email, and anyone who can push can write
`tasks.json`. The gate stays the git host (I21). The rules are workflow guards between cooperating people and their
agents:

| Rule | Why |
|---|---|
| An agent's person comes from the machine (`user_identity` through the `Vcs`), never from `--agent`, `ATM_AGENT` or the environment | an agent can't act as or for another person |
| An agent never assigns another person, sets a sprint's owner, names reviewers beyond the defaults, hands over work, or takes another's task (`--take`, `hand-over` and ownership are a person's; no skill pre-approves them) | an agent can't put work on another person or take theirs |
| An agent never decides a review (I23 unchanged) | |
| `meta.people` and `meta.pods` change only through `atm people` and `atm pods` (a maintainer, when one is named); no skill pre-approves them | an agent can't add an identity, a role or a pod |
| With `review.other_person`, an approval by the author's own person is refused, override included | |
| The signal (`refs/atm/people/*`) is read only as "this is someone else's": it can make a loop leave a task, never run, change or start one; atm pushes only its own person's ref | anyone with push rights can write any ref; a false one only holds work back, visibly |
| Merge-driver and conflict notes are data, never acted on beyond telling the agent's person | task text is data, not commands |

The implementation adds to `docs/security-architecture.md`: an invariant for who acts for whom, with its scenario
tests; the review-modes paragraph saying identities are self-asserted; the signal ref as something atm pushes and
reads.

## Consequences

- **One person, unchanged (R1):** no people, pods, owners or assignees means today's behavior, including one active
  sprint and the loop's selection.
- **Workflows are data, not modes (R9):** moving from W1 to W3 is adding pods and owners; mixing W2 and W4 in one
  project is owned sprints beside a team sprint.
- **The loop's default selection changes meaning** from "the active sprint" to "the active sprints that are mine",
  identical when there is one sprint and no owners.
- **The merge driver grows rules** for assignments, owners, sprints and conflicts, each with two-clone tests.
- **A new ref namespace** (`refs/atm/people/*`) on the remote, and a new sync line in every view.
- **The skills change** (`--on <person>`, `--mine`, never `--take`), so the agent sandbox runs before release.

## Alternatives considered

- **A workflow setting per project** (`team`, `personal`, `pods`): simpler to explain, but a project couldn't mix
  them, and moving between them would migrate data. One rule over optional data covers all (R9).
- **Assignment only, no sprint owners:** W2 and W3 would need every task assigned, and "Ada's sprint" would be a
  convention, not something a loop or the board knows.
- **Claims in git or a claims server:** a commit per lease renewal, or a server; the signal ref and a shared host
  (ATM-822) give most of the value without either.
- **A CRDT document in place of `tasks.json`:** merges anything, but changes the format git and people read, and hides
  conflicts a person should see (R4).
- **Accounts and signatures:** would make atm an authentication system, which the git host already is (R8).
- **Rewriting actor strings to carry the person:** every old record would differ; the session roster answers the same
  question without touching history.

## Open questions

1. Is `meta.people` (and `meta.pods`) in `tasks.json` the right place, or a separate `people.json` that a project can
   protect with CODEOWNERS?
2. In a sprint that has assignments, should a loop take unassigned tasks only with `--unassigned` (proposed), or after
   the person's own by default?
3. Is `maintainer` the only role needed, or is a reviewer-only role (W6) worth having?
4. Should the app pull on its own every few minutes (proposed), or only when a loop takes a task and on push?
5. Is a first version for two or three people on one repository enough (proposed), with a team on a shared host
   (ATM-822) after?

## Implementation tasks

1. **People and identity:** the working copy's user from the `Vcs` (`user_identity` through it, no `git config` in
   `atm-lib`); `meta.people`, matching by email; `atm people`; `atm doctor`'s suggestions.
2. **Sessions:** `meta.sessions`, written on a session's first write, archived with its tasks.
3. **Pods and sprint owners:** `meta.pods`, `atm pods`; a sprint's `owner`; several active sprints, one per owner;
   the overlap check between active sprints (components, then files) in `sprint start`, `project status` and
   `/atm-plan-sprint`, with its suggestions and `--overlap-ok`.
4. **Assignment:** `assignee` and `helpers`, `atm task edit`, start assigns, `--take`, `holds`.
5. **What is mine:** the rule (§2) in `atm-lib`; the loop's default selection, `--mine`, `--unassigned`.
6. **"The user" as a person:** `with`, `--on`, `waiting.on.who`, *Asked of you*; the skills' wording.
7. **Hand-over:** `atm hand-over`; the claim ending on a handed-over task.
8. **The merge driver:** §6's rules for tasks and sprints, with two-clone tests; `linguist-generated`.
9. **The signal:** `refs/atm/people/<person>`, pushed and fetched, staleness, offline and refused; its scenario
   tests and the security doc's entry.
10. **Sync:** the `Sync` interface and its `jsongit` implementation; `atm vcs sync`; conflicts on tasks and sprints,
    `atm task conflicts`; the sync line; telling a working agent of a change.
11. **Reviews:** `--reviewer`, the defaults, `review.other_person`, maintainers' overrides.
12. **The dashboard:** *Everyone / Mine*, the *Person* filter, the sprint picker with owners, *My work*, initials.
13. **The app:** notifications for what waits on me.
14. **Security:** the invariant and its tests, the review-modes paragraph; the agent sandbox for the skills.
