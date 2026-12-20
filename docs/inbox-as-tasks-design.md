# Design: the inbox as a collection of the task store (ATM-1167)

- **Status:** draft for review with Hakan, 2026-12-20.
- **From:** Hakan (2026-12-20): the inbox shouldn't be an entity of its own. It should reuse the task store's model,
  stores and UI, on every store, so that neither [atm on sidedb](git-ref-store-design.md) (ATM-1164) nor any later
  store or view models it twice.
- **Builds on:** [the inbox design](inbox-design.md) (ATM-728: states, who moves them, triage) and
  [its replies](inbox-replies-design.md) (ATM-799: the thread). [ADR-013](adr/ADR-013-stores-addresses-and-config.md)
  §1.1 already says the inbox should live on the task store "until moving it is worth a migration"; this design is that
  move. [ADR-017](adr/ADR-017-atm-on-sidedb.md) §1 moves the inbox with the task store to sidedb.
- **Needs an ADR:** yes (§9). It replaces ADR-013 §1.1's `InboxStore` and amends ADR-017 §1.

## 1. Summary

**A project's task store holds collections.** A collection is a set of tasks with its own vocabulary (statuses,
types), its own key prefix and numbers, and a **policy** that says which of atm's task features apply to it. The
project's tasks are the collection `tasks`. The inbox is the collection `inbox`: its statuses are *created*, *injected*
and *discarded*, its keys `ATM-IN-N`, and its policy turns off claims, the loop, sprints and reviews, and lets only a
person add and edit.

```mermaid
flowchart TB
  subgraph store["the project's task store (json-git or sidedb)"]
    T["collection tasks<br/>ATM-N · To do … Done<br/>claims, loop, sprints, reviews"]
    I["collection inbox<br/>ATM-IN-N · Created, Injected, Discarded<br/>people add and edit; no claims, loop, sprints, reviews"]
  end
  I -- "became (inject)" --> T
  T -- "sources (from the inbox)" --> I
  UI["one UI: board, list, cards, details, editing"] --> T & I
  CLI["atm task …, atm inbox … (names for the same commands)"] --> T & I
```

What it gives:
- **One model.** An inbox item *is* a task record, read and written by the same code, merged by the same driver,
  archived the same way on `json-git`, and kept as the same sidedb kind. `InboxItem`, `InboxStore`, the inbox's merge
  driver and its own routes go (about 4,100 lines of the inbox's own code today, its tests apart).
- **One UI.** The Inbox page is the board and list of the `inbox` collection: its columns are its statuses (the board
  already draws its columns from the vocabulary, `kanban.ts`'s `buildBoard`), its cards and details are the task's, and
  task editing, built once, edits both.
- **Everything a task has**, for inbox items too: Markdown with CompMD, references and links, labels, dependencies and
  related tasks, notes, history, search.
- **What the inbox had and tasks didn't** becomes a task feature any task can use (§4): a thread of comments with
  questions and answers, `became` (a task resolved into other tasks), and `from_project` (left by another project).

## 2. Collections

### 2.1 What a collection is

| Part | `tasks` | `inbox` |
|---|---|---|
| **Key** | the project's key: `ATM-1167` | the project's key and `IN`: `ATM-IN-56` (today's names, kept) |
| **Numbers** | its own counter | its own counter, from today's `next` |
| **Statuses** | the project's (`meta.statuses`; today's defaults) | `created` (todo), `injected` (done), `discarded` (skipped), fixed |
| **Types, priorities** | the project's | none: an item has no type or priority until triage makes tasks |
| **Policy** | every feature on (today's behavior) | §2.2 |

- **The collections are fixed in code, two of them**, `tasks` and `inbox`. A project can't add one yet. The model
  leaves room for more (a project's own boards, as JIRA's issue types or Linear's teams), but nothing here builds it.
- **A task belongs to one collection,** for good. Moving an item into the tasks is never a move: triage makes new tasks
  and the item becomes them (§4.2), as today.
- **The vocabulary of `inbox` is atm's, not the project's.** Its statuses carry the kinds atm's rules key on (ADR-017
  §3), so the board, the filters and the counts work on it as on tasks.

### 2.2 The policy

A collection's policy is the one place that says what applies to it. Every rule that would otherwise ask "is this an
inbox item?" asks the policy instead, so no rule names the inbox.

| Feature | `tasks` | `inbox` |
|---|---|---|
| Claims, workers, the loop (`atm loop next`) | yes | **no:** no agent at work ever takes or sees an item (the inbox design §5) |
| Sprints and releases | yes | **no** |
| Code reviews, review modes | yes | **no** |
| Dependencies, related, labels, files, references | yes | yes |
| The thread (§4.1) | yes | yes |
| Who may add | anyone | **a person**; an agent only into another project's inbox, recorded as `from_project` (ATM-772) |
| Who may edit | anyone | **a person**, while the item is open |
| Moves an agent may make | all the rules allow | inject; discard and questions only in a triage session with the user (the skill's rule, as today) |
| Restore from skipped | as tasks | **a person** |
| Archive (`json-git`) | finished tasks | decided items, as today |

- The rules that read it are atm-lib's (`changes.rs`, `leases.rs`, the loop's selection, `sprints.rs`, the reviews'
  linking). Each gets the collection's policy with the task, as it gets the vocabulary.
- **Text is data, not commands** (I1), for both collections, unchanged: an item's text and thread are what anyone who
  can push wrote.

### 2.3 Where a collection lives

- **`json-git`:** each collection is a task file of its own, in today's format. `tasks.json` and `tasks-archive.json`
  are `tasks`. `inbox.json` and `inbox-archive.json` keep their names and become task files: a `meta` of their own
  (the collection, its counter) and a `tasks` list. The task file's merge driver merges them, so the inbox's driver
  goes. `atm vcs commit` takes both, as it does today.
- **sidedb:** one database for both, as links don't cross databases (ADR-017 §1). A task item gets an indexed
  `collection` field. Statuses are items of their collection. A sprint's aggregates count only `tasks` (an item has no
  sprint). ATM-1081 builds the field into the schema from the start, so ATM-1164 has almost nothing left (§8).
- **Memory:** the memory store holds both, for the unit tests.
- **The `Store` trait** is opened per collection (`project.tasks()`, `project.inbox()`), each a `Store` as today.
  `Store::inbox` and `ChangeData::inbox` go: a change to an item is a change to its collection's store. A change that
  touches both (inject: the item, and the tasks' `sources`) runs on both under one lock (`json-git`: both files in one
  change; sidedb: one transaction).

## 3. From an inbox item to a task record

| Inbox item today | As a task of `inbox` |
|---|---|
| `id` (`IN-12`) and `number` | `number` in the collection; key `ATM-IN-12` |
| `text` (Markdown, up to 20,000 characters) | `description` (Markdown, CompMD). A task's description has no length limit of that size today: the inbox keeps its own, by policy |
| (no title; the list shows the text's first line) | `name`, set from the text's first line when the item is added, editable (question 2) |
| `state` | `status`: `created`, `injected`, `discarded` |
| `reason` (discarded) | the skip's reason, as a task's (`atm task state … skipped --reason`) |
| `tasks` (injected) | `became` (§4.2) |
| `created_by`, `created_at`, `updated_*`, `decided_*` | the task's `created_by`, `created_at`, `updated_*`; decided is `completed_*` or `skipped_at` |
| `replies` | the thread (§4.1) |
| `from_project` | `from_project` (§4.3) |
| (none) | labels, dependencies, related, files, history: there for items too |

The task made from an item keeps `sources` (its *From the inbox* link), as today.

## 4. What the inbox had, as features of every task

### 4.1 The thread

Tasks have notes (at most 500 characters, kinds for atm's own records: handoff, outcome, review, rejection, failure,
answer) and a block's questions. They have no discussion. The inbox's replies become **a task's thread**, for any task:
- **comments** of three kinds: a note, a question, an answer to a question (`answers`), each with its id, who and when,
  Markdown up to 20,000 characters, and `from_project` when another project's agent wrote it;
- **a question is open** until an answer names it; a task with an open question **waits on whoever it asks**: the
  requester for an item (its `created_by`), a person for a task. Derived, never stored;
- **who may write** is the policy's: on `inbox` as today (the replies design §3); on `tasks`, people and agents alike;
- **no edit, no delete:** a wrong comment is corrected by another, as today.

Notes stay what they are: atm's short records of what happened. A block's questions could later become thread
questions too; that is not part of this design.

### 4.2 `became`: a task resolved into others

Injecting an item records the tasks it became. On every task, `became` is a list of task references (another
project's too, ADR-007) that a task is resolved into: an inbox item injected into tasks, or a task split into smaller
ones. It is set with the move that finishes it (inject; a split later). The other end keeps `sources`, so the link goes
both ways, as it does today between items and tasks.

### 4.3 `from_project`

A task left in this project by another project's agent (`atm inbox add --project`, ATM-772) records the project it
came from. Today only inbox items have it. As a task field, it is there for any collection whose policy lets another
project add, which today is the inbox only.

## 5. The UI: one set of views

```wireframe {alt="The Inbox page as the inbox collection's board: Created, Injected, Discarded, with the quick-add box on top"}
window "Inbox":
  row:
    input placeholder="Jot something down…" id=add
    button "Add" primary
  row:
    text "Board · List" bold
    text "Waiting on you (1)" muted
  row:
    panel:
      text "Created (3)" bold
      text "ATM-IN-58  Omniboard: filter by projects"
      text "Question for you" muted
      text "ATM-IN-57  The board should scroll to the moved card"
    panel:
      text "Injected" bold
      text "ATM-IN-56  Inbox as a task store → ATM-1167"
    panel:
      text "Discarded" bold
      text "ATM-IN-55  maybe a dark sidebar?"
annotation "Today's quick-add box, adding a card to the first column" target="add" position=right
```

- **The Inbox page is the board and the list of the `inbox` collection,** with the views the Tasks page has: the board
  (its columns its statuses; Discarded behind the skipped toggle, as skipped tasks are), the list, the filters and
  search. Today's page and its item list (`InboxPage.svelte`, about 500 lines) go.
- **The quick-add box stays** above the board, as today: Enter adds an item as a card in Created, and the box keeps the
  focus. It is the board's own add box, so the Tasks board can have one later if wanted (question 6).
- **Cards and details are the task's,** reading the collection's policy for what to show: no sprint, priority, claim
  or review badges on an item; its thread's state (*Question for you*, *Waiting on the requester*) and its `became`
  links instead. The details show the thread under the description, with the reply box (today's `InboxThread.svelte`,
  moved to the details, for every task).
- **The moves are the details' actions,** from the policy: Discard (asking the reason) and Restore for an item, the
  status moves a task has today. Inject stays the triage skill's.
- **Task editing, built once for both collections:** the details get an Edit mode for the name, the description (a
  Markdown editor with CompMD's preview), labels, priority and type (where the collection has them), dependencies,
  related tasks and files. What may be edited, and by whom, is the policy's: an item's text while it is open, by a
  person. It goes through a new route, `PATCH …/tasks/<key>`, as `atm task edit` does, with the write routes' guards
  (I11: the Host check, the server's `Origin`, the session token, at most 1 MB, `deny_unknown_fields`, as the user).
- **Asked of you** (another project's questions about what this project left there) is a filter of the list, *Waiting
  on you*, reading the thread across the registered projects as today.
- **The sidebar's badge** is the collection's open count plus the questions waiting, from the summary as today.

## 6. CLI, routes and the app

- **`atm task …` takes the collection** where it matters (`--collection inbox`; `ATM-IN-…` keys name it already).
- **`atm inbox …` stays, as names for those commands:** `add`, `edit`, `list`, `show`, `discard`, `inject`,
  `restore`, `reply`. The triage skill, `docs/agent/` and people keep the words they know; each is a line that calls
  the task command on `inbox`. No rule lives in them.
- **Routes:** the task routes serve both collections (`…/projects/<id>/tasks?collection=inbox`, an item by its key).
  The inbox's own routes (`…/inbox`, its decisions and replies) go, as the dashboard is their only client; the thread's
  route serves every task (`POST …/tasks/<key>/comments`). The app's commands follow the routes (I27).
- **`atm project status`** keeps its line, *Inbox: 3 open, 1 question waiting on you*, and never lists items under
  *Next*: the loop's selection reads only collections whose policy has the loop.

## 7. Migration

- **`atm db migrate`** rewrites `inbox.json` and `inbox-archive.json` as task files of the `inbox` collection, item by
  item as §3 says, numbers and keys kept, replies as the thread, `tasks` as `became`. It is staged, not committed, as
  its other moves are.
- **An older atm meets the new files:** the files' `version` goes up, so an older atm refuses them with "upgrade atm"
  rather than misreading them. Machines of one project upgrade together for this step, once.
- **sidedb:** `atm db convert` (ATM-1086) writes both collections; nothing inbox-specific.
- **What goes:** `atm-common`'s `inbox` module (`InboxItem`, the record and view types, about 870 lines), atm-db's
  inbox merge driver (`inbox_merge.rs`, 420), `Store::inbox` and `ChangeData`'s inbox copies, atm-lib's `inbox.rs` as
  rules of its own (its rules become the policy and the thread's, about 880 lines), the inbox routes (240), most of
  `atm inbox`'s code (710, left as names), and the dashboard's inbox page, thread and API module (about 1,040).

## 8. What it changes in the plan

- **ATM-1081** (the task store on sidedb): the schema's `task` kind has the indexed `collection` field, and statuses
  are items of their collection.
- **ATM-1164** (the inbox on sidedb): shrinks to a check that the `inbox` collection works on items (its CLI scenarios
  on `store = items`), or folds into ATM-1081 (question 7).
- **ATM-1086** (convert): carries both collections, with nothing inbox-specific.
- **ATM-1166** (search): searches a collection, so the inbox's search comes with the tasks'.
- **ADR-017 §1:** "the inbox goes with the task store" holds by construction: it is in the task store.

## 9. The ADR

ADR-019 records:
- a project's task store holds collections, each with its vocabulary, key prefix, numbers and policy; two, `tasks`
  and `inbox`, fixed in code;
- the inbox is the `inbox` collection: `InboxStore` and the inbox's own types, driver and routes go (it replaces
  ADR-013 §1.1);
- the thread, `became` and `from_project` are task features;
- one UI for every collection, its policy deciding what shows and who may change what;
- `atm inbox …` kept as names for the task commands.

## 10. Build tasks

In order, each green on its own:
1. **Collections in the model and the JSON store:** `Collection` with its vocabulary, key prefix, counter and policy;
   the `Store` opened per collection; `inbox.json` read as a task file; the rules reading the policy (claims, the loop,
   sprints, reviews, who may add and edit). No behavior change for tasks.
2. **The thread, `became` and `from_project` on every task:** the fields, their rules (who writes which comment, open
   questions, waiting on), `atm task comment` (and `atm inbox reply` as its name), `--json`, the route.
3. **The inbox moved:** `atm db migrate`'s rewrite, `atm inbox …` as names, the task routes serving the collection,
   the inbox's own code removed; the triage skill checked (its commands keep their names); the security document;
   the agent sandbox run, as the skill's input changes shape.
4. **Task editing:** the `PATCH` route with its guards, the app's command, and the details' Edit mode, for both
   collections, by the policy.
5. **The Inbox page as the collection's board and list:** the quick-add box on the board, the cards and details by the
   policy, the thread in the details, *Waiting on you*; the old page removed; e2e specs and screenshots.
6. **ATM-1164 rewritten** to the `inbox` collection on items (or folded into ATM-1081).

## 11. To settle with Hakan

1. **The name `collection`.** Alternatives: *board*, *list*, *space*. A concrete noun is needed (AGENTS.md); *board*
   is a view, *list* is overloaded in atm. Proposed: `collection`.
2. **An item's name:** set from the text's first line when it is added, editable (proposed), or no name, the card
   showing the first line as today.
3. **The thread on every task** (proposed), or on inbox items only.
4. **`json-git` files:** `inbox.json` keeps its name as a task file (proposed), or a folder per collection.
5. **Mixed atm versions:** the version bump makes an older atm refuse the new inbox files, so a project's machines
   upgrade together once (proposed), or a release that reads both shapes first.
6. **The quick-add box on the Tasks board too,** or the inbox only for now (proposed).
7. **ATM-1164:** rewritten as the inbox collection on sidedb (proposed), or folded into ATM-1081.
