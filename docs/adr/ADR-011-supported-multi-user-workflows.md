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

## The workflows

### W1. Team-owned sprint

The whole team works on one sprint. At planning, tasks are assigned to people; each person's agents work through
that person's tasks.

```mermaid
flowchart LR
  P[Plan the sprint together] --> A[Assign each task to a person]
  A --> S[Start the sprint]
  S --> L1[Ada's agents loop over Ada's tasks]
  S --> L2[Bob's agents loop over Bob's tasks]
  L1 --> R[Review]
  L2 --> R
  R --> C[One person closes the sprint for the team]
```

- **W1.1** A task can be assigned to a person at planning, and reassigned later by a person.
- **W1.2** A person's loop takes only their own tasks, and unassigned ones only if they say so; an unassigned task
  their loop starts is assigned to them first, so it is theirs before any work begins.
- **W1.3** The dashboard toggles between the whole sprint and one person's view of it (their tasks only).
- **W1.4** The sprint's progress and report stay the team's: one report for all. The team may go through it together,
  but one person closes it (they ask their agent, as today), for everyone: any member of the team, or a maintainer.

### W2. Individual-owned sprints

Sprints, not tasks, are given to people. Several sprints are active at once, each owned by one person, and each works
as a single-person sprint does today.

```mermaid
flowchart LR
  B[(Backlog)] --> SA[Sprint 'Inbox v2' · owner Ada]
  B --> SB[Sprint 'Sync' · owner Bob]
  SA --> LA[Ada's agents loop over Ada's sprint]
  SB --> LB[Bob's agents loop over Bob's sprint]
  LA --> CA[Ada closes her sprint]
  LB --> CB[Bob closes his sprint]
```

- **W2.1** A project can have several active sprints at once, each with an owner.
- **W2.2** A person's loop takes their own active sprints' tasks by default; another person's sprint only when named.
- **W2.3** Inside an owned sprint, tasks need no assignment: everything in it is its owner's.
- **W2.4** Each owner plans, starts and closes their own sprint; a sprint's report is its own.
- **W2.5** The project's overview shows every active sprint with its owner; the dashboard opens on the viewer's.

### W3. Pod-owned sprints

A hybrid of W1 and W2: a few people own a sprint together, several pods' sprints run at once, and inside each sprint
tasks are assigned as in W1.

```mermaid
flowchart TB
  subgraph Pod1[Pod 'Core' · Ada, Bob]
    S1[Sprint 'Sync'] --> T1[ATM-901 → Ada]
    S1 --> T2[ATM-902 → Bob]
    S1 --> T3[ATM-903 unassigned: Ada or Bob]
  end
  subgraph Pod2[Pod 'App' · Cy]
    S2[Sprint 'Menus'] --> T4[ATM-910 → Cy]
  end
```

- **W3.1** A pod is a named group of people; a sprint can be owned by a pod.
- **W3.2** Within a pod's sprint, tasks are assigned to its members (W1.1); unassigned ones are any member's to take.
- **W3.3** Several pods' sprints are active at once (W2.1); a person in two pods sees both as theirs.
- **W3.4** The views of W1.3 exist per pod too: the pod's sprint, and one member's part of it.

### W4. Pull from a shared sprint (Kanban-style)

Nothing is assigned ahead. Whoever is free starts the next ready task, and starting it makes it theirs. Optionally,
each person holds at most a few tasks at once.

```mermaid
sequenceDiagram
  participant A as Ada's agent
  participant atm
  participant B as Bob's agent
  A->>atm: loop next
  atm-->>A: ATM-920 (ready, unassigned) — now Ada's
  B->>atm: loop next
  atm-->>B: ATM-921 (ATM-920 is Ada's now)
  Note over A,B: on two machines, Bob learns of Ada's start before either merges
```

- **W4.1** Starting an unassigned task makes it the starter's person's, visibly to everyone, before any merge.
- **W4.2** Two people starting the same task on two machines is detected and resolved without losing either's work.
- **W4.3** An optional limit on how many tasks a person holds at once; a loop at its limit takes nothing new.

### W5. Swarming on one task

Several people, with their agents, work on one large task together: one leads, the others help (a design with a
prototype, a release, a hard bug).

- **W5.1** A task has one assignee (who leads it and answers for it) and may name helpers.
- **W5.2** A helper's agents may work on it (on their own branch) without taking it from its assignee.
- **W5.3** The task's notes and history show who did what.

### W6. Maintainers and contributors

A project with maintainers who plan and decide, and contributors who take tasks and send their work for review
(InnerSource, open source, a lead with a team).

```mermaid
flowchart LR
  C[Contributor picks a ready task] --> W[Works on their branch]
  W --> PR[Change for review]
  PR --> M{A maintainer decides}
  M -- approved --> D[Done, merged]
  M -- changes --> W
```

- **W6.1** People can have roles; a maintainer plans sprints, assigns tasks and decides reviews; a contributor works
  on tasks and asks for review.
- **W6.2** A review can require someone other than the person whose agents did the work.
- **W6.3** A contributor's agents never change the plan (sprints, assignments, other people's tasks).

### W7. Hand-over

A person hands their open work to someone else: going on leave, a shift ending in another time zone, a change of
focus.

- **W7.1** A person can hand over one task, or everything they hold (tasks and owned sprints), to another person.
- **W7.2** A hand-over carries a note; work in progress stays committed; the new owner's agents pick it up.
- **W7.3** An agent working on a handed-over task stops on it at its next command and says so.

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
