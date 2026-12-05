# Multi-user atm workflows (ATM-838)

**Status:** draft, for review with Hakan. §11 lists the questions to settle; §12 the tasks it would become.

Today atm assumes **one person and their agents** per project. This design lets several people, each with their own
agents, work on one project, without making the one-person case any heavier: someone who never names a second person
sees no change.

## 1. Where atm assumes one person today

| Where | Today | What breaks with two people |
|---|---|---|
| **Who's who** (`atm_lib::actor`) | an agent is `<harness>:<session>` (ATM-660); a person is git's `user.name` (read with `git config` in `atm-lib`), else `user@host`; `user_identity` is "the person at this machine" | nothing says *whose* agent `claude:0f56a916` is, so "my agents' work" can't be shown |
| **"The user"** | `with: user`, `blocked --on user`, `waiting.on: "user"`, *Asked of you*, the app's notifications | "the user" is whoever looks; with two people, both see every question and every task done together as theirs |
| **Reviewers** | a review's `reviewers` (`review.md`), by default the person at the machine; I23: decided by its reviewers, or with none named by anyone but the author | nothing asks a *specific* person; a person can only review on their own machine's default |
| **Claims** | `claims.json` in the clone's git common dir, shared by its worktrees only | two people on two machines can claim the same task; neither knows until the merge |
| **The task file** | `tasks.json` in git, merged per task by atm's merge driver | works already for different tasks; the same task changed on both sides needs a rule (§5.3); who started what reaches the others before a merge (§5.2) |
| **Selecting work** | `atm loop next` takes the next ready task of the sprint | Alice's loop can take the task Bob meant to do |

## 2. In short

- **People are named once**, in `meta.people`: a short handle, a display name, and the git emails that are them (§3).
  Without the list, atm works as now.
- **Every agent works for a person:** the person at the machine it runs on. atm records that once per session, so
  `claude:0f56a916` shows as *Hakan's agent* (§3.2).
- **Tasks can be assigned** to a person (`assignee`). A loop takes unassigned tasks and its own person's, never
  someone else's (§4).
- **"The user" becomes a person:** `with`, `blocked --on`, questions, and *waiting on* name who. Unnamed, they mean the
  assignee, else anyone, which is today's behavior (§4.3).
- **Reviews ask named people**, with per-component defaults and an optional "someone other than the author's person"
  rule (§7).
- **Claims stay local; assignment coordinates across machines.** The merge driver flags two people starting the same
  task. A project shared through a remote host (ATM-822) gets one set of claims for free (§5).
- **Offline-first:** each copy is a replica atm always works on; a store that can be shared says when it last synced,
  what isn't shared yet and what came in, and conflicts are kept for a person, never lost (§6).
- **The dashboard and the app gain a "me":** a *My work* view, filters by person, and notifications only for what
  waits on me (§8).
- **atm is not an authentication boundary.** Git identities are self-asserted; the gate stays the git host's review
  (I21). The rules here keep honest people and their agents from stepping on each other (§9).

## 3. Who's who

### 3.1 People: `meta.people`

```json
"people": [
  { "id": "hakan", "name": "Hakan Serce", "emails": ["hakan@example.com"], "roles": ["maintainer"] },
  { "id": "ada",   "name": "Ada L.",      "emails": ["ada@example.com"] }
]
```

- **`id`** is the handle used everywhere a person is named (`assignee`, `reviewers`, `--on ada`): lowercase letters,
  digits and `-`, unique, never `user` or an agent prefix.
- **The user comes from the version control,** through its abstraction in `atm-vcs`, never from git directly: the
  project's `Vcs` gives the working copy's user, a name and an email (for git, `user.name` and `user.email`). Only
  `atm-vcs` runs git (as it already does for commits and history); `atm_lib::actor`'s `user_identity`, which runs
  `git config` itself today, asks the `Vcs` instead, so another version control gives its own user the same way.
- **A person is matched by that user's email**, which is steadier than the name (people change how they write their
  name; the email is what their commits carry). If no email matches, the user's name is matched against `name`. If
  neither matches, the actor is recorded as today, an unknown person, and `atm doctor` suggests adding them.
- **`roles`** are few and optional: `maintainer` may override who decides a review (§7.3) and edit `meta.people`.
  Without any `maintainer`, anyone may, as today.
- **Adding people:** `atm people add <id> --name '…' --email …`, `atm people list`, and the dashboard's project
  settings. The first person is added for you, from the version control's user, when a second one is.

### 3.2 Whose agent: the session roster

An agent works for the person at the machine it runs on (`user_identity`, matched as above). atm records that
**once per session**, the first time the session writes:

```json
"sessions": { "claude:0f56a916": { "person": "hakan", "harness": "claude", "since": "2026-12-02T01:03:00Z" } }
```

- The actor strings in tasks, notes and reviews stay as they are (`claude:0f56a916`), so nothing old has to be
  rewritten. The roster is how the dashboard says *Hakan's agent* and how `--mine` (§4.2) finds my agents' work.
- **It lives in `meta.sessions`** (a map, merged per key by the merge driver). `atm db archive` drops sessions that no
  remaining task names.
- **An agent can't change whose it is.** The person comes from the machine, never from `--agent` or the
  environment. An agent naming a person stays refused (ATM-660).

## 4. Assignment

### 4.1 The field

`assignee` on a task: a person's `id`, or none. `atm task edit <id> --assign ada | --unassign`, the dashboard's card
menu and the task page. Agents never assign tasks to someone else; an agent may assign *its own person* to a task
only when the person asks in the conversation, the same way agents create tasks today.

### 4.2 What a loop takes

| Task | Alice's agents' `atm loop next` |
|---|---|
| unassigned | taken (as today) |
| assigned to Alice | taken first, before unassigned tasks of the same priority |
| assigned to Bob | **never taken**; `atm task state <id> in_progress` refuses it too, unless `--take` with a note, which reassigns it and tells Bob (§8.3) |

- `--mine` takes only tasks assigned to the agent's person. `--unassigned` takes only the others.
- **Starting a task assigns it** to the starter's person, if it was unassigned, so the assignment travels with the
  next push and tells the other machines it is taken (§5.1, §5.2).
- `atm project status` and `atm task list --mine` show my work first.

### 4.3 "The user" becomes a person

| Today | Becomes |
|---|---|
| `with: user` | `with: <person>`, or `with: user`, meaning the assignee, else anyone (today's meaning) |
| `blocked --on user` | `blocked --on <person>`; `--on user` means the assignee, else the task's creator if a person, else anyone |
| `waiting.on: "user"` | `waiting.on: "person"`, with `who` naming them (or none: anyone) |
| *Asked of you* (ATM-814) | questions whose `who` is me, or anyone |
| `--with-user` | takes `with` tasks for the loop's own person only |

The words `user` and `--on user` stay valid, so the skills and every existing task keep working.

## 5. Sharing the task file

### 5.1 Claims stay per clone; assignment is the signal between machines

Claims are a lease renewed every few minutes. Putting them in git would mean a commit and a push per renewal, which
isn't workable. So:

- **Claims stay in the clone's git common dir**, as now: they keep agents of one person, on one machine, apart.
- **Across machines, the assignment is the signal.** Starting a task assigns it (§4.2), and that change reaches
  others with the push. A loop that sees a task assigned to someone else leaves it.
- **The race window** (both people start the same unassigned task before either pushes) is caught at the merge (§5.3)
  and is cheap: the second one learns at their next pull, not after hours.

### 5.2 Where the task file's changes travel: branches, PRs and CI

`tasks.json` is a file in the repository, and atm already commits it with each task's work (`atm vcs commit`). With
several people, that stays the rule, and two channels carry its changes:

**1. With the work, on each person's own branches (the record).** Alice works on her branches (a feature branch, or
her release branch in a `pull-request` project), Bob on his. Each task's commit carries its `tasks.json` change, so
a task's status, assignment and notes travel with the code that did it, through the same PR, the same review and the
same CI run. Nothing goes to the main branch directly (its protection rules stay as they are).
- **Merging the main branch into a branch**, or one branch into another, merges `tasks.json` per task with atm's
  merge driver (§5.3). Locally, that is automatic (`.gitattributes` plus the clone's git config, as today).
- **GitHub's own merge button doesn't run a custom merge driver**, so a PR whose `tasks.json` conflicts with the main
  branch shows a conflict. It is resolved the way the project resolves any conflict: merge the main branch into the
  branch locally (the driver does it), push, and the PR is clean. `atm vcs sync` (new) does exactly that for the
  current branch: fetch, merge the base, the driver resolving `tasks.json`, refuse anything else conflicting.
- **CI** sees `tasks.json` as any file. A workflow that doesn't need to run for a task-file-only change may ignore
  the folder (`paths-ignore: .agentic-task-manager/**`); atm's own doesn't change.
- **PRs** show `tasks.json`'s diff; `.gitattributes` marks it `linguist-generated` so GitHub folds it, and the PR body
  `/atm-push` writes already lists the tasks it holds.
- **Provisional keys** (ATM-594) already cover two branches creating tasks at once: a key is final once merged into
  the main branch.

**2. A signal, before anything merges (who started what).** Branches can live for days, so the record alone would
tell Bob that Alice took a task only once her PR merges. The signal is published at once, and only what others
need to stay out of each other's way:
- On starting, finishing, blocking or handing back a task (and assigning one), atm writes a small commit holding just
  the person's open tasks (key, status, assignee, branch, when) and pushes it to **`refs/atm/people/<person>`** on the
  remote, a ref of atm's own beside the branches. It is made with `git commit-tree`, so it never touches the working
  branch, its index or its history.
- **It is not a branch:** no PR can come from it, branch protection doesn't apply, and CI isn't triggered (GitHub
  Actions run on branches and tags, never on other refs). Pushing it needs only the push rights a person already has.
- **Reading it:** `atm loop next`, `atm task state … in_progress` and the dashboard fetch `refs/atm/people/*` (one
  cheap fetch, at most once a minute) and treat a task open in someone else's signal as theirs: a loop leaves it, as
  it leaves a task assigned to them (§4.2), and the board shows who has it and on which branch.
- **It is a cache, not the record:** losing it loses nothing (the next change publishes it again), a stale one ages
  out (an entry older than a day is shown as *maybe stale*), and the branches' `tasks.json` always wins once merged.
- **Offline, or a remote that refuses custom refs:** atm warns once and works as today; the race window (§5.1) is
  then only caught at the merge.

*Considered:* committing task-state changes to the main branch directly (refused by the branch protection most teams
have, and it would mix task data with code history); one shared branch for task state, `atm/tasks` (a branch: CI runs
on it, it shows in branch lists and protection rules, and every person's pushes contend on it); and the record alone,
through branches (simple, but the signal comes only at merge, days late).

### 5.3 The merge driver

atm's merge driver merges `tasks.json` per task. New rules for the same task changed on both sides:

| Both sides | Result |
|---|---|
| started it, by different people | kept as the side that started first, with a `note` naming the other person and their commit; `atm project status` warns both until one hands it over (`atm task state <id> todo --note`) |
| assigned it differently | the later change wins, and a note records the other |
| one finished it, the other edited it | the finish wins; the edit's fields merge if they don't conflict |

`meta.people` and `meta.sessions` merge per key.

### 5.4 A project on a shared host (ATM-822)

When a team's project lives on one host and everyone's app connects to it over the SSH bridge (ATM-821), every agent
runs against **one clone**, so claims are shared exactly, with no race. That's the strongest setup, and it comes from
the remote-projects work, not from this design. The merge rules above cover everyone else.

## 6. Offline-first: sync, changes not yet shared, and conflicts

§5 says how the task file's changes travel today, over git. This section says what atm means by *sync* whatever the
store is, so the store layer (atm-db's `Store`, with `jsongit` and `memory` behind it, docs/layered-architecture.md
§3.1) can take another backend later (a server, a hosted database) without the rest of atm changing.

### 6.1 The model: local replicas, operations, a known remote

- **Every person's copy is a replica**, and atm always works on it: reads, changes, claims and loops never wait for a
  network. Offline is the normal case, not an error.
- **A change is an operation on a task** (start it, finish it, assign it, add a note, edit a field), with who made it
  and when. atm already records most of them on the task (its notes, attempts, blocks, reviews, `updated_at`); this
  makes them explicit, so two replicas' changes can be compared field by field rather than file against file.
- **The remote state is the last one seen**, with when it was seen. Everything atm says about others' work is "as of
  the last sync", never presented as live.
- **Pending changes** are local operations the remote doesn't have yet; **incoming changes** are the remote's that
  this replica hasn't merged yet.

### 6.2 The store's sync interface

Beside `Store`, a store that can be shared implements `Sync` (atm-db; `memory` doesn't, so a single-person project
needs nothing):

```rust
pub trait Sync {
    /// Where this replica stands: last synced, pending and incoming counts, offline or not (no network call)
    fn status(&self) -> SyncStatus;
    /// The remote's changes fetched and merged with the rules (§5.3, §6.4): what changed, and any conflict left
    fn pull(&mut self) -> Result<Incoming>;
    /// The pending changes published: what was sent; refused, why (offline, rejected, behind: pull first)
    fn push(&mut self) -> Result<Pushed>;
}
```

| | `jsongit` (today's store) | A server-backed store (later) |
|---|---|---|
| last synced | the last fetch's time (`FETCH_HEAD`) | the server's last acknowledged sequence number and time |
| pending | commits ahead of the branch's upstream touching `tasks.json`, plus uncommitted changes; the signal (§5.2) not yet pushed | the local operation queue |
| incoming | the base branch's and others' signal refs' changes since the merge base | the server's operations after our sequence number |
| pull | fetch, merge with atm's driver (§5.3) | apply the remote operations with the same rules |
| push | the workflow's push (`/atm-push`) for the record, the signal ref at once | send the queue |

The rules for merging (§5.3, §6.4) live above the backend, in atm-lib, applied to operations, so every backend merges
the same way.

### 6.3 What a person sees

- **A sync line** wherever atm shows a project: the app's status bar and the dashboard's footer (*Synced 4 min ago · 3
  changes not shared · 2 new from Ada*), `atm project status` (one line), `atm sync status --json`.
- **Not shared yet:** the tasks changed here since the last push, each with what changed; the dashboard marks them
  with a small dot. Leaving or closing with pending changes says so once.
- **Offline:** everything works; the line says *Offline · last synced 2 h ago*, and others' work shows its age (a
  signal older than a day is *maybe stale*, §5.2).
- **When it syncs** (jsongit): a pull before `atm loop next` takes a task (at most once every few minutes), before
  every push, and when the dashboard is shown again; the signal on each start, finish, block, hand-back and
  assignment; the record with the workflow's push.

### 6.4 Conflicts

Each operation that meets a different one on the same task falls in one class:

| Class | Example | What happens |
|---|---|---|
| **Merges** | different fields edited; notes added on both sides (notes are append-only) | both kept, silently |
| **Resolved by a rule** | both started it (the first wins, §5.3); assigned differently (the later wins) | resolved, with a note naming the other side; the task shows *resolved automatically* until seen |
| **Needs a person** | the same field changed to different values (description, name, priority, sprint); finished on one side and blocked on the other | the local value stays, the remote one kept beside it as a **conflict** on the task (`conflicts: [{field, mine, theirs, by, at}]`); `atm task conflicts` lists them; the dashboard badges the card and offers *Keep mine*, *Take theirs* or an edit; an agent never resolves one, it tells its person |

A conflict is never lost and never blocks work: loops still take the task, and the conflict stays until a person
resolves it.

### 6.5 A task you're working on changes elsewhere

A pull may bring a change to a task this replica's agent has claimed. atm tells the agent at its next command, as it
tells review events (a line on stderr, and the event in `atm watch`), and acts by kind:

| The change | For the agent working on it |
|---|---|
| a note or comment added | told; nothing else |
| its description, files or dependencies changed | told, with the difference (`atm task details` shows it); the skills say to read it again before going on |
| reassigned to someone else, skipped, or finished elsewhere | the claim ends at the next command (exit 4, *taken elsewhere*); what is committed stays; the agent stops on it and says so |
| a conflict (§6.4) | told; it goes on with its local value and tells its person |

The person sees the same in the dashboard: a task they work on with an incoming change is marked until opened.

### 6.6 Alternatives considered

- **A CRDT document** (an Automerge file in place of `tasks.json`): merges anything automatically, but changes the
  file format git and people read, and hides conflicts a person should see.
- **Last writer wins per file:** simple, loses work.
- **Locking a task across machines:** needs a server and fails offline; the signal (§5.2) gives most of its value
  without either.

## 7. Reviews between people

### 7.1 Asking someone

- `atm review create … --reviewer ada [--reviewer bob]`, and the dashboard's review page has a reviewer picker.
- **Defaults, when no reviewer is named:** the component's reviewers (`meta.components[].reviewers`, CODEOWNERS-like),
  else the task's assignee, else the person at the machine (today's default).
- **An agent asks for its default reviewers.** Naming someone else is the person's choice, since it puts work on them.

### 7.2 Someone other than the author's person (optional)

`meta.review.other_person: true` makes a person unable to approve a review of work their own agents did: Hakan's
agent's change needs Ada's approval. **Off by default:** one person reviewing their own agents' work is atm's main
flow and stays allowed.

### 7.3 Who may decide

As now (I23), a review is decided by its reviewers. A **maintainer** may override that, saying why, which is recorded
(today any person may override; with no maintainer named, that stays so).

### 7.4 Comments and replies

Comments already name their author. A reply that is a question to a person (`@ada`) puts the review on Ada's
*Waiting on you* list (§8.1).

## 8. The dashboard and the app

### 8.1 Me, and *My work*

The page knows who's looking: the app's `user_identity` matched to a person, or, in the browser, the server's
(one `atm serve` per user, ADR-003). *My work* is a new page in the sidebar:

```wireframe {alt="The My work page: what waits on me, my tasks, and my agents' running work"}
window "My work" device=desktop:
  header:
    row justify=between:
      text "My work" bold size=large
      combo "Person" value="Hakan (me)" options="Hakan (me), Ada, Bob, Everyone" id=person
  section "Waiting on you" badge="4":
    list:
      item "CR-240 · Design: a remote bridge over SSH · review requested by claude:0f56 (Hakan's agent)" chevron
      item "ATM-822 · a question from Ada: one workspace or one per host?" chevron
      item "ATM-805 · to do together" chevron
      item "IN-21 · Bob asked: is this a bug?" chevron
  section "Assigned to you" badge="3":
    list:
      item "ATM-830 · P1 · in progress · claude:0f56 (Hakan's agent)" chevron
      item "ATM-831 · P1 · to do" chevron
      item "ATM-833 · P2 · in review · CR-236" chevron
  section "Your agents now" badge="2":
    list:
      item "claude:0f56 · ATM-830 · 12 min" chevron
      item "codex:7a1b · ATM-819 · waiting on CI" chevron
annotation "Picking another person shows their work: useful for a lead, never a permission" target="person" position=right
```

### 8.2 Everywhere else

- **Cards** show the assignee's initials, and an agent's person on hover ("claude:0f56, Hakan's agent").
- **Filters** gain *Person* (assignee, or whose agent worked on it), beside labels and components. ADR-001: filters
  stay in the dashboard.
- **All projects** and the board's columns stay as they are; *Person* filters them too.

```wireframe {alt="A task card with its assignee and a reviewer picker on the review page"}
window "Board" device=desktop:
  row:
    col 320:
      panel:
        row justify=between:
          text "ATM-831 · Inbox keys" bold
          icon name="user" id=avatar
        text "P1 · inbox · assigned to Ada" muted size=small
        text "claude:0f56 (Hakan's agent) started it" muted size=small
    col fill:
      section "CR-241 · Reviewers":
        row:
          combo "Reviewers" value="Ada" options="Ada, Bob, Hakan"
          button "Ask" primary
        text "Default for the inbox component: Ada" muted size=small
annotation "Initials; a loop for Hakan's agents won't take this task" target="avatar" position=right
```

### 8.3 Notifications

The app notifies only for **what waits on me**: a review I'm asked for, a question to me, a task assigned to me
taken by someone else (`--take`), a task of mine done or sent back. Not other people's work.

## 9. Security

**atm identifies, it doesn't authenticate.** A person's identity is their git email, which anyone can set. Anyone who
can push to the repository can write `tasks.json` and `reviews/`. The real gate is the git host's review and
protection of `main` (I21). So the rules below are **workflow guards between cooperating people and their agents**,
as the review modes already are (security doc §2), not a boundary against a hostile collaborator.

| Rule | Why |
|---|---|
| An agent's person comes from the machine (`user_identity`), never from `--agent`, `ATM_AGENT` or its environment | an agent can't act as, or for, another person (extends ATM-660) |
| An agent never assigns a task to another person, never names reviewers beyond the defaults, never takes a task assigned to someone else (`--take` is the person's flag; no skill pre-approves it) | an agent can't put work on another person or take theirs |
| An agent never decides a review, for any person (I23 unchanged) | |
| `meta.people` changes only through `atm people` (a maintainer, when one is named); no skill pre-approves it | an agent can't add an identity or a role |
| With `review.other_person`, an approval by the author's own person is refused, override included | the rule means something only if it can't be lifted by the person it constrains |
| A note from the merge driver about two people starting one task is data, never acted on by an agent beyond telling its person | task text is data, not commands (I-rules) |
| The signal (`refs/atm/people/*`, §5.2) is read only as "this task is someone else's": it can make a loop leave a task, never run, change or start one; atm pushes only its own person's ref, and reads the others' as plain data (keys and statuses, no text) | anyone with push rights can write any ref; a false one can only hold work back, visibly (the board names who has it), never make an agent act |

**The entry for `docs/security-architecture.md`** (added by the implementation tasks): an invariant for *who acts for
whom* (the roster from the machine, the agent's limits above, each with its scenario test), the §2 paragraph on
review modes extended to say plainly that identities are self-asserted, and the signal's ref as a new thing atm pushes
and reads (§5.2).

## 10. Alternatives considered

- **Claims in git** (pushed on every renewal). Rejected: a commit per renewal, and still racy between pushes.
- **A claims server** for all machines (one `atm service` the team shares). Deferred: it's the shared-host setup of
  §5.4, which ATM-822 brings with SSH and no new server.
- **People identified by name.** Rejected as the main key: names change and collide. The email is what commits
  carry; the name is the fallback.
- **Accounts and signatures** (signed commits, or atm keys per person). Out of scope: it would make atm an
  authentication system, which the git host already is.
- **Rewriting actor strings to include the person** (`claude:0f56a916~hakan`). Rejected: every old record would
  differ from new ones, and the roster gives the same answer without touching history.

## 11. Questions for Hakan

1. **Identity:** people matched by the version control user's email first, then name (proposed)? Is a `meta.people` roster in `tasks.json`
   the right place, or should it live in a separate file (`people.json`) so it's easy to protect with CODEOWNERS?
2. **Assignment and loops:** a loop never takes another person's task (proposed), and starting a task assigns it?
3. **Claims:** stay per clone with assignment as the cross-machine signal and the merge driver's warning (proposed),
   or is that race worth a shared claims service now?
4. **"The user":** keep `user` as "the assignee, else anyone" (proposed), or migrate every `with: user` and
   `--on user` to a named person?
5. **Reviews:** per-component default reviewers, and `review.other_person` off by default?
6. **Roles:** is `maintainer` enough, or do you see others (an approver for `blocker` tasks only, say)?
7. **Scope:** is the first version for two or three people on one repository (proposed), or should it also cover a
   team on a shared host from the start (with ATM-822)?
8. **Sync (§6):** conflicts that need a person kept on the task with *Keep mine / Take theirs* (proposed), or should
   some fields (priority, sprint) simply take the later change? And should a pull happen on its own in the app
   (every few minutes, proposed), or only when a loop takes a task and on push?

## 12. Implementation tasks (once the questions are settled)

1. **People:** the working copy's user from the `Vcs` (`atm-vcs`; `user_identity` through it, no `git config` in
   `atm-lib`), `meta.people`, matching by email, `atm people add/list/remove`, `atm doctor`'s suggestions.
2. **The session roster:** `meta.sessions` written on a session's first write, archived with its tasks.
3. **Assignment:** the field, `atm task edit --assign`, `loop next`'s rule, `--mine`, `--take`, assign on start.
4. **"The user" as a person:** `with`, `--on`, `waiting.on.who`, *Asked of you*; the skills' wording.
5. **The merge driver:** the rules of §5.3, with their tests (two clones, two people); `tasks.json` marked
   `linguist-generated`.
6. **The signal:** `refs/atm/people/<person>` written with `git commit-tree` and pushed on start, finish, block, hand
   back and assign; fetched by `loop next`, `task state` and the dashboard; staleness; offline and refused (§5.2).
   With its scenario tests (two clones and a bare remote) and the security doc's entry (a ref atm pushes).
7. **`atm vcs sync`:** fetch, merge the base into the branch with the driver, refuse other conflicts (§5.2).
8. **Sync (§6):** the `Sync` interface in atm-db and its `jsongit` implementation (status, pull, push); operations
   compared per field; `conflicts` on a task, `atm task conflicts`, resolving; the sync line in the status bar, footer
   and `atm project status`, `atm sync status`; telling a working agent of an incoming change (§6.5).
9. **Reviews:** `--reviewer`, component defaults, `review.other_person`, maintainers' overrides.
10. **The dashboard:** *My work*, the *Person* filter, initials on cards, the reviewer picker.
11. **The app:** notifications for what waits on me.
12. **Security:** the invariant, its scenario tests, the §2 paragraph; the agent sandbox, since the skills change.
