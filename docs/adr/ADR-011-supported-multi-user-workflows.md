# ADR-011: Supported multi-user workflows

- **Status:** proposed, 2026-12-05; with [ADR-012](ADR-012-atm-changes-for-multi-user-workflows.md), which says how
  atm supports them, replaces `docs/multi-user-design.md` (ATM-838's first draft)
- **Context:** ATM-838. Today atm assumes one person and their agents per project. This record says which ways of
  working together atm supports: the scenarios and what each requires. It decides nothing about atm's design; ADR-012
  proposes one model for all of them.
- **Sources for the list beyond the first three:** Kanban's pull system and swarming
  ([Businessmap](https://businessmap.io/blog/agile-swarming), [TechBeacon](https://techbeacon.com/agile-swarm-how-design-shareable-work-software-project-teams)),
  Shape Up's fixed cycles for small teams ([Basecamp](https://basecamp.com/shapeup/2.2-chapter-08)), and InnerSource's
  contributor and trusted-committer roles ([InnerSource Commons](https://innersourcecommons.org/learn/learning-path/contributor/04/),
  [Trimble](https://devguide.trimble.com/innersource/innersource-roles/))

## Terms

| Term | Meaning |
|---|---|
| **Person** | someone who works on the project: they plan, decide, review, and run agents |
| **Agent** | a harness session (`claude:0f56a916`) working **for one person**: the person at the machine it runs on |
| **Pod** | a few people who own work together; a project may have several |
| **Team** | everyone on the project |
| **Owner** (of a sprint) | who the sprint's work belongs to: the team, a pod, or one person |
| **Assignee** (of a task) | the person a task belongs to within its sprint |
| **Mine** | for a person: tasks assigned to them, and unassigned tasks of sprints they own (alone or in a pod) |
| **Pull / push** | taking others' changes into my copy / sharing mine. Two kinds travel: the **signal** (who holds which task, now; small, pushed at once, never conflicts) and the **record** (the task file's changes, which travel with the work through branches and merge) |

## The workflows

### W1. Team-owned sprint

The whole team works on one sprint. At planning, tasks are assigned to people; each person's agents work through
that person's tasks.

Each person's loop runs on their own machine and repeats the same steps for every task: pull, take the task, do it,
review it, push and merge. Two reviews happen, at different times:
- **The task's review**, inside the loop: each task's code review, as its review mode asks (`blocker`: before the
  loop goes on; `async`: while it goes on). This is where a task's change is reviewed.
- **The sprint review**, once, at the end: the tasks whose review mode is `batch` (done without a review of their
  own, waiting for this one) and the sprint's report. It is today's end-of-sprint review, held by the team.

```mermaid
flowchart TB
  P[Plan the sprint together: assign each task to a person] --> PP[Push the plan]
  PP --> S[Start the sprint]
  S --> A1
  S --> B1
  subgraph Ada[Ada's machine]
    subgraph LA[Ada's agents' loop, over Ada's tasks]
      A1[Pull: merge main into Ada's branch] --> A2[Take Ada's next task, push the signal]
      A2 --> A3[Do the task, commit it on Ada's branch]
      A3 --> A4[The task's review, by its review mode]
      A4 --> A5[Push the branch, PR and CI, merge into main]
      A5 --> A1
    end
  end
  subgraph Bob[Bob's machine]
    subgraph LB[Bob's agents' loop, over Bob's tasks]
      B1[Pull: merge main into Bob's branch] --> B2[Take Bob's next task, push the signal]
      B2 --> B3[Do the task, commit it on Bob's branch]
      B3 --> B4[The task's review, by its review mode]
      B4 --> B5[Push the branch, PR and CI, merge into main]
      B5 --> B1
    end
  end
  LA -- Ada's tasks done --> R
  LB -- Bob's tasks done --> R
  R[Sprint review: the batch tasks and the report, together] --> C[One person closes the sprint for the team]
```

How often the loop goes round its push and merge step is the person's choice (each task, every few tasks, or once at
the end, as the loop's push options say today); the less often, the longer a branch drifts from main and the more
there is to merge. The signal is pushed at each start and finish whatever that choice is, so others always know who
holds what.

**Branches.** Each person works on a remote branch of their own for the sprint (`dev/<sprint>/<person>`), never on
one they share: two people pushing to one branch would have to pull before every push and would meet each other's
half-done work. A person may also split their work into a branch per task; what matters is that only one person
pushes to a branch. Where the branches merge depends on how the team releases:
- **Into main**, each through its own pull request and CI, when main is always releasable.
- **Into the sprint's branch** (`dev/<release>`), when a sprint is released as one: each person's branch merges there
  through a pull request, and the sprint's branch reaches main through one pull request at the release, as this
  repository works today with one person.

- **W1.1** A task can be assigned to a person at planning, and reassigned later by a person.
- **W1.2** A person's loop takes only their own tasks, and unassigned ones only if they say so; an unassigned task
  their loop starts is assigned to them first, so it is theirs before any work begins.
- **W1.3** The dashboard toggles between the whole sprint and one person's view of it (their tasks only).
- **W1.4** The sprint's progress and report stay the team's: one report for all. The team may hold the sprint review
  together (the batch tasks and the report), but one person closes it (they ask their agent, as today), for
  everyone: any member of the team, or a maintainer.
- **W1.5** Each person's work travels on branches only they push to (a branch per person per sprint, or per task),
  merging into main or into the sprint's branch; atm requires no particular naming.

### W2. Individual-owned sprints

Sprints, not tasks, are given to people. Several sprints are active at once, each owned by one person, and each works
as a single-person sprint does today.

Each owner runs W1's loop alone, over their own sprint, and plans, reviews and closes it alone. What the owners share
is the backlog they plan from and the code their sprints change.

```mermaid
flowchart TB
  B[(Backlog)] --> PA
  B --> PB
  subgraph Ada[Ada's machine]
    PA[Pull, plan 'Inbox v2', check overlap with active sprints, push the plan] --> SA[Start it]
    SA --> A1
    subgraph LA[Ada's agents' loop, over 'Inbox v2']
      A1[Pull: merge main into dev/inbox-v2] --> A2[Take the sprint's next task, push the signal]
      A2 --> A3[Do the task, commit it on dev/inbox-v2]
      A3 --> A4[The task's review, by its review mode]
      A4 --> A5[Push the branch]
      A5 --> A1
    end
    LA -- sprint done --> RA[Ada's sprint review: her batch tasks and report]
    RA --> MA[PR and CI, merge dev/inbox-v2 into main]
    MA --> CA[Ada closes her sprint]
  end
  subgraph Bob[Bob's machine]
    PB[Pull, plan 'Sync', check overlap, push the plan] --> SB[Start it]
    SB --> LB[Bob's agents' loop over 'Sync': the same steps, on dev/sync]
    LB -- sprint done --> RB[Bob's sprint review]
    RB --> MB[PR and CI, merge dev/sync into main]
    MB --> CB[Bob closes his sprint]
  end
```

- **Reviews.** Each task's review in the owner's loop, as in W1; the sprint review is the owner's alone, over their
  sprint's batch tasks and report.
- **Pull.** Before planning: the backlog is shared, and two owners may want the same task. In the loop, main is merged
  into the sprint's branch at each round, so another sprint's merged work reaches this one early, while it is small.
- **Push and merge.** The plan is pushed right after planning, so another owner planning next sees the task gone from
  the backlog. The sprint's branch is pushed each round (a backup, and others can look); it merges into main once,
  through a pull request, when the sprint ends, or in pieces as its tasks are done when main must stay current.
- **Branches.** A sprint has one owner, so its branch is the owner's: `dev/<sprint>`, which only they push to.

- **W2.1** A project can have several active sprints at once, each with an owner.
- **W2.2** A person's loop takes their own active sprints' tasks by default; another person's sprint only when named.
- **W2.3** Inside an owned sprint, tasks need no assignment: everything in it is its owner's.
- **W2.4** Each owner plans, starts and closes their own sprint; a sprint's report is its own.
- **W2.5** The project's overview shows every active sprint with its owner; the dashboard opens on the viewer's.
- **W2.6** Sprints run in parallel only where their work doesn't overlap: **the boundary between them is the
  component** (the parts of the project, by their files). Two sprints touching the same component, worked apart for
  days, end in rework rather than a merge. Before a sprint starts beside others, atm checks whether their tasks
  share components (or files) and, if they do, says which and suggests another way: run the overlapping sprint after
  the other, move the overlapping tasks to one of them, or work the two together as one pod's sprint (W3).

### W3. Pod-owned sprints

A hybrid of W1 and W2: a few people own a sprint together, several pods' sprints run at once, and inside each sprint
tasks are assigned as in W1.

Inside a pod, its members work as a W1 team on their pod's sprint; between pods, the sprints run side by side as W2's
do. So the boxes nest one level deeper: a pod holds its members' machines, and each machine holds its person's loop.

```mermaid
flowchart TB
  subgraph Core[Pod 'Core' · sprint 'Sync' on dev/sync]
    subgraph Ada[Ada's machine]
      subgraph LA[Ada's loop: ATM-901, and ATM-903 if she starts it first]
        A1[Pull: merge dev/sync into dev/sync/ada] --> A2[Take Ada's next task, push the signal]
        A2 --> A3[Do the task, commit it on dev/sync/ada]
        A3 --> A4[The task's review]
        A4 --> A5[Push, PR and CI, merge into dev/sync]
        A5 --> A1
      end
    end
    subgraph Bob[Bob's machine]
      LB[Bob's loop: ATM-902, the same steps on dev/sync/bob]
    end
    LA -- done --> R1
    LB -- done --> R1
    R1[The pod's sprint review, together] --> M1[PR and CI, merge dev/sync into main]
    M1 --> C1[One member closes 'Sync']
  end
  subgraph App[Pod 'App' · sprint 'Menus' on dev/menus]
    LC[Cy's loop: ATM-910, as in W2] --> M2[PR and CI, merge dev/menus into main]
  end
```

- **Reviews.** Each task's review in its person's loop; the sprint review is the pod's, held by its members together,
  and one of them closes the sprint (W1.4).
- **Pull.** Inside the pod, as W1: the pod's sprint branch is merged into a member's branch at each round, and the
  signal is pulled before a loop starts an unassigned task (ATM-903 above). Across pods, as W2: before planning, and
  main merged into the pod's sprint branch, so pods meet each other's work early.
- **Push and merge.** A member's branch merges into the pod's sprint branch through a pull request as often as they
  choose (W1); the pod's sprint branch merges into main when the sprint ends, as W2's sprint branch does.
- **Branches.** Two levels: the pod's sprint branch (`dev/<sprint>`), which only pull requests change, and a branch
  per member under it (`dev/<sprint>/<person>`), which only that member pushes to. W2.6's overlap check applies
  between pods' sprints.

- **W3.1** A pod is a named group of people; a sprint can be owned by a pod.
- **W3.2** Within a pod's sprint, tasks are assigned to its members (W1.1); unassigned ones are any member's to take.
- **W3.3** Several pods' sprints are active at once (W2.1); a person in two pods sees both as theirs.
- **W3.4** The views of W1.3 exist per pod too: the pod's sprint, and one member's part of it.

### W4. Pull from a shared sprint (Kanban-style)

Nothing is assigned ahead. Whoever is free starts the next ready task, and starting it makes it theirs. Optionally,
each person holds at most a few tasks at once.

Everyone's loop takes from the same pool, so this is the workflow where starts collide, and the loop's first step is
to learn what others have started. Work flows one task at a time: each task is merged on its own, soon after it is
done, so nobody's work waits for anyone else's.

```mermaid
flowchart TB
  subgraph Ada[Ada's machine]
    subgraph LA[Ada's agents' loop, over the shared sprint]
      A0{At Ada's limit?} -- no --> A1[Pull the signal, if over a minute old]
      A1 --> A2[Start the next ready task nobody holds: it is Ada's, push the signal at once]
      A2 --> A3[Branch task/ATM-920 from main, do the task, commit]
      A3 --> A4[The task's review]
      A4 --> A5[Push, PR and CI, merge into main]
      A5 --> A0
      A0 -- yes --> AW[Wait for a review or a merge to free a place]
      AW --> A0
    end
  end
  subgraph Bob[Bob's machine]
    LB[Bob's loop: the same steps; it skips ATM-920, held by Ada, and takes ATM-921]
  end
  A2 -. signal .-> LB
```

- **Reviews.** Each task's review in its loop. A Kanban flow has no sprint review of its own: where the team still
  runs the pool as a sprint, its end is W1's sprint review; otherwise batch-mode tasks don't fit this workflow, and its
  tasks are reviewed one by one.
- **Pull.** The signal, before every start (at most a minute old), since every start can collide. Main, at each new
  branch: a task's branch starts from the latest main.
- **Push and merge.** The signal at once on every start, finish and hand-back. The task's branch is pushed and merged
  into main as soon as the task's review passes: one task per merge, the shortest drift of any workflow.
- **Branches.** A branch per task (`task/<key>`), made from main when the task starts and pushed only by the person
  who started it. A person's limit (W4.3) counts each task they hold until it is merged.

- **W4.1** Starting an unassigned task makes it the starter's person's, visibly to everyone, before any merge.
- **W4.2** Two people starting the same task on two machines is detected and resolved without losing either's work.
- **W4.3** An optional limit on how many tasks a person holds at once; a loop at its limit takes nothing new.

### W5. Swarming on one task

Several people, with their agents, work on one large task together: one leads, the others help (a design with a
prototype, a release, a hard bug).

The lead runs the task as their own; the helpers take parts of it. Their work meets on the task's branch, which the lead
owns, and reaches main once, as the task.

```mermaid
flowchart TB
  subgraph Ada[Ada's machine: the lead, ATM-930's assignee]
    subgraph LA[Ada's work on ATM-930]
      A1[Start ATM-930, branch task/ATM-930 from main, push it] --> A2[Do Ada's part, commit, push]
      A2 --> A3[Review and merge the helpers' PRs into task/ATM-930]
      A3 --> A2
      A3 -- all parts in --> A4[The task's review, of the whole]
      A4 --> A5[PR and CI, merge task/ATM-930 into main]
    end
  end
  subgraph Bob[Bob's machine: a helper]
    subgraph LB[Bob's loop on his part]
      B1[Pull: merge task/ATM-930 into task/ATM-930/bob] --> B2[Do Bob's part, commit, note it on the task]
      B2 --> B3[Push, PR into task/ATM-930]
      B3 --> B1
    end
  end
  A1 -. branch .-> B1
  B3 -. PR .-> A3
```

- **Reviews.** Two levels: the lead reviews each helper's pull request as it merges into the task's branch, and the
  task's own review, by its review mode, covers the whole change once all parts are in.
- **Pull.** Helpers merge the task's branch into theirs before each step, so they build on each other's merged
  parts; the lead merges main into the task's branch when it is behind.
- **Push and merge.** Helpers push and open a pull request per part; notes on the task travel with them and merge.
  Only the lead changes the task's status and merges the task's branch into main.
- **Branches.** The task's branch (`task/<key>`), which only the lead pushes to and helpers' pull requests change, and
  a branch per helper under it (`task/<key>/<person>`).

- **W5.1** A task has one assignee (who leads it and answers for it) and may name helpers.
- **W5.2** A helper's agents may work on it (on their own branch) without taking it from its assignee.
- **W5.3** The task's notes and history show who did what.

### W6. Maintainers and contributors

A project with maintainers who plan and decide, and contributors who take tasks and send their work for review
(InnerSource, open source, a lead with a team).

Two kinds of loop run: the maintainers' (plan, then decide and merge what contributors send) and each contributor's
(take a task, do it, send it). Contributors never merge their own work; a maintainer does, after deciding its review.

```mermaid
flowchart TB
  subgraph Mai[A maintainer's machine]
    M1[Pull, plan the sprint, assign or open tasks to contributors, push the plan] --> M2[Decide reviews of contributors' PRs]
    M2 -- approved --> M3[CI, merge into main]
    M2 -- changes --> M2
    M3 --> M2
    M2 -- sprint done --> M4[Sprint review, close the sprint]
  end
  subgraph Con[A contributor's machine]
    subgraph LC[The contributor's loop]
      C1[Pull main] --> C2[Take a task assigned or open to them, push the signal]
      C2 --> C3[Branch, do the task, commit]
      C3 --> C4[Push, PR: the task's review, by a maintainer]
      C4 -- changes asked --> C3
      C4 -- merged --> C1
    end
  end
  M1 -. plan .-> C1
  C4 -. PR .-> M2
  M3 -. merged .-> C4
```

- **Reviews.** Every contributor's task is reviewed by a maintainer, whatever its review mode (W6.2): the review is
  the pull request's, and its decision is the maintainer's. A maintainer's own tasks follow their review mode. The
  sprint review and the close are the maintainers'.
- **Pull.** Contributors: main, before taking each task, so they work from the current plan and code. Maintainers:
  before planning.
- **Push and merge.** Contributors push their branch and open a pull request per task; a maintainer merges it once
  approved and green. The plan is pushed right after planning, by maintainers only.
- **Branches.** A branch per task in the contributor's name (`<person>/<key>`), or in their fork where they can't push
  to the repository; only they push to it.

- **W6.1** People can have roles; a maintainer plans sprints, assigns tasks and decides reviews; a contributor works
  on tasks and asks for review.
- **W6.2** A review can require someone other than the person whose agents did the work.
- **W6.3** A contributor's agents never change the plan (sprints, assignments, other people's tasks).

### W7. Hand-over

A person hands their open work to someone else: going on leave, a shift ending in another time zone, a change of
focus.

A hand-over is not a loop but a moment in one: the giver's loop stops, their work is pushed as it stands, and the
receiver's loop picks it up from there.

```mermaid
sequenceDiagram
  participant GA as Ada's agent
  participant A as Ada
  participant R as The remote
  participant B as Bob
  participant BA as Bob's agent
  A->>R: hand over ATM-940 to Bob, with a note: the signal and the plan, at once
  A->>R: push dev/sync/ada, with the work in progress committed
  GA->>GA: next command: ATM-940 is Bob's now, so it stops on it and says so
  BA->>R: pull the signal and dev/sync/ada
  BA->>BA: merge dev/sync/ada into dev/sync/bob, read the note
  BA->>BA: go on with ATM-940 in Bob's loop
```

- **Reviews.** A task in review stays in review: the receiver answers its comments and adds its rounds from then on.
  An open sprint review goes with an owned sprint to its new owner.
- **Pull.** The receiver pulls the signal and the giver's branch before starting anything handed over.
- **Push and merge.** The hand-over is pushed at once (the signal and the plan), and so is the giver's branch, with
  everything committed. Nothing is merged by the hand-over itself.
- **Branches.** The receiver merges the giver's branch into their own and goes on there; the giver stops pushing to
  theirs, which is deleted once its work is merged. So a branch still has one person pushing to it.

- **W7.1** A person can hand over one task, or everything they hold (tasks and owned sprints), to another person.
- **W7.2** A hand-over carries a note; work in progress stays committed; the new owner's agents pick it up.
- **W7.3** An agent working on a handed-over task stops on it at its next command and says so.

## When each workflow pulls and pushes

How often a copy syncs is a trade: syncing often costs a network round and interrupts; syncing rarely lets two people's
changes drift apart, and the longer they drift, the more conflicts there are to resolve. The workflows differ in how
much their people's work can collide, so each syncs as often as its collisions need, and no more.

| | Can collide on | Pull | Push the signal | Push the record | Without syncing, a copy can go |
|---|---|---|---|---|---|
| **W1** team sprint | an unassigned task two people start; the plan, if edited by two | before planning, and before a loop starts an unassigned task | on every start, finish, block, hand-back, assignment | with the work (each person's branch); the plan once, right after planning | long, on assigned tasks (nobody else takes them) |
| **W2** personal sprints | the backlog, when two people pull tasks into their sprints; **the code, when two sprints share a component** (rework, not a merge: W2.6 keeps them apart) | before planning a sprint | as W1 | with the work | longest, as long as the sprints share no component |
| **W3** pod sprints | within a pod as W1; across pods as W2 | as W1 inside the pod | as W1 | as W1 | as W1 inside a pod, as W2 across pods |
| **W4** pull | the shared pool: every start can collide | **before every start** (a fresh signal, at most a minute old) | **on every start, at once** | with the work, each task merged on its own | only as long as no task is started |
| **W5** swarm | one task: notes (they merge), its status (only the assignee changes it) | before each helper's step on the task | as W1 | with the work, on each person's branch | long for notes; status is the assignee's |
| **W6** maintainers | the plan (maintainers) and the work (contributors), apart | contributors before taking a task; maintainers before planning | as W1 | contributors with their pull requests; maintainers' plan once, after planning | long: contributors meet the plan through review |
| **W7** hand-over | the handed-over work, until the receiver has it | the receiver, before starting | the hand-over, **at once** | the hand-over, at once | not across a hand-over |

- **SR1.** The signal makes collisions rare: a start is seen by others within a minute, before anything merges.
- **SR2.** Pulling before a start is needed only where someone else could start the same task (W1's unassigned
  tasks, W4's pool, W7's receiver); a person's own assigned task or own sprint never needs it.
- **SR3.** Planning is the one shared edit: it is pulled before and pushed right after, so it doesn't drift.
- **SR4.** Offline, every workflow keeps working; what can collide is caught at the next merge and resolved by
  ADR-012's rules, never lost (R4).

## What every workflow requires

- **R1. One person stays as simple as today.** A project that names no second person sees no change: no roster,
  owner or assignment to set up.
- **R2. Every agent works for exactly one person,** the person at the machine it runs on. It can't act as, or for,
  another.
- **R3. Offline first.** Everyone works on their own copy, always; sharing happens when they sync, and the dashboard
  says what isn't shared yet and what came in.
- **R4. Nothing is lost.** Two people's changes to one task merge, or are resolved by a stated rule with a note, or
  are kept side by side for a person to choose. Never silently dropped.
- **R5. Me and everyone.** Every view can show the whole project or one person's part of it, and "waiting on you"
  means the viewer.
- **R6. Questions and shared work name a person.** A task done together with "the user", a question, and *waiting
  on* name which person, or anyone.
- **R7. Reviews ask named people,** with defaults, and the rule of who may decide.
- **R8. atm identifies, it doesn't authenticate.** The git host stays the security boundary; atm's rules keep
  cooperating people and their agents out of each other's way.
- **R9. One model.** The workflows are uses of one model, not modes to switch between: a project can move from W1 to
  W3, or mix W2 and W4, without migrating its data.

## Which workflow needs what

| Needs | W1 | W2 | W3 | W4 | W5 | W6 | W7 |
|---|---|---|---|---|---|---|---|
| People named once | ● | ● | ● | ● | ● | ● | ● |
| Task assignee | ● | | ● | ● (at start) | ● | ● | ● |
| Task helpers | | | | | ● | | |
| Sprint owner (person) | | ● | | | | | ● |
| Sprint owner (pod) | | | ● | | | | |
| Several active sprints | | ● | ● | | | | |
| A loop scoped to "mine" | ● | ● | ● | ● | ● | ● | ● |
| Start makes it mine, seen across machines | | | ● | ● | | ● | |
| Limit on tasks held | | | | ● | | | |
| Roles | | | | | | ● | |
| Review by another person | | | | | | ● | |
| Hand-over | ● | ● | ● | ● | ● | ● | ● |

## Out of scope

- **Accounts, sign-in and permissions enforced by atm:** the git host's job (R8).
- **Time tracking, estimates and capacity planning.**
- **Several projects' sprints planned together** (a program over projects): a later record, on workspaces.
