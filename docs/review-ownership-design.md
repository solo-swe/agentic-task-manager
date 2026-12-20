# Reviews that survive sessions, machines and people (ATM-974)

Status: proposed, for review with Hakan. It designs the two cases ATM-974 still holds after it was narrowed on
2026-12-19: **a review outlives its agent's session** (ATM-IN-49) and **several people, on both stores**. An approval
staying valid is built (ATM-1112), overrides are designed apart (ATM-1116), and who is on a task (owner, worker and
heartbeat, no lock) is decided in [ADR-017 §4](adr/ADR-017-atm-on-sidedb.md#4-who-is-on-a-task-owner-worker-heartbeat-and-no-lock).
This document puts those pieces under one model of who a review belongs to, and lists the build.

## 1. Where it gets stuck today

### 1.1 A review belongs to the session that opened it

A review's `author` is an `Actor`, and an agent's actor is its session (`claude:b9a31f8c`). Three parts of atm key on
it:

| Where | What it does | Code |
|---|---|---|
| **Adding a round** | only the author: "only CR-7's author adds its rounds" | `atm-review/src/rules/table.rs` (the `Round` arm) |
| **Asking for the review, changing its summary** | only the author | the same table |
| **The watch's decisions** | a decision counts as the agent's when it is its own review, or names a task it started | `review_listen/work.rs`, `decision_about_my_work` |
| **The watch's comments** | a comment counts when it is in the agent's review's tasks, its working copy, or a chain it wrote in | `review_listen/work.rs`, `watch.rs` |
| **The reminder** | open reviews that are its own, or name a task it started or finished | `review_listen/lease.rs`, `open_and_changed` |
| **What it has read** | a watch's cursor, keyed on the project and the agent | `review_listen/cursor.rs`, `watch_key` |

The reminder and the watch already widened from the author to "a task it started" (ATM-600). That widening is why
the current session hears CR-500 to CR-503. It doesn't cover what IN-49 met:
- **A new session never started the task.** CMD-332 was taken over while in review: the new session never ran
  `in_progress` on it, because a task in review can't be started. So it isn't "a task it started", and the review isn't
  its own. Nothing of atm's counts it as the session's, and the reminder never fires.
- **Even when it hears, it can't answer.** A comment asking for a fix needs a round, and only the author adds one. The
  agent has to ask the person to take the task back to in progress, or to open a new review (the CMD incidents' five
  steps).
- **Its cursor starts empty.** A new session's watch starts from now. What came while no one listened is caught only
  because the first watch reports "what changed since the last watch", which is the *old* session's last watch, not
  read by anyone.
- **No one is told.** atm knows whether a watch runs (each watch's lease, 60 s). It asks that only for the agent
  running a command, about its own reviews. The person approving CR-415 had no way to see that nothing would act.

### 1.2 Several people

**On review folders (`json-git`, the shared branch of ADR-014).** Machine A's agent opens CR-7 and pushes. Person B
pulls, reviews it on their dashboard and approves:
- The decision is written to B's review folder and B's `tasks.json` (the task's review state). Nothing pushes it: the
  dashboard never runs git. B has to commit and push, or their next loop does.
- A's watch follows A's files. It learns of the decision only when A pulls, and A's agent pulls only before its next
  task. An agent waiting on that review (a `blocker` task) waits until someone pulls by hand.
- Whose decision it is works already: the decision names B, `decides` accepts any person not the author, and I23
  refuses an agent. The approval's validity (ATM-1112) is by commits, so it holds across clones: a commit A made
  after the approved round makes it stale when the two meet.
- The watch's lease and cursor are in A's state folder. B can't know whether anything on A listens.

**On sidedb** (ADR-017 §6). The review and the task sync within a minute, with no push. A's watch follows the change
feed, so the decision reaches A's agent within a minute of B's write. What's still missing is the same as above: the
review must be A's *current* agent's, and B must be able to see whether that agent listens.

## 2. The model

### 2.1 A review belongs to its task, and answers to the task's worker

- **The worker of a review** is who works on its task now. ADR-017 §4 gives every task a `worker`. Until that field is
  built, the worker is the actor who last *took* the task: who started it, or who adopted its review (§2.2). For a
  review of several tasks (a batch), each task's worker answers for its own files, as the watch already sorts comments
  by task.
- **The author stays** as who opened the review: a fact in its history, shown on the page, and the "anyone but its
  author" side of who decides (§2.3). It no longer gives anyone rights.
- **Every rule that keys on the author keys on the worker instead:** adding a round, asking for the review, changing
  its summary, and what the watch, the reminder and the inbox count as one's own.
- **A review with no worker yet** (an old one, or a task no one took) answers to its author, as today, so nothing
  already open changes.

### 2.2 Taking a task takes its review

- **Taking a task** (start, take over, `atm loop next --claim`) makes the taker the worker of the task's open reviews,
  in the same write. A task in review is taken by **adopting** its review, since in review it can't be started.
- **`atm review adopt CR-7`** makes the agent running it the review's worker. **`--orphaned`** adopts every open review
  in the project that no one listens to (§2.4) and whose tasks the agent may take. Both:
  - inform and never refuse (ADR-017 §4): adopting a review whose worker listens is allowed, says whose it was, and that
    worker is told at its next command, as a take-over of a task is;
  - are recorded in the review's history ("taken over by `claude:310896f7` from `claude:b9a31f8c`") and in its tasks'
    notes;
  - carry over the read position: the adopter's watch starts from the old worker's cursor for that review, so its first
    run tells it everything that came since the old worker last read. The other reviews' cursors are the adopter's own.
- **A person** may adopt a review too: they become its worker, and the agents' reminders stop counting it.
- **Handing a task over hands over its review.** ADR-017 §4's take-over of the task does both, with no second step.

### 2.3 Who decides, and when a decision counts

These are today's rules, said once for every case:
- **Only a person decides** (I23). An agent's decision is refused, whoever's machine it is on.
- **Who may decide:** the review's named reviewers; with none named, any person but its author. The worker is never
  asked to approve its own work, so a person who adopted a review can't decide it either.
- **A decision is the person's who made it**, recorded with their name, wherever they made it. On `json-git` it
  travels as the review folder and `tasks.json` do; on sidedb it syncs.
- **It counts for its task** while nothing was committed on the task after the approved round (ATM-1112), across clones
  as on one machine.

### 2.4 Someone is listening, or everyone knows no one is

- **Listening** means the review's worker has a watch running: its lease holds.
- **An open review with no one listening** (no worker's lease holds, or the worker is gone) is said:
  - by `atm status` and `atm project status`: "2 open reviews have no one listening: CR-415, CR-413";
  - by the agent's stderr nudge, to **any** agent in the project, not only the worker: "CR-415 has no one listening:
    `atm review adopt CR-415` if its task is yours to take". So a new session hears of its predecessor's reviews on its
    first command;
  - by the dashboard, on the review page beside Approve and in the review list: "No one is listening: nothing will act
    on this until an agent takes it over." Approving stays possible: an approval doesn't need anyone to act on it right
    away.
- **Across machines** the worker's lease isn't known on another machine:
  - on `json-git` the dashboard on B says "listening: not known here (CR-7 is `claude:…`'s on another clone)", from the
    worker recorded in the review;
  - on sidedb the worker's **heartbeat** (ADR-017 §4) carries whether its watch runs: a watch renews the heartbeat with a
    `listening` flag, so B sees within a minute whether A's agent listens.

### 2.5 A decision reaching the first machine

- **sidedb:** nothing to add. The decision syncs, A's watch follows the change feed and ends with the decision line.
- **`json-git`:** the shared branch is the only way between the clones. Two small steps make it work without anyone
  remembering:
  1. **B's decision is pushed with B's next sync.** In a shared project (`meta.workflow.shared`), the dashboard says
     after a decision "Pushed with your next pull and push", and B's loop commits and pushes the review folder with
     `tasks.json`, as it does task statuses (ADR-014's step 4).
  2. **A's watch looks upstream.** In a shared project, a running watch fetches the shared branch every few minutes
     (no merge, no change to A's files) and reads the review folders it changed. A decision or comment found there ends
     the watch with its line, marked `"upstream": true`, and the agent pulls before acting on it (the skills say so).
     Fetching is a network call the watch makes in the background, never a command waiting on it. *Open question Q3.*

## 3. What each front end shows

| | Today | With this design |
|---|---|---|
| `atm review show` | author | author, **worker** (and whether it listens, on this machine), its history of takes |
| `atm review adopt` | none | new (§2.2) |
| `atm status`, `atm project status` | open reviews, waiting on whom | the same, plus "no one listening" |
| stderr nudge | your reviews, when you don't watch | yours (as worker), plus the project's unlistened reviews, to any agent |
| `atm loop next --json` `watch` | `open`, `since_last_watch` | adds `orphaned`: open reviews no one listens to |
| dashboard, review page | author | worker and listening, beside Approve; "taken over by" in its history |
| dashboard, review list | status | a "no one listening" mark |

## 4. What the skills and `docs/agent/` say

- `docs/agent/reviews.md`: a review answers to its task's worker. When the nudge names an unlistened review whose task
  you may take, adopt it, start your watch, and answer what it tells you. A comment a review asks of you is yours to
  answer with a round, whoever opened the review.
- `docs/agent/claims.md` (or what replaces it with ADR-017 §4): taking a task takes its open reviews.
- `docs/agent/shared.md`: in a shared project, a watch line marked `upstream` means pull before you act.
- The loop and do-task skills: at the start, if `watch.orphaned` names reviews of tasks in your selection, adopt them
  before taking new work.

The skill change goes through the agent sandbox before the release PR (AGENTS.md, Security).

## 5. The build, in order

1. **The review's worker** (atm-review, atm-lib): a `worker` on the review header, written by a take and by
   `atm review adopt`, falling back to the author when empty. The rules table's author checks become worker checks.
   Unit tests per rule and per store (the store contract), and the CLI suite's take-over scenario. *P0.*
2. **Adoption** (atm-lib, atm-cli): `atm review adopt CR [--orphaned]`, the history entry, the task note, the old
   worker told, the cursor carried over; starting or taking over a task adopts its open reviews. *P0, after 1.*
3. **No one listening** (atm-lib, atm-cli, dashboard): the signal in status, the nudge to every agent, `watch.orphaned`,
   the review page and list. *P1, after 1.*
4. **Docs and skills** (`docs/agent/`, skills): §4, then the sandbox run. *P1, after 2 and 3.*
5. **Decisions across clones on `json-git`** (atm-lib, skills): the decision pushed with B's next sync, and the watch
   fetching upstream (if Q3 is yes). *P2, after 2.*
6. **On sidedb**: the heartbeat's `listening` flag and the watch on the change feed. Part of the sidedb store's build
   (ADR-017), not a task of its own here: a note on that build task. *With sidedb.*

## 6. Questions for the review

- **Q1. A `worker` beside the `author`, or the author moving?** Proposed: keep the author as who opened the review, and
  add the worker. The other way (the author field moving on a take) loses who opened it, and the decide rule ("anyone
  but its author") would then let the original author decide their own work once someone else took it.
- **Q2. Adopting a review whose worker listens:** proposed allowed, recorded and told (ADR-017 §4's "inform, never
  refuse"). The alternative refuses it unless the old worker is idle, which is a lock in all but name.
- **Q3. The watch fetching upstream on `json-git`:** proposed yes, in shared projects only, every five minutes. Without
  it, a decision made on another clone reaches the agent only at its next pull, and a `blocker` task waits for a person
  to pull by hand.
- **Q4. The "no one listening" nudge to every agent:** proposed yes, once per review per session, with the adopt
  command. The alternative, only to agents whose selection holds the task, misses a new session that hasn't picked
  anything yet.
