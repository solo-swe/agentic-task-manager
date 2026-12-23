# Design: the inbox as a collection of the task store (ATM-1167)

- **Status:** draft for review with Hakan, 2026-12-20; round 2 (CR-518): notes and a conversation instead of the
  inbox's questions and answers, `became` read from `from`, the global quick add, other tools (Appendix A), and the
  decisions taken (§11).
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
  T -- "from (an item's tasks are read from it)" --> I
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
- **What the inbox had and tasks didn't** becomes a task feature any task can use (§4): a **conversation** of threads,
  as a code review's, beside the notes, which stay a flat list; `from` for any task (an item's tasks are read from it,
  no new relation); and `from_project` (left by another project).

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
| Notes and the conversation (§4.1) | yes | yes |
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
  (Replaced by [ADR-020](adr/ADR-020-a-collection-is-a-task-attribute.md): one store of every item, `collection` a
  task field, and a filtered view of the store for each collection.)
  `Store::inbox` and `ChangeData::inbox` go: a change to an item is a change to its collection's store. A change that
  touches both (inject: the item's status, and the tasks' `from`) runs on both under one lock (`json-git`: both files in one
  change; sidedb: one transaction).

### 2.4 Challenged: how other tools hold incoming work

Appendix A has the survey. Four shapes come out of it, and the collection is one of them:

| Shape | Who does it | For atm |
|---|---|---|
| **A. A separate entity** | atm today; GitHub's Discussions beside its issues | What this design removes: two models, two UIs, a conversion between them. |
| **B. A triage status in the one set** | Linear (*Triage*, a status category of a team), Plane (*Intake*: pending, accepted, declined, duplicate, snoozed) | Simplest model: no collection at all. But an accepted item *becomes the task*, keeping its key, while atm's triage makes several tasks of one item (or merges it into one) and keeps `ATM-IN-N` as its name. And every rule would ask "is it in triage?": the check this design is meant to remove, moved from a type to a status kind. |
| **C. A type with its own workflow, one numbering** | Jira (a workflow scheme maps a workflow to each work type in a space), GitHub's issue types | Items would be `ATM-N`, mixed into the tasks' numbers, and the claims, loop and sprint rules would still need exceptions per type. |
| **D. A container with its own key, numbers and workflow** | Jira spaces, Linear teams, Plane projects, Todoist's Inbox (a project like any other) | **This design.** One record and one UI, its own key and numbers, and the differences in one place, the policy. |

What D takes from the others:
- **From B:** the inbox is out of the tasks' views by default (Linear hides triage issues unless a filter asks for
  them): the Tasks page shows only `tasks`. A duplicate is a resolution that links to the original (Linear, Plane),
  as `duplicate_of` already does. Later, if wanted: a triage owner (Linear's rotating responsibility) and snooze
  (Plane).
- **From C:** a collection's vocabulary is its own, as a Jira work type's workflow is.
- **From Jira's split** (*split to* and *split from*, one link read from both ends) and GitHub's sub-issues: an item's
  tasks are one link, `from`, read from both ends (§4.2).
- **From Todoist:** a global quick add (§5.1).

The weak point of D, to keep in mind: an item never becomes the task itself, so the item and its task are two
records. That is today's model, and triage's one-to-many makes it the right one; a move between collections could be
added later if a single item should become a task as it is.

## 3. From an inbox item to a task record

| Inbox item today | As a task of `inbox` |
|---|---|
| `id` (`IN-12`) and `number` | `number` in the collection; key `ATM-IN-12` |
| `text` (Markdown, up to 20,000 characters) | `description` (Markdown, CompMD). A task's description has no length limit of that size today: the inbox keeps its own, by policy |
| (no title; the list shows the text's first line) | `name`, set from the text's first line when the item is added, editable (decided, §11) |
| `state` | `status`: `created`, `injected`, `discarded` |
| `reason` (discarded) | the skip's reason, as a task's (`atm task state … skipped --reason`) |
| `tasks` (injected) | not stored: the tasks whose `from` names the item (§4.2) |
| `created_by`, `created_at`, `updated_*`, `decided_*` | the task's `created_by`, `created_at`, `updated_*`; decided is `completed_*` or `skipped_at` |
| `replies` | the conversation (§4.1): each question a thread, its answers replies, each note a note |
| `from_project` | `from_project` (§4.3) |
| (none) | labels, dependencies, related, files, history: there for items too |

The task made from an item keeps `from` (its *From the inbox* link), as today.

## 4. What the inbox had, as features of every task

### 4.1 Notes and the conversation

The inbox's replies invented a question-and-answer protocol of their own (a reply of the kind question, an answer
naming it). Two plainer things replace them, on every task, as two sections of the task's details:

**Notes: a flat list, as today.** atm's records of what happened (handoff, outcome, review, rejection, failure, answer)
and anyone's note. No replies, no threads. Their limit goes from 500 characters to **20,000**, Markdown, as a
description's or a comment's: the 500 kept `tasks.json` small, and with archiving and sidedb that matters less than
cutting a handoff short. An inbox item's notes (today's replies of the kind note) are notes.

**The conversation: threads, as a code review's** (ADR-018's chains, without the code anchor):
- a **thread** is a first comment and its replies, in order; each comment has its id, who and when, Markdown up to
  20,000 characters, and `from_project` when another project's agent wrote it;
- **a thread is a discussion or an issue.** Starting it, its author ticks **Issue** when it needs an outcome (a
  question to answer, a change to make); a reply can tick or untick it, the latest one counting, as Gerrit's
  *Resolved* box does (Appendix A.3). A discussion has no state and asks nothing of anyone;
- **an issue is open until resolved.** Whoever started it, or a person, resolves it; an agent never resolves a
  person's issue (I23's rule, as in reviews);
- **waiting on:** an open issue started by someone other than the requester (the task's `created_by`) waits on the
  requester: *Question for you* on an item another project left, *Waiting on you* in that project. One the requester
  started waits on the project, shown as an open issue on the card, for no one in particular. Derived, never stored;
  it replaces `open_questions` and `waiting_on_requester`. Discussions never make anyone wait;
- **who may write** is the policy's: on `inbox` as today (the replies design §3: the requester, a person here, and an
  agent only in triage with the user); on `tasks`, people and agents alike;
- **no edit, no delete,** as today: a wrong comment is corrected by the next.

A block's questions (`atm task state … blocked --question`) stay as they are in this design. They are the next thing
the conversation could take over: a block's question as a thread, its answer the reply that resolves it. That is a
follow-up, not part of this work.

### 4.2 An item's tasks: `from`, read from both ends

No new relation. A task already records the inbox items it was made from (`from`, `sources` in the code). It becomes a
list of task references (`ATM-IN-12`, `ATM-1167`; another project's too, ADR-007), and the other end is read from it:
an item's tasks are the tasks whose `from` names it, as Jira's *split from* and *split to* are one link read from both
ends. So:
- **injecting** writes `from` on the tasks and moves the item to `injected`; the item stores nothing more;
- **splitting a task** later is the same link: the new tasks' `from` names it;
- **on `json-git`,** the reverse is read from the loaded collections (atm reads both files anyway); **on sidedb,** `from`
  is a link, and links are read from both ends.

The task relations stay four, as today: dependencies, related, `duplicate_of`, `from`.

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
- **The quick-add box stays** above the inbox's board, as today: Enter adds an item as a card in Created, and the box
  keeps the focus. The Tasks board doesn't get one (decided, §11); the quick add (§5.1) is the other way in.
- **Cards and details are the task's,** reading the collection's policy for what to show: no sprint, priority, claim
  or review badges on an item; its conversation's state (*Question for you*, *Waiting on the requester*) and its tasks
  (§4.2) instead. The details get two sections under the description, for every task: **Notes**, the flat list, and
  **Conversation**, its threads with a reply box on each and a box to start one (the review page's chains, reused,
  without the code; today's `InboxThread.svelte` goes).
- **The moves are the details' actions,** from the policy: Discard (asking the reason) and Restore for an item, the
  status moves a task has today. Inject stays the triage skill's.
- **Task editing, built once for both collections:** the details get an Edit mode for the name, the description (a
  Markdown editor with CompMD's preview), labels, priority and type (where the collection has them), dependencies,
  related tasks and files. What may be edited, and by whom, is the policy's: an item's text while it is open, by a
  person. It goes through a new route, `PATCH …/tasks/<key>`, as `atm task edit` does, with the write routes' guards
  (I11: the Host check, the server's `Origin`, the session token, at most 1 MB, `deny_unknown_fields`, as the user).
  This is atm's first editing of tasks in the dashboard, and the start of editing generally: the same Edit mode is
  what later tasks build on.
- **Asked of you** (another project's questions about what this project left there) is a filter of the list, *Waiting
  on you*, reading the conversations across the registered projects as today.
- **The sidebar's badge** is the collection's open count plus the threads waiting on you, from the summary as today.

### 5.1 The quick add

A shortcut opens a small dialog to jot an item down from anywhere, as Todoist's global Quick Add does:

```wireframe {alt="The quick add: a project picker set to the last one used, and a text box with the focus"}
window "Add to the inbox":
  row justify=between:
    combo "Project" value="agentic-task-manager" id=project
    text "Enter adds · Esc closes" muted
  input placeholder="Jot something down…" id=text
annotation "The last project used, remembered" target="project" position=right
annotation "Has the focus: start typing at once" target="text" position=right
```

- **In the dashboard,** a key (one the keyboard shortcuts don't use yet, chosen in the build task) opens it on any
  page.
- **In the app, globally:** a system-wide shortcut opens it over whatever has the focus, with the app in the
  background. This needs Tauri's global-shortcut plugin, a new dependency for the user to approve when its task
  starts.
- **The project** is the last one used, remembered on this machine; the picker lists the registered projects. The
  text box has the focus, so typing starts at once; Enter adds the item to that project's inbox (its first line its
  name, §3) and closes the dialog, Shift+Enter is a new line, Esc closes it.
- It adds through the same route as the inbox's box (a person adding, the policy's rule), so nothing new is allowed.

## 6. CLI, routes and the app

- **`atm task …` takes the collection** where it matters (`--collection inbox`; `ATM-IN-…` keys name it already).
- **`atm inbox …` stays, as wrappers of the task commands with `--collection inbox`:** `add`, `edit`, `list`, `show`,
  `discard`, `inject`, `restore`, `reply`. The triage skill, `docs/agent/` and people keep the words they know; each
  is a line that calls the task command on `inbox` (`atm inbox list` is `atm task list --collection inbox`). No rule
  lives in them.
- **Notes and the conversation:** `atm task note` (as today, its limit raised), `atm task comment <key> [--reply-to
  <thread>] [--issue | --no-issue]` and `atm task resolve <key> <thread>`; `atm inbox reply` wraps `atm task comment`.
- **Routes:** the task routes serve both collections (`…/projects/<id>/tasks?collection=inbox`, an item by its key).
  The inbox's own routes (`…/inbox`, its decisions and replies) go, as the dashboard is their only client; the
  conversation's routes serve every task (`POST …/tasks/<key>/comments`, and its resolve). The app's commands follow
  the routes (I27).
- **`atm project status`** keeps its line, *Inbox: 3 open, 1 question waiting on you*, and never lists items under
  *Next*: the loop's selection reads only collections whose policy has the loop.

## 7. Migration

- **`atm db migrate`** rewrites `inbox.json` and `inbox-archive.json` as task files of the `inbox` collection, item by
  item as §3 says, numbers and keys kept; every reply a comment of the conversation, so `rN` stays `cN` (a question an
  issue thread, its answers replies to it, a note a thread with no issue); `tasks` as `from` on those tasks. It is
  staged, not committed, as its other moves are. Until it runs, the inbox collection reads the old file as empty, never
  writes over it, and `atm doctor` names it (ATM-1170).
- **An older atm meets the new files:** they have no `items` list, so an older atm refuses them ("the inbox: no list
  of items") rather than misreading them (decided, §11: refusing is enough). Machines of one project upgrade together,
  once.
- **sidedb:** `atm db convert` (ATM-1086) writes both collections; nothing inbox-specific.
- **What goes:** `atm-common`'s `inbox` module (`InboxItem`, the record and view types, about 870 lines), atm-db's
  inbox merge driver (`inbox_merge.rs`, 420), `Store::inbox` and `ChangeData`'s inbox copies, atm-lib's `inbox.rs` as
  rules of its own (its rules become the policy and the conversation's, about 880 lines), the inbox routes (240), most of
  `atm inbox`'s code (710, left as names), and the dashboard's inbox page, thread and API module (about 1,040).

## 8. What it changes in the plan

- **ATM-1081** (the task store on sidedb): the schema's `task` kind has the indexed `collection` field, and statuses
  are items of their collection.
- **ATM-1164** (the inbox on sidedb): rewritten (decided, §11) as a check that the `inbox` collection works on sidedb
  (its CLI scenarios on `store = sidedb`, the conversation and `from` as links).
- **ATM-1086** (convert): carries both collections, with nothing inbox-specific.
- **ATM-1166** (search): searches a collection, so the inbox's search comes with the tasks'.
- **ADR-017 §1:** "the inbox goes with the task store" holds by construction: it is in the task store.

## 9. The ADR

ADR-019 records:
- a project's task store holds collections, each with its vocabulary, key prefix, numbers and policy; two, `tasks`
  and `inbox`, fixed in code;
- the inbox is the `inbox` collection: `InboxStore` and the inbox's own types, driver and routes go (it replaces
  ADR-013 §1.1);
- every task has notes (a flat list, up to 20,000 characters) and a conversation (threads, those ticked *Issue* resolved as a review's);
  the inbox's questions and answers go;
- `from` is a list of task references read from both ends; an item's tasks are not stored; `from_project` is a task
  field;
- one UI for every collection, its policy deciding what shows and who may change what;
- `atm inbox …` kept as wrappers of the task commands on `inbox`.

## 10. Build tasks

In order, each green on its own:
1. **Collections in the model and the JSON store:** `Collection` with its vocabulary, key prefix, counter and policy;
   the `Store` opened per collection; `inbox.json` read as a task file; the rules reading the policy (claims, the loop,
   sprints, reviews, who may add and edit). No behavior change for tasks.
2. **Notes, the conversation, `from` and `from_project` on every task:** the notes' limit raised; threads with their
   rules (who writes, who resolves, waiting on); `from` as task references read from both ends; `atm task comment`
   and `atm task resolve` (and `atm inbox reply` wrapping it), `--json`, the routes.
3. **The inbox moved:** `atm db migrate`'s rewrite, `atm inbox …` as wrappers, the task routes serving the collection,
   the inbox's own code removed; the triage skill checked (its commands keep their names); the security document;
   the agent sandbox run, as the skill's input changes shape.
4. **Task editing:** the `PATCH` route with its guards, the app's command, and the details' Edit mode, for both
   collections, by the policy.
5. **The Inbox page as the collection's board and list:** the quick-add box on the board, the cards and details by the
   policy, the Notes and Conversation sections in the details, *Waiting on you*; the old page removed; e2e specs and
   screenshots.
6. **The quick add (§5.1):** the dialog and its key in the dashboard, the last project remembered; in the app, the
   global shortcut (Tauri's global-shortcut plugin, once its dependency is approved).
7. **ATM-1164 rewritten** to the `inbox` collection on sidedb.

## 11. Decisions

Settled in CR-518's first round (Hakan, 2026-12-20):
- **An item's name** is set from its text's first line when it is added, and editable.
- **`json-git` files:** `inbox.json` and `inbox-archive.json` keep their names, as task files.
- **Mixed atm versions:** an older atm refusing the new files is enough; no release that reads both shapes.
- **No quick-add box on the Tasks board;** a quick add by shortcut instead, global in the app (§5.1).
- **ATM-1164** is rewritten as the inbox collection on sidedb.
- **Notes stay flat, with a far higher limit; a conversation of threads** replaces the inbox's questions and answers
  (§4.1).
- **`atm inbox …`** wraps the task commands with `--collection inbox`.

Proposed in round 2, for Hakan:
1. **The name: `collection`** (Appendix A.2). Every tool's word for this is taken in atm (*project*) or names
   something else (Jira's *space*, a container of everything; Linear's *team*, people; *list* and *board*, atm's
   views). *Collection* is a concrete noun no tool uses for a different idea, and it says what it is: a set of tasks
   of one kind, with its own rules.
2. **Issues and waiting on** (§4.1, round 3): a thread ticked *Issue* needs resolving; an open issue someone else
   started waits on the requester. Only issues make anyone wait.
3. **The notes' limit: 20,000 characters,** as a description's and a comment's.
4. **`from` read from both ends** (§4.2) rather than a stored `became`.

## Appendix A: how other tools do it

What each tool offers that this design touches: where work lives, how incoming work arrives and is triaged, how
items relate, and how people talk about an item. From the tools' public documentation (sources at the end), as of
2026-12.

### A.1 The tools

| Tool | Where work lives | Incoming work | Relations | Talk on an item |
|---|---|---|---|---|
| **Jira** | Spaces (projects until 2025), each with its key and numbers; work types (bug, task, story), a workflow per type through a workflow scheme | No inbox in Jira itself; Jira Service Management's requests and Product Discovery's ideas live in spaces of their own type | Link types, each with two names read from both ends (*blocks* / *is blocked by*; splitting an issue links *split to* / *split from*); sub-tasks | Comments, and since 2025 replies to a comment in Cloud (one level, the community reports); history apart |
| **GitHub Issues** | Repositories; issue types per organization; Projects as views across them | No inbox; Discussions are a separate entity, converted to an issue when they become work | Sub-issues (several levels), dependencies (*blocked by* / *blocking*), duplicates closed as such | Flat comments on issues; threaded replies only in Discussions |
| **Linear** | Teams, each with its key, numbers and workflow statuses | **Triage**, a status category of the team: issues from integrations or from people outside the team land there, hidden from views by default, with a rotating owner and rules | Blocked by, blocking, related, duplicate (the duplicate canceled and merged into the original); sub-issues; a mention in text makes a related link | Comments with replies |
| **Plane** | Projects, each with its key and states | **Intake**: an item is pending until accepted (into a state of the workflow), declined, marked duplicate or snoozed; declined and duplicates stay in Intake for the record | Relations, sub-work items (across projects since 2026) | Comments |
| **Azure DevOps** | Projects; work item types, each with its own states (the process) | No inbox | Links of named types, parent and child | A **Discussion** section, its comments kept in the History field; edits and deletions audited there |
| **Todoist** | Projects; **the Inbox is a project**, where a task goes without one | **Global Quick Add:** a system-wide shortcut on the desktop apps opens a box to type a task; `#` picks a project | Sub-tasks | Comments |

### A.2 What it says for this design

- **A container with its own key, numbers and workflow** is what Jira, Linear and Plane all have; the inbox as one of
  a project's containers is Todoist's model exactly. §2.4 weighs it against Linear's and Plane's triage status.
- **Relations are links read from both ends** everywhere (Jira's link types say it most plainly). So no stored
  `became` (§4.2).
- **Talk is threads; records are a flat list.** Jira added replies, Linear has them, GitHub has them where people
  discuss (Discussions); Azure DevOps keeps the discussion apart from the record of changes. atm's notes are that
  record, and the conversation is the discussion (§4.1). No tool has a question and answer protocol of its own:
  a question is a comment, answered by a reply.
- **Getting work in fast** is a shortcut and a small box (Todoist's global Quick Add), not a form (§5.1).
- **Names:** Jira's *space*, Linear's *team*, Plane's and Todoist's *project*, Azure DevOps's *work item type*. atm's
  *project* is the whole, so the part needs another word: `collection` (§11).

### A.3 Comments that need an outcome

Code review tools have long told a remark from a comment that must be dealt with:

| Tool | How |
|---|---|
| **Gerrit** | Every comment has a *Resolved* box; a thread is unresolved by its latest comment. *Done* and *Ack* are replies with the box ticked. Projects can refuse to submit a change with unresolved comments. |
| **GitLab** | Two kinds of comment: a plain one, and a thread that can be resolved (merge requests; issues since 16.3). |
| **Bitbucket** | A task attached to a comment; a merge check can require every task resolved. |
| **Conventional Comments** | A label says what the comment is (*issue*, *question*, *suggestion*, *nitpick*, *note*), and a decoration whether it blocks (*blocking*, *non-blocking*). |

So the *Issue* box (§4.1) has precedent: Gerrit's *Resolved* box turned around, ticked to say it needs an outcome,
with GitLab's split between a plain comment and a resolvable thread.

Sources: [Jira workflow schemes](https://support.atlassian.com/jira-cloud-administration/docs/configure-workflow-schemes/),
[Jira's split issues](https://confluence.atlassian.com/jirasoftwareserver104/creating-issues-and-sub-tasks-1527941215.html),
[Jira's projects become spaces](https://community.atlassian.com/forums/Jira-articles/Evolving-Jira-terminology-Projects-will-soon-be-Spaces/ba-p/3034977),
[Jira's comment replies](https://community.atlassian.com/forums/Jira-articles/Reply-to-comments-for-meaningful-conversations-in-Jira/ba-p/2961678),
[GitHub issues](https://docs.github.com/en/issues/tracking-your-work-with-issues/learning-about-issues/about-issues),
[GitHub issue dependencies](https://docs.github.com/en/issues/tracking-your-work-with-issues/using-issues/creating-issue-dependencies),
[Linear triage](https://linear.app/docs/triage), [Linear workflows](https://linear.app/docs/configuring-workflows),
[Linear issue relations](https://linear.app/docs/issue-relations), [Plane intake](https://docs.plane.so/intake/overview),
[Azure Boards history and discussion](https://learn.microsoft.com/en-us/azure/devops/boards/queries/history-and-auditing?view=azure-devops),
[Todoist Quick Add](https://www.todoist.com/help/articles/use-quick-add-in-todoist-va4Lhpzz),
[Gerrit's review UI](https://gerrit.googlesource.com/gerrit/+/65030d4aa8aafb5b88afcd3f20349376e1298df2/Documentation/user-review-ui.txt),
[Gerrit's Done and Ack](https://groups.google.com/g/repo-discuss/c/5y2U6Fo8pQ4),
[GitLab comments and threads](https://docs.gitlab.com/user/discussions),
[Bitbucket merge checks](https://confluence.atlassian.com/bitbucket/merge-checks-856691474.html),
[Conventional Comments](https://conventionalcomments.org/).
