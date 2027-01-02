# Software factories in atm: the overall design

ATM-1468, 2026-12-31. Draft. The detailed designs follow it, each with a task of its own:

- [the team](factory-team-design.md) (ATM-1469)
- [the broker](factory-broker-design.md) (ATM-1470)
- [the workflow](factory-workflow-design.md) (ATM-1471)
- [the metrics and the token budget](factory-metrics-design.md) (ATM-1472)
- [the executor](factory-executor-design.md) (ATM-1473)

One more is proposed: how much to run at once (§10.2).

## 1. In short

The user defines a **team** of agents and people, and a **factory workflow**. For each task, atm makes the workflow
into **steps**: build steps such as a design, code or tests, each in a loop with verifications of its own. It says
which steps are ready and suggests a team member for each. The user's own agent session starts those members as its
subagents and records what came of each step. atm updates the steps, and sends work back until every verification
passes. **Metrics** record how the agents did, and improve the suggestions.

**Every project has a factory.** One that defines no team and no workflow uses the default, which is how atm works today
(§3.5).

What to do next works like a priority queue of ready steps, from all the sprint's tasks. atm doesn't store it: it works
it out again each time a step ends. §4.3 shows the loop, with an example.

1. **atm runs nothing** (§4). It plans, suggests, records and refuses. Starting agents and running tests stay with the
   user's harness, under its permissions. Invariant I24 (atm runs no command it is given) stays as it is.
2. **The workflow is held by atm, not by an agent's memory** (§4.2). A task can't be done while a step is open, and the
   session is told what is next until none is left.
3. **A task and a step are two things** (§3). A task is what the user wants. A step is a piece of the work on it.
4. **Any harness can drive it** (§7). One without subagents, or without another feature, keeps working in a simpler way.
5. **What runs in parallel is steps, not tasks** (§6.6). While one task's long verification runs, another task is
   built in its own worktree. The first version does this within limits the user sets. Right after it, atm works out
   the limits itself.
6. **What a task is like decides who works on it** (§3.1 to §3.3): its complexity, impact, size and the capabilities it
   needs. They also decide who reviews it, and whether a person has to approve it.
7. **Members are defined once, in atm** (§3.2), with a model level that each harness maps to its models. Their
   subagents are made for a build-verify loop and stay until it is done. When the team lacks a capability, the user is
   told what to change (§3.3).
8. **The sprint has meetings around the work** (§6.8): refinement, a demo and a retro.
9. **Tokens have a budget** (§6.9), which the suggestions and the loop keep to.
10. **The rules are a new crate,** `atm-factory`, in atm's layers (§4.4).

## 2. The parts

```mermaid
flowchart LR
  subgraph peopleSide[People]
    user(["🧍<br/>User"])
    people(["🧍🧍<br/>Teammates"])
  end
  subgraph harness[Harness]
    session[User's session]
    agents[Agent members]
    commands[Test commands]
    session <-- "brief, results" --> agents
    session -- runs --> commands
  end
  subgraph atm[atm]
    steps[(Tasks' steps)]
    broker[Broker]
    workflow[Workflow] --> steps
    steps --> broker
    team[Team] --> broker
    metrics[Metrics] --> broker
    budget[Token budget] --> broker
  end
  user -- talks --> session
  user -- "approves, sets limits" --> steps
  people -- "work, reviews" --> steps
  session -- results --> steps
  broker -- "next steps" --> session
```

**The harness runs everything:** the user's session, which is the executor, the members as its subagents, and the test
commands. **atm runs nothing:** it plans, suggests, records and refuses.

What crosses each boundary:

- **Between the harness and atm,** only atm's commands and their answers. The session runs them, and the harness runs one
  as its hook (§4.2). atm never reaches into the harness.
- **Between people and atm,** its page, the app and its commands. Approvals go this way, never through the session.
- **Between the user and the harness,** the conversation, and the harness's own permission prompts.

| Part | Responsible for | Is |
|---|---|---|
| **Team** | who can work: each member's capabilities, and an agent's context, tools, model level and cost | a definition |
| **Factory workflow** | which steps a task goes through and when each applies, their order, limits and approval rules | a definition |
| **Broker** | suggesting a member for each ready step, and saying why | a rule in atm |
| **Executor** | starting the members, giving them their brief, recording results, talking to the user | the user's session, with a skill |
| **Metrics** | how agent members did, by model, type, cost and more | worked out from the steps |
| **Token budget** | what was spent, what is left, and what the next step is likely to cost (§6.9) | worked out from the steps, with the user's prices and limits |

## 3. Tasks, steps and other names

**A task is what the user wants:** a capability, a bug fix, a design. It is what is on the board and in a sprint, as
today. **A step is a piece of the work on one task:** build it, review it, test it by hand, audit its security. The user
writes tasks. atm makes the steps from the workflow, and they show inside their task, never as cards of their own: a
task for each step would fill the board and the sprint with work the user didn't ask for.

**A workflow is made of build steps, and each has verifications of its own.** A build step makes something, and its
verifications check it. When one fails, the work goes back to that build step, until all have passed. That is a
**build-verify loop**, and a task goes through one loop after another:

```mermaid
flowchart TB
  task["Task: export a report as PDF"] --> proto
  subgraph loop1[" "]
    proto["Build: prototype<br/>(when needed)"] --> protoReview[Prototype review]
    protoReview -. fails .-> proto
  end
  protoReview --> design
  subgraph loop2[" "]
    design["Build: design<br/>(when needed)"] --> designReview[Design review]
    designReview -. fails .-> design
  end
  designReview --> code
  subgraph loop3[" "]
    code[Build: code and unit tests] --> unit[Unit tests]
    unit --> review["Code review, UI review,<br/>existing e2e tests"]
    review -. fails .-> code
  end
  review --> tests
  subgraph loop4[" "]
    tests["Build: new e2e tests<br/>(when needed)"] --> testReview[Test review]
    testReview --> e2e[Run the new tests]
    e2e -. fails .-> tests
  end
  e2e --> approval["User approval<br/>of the whole task"]
  approval --> merge[Merge]
```

| Build step | What it makes | Its verifications, for example |
|---|---|---|
| **Prototype** (a spike) | an answer to a question, by trying | prototype review |
| **Design** | the approach, an API, a screen | design review, UX review, the user's approval of the design |
| **Code** | the code and its unit tests, or a document | unit tests, code review, UI review, security audit |
| **Tests** | what a verification needs and isn't there yet: e2e tests, UI automation, a manual test plan | test review, a run of the new tests |

The tests step is best done by a member who didn't write the code, so the tests check what the task asks for and not
what the code does. When a run fails because the code is wrong, the work goes back to the code loop.

A verification is one of four kinds, by what shows that it passed:

| Verification | Examples | What shows it passed |
|---|---|---|
| **Review** | design review, code review, UI review, security audit | a verdict and comments, in a code review |
| **Test** | unit, integration, e2e, UI automation | the command, its result and the commit it ran on |
| **Manual test** | on a VM, in the browser | a report with screenshots |
| **User approval** | of a design, or of the finished work | a person's decision |

**Some verifications are of the whole task** and not of one build step, such as a manual test or the user's approval of
the finished work. They come after its last loop and before the merge. Each names the loop that opens again when it
fails, usually the code's, and whoever finds the failure can name another (§6.2).

**The merge is one more loop,** the last, for a task with a branch of its own (§6.6). Its build brings the shared branch
into the task's, and its verifications are the tests that run again on the result. When they pass, the shared branch
moves forward to it.

Each colored box in the diagram is one loop.

**All of these are examples.** A project defines its own build steps, verifications, roles, capabilities, levels and
parameters, new ones that nobody thought of here included. What atm fixes is the model they have to fit:

- a workflow is a graph of loops, each a build step with verifications of its own, then verifications of the whole task,
  then the merge's loop;
- a verification that fails opens a loop again: its own, or for one of the whole task the loop it names;
- a verification passes by one of the four kinds of evidence above;
- a member has capabilities and, when it is an agent, a level, context and tools;
- a step needs capabilities, and atm matches the two.

The names the detailed designs use. `atm project workflow` already means how a project pushes, so the new one is always
a **factory workflow**.

| Name | What it is |
|---|---|
| `Team`, `TeamMember` | the team, and one member of it: an agent (Omar, a Rust Developer) or a person (Hakan) |
| `Capability` | something a member can do that a task or a step can need |
| `TaskProfile` | a task's complexity, impact, size and needed capabilities (§3.1) |
| `MemberJob` | what a member has to do on a review now. In a workflow it is a review step ([members in reviews](factory-reviews-design.md)) |
| `ModelLevel`, `ModelMap` | how strong a model a member needs, and each harness's models for each level (§3.2) |
| `HarnessDefinition` | what atm knows of a harness: its features, its model map and how it gives a member its tools (§3.2, §7) |
| `MemberTool` | a tool a member works with: an ability, a skill, an MCP server or a program (§3.2) |
| `CapabilityGap` | something the team can't do or review, the tasks it affects, and what is recommended (§3.3) |
| `FactoryWorkflow`, `WorkflowStep` | the workflow, and one step as it defines it |
| `BuildLoop` | a build step with its verifications, repeated until they all pass |
| `WorkflowParameter` | a choice a workflow leaves to each task, such as whether it needs a design (§3.1) |
| `TaskStep`, `StepKind` | one step of one task and where it stands, worked out and never stored (§6.5), and its kind |
| `StepAttempt` | one member doing one step once: who, the model, the commit, the result, time, tokens. It is added when it ends and never changed. A retry is a new attempt |
| `AttemptLease` | an attempt under way on this machine, held by the session that started it (§6.5) |
| `ReviewScope` | the paths a review or a manual test is about (§6.2) |
| `MemberSuggestion` | the broker's answer: a ranking of members, and why |
| `ReviewRule`, `ApprovalRule` | what must hold before a review is approved (§5.3), and the one of them that says how many approvals, or which ones, it needs |
| `TokenUsage`, `ModelPrice`, `TokenBudget` | the tokens of an attempt, what a model's tokens cost, and what may be spent and is left (§6.9) |

### 3.1 What a task is like

Each task gets a **profile**, proposed by an agent and settled with the user when the sprint is refined (§6.8):

| | Values | What it is for |
|---|---|---|
| **Complexity** | Simple, Standard, Complex, Highly complex | the level of who builds and reviews it, whether it gets a prototype or a design, whether a person approves it |
| **Impact** | Isolated, Module, Layer (a crate or package), Architecture | who reviews it, whether it gets a design, whether a person approves it |
| **Size** | S, M, L | planning. Anything larger is broken into tasks before it starts |
| **Capabilities** | a list the project can extend: Rust, Svelte, web, UX, CI, unit testing, e2e testing, Docker and VM, manual testing, security, architecture, … | which members can do it, and which reviews it needs |

**These are the defaults atm brings.** The first three are vocabularies of the project, each with its values in order, as
its priorities are. A project can change the values or add a vocabulary of its own, and a workflow's conditions name
them.

**A profile also has the workflow's parameters:** the choices a workflow leaves to each task, such as *needs a
prototype*, *needs a design* or *needs new e2e tests*. The workflow names them, and proposes a value from the rest of the
profile.

**Nobody adds or removes a step.** atm makes every step, from the workflow and the task's profile. An agent, the team or
the user decides only the values in the profile, and atm works out again which steps the task gets.

**The profile decides which loops and checks a task gets, so not everyone may change it:**

- **An agent may raise a settled profile, and only a person may lower it.** A change lowers a task when what the task then
  asks for is less: a step fewer, a lower level for a step, or a weaker approval rule. It counts as lowering whatever
  else it adds, and whichever value was changed: turning *needs a design* off does it, and so does turning
  *documentation only* on. atm works out the steps before and after the change, and compares them. A profile lowered on
  another clone counts here once a person accepts it (§8).
- **A task whose profile nobody settled** gets every verification of the loops it goes through and of the whole task,
  user approval included, until a person settles it. It gets no optional loop for this alone: no prototype, no design
  and no new tests. Tasks added in the middle of a sprint start this way.
- **atm raises it from the files changed.** When they show a wider impact than stated, or touch paths the workflow names
  for a capability (`docs/security-architecture.md` always needs security), atm says so and raises the profile, which
  brings in the steps that follow. It never lowers one that way.

### 3.2 The team, and models by level

A member has a name, a role, capabilities, context, tools and a **model level**, not a model. For example:

| Member | Role | Level | Capabilities |
|---|---|---|---|
| Dave | Web Developer | L1 | web, Svelte, unit testing |
| Lena | Senior Web Developer | L2 | web, Svelte, unit testing, e2e testing |
| Omar | Rust Developer | L2 | Rust, CI, unit testing |
| Annya | UX Specialist | L2 | UX, manual testing |
| Ava | Architect | L3 | architecture, Rust |
| Oz | Philosopher: questions the reasoning and what is taken for granted | L3 | design review |
| Julia | Problem Solver: takes what others got stuck on | L4 | Rust, Svelte, architecture |
| Sean | Security Auditor | S1 | security |
| Tim | Process Improver | L3 | retros, workflows |

A team works best with at least two members for each kind of coding, one to write and one to review, with one of them
at a low level. Otherwise small tasks go to the most expensive models. An agent member can't have the name of a person
on the project, so that an approval by that name is always the person's.

atm keeps a **harness definition** for each harness: which of §7's features it has, how it gives a member its tools,
and its **model map**, from a level to its models, the preferred one first:

| Level | Claude Code | Codex, OpenCode |
|---|---|---|
| L1 | Haiku | the spike proposes them (§7) |
| L2 | Sonnet | |
| L3 | Opus | |
| L4 | Fable, else Opus | |
| S1, for security | Mythos, else Fable, else Opus | |

- **The next model in the list is used** when the first isn't available to the user, or when the plan advises against
  it, such as close to a token limit. The attempt records the model that did the work, so the metrics compare models and
  not only levels.
- **The same team works in any harness.** Only the harness definition differs. atm brings one for each harness it knows.
  The user can change it or add one for another harness, and new models need a new map and no change to the team.

**The member is kept in atm, and its subagent is made when it is first needed in a loop.** No subagent file is committed
to the repository, and what the member knows is in no file:

1. atm puts the brief together: who the member is, its context, the task and the step (§6.1);
2. atm names the model from the member's level, the harness's map and the token budget;
3. the session starts a general subagent of its harness with that brief and that model;
4. **the subagent stays until its build-verify loop is done** (§6.2). The builder gets the failures, and a reviewer the
   fix, in the session where they already know the work. Starting each round anew would pay for that knowledge again
   every time.

| | A committed file for each member | **Made for each loop** (this design) |
|---|---|---|
| What it knows | the same text every time | what this loop needs: its whole context, and the documents that fit the task |
| Model | fixed in the file | chosen each time, so a short budget can change it |
| Changing a member | edit a file for each harness, and keep them the same | edit it once, in atm |
| A harness's own tool limits | in the file | through a small file on the machine, below |

**A member lists its own tools:** abilities such as editing files or using a browser, skills, MCP servers and
programs. They are the one thing a brief can't enforce. In Claude Code, what a subagent may use is set in a file and
not when it is started. So atm writes a small file with a member's tools for the user, outside the repository, when
the member is accepted. A harness without such limits gets them in words (§7). What a step allows counts too: nobody
edits files in a review.

**Members themselves aren't made up for each task.** They keep their names and definitions, or there would be nothing
to accept (§8), to measure, or to improve in the retro. When the team lacks a capability, a change to it is recommended
(§3.3).

### 3.3 What is decided from them

The workflow says when each step applies, by the task's profile. atm works out the steps and suggests the members. A
workflow could say:

| Loop | Applies when | Step | Suggested member |
|---|---|---|---|
| Prototype | *needs a prototype*: proposed when Highly complex | build | has the capabilities the question needs |
| | | prototype review | has design review, and the user when it is something to look at or try |
| Design | *needs a design*: proposed for Complex or above, or impact Layer or above | build | has architecture |
| | | design review | has design review, such as the Philosopher |
| | the task needs UX | UX review | has UX |
| Code | always | build, with unit tests | has the task's coding capabilities, such as Rust and Svelte |
| | | unit tests | the session, as it is a command |
| | | code review | has the task's coding capabilities, and didn't write the code |
| | the task needs UX | UI review | has UX |
| | impact Layer or above | architecture review | has architecture |
| | the task needs security | security audit | has security |
| | the change touches files the e2e tests cover, or impact Module or above | run of the existing e2e tests | the session, as it is a command |
| Tests | *needs new e2e tests*: proposed when the task needs e2e testing | build | has e2e testing, and didn't write the code |
| | | test review | has e2e testing or the coding capabilities, and didn't write the tests |
| | | run of the new tests | the session, as it is a command |
| The whole task | the task needs manual testing | manual test; a failure opens the code loop | has manual testing |
| | every task at first, later only Highly complex or impact Architecture (below) | user approval; a refusal opens the code loop, or the one the person names | the person the workflow names |
| Merge | the task has a branch of its own (§6.6) | build: bring the shared branch in | the session, or on a conflict the code's builder |
| | | the tests that run again on the result | the session |

So a task without UX gets no UX Specialist, and a small isolated fix gets a coder, tests and one reviewer.

**Whether a task gets a prototype, a design or new tests** is a parameter of its profile (§3.1):

1. the workflow proposes the value from the rest of the profile, as above;
2. the team may add one, in refinement or later. A builder who finds the task less clear than it looked can ask for a
   design;
3. the user has the last word, and only a person takes one away.

**A prototype answers a question,** such as "can this library do it?" or "does this screen feel right?". The question
is written down before it starts, with a limit on time or tokens. Its review asks whether the question is answered, not
whether the code is good. What was learned goes into the brief of the design and the build. The code is never merged:
it stays on a branch of its own, and the build starts afresh. A prototype usually comes before the design, which needs
its answer. A workflow can put it after the design instead, to try a designed screen.

The design's reviewers are chosen like any others: the Philosopher for its reasoning, the UX Specialist when it has a
screen, the Security Auditor when the task needs security. The workflow can also ask for the user's approval of the
design, before any code is written.

**Each step asks for its own part of the task's capabilities.** For a task that needs Rust, Svelte and UX, the coder
needs Rust and Svelte, and the UI reviewer UX. When no one member has a step's whole part, refinement proposes to
split the task. If it isn't split, atm suggests the member with most of it and says what is missing.

**When the team lacks a capability,** the user is told, with a recommendation. atm sees a gap when:

- a task needs a capability that no member has, or none at the level the task calls for;
- only one member has a capability that a design or a build needs, so no one else can review the work;
- a member's note says something was missing, or steps that need a capability keep failing (§6.8).

| The gap | What is recommended |
|---|---|
| Close to what a member already does, at their level | update that member: the capability, and the context that goes with it |
| A different kind of work, or another level | a new member, with a drafted definition |
| Needed once | go on with the best partial match, and more in the brief |

Gaps show in refinement, before the work starts, on the sprint's page, and in the retro, each with the tasks it
affects. The session or the Process Improver drafts the change, and the user accepts it (§8). Work goes on meanwhile
with the best partial match, and its attempts are marked.

**The level that suits a task:** Simple L1, Standard L2, Complex L3, Highly complex L4. It holds for whoever designs,
codes or reviews it, so no L1 member reviews a highly complex task. Of the members with the capabilities, atm suggests
the one whose level is nearest, a higher one before a lower one, and says so when no one reaches the level. A
specialist's review, such as the security audit, is at the specialist's own level. After repeated failures atm suggests
a member of a higher level, such as the Problem Solver.

**User approval starts wide and narrows.** A new team's workflow asks for it on every task. As trust grows, the user
limits it to complex or high-impact ones. The metrics help: they show how often the user's approval changed anything,
by complexity and impact. atm never narrows it by itself.

### 3.4 What a workflow must be able to say

This section lists what a workflow has to express. How it is written, its grammar and exactly what each part means are
defined in [the workflow's design](factory-workflow-design.md) (task ATM-1471).

**Steps**

| | A workflow can say |
|---|---|
| WF-1 | its build steps, the verifications of each, and those of the whole task, named as the project likes. None of the names or examples in this document is a fixed list |
| WF-2 | what each step needs: the member's capabilities, whether a specialist does it at their own level, a command to run, a VM or another thing there is one of, and whether it is heavy or needs the machine to itself |

**Order**

| | A workflow can say |
|---|---|
| WF-3 | **what comes after what:** each step names the steps it depends on, one or several. The steps and their dependencies are a graph without circles (a DAG) |
| WF-4 | **what may run side by side** needs nothing of its own: it follows from the graph. Steps with no path between them may run at once, and a step that depends on several is where they come together |
| WF-5 | **loops:** each build step has its own verifications, and the work goes back to it until they all pass. A verification can also send it further back, such as from the code to the design, or from a test run to the code. A verification of the whole task names the loop it opens. Going back isn't a dependency, which would make a circle: it opens an earlier step again, and the graph stays as it is |
| WF-6 | for each loop, the merge's included: which paths each review and manual test is about, which decides what still stands after a fix (§6.2), and the limits of rounds, time and tokens at which it stops for the user |

**Conditions**

| | A workflow can say |
|---|---|
| WF-7 | **what always applies, and what only under a condition:** on the task's complexity, impact, size, capabilities, type, label or component, or on the files changed. Conditions combine with *and* and *or* |
| WF-8 | **what is optional:** a loop or a step that depends on a parameter of the task. The workflow names its parameters, how each is proposed, and who may set it. Nobody adds or removes a step in any other way |
| WF-9 | what follows when a loop or a step is left out: what comes after it waits for what it waited for. A build step takes its verifications with it |
| WF-10 | steps that a result brings in, such as a security audit when the change touches certain files |

**Reviews and approval**

| | A workflow can say |
|---|---|
| WF-11 | who reviews: how many, which members, people or capabilities, and which related members atm adds, from the profile and the files changed |
| WF-12 | the approval rule: how many approvals, which ones, or both. Without one, every reviewer has to approve |
| WF-13 | whether a person approves, who, under which condition and at which points: the prototype, the design or the finished work |

**The workflow as a whole**

| | |
|---|---|
| WF-14 | A project can have several workflows, and says which tasks each is for, with one as the default. Without one of its own, the default is atm's (§3.5). It is always clear which one a task gets |
| WF-15 | A task keeps the workflow it was settled with in refinement, at the revision it had then (§8). A new type, label or component doesn't change it, and only a person may give it another workflow or revision. Until it is settled, it gets the verifications of the default workflow and of each one it matches |
| WF-16 | It is text a person can read and an agent can write, and atm can draw it as a graph |
| WF-17 | It holds no scripts. atm can check all of it before a task starts: every step exists, nothing goes in circles, every build is verified (atm's own default may leave it out, §3.5), every verification has a loop to open when it fails, and the team can meet every approval rule |
| WF-18 | atm can show, before a task starts, which steps it would get and why |
| WF-19 | A changed workflow says what happens to tasks part way through the old one |
| WF-20 | It says which priorities go before tasks already open, if any (§4.3) |

**Flows it has to support.** `{ build ⇄ verifications }` is a loop, repeated until all its verifications pass. `→` is
"then", `|` separates what runs side by side, and `[ … ]` is only under a condition:

1. **A small fix:** { code ⇄ unit tests → code review } → merge.
2. **A feature:** [{ prototype ⇄ prototype review }] → [{ design ⇄ design review | [UX review] }] → { code ⇄ unit
   tests → ( code review | [UI review] | [security audit] | [existing e2e tests] ) } → [{ new e2e tests ⇄ test review →
   run them }] → user approval → merge.
3. **A change with high impact:** { design ⇄ review by two → user approval } → { code ⇄ unit tests → ( integration
   tests | code review with two approvals, one of them the Architect's ) } → manual test on a VM → user approval →
   merge.
4. **A document or a design as the whole task:** { design ⇄ design review | [UX review] } → user approval → merge.
5. **A question to answer:** { prototype ⇄ prototype review } → user approval, with nothing merged.
6. **Tests first:** { design ⇄ design review } → { e2e tests ⇄ test review } → { code ⇄ unit tests → ( e2e tests | code
   review ) } → merge.
7. **A design found wrong:** the code review in { code ⇄ … } finds the design wrong → { design ⇄ design review } again →
   { code ⇄ … } again, with what still stands kept (§6.2).
8. **Something of the project's own:** { translation ⇄ review by a native speaker } → { recording ⇄ sound check } →
   user approval.
9. **The default, as atm works today:** { build ⇄ [the review its review mode asks for] } (§3.5).

### 3.5 The default workflow

A project that defines nothing gets the workflow that comes with atm. It asks for nothing beyond how atm works today:

> { build ⇄ [the review its review mode asks for] }

| | In the default workflow |
|---|---|
| **Who works** | the user's session. No team is needed |
| **The review** | as the review mode says. With `blocker` the task waits for its review, and no other task starts meanwhile. With `async` only the task waits. `batch` leaves it to the end-of-sprint review, and `none` has no review step |
| **A commit after the approval** | needs a new review, as today, whatever it touches |
| **The next task** | by sprint, then priority, then number, as today. The rest of §4.3's order is for a workflow of the project's own |
| **What the user has to fill in** | nothing: no profile, no parameters, no prices, no limits. A task without a settled profile gets nothing extra, as this workflow has no other step to add. So no task starts to wait for an approval when atm is updated |
| **Branches and merging** | as the project works today. One with a branch for each task keeps its merge at the approval |
| **What is stored** | nothing more: its attempts are the status changes and the reviews atm already keeps (§6.5). So it works in every store |
| **Accepting it (§8)** | not needed, as it comes with atm |

**A few things change for everyone,** in reviews: with several reviewers named all of them have to approve (§5.3),
where one was enough before. [Members in reviews](factory-reviews-design.md#61-the-rules) lists the others.

**A project grows from there,** one part at a time: a team, whose members the user adds to reviews (§5.3), then a workflow
of its own, for some tasks first or for all.

**So there is one way to work and not two,** in the code too. The default is a definition that atm brings, read as any
other workflow is. `/atm-do-task` and `/atm-loop-tasks` go through the factory in every project, and the next step,
the hook and the board mean the same everywhere.

## 4. atm plans, the session does

### 4.1 Who does what

| Decision | atm | The session |
|---|---|---|
| Which workflow a task uses | by its label, component or type, else the default, until it is settled in refinement | |
| Which steps a task has | always, from the workflow and the task's profile | may raise a value in the profile |
| Which steps are ready | always | |
| Who does a step | suggests, from the task's profile, the members' capabilities and levels, metrics and budget | follows, or takes another and says why. In a review it follows, unless that member can't be started |
| Who reviews | the workflow's required reviewers, and related members from the profile and the files changed | |
| Starting a member, running a command | never | always, under its harness's permissions |
| Whether a review passed | when its rules hold, or a person overrides them (§5.3) | |
| What happens after a failure | opens the build step of its loop again, or of the loop it names, with the failures | |
| Going on after repeated failures | stops at the workflow's limit, for the user | |
| Whether the task is done | only when every step has passed | |
| User approval | takes it from a person only | says it is waiting |

**The broker is a rule in atm and not an agent.** An agent asked at every step would cost tokens each time, to advise a
session that can judge for itself. For a build or a test the session is free to choose another member than the one
suggested, and says why. For a review it takes another only when the suggested one can't be started, as the session may
have written the change, and would pick its own reviewer. The user can choose another at any time.

### 4.2 How we know the workflow is followed

The session is an agent, so it can forget, stop early or take a shortcut. Three things hold it to the workflow:

1. **The steps are in atm, not in its context.** After each result atm answers with the next steps. A session that lost
   its context, or a new one, asks and goes on from there.
2. **atm refuses shortcuts.** A step can't start before the steps of its task it depends on. The task can't be done
   with a step open. An agent can't add, skip or remove a step. It can only raise a value in the task's profile. These
   are rules on facts atm holds, as in [agent enforcement](agent-enforcement-design.md).
3. **The harness keeps it going.** Claude Code and Codex let a hook refuse the end of a turn and say why. atm's hook
   answers "ATM-5 has two steps ready" until none is. `atm agents install` installs it with the skills, for everyone.
   For Claude Code it is the hook atm already has for unread review comments, with one more question to answer.

**What is certain, and what isn't.** Which step is next, and that none is skipped, is certain, as atm works it out and
refuses the rest. That the session takes the next step is not: the skill asks for it and the hook insists. Claude Code
gives in after eight refusals in a row without a tool call. The board then shows the task with a step nobody took.

**When the hook holds a session.** As everyone has it, it must never get in the way of an ordinary conversation. It
refuses the end of a turn only when all of these hold:

- the session works on a task it claimed, or on a sprint it was asked to loop through;
- a step it could take is ready, within the limits. After a single task, the next one doesn't count;
- nothing the session asked the user is waiting for an answer.

**A question has to be known to atm.** The skill records it by blocking the task on the user, as today. A session may also
just ask in the conversation and end its turn. Where the harness gives the hook the turn's last message, a message that
asks something lets the session stop, and when in doubt it may stop too. The spike tries this (§7), as it decides whether
the hook gets in people's way.

In any other case it says nothing, also in a project without atm, or when all that is left waits for a person. The
user can still interrupt the session at any time, and can remove the hook or turn it off for a project.

**What this gives up,** compared with atm starting the members and running the tests itself:

| | atm runs members and tests | **atm suggests** (this design) |
|---|---|---|
| The next step is taken | always | very likely, and seen on the board when it isn't |
| A test result | read by atm from the exit code | reported by an agent |
| Going on without a session | yes | no |
| What must be built | process control, an adapter per harness, trust to run commands | commands, a skill and a hook |
| Security | I24 changes, and atm starts programs | I24 stays; that a reviewer isn't the builder is the session's word (§9) |
| Members of different harnesses in one task | yes | only as far as the session can start them (§7) |
| Talking to a member | uncertain | the harness's own way, in Claude Code and Codex |

**If an agent proves too loose a driver,** a small program can take its place later, on an agent SDK, calling the same
atm commands. It would be fully deterministic, and nothing in atm would change. That is where an SDK fits: beside atm,
never inside it. The metrics will show whether it is needed, as every stall and every skipped suggestion is recorded.

### 4.3 The loop: what is ready, and what is next

```mermaid
flowchart TB
  result["The session records a result,<br/>or asks what is next"] --> update[atm updates that task's steps]
  update --> collect["1. Collect the ready steps,<br/>of all the sprint's tasks"]
  collect --> sort[2. Sort them]
  sort --> fit[3. Take those that fit the limits]
  fit --> answer{4. Anything to start?}
  answer -- "yes: steps, members, briefs" --> start[The session starts them]
  start --> running[Steps are running]
  answer -- "no, but steps are running" --> running
  running -- a step ends --> result
  answer -- "no, all that is left waits on a person" --> listen[The session listens]
  listen -- "a person approves, reviews or answers" --> result
  answer -- "no, nothing fits the token budget" --> pause[The session waits for the reset]
  pause -- "the reset, or a raised limit" --> result
  answer -- "no, every task is done" --> stop[The sprint is ready for its demo]
```

**The loop turns each time a step ends.** atm does the numbered parts, and the session starts the steps and records
what came of them. It works like a priority queue whose entries are ready steps, such as "ATM-5: code review".

**A person's step turns it too.** Such a step doesn't count as running, and the session listens for its end in the
background, as it listens for review comments today. That covers an approval on atm's page and a verdict that comes with
a sync. Where a harness can't listen, the user's next message or a new session starts the loop again.

**So does the token budget,** when ready steps are left and none fits it. atm says so with the time, such as "nothing
fits until 14:00", and the board shows it. The session's listening ends at that time, or when the user raises a limit.
A budget with no reset, such as a sprint's, waits for the user.

**1. A step is ready** when all of these hold:

- its task is in the active sprint, or the user asked for it by name, and it isn't blocked or stopped at a limit;
- no other task waits for a review that holds everything up, as the review mode `blocker` does;
- the workflow asks for the step at this task's profile, its parameters included (§3.1);
- it isn't running, and has no pass that still stands. After a fix, a test's pass no longer does, and a review's does
  unless the fix changes something in its scope (§6.2);
- every step it depends on, in its own task, has passed;
- every task its task depends on is done, or an early start is the better plan (§6.7);
- its worktree is free: a build step doesn't start while a verification runs there, nor the other way round.

A failed verification makes its loop's build step ready again, or that of the loop it names, and the steps after it
wait for the new result. The next loop starts only when every verification of this one has passed.

**2. Sorted,** each rule deciding only between steps the ones before it leave equal:

1. tasks whose workflow says their priority goes first, open or not. In a workflow that says so for P0, a new P0 task
   takes the next free place. Nothing that runs is stopped for it;
2. steps of tasks already open, before a task not begun yet. Finishing comes before starting, or the sprint ends up with
   many tasks begun and none merged;
3. the task's priority, or that of the most urgent task waiting for it;
4. the fewest steps left until the task is done;
5. the most work waiting for it;
6. the lowest task number, so the same facts always give the same order.

**3. Fitted:** atm goes down the list and takes each step that the limits, the things there is one of (§6.6) and the
token budget (§6.9) still leave room for. A step that doesn't fit is passed over. One kept from a place or the machine
for too long (30 minutes to start with) is waited for: nothing new that would keep it from fitting starts before it.
Otherwise a test that needs the machine to itself might never run. A step that waits for tokens never holds up others
this way, or one costly step would stop all the cheap ones.

**4. Answered:** the steps to start now, each with its suggested member and brief, and what waits and why.

**An example.** Three tasks of equal priority, none of which needs a prototype or a design. ATM-8 depends on ATM-5. The
limits are two open tasks, one build and one heavy test at a time.

| What just happened | Ready steps, in order | atm says start | What waits, and why |
|---|---|---|---|
| The sprint starts | ATM-5 build, ATM-6 build | ATM-5 build | ATM-6 build: one build at a time. ATM-8 isn't ready: it needs ATM-5 |
| ATM-5 is built | ATM-5 unit tests, ATM-6 build | both | |
| ATM-5's unit tests pass | ATM-5 code review, ATM-5 e2e tests | both | |
| ATM-5's review asks for changes | none | nothing | ATM-5 build isn't ready: its e2e tests still run in that worktree |
| ATM-5's e2e tests pass | ATM-5 build | nothing | ATM-5 build: ATM-6 is still being built |
| ATM-6 is built | ATM-5 build, ATM-6 unit tests | both | |
| ATM-5 passes everything and is merged | ATM-8 build, with what ATM-6 has ready | ATM-8 build, if no other build runs | |

**The queue is never stored.** What is stored is each step's results, the dependencies, the profiles and the limits. A
stored queue would have to be corrected at every result, edit and sync, and two clones could disagree about it. A
person or the session may still take any other ready step.

Right after the first version, weighing the machine and the tokens (§10.2) replaces the sorting and the fixed limits. The
loop stays the same. [The executor's design](factory-executor-design.md) has the detail.

### 4.4 Where it lives in atm

**One new crate, `atm-factory`, holds the factory's rules.** It is pure: it takes records and facts, and returns what to
do. It reads no file, runs no git and knows no store. The rest goes into the [layers](layered-architecture.md) atm has.

```mermaid
flowchart TB
  dashboard[Dashboard] -- HTTP --> api[atm-api]
  api --> lib
  cli[atm-cli] --> lib
  app[The app] --> lib
  lib[atm-lib<br/>+ factory module] --> factory[atm-factory<br/>new crate]
  lib --> review[atm-review<br/>+ verdicts, review rules]
  lib --> db[atm-db<br/>+ factory records]
  lib --> vcs[atm-vcs]
  factory --> common[atm-common<br/>+ factory record types]
  review --> common
  review --> vcs
  db --> common
  vcs --> common

  classDef created fill:#1a7f37,stroke:#0f5323,color:#ffffff,stroke-width:3px
  classDef extended fill:#fff3c4,stroke:#b58900,color:#1f2328
  classDef unchanged fill:#eaeef2,stroke:#8c959f,color:#1f2328
  class factory created
  class lib,review,db,common,cli,api,app,dashboard extended
  class vcs unchanged
```

**Green** is the new crate, **yellow** what gets something new, and **gray** what stays as it is. The arrows are
"depends on". Left out are atm-fs, atm-docs and atm-protocol, which don't change, the front ends' own
use of atm-common, and atm-cli's of atm-api, whose server it starts.

| Crate | What the factory adds | Why there |
|---|---|---|
| **atm-common** | the records: `TaskProfile`, `Team`, `TeamMember`, `FactoryWorkflow`, `StepAttempt`, `HarnessDefinition`, `TokenUsage`, and the types worked out from them, such as `TaskStep` | every record's type is there, and the dashboard's TypeScript is made from them |
| **atm-factory** (new) | reading and checking a workflow; which steps a task gets; the loop (§4.3); the broker's ranking; capability gaps; the token budget and its estimates | rules only, tested without a store, git or a clock |
| **atm-db** | a `Dao` for each new record in the project's store: teams, workflows, attempts; stores for what stays on the machine: limits, the leases of attempts under way, allowances, accepted definitions, harness definitions | data access is its job. A store that can't keep the records says so, and only the default workflow (§3.5) is offered there |
| **atm-review** | several verdicts on a review, and the rules it has to satisfy, the approval rule among them | useful without a factory, and a review's rules are already there |
| **atm-vcs** | nothing new at first. A task's changed files, its branch and its merge are there (ATM-1132) | |
| **atm-lib** | a `factory` module: reads the records, asks git and the reviews for the facts, calls atm-factory, adds the attempt, and moves the task's status through the task table. Its `agents` module writes the members' tools and installs the hook | it is the one place where stores, git and rules meet |
| **atm-cli, atm-api, the app** | `atm team`, `atm harness` and `atm factory` commands; routes for the board, for accepting a definition and for limits | they map calls to atm-lib and hold no rule |
| **Dashboard** | a task's steps, the team, the workflow as a graph, the budget, the sprint's page | |
| **`skills/`, `docs/agent/`** | the executor's skill, and its reference | any harness reads them |

**Dependencies:**

- **atm-factory depends on atm-common only,** and on a parser for the format [the workflow's
  design](factory-workflow-design.md) chooses.
- **Only atm-lib depends on atm-factory.** The front ends reach it through atm-lib, as they do everything else.
- **atm-factory and atm-review don't know each other.** atm-lib asks atm-review whether a review passed, and gives
  atm-factory the answer.

**Why a crate and not a module of atm-lib:** the compiler then keeps the rules free of stores, git and the clock, as
the layers' own rule is kept. atm-review is the precedent, a domain with a crate of its own. It differs in one way:
atm-review has its own store, while the factory's records are kept with the tasks and sprints they belong to.

**What happens to the rules atm has.** Some of them decide today what the factory decides. Each question keeps one answer:

| The question | Today, in atm-lib | With the factory |
|---|---|---|
| What is a task's status, and what may change it? | the task table (`state`), and with a review's events `lifecycle` | the table stays the only thing that changes a status. atm-factory says which status a task should now have, and atm-lib takes it there through the table, as `lifecycle` does for a review's events |
| Which task is next? | `loop_rules` | the loop of §4.3. Today's order becomes the default workflow's |
| Who does a task wait on? | `waiting` | stays, as it reads the status and the review |
| When is a branch made and merged? | `task_branches` | stays: starting a task makes the branch, and the merge's loop uses the same merge |

**So it goes one way:** results decide the steps, the steps decide the status, and everything else reads the status.
Today's commands stay, and each says what became of a step:

- `atm task state ATM-5 in_progress` starts the build;
- `atm review create` and `atm review round` say that it is built;
- a review's decision is the result of its review steps;
- `atm task state ATM-5 done` is refused while a step is open.

In the default workflow these are also where the results are kept, so the factory reads them there. Where the table has no
move that a step needs, it gets one, in the table. The executor's design has the whole mapping, tested against the table.

**What one call does,** when the session records a result with a factory command:

1. atm-cli reads the arguments and calls atm-lib;
2. atm-lib reads the sprint's open tasks with their attempts, the team and the workflow through atm-db, the changed files
   from atm-vcs, and the verdicts from atm-review;
3. atm-factory takes these, the new result and the time. It returns the status each task should have, and what to start
   next, with members and briefs;
4. atm-lib adds the attempt through atm-db, ends its lease, and changes the statuses through the task table;
5. atm-cli prints the answer, for the session to act on.

**What a call may read,** as it runs after every step, and the hook at the end of every turn:

- **the open tasks of the active sprint,** and a task asked for by name, never the whole project;
- **a task's changed files** once for each pair of commits, as that answer never changes;
- **for the token estimate** (§6.9), a summary by kind of step, size and model, not every attempt ever made;
- **for the hook,** the tasks the session holds first, and the sprint only when it loops through one and those have
  nothing ready.

The benchmark (`cargo make bench`) gets a case for it: a step's result in a sprint of 50 tasks, in a project of 10,000.

**Two calls at the same time** are usual, as steps that run side by side can end together:

- **Neither undoes the other.** Two results are two attempts added, never two changes to one record. The same holds
  between clones. Only the task's status can be written twice, and there the store refuses a write when the value it
  was based on has changed, and atm-lib reads again and retries, as [ADR-021](adr/ADR-021-rules-emit-change-sets.md)
  proposes.
- **They don't both take the last free place.** A start takes a lease (§6.5), and the limits count the leases alive on
  this machine. Counting and taking are one step under one lock, so the second call finds the place taken.

An ADR records the new crate when it is built.

## 5. People

### 5.1 The user

- **One agent to talk to:** the session they start today, in the harness they like. It stays small, as members read the
  code and it reads results. Fresh contexts were [measured](fresh-session-loop.md) to save an estimated four to five
  times the tokens read per task late in a long loop.
- **Reaching a member:** the user opens a running subagent and talks to it, where the harness allows it (§7). This is
  what ATM-740's headless sessions had lost.
- **Always the user's:** approvals where the workflow asks for one, a member's question, and a limit reached. Not every
  task needs the user.

### 5.2 People on the team

A person is a member too, with a name and capabilities but no model, tools or cost. A step, a review and an approval
rule can name either: "Ava and Hakan".

- **Given a step,** a person sees it as waiting on them. It waits as long as they need, and that time counts toward no
  limit.
- **They finish it** by committing, giving a verdict or reporting a result. Someone on another machine pushes their
  commits, and the rest comes with `atm sync`.
- **User approval** is a person's. The workflow may name whose, else it is the user's. It is given on atm's page or in
  the app, never passed on by a session. It counts only when given on the machine where the task is worked on, unless
  the workflow allows it from elsewhere: a synced approval is a record anyone who can push could write.
- **The broker suggests agents.** A person gets a step when the workflow or the user names them, or when no agent has
  the capability. The metrics give people no score.

### 5.3 Adding a member to a review

[Members in reviews](factory-reviews-design.md) has the detail of this section. The user can add a member of the team
to any code review, on atm's page, in the app or with a command. The review needs no workflow and no task profile. The
member then takes part in it as a person would:

```mermaid
sequenceDiagram
  actor U as User
  participant A as atm
  participant S as User's session
  participant R as Ava, Architect
  U->>A: add Ava to CR-7, on its page
  A-->>S: CR-7 asks for Ava, with brief and model
  S->>R: start as a subagent
  R->>A: comments on lines, and a verdict
  Note over U,A: the user sees them in the review
  U->>A: replies to one of the comments
  A-->>S: CR-7 has a reply for Ava
  S->>R: resume, with the reply
  R->>A: answers in the same thread
```

- **The executor handles it.** The session listens for reviews that ask for a member, in the background, as it listens
  for comments on its own work today. It starts the member with atm's brief, on the model of the member's level.
- **The member follows up.** A reply in a thread it started, a question to it, or a new round of the change brings it
  back. Its subagent is kept until the review is decided, or a new one gets the review so far in its brief (§6.2).
- **It reads the whole change again before its verdict** when the review had several rounds. Reading only what changed
  since the last round misses parts that no longer fit together.
- **It closes its own comments,** each once it has checked the fix or the answer. The user can close any of them at any
  time. The author of the change never closes a reviewer's comment.
- **What it writes carries its name,** such as "Ava (agent)", and not the session's. So the session that wrote the
  change can also start its reviewer, and the review shows the two apart. That they were really different agents is
  the session's word (§9), so a review that matters keeps a person among its reviewers. atm refuses a verdict on a
  member's own work.
- **Only a person adds a member this way.** atm refuses it from an agent, as an agent could otherwise choose who reviews
  its own work. The reviewers of a workflow are added by atm, from a definition a person accepted (§8).
- **The review shows where each member stands:** waiting for a session, reviewing, or done with a verdict.
- **A session has to be running,** as atm starts nothing. Without one, the review says that Ava waits for a session, and
  the next one that listens takes it. When several listen, the one that gets the lease takes it (§6.5).

**A review is approved when its rules hold.** It starts with two:

1. **every comment is resolved,** as today;
2. **every reviewer has approved.** Adding Ava means that the review waits for Ava's approval too.

When the last of them is met, the review is approved by itself. The page lists the rules with what is missing, such as
"Ava hasn't approved, 2 comments are open".

- **A person is a reviewer like the others,** and can approve before or after them. Outside a workflow of the
  project's own, every review needs the approval of a person who isn't its author: those named, else any one of them,
  as today. On the user's own change with nobody else on the project, that is an override. A workflow names the
  reviewers of its review steps itself, and may leave people out, such as for small fixes. So no review passes on
  agents' word alone unless a person accepted a workflow that says so.
- **A workflow can set the second rule differently** (WF-12), such as two approvals, one of them the Architect's. That is
  its approval rule.
- **A person can override the rules** and approve at once, whatever is missing. The review records what was, and members
  still reviewing are told to stop. An override approves this review only: the task's tests and other steps still have to
  pass. An agent can never override.
- **After a later round,** a member's approval stands unless the round changes something in its scope (§6.2). A person's
  stands for the fixes the others asked for. When the round changes a file none of their comments since is on, the
  person is asked again. They see what changed since the approval, and can take it back until the review is approved.

A workflow's review steps use the same parts. There atm adds the members (§3.3).

## 6. How a task goes through

### 6.1 Start to done

```mermaid
sequenceDiagram
  actor U as User
  participant S as User's session
  participant A as atm
  participant D as Omar, Rust Developer
  participant R as Ava, Architect
  U->>S: take ATM-5 through the factory
  S->>A: start ATM-5
  A-->>S: ready: build. Suggested: Omar
  S->>D: start as a subagent, with the brief
  D-->>S: committed
  S->>A: build done
  A-->>S: ready: unit tests, for the session itself
  S->>S: runs them, two fail
  S->>A: failed, with the failures
  A-->>S: build is open again, with the failures
  S->>D: resume, with the failures
  D-->>S: committed
  S->>A: build done
  A-->>S: ready: unit tests again
  S->>S: runs them, all pass
  S->>A: passed
  A-->>S: ready: code review. Suggested: Ava
  S->>R: start, with the review
  R-->>A: approved, in the code review
  A-->>S: waiting for the user's approval
  S->>U: ready for you
  U->>A: approved, on atm's page
  A-->>S: ready: merge
  S->>A: merged
  A-->>S: every step passed, the task is done
```

This task needs no prototype or design. atm writes each member's **brief**: who it is and its context, the task, the
step, what earlier steps left, and the failures to fix. The session passes it on, so what a member is told doesn't
depend on what the session remembers.

Omar's subagent and Ava's both stay until the code loop is done. Only where the harness can't resume one, or it is gone,
is a new one made, with the failures and what was done so far in its brief.

### 6.2 The build-verify loop

Each build step, whether a prototype, a design, code or tests, has a loop of its own:

1. **Build:** a member makes it, or fixes it.
2. **Verify:** the loop's verifications run, the quick ones first. Those that don't depend on each other are ready
   together, so several reviewers work side by side.
3. **All passed?** Then the loop is done, and the next one starts. Else back to 1, with every failure and comment.

**Its members stay for the whole loop.** The builder and the reviewers keep their subagents until the loop is done, so
they fix and look again with what they already know. A waiting subagent takes no tokens. A new one is made, with what
was done so far in its brief, only when the old one is gone, or when it has read so much in a long loop that a fresh
one is cheaper by the token budget's estimate (§6.9). When the loop is done, atm says they can end. The next loop has
members of its own, and gets what this one made in its brief.

**A loop has one code review.** Each review verification of the loop is a reviewer on it, such as the code reviewer,
the UX Specialist and the Security Auditor, and its step passes with that reviewer's approval. A round of the loop is
a round of the review. So "every review step passed" and "the review's rules hold" (§5.3) are one statement, and the
workflow's approval rule is that review's rule. A design or a prototype is reviewed the same way, on the commit of its
document or code. Tests and manual tests are not reviewers: they stay steps of their own. The loop is done when its
review is approved and its other verifications passed.

**After a fix,** what runs again depends on the verification:

- **tests** always run again, and a loop is done only when they passed on its last commit;
- **reviews and manual tests** stand, unless the fix changes a file in their **scope:** the paths the workflow gives
  them, such as the dashboard's for the UI review. One without a scope is about the whole change, so it looks again
  after every fix, which is cheap for a member that stays through the loop. A reviewer asked again gets what changed,
  and reads the whole again before its verdict after several rounds (§5.3);
- **a user's approval** is asked last in its loop, once everything else passed. Only a refusal sends work back. In a
  review, the user may approve before the others (§5.3).

**Going further back.** A verification can find that an earlier loop's work is wrong: the code review a wrong design, or
a test run wrong code. That loop opens again with the reason. The loops after it go through their verifications again,
by the same rules, so what still stands is kept.

**After the last loop come the verifications of the whole task,** such as a manual test and the user's approval. A
failure opens the loop the workflow names for it, or the one named by whoever found it. From there it goes on as above,
and the whole task's verifications follow the same rules after a fix. The user's approval is the last of them.

**The loop stops for the user** at the workflow's limit of rounds, time or tokens. Tokens are those the harness reports,
else an estimate (§6.9).

Today a task's approved review stops counting at any new commit. The default workflow keeps that (§3.5). In a workflow
of the project's own, the rule for reviews above replaces it.

### 6.3 What a reported result is worth

atm doesn't run the tests, so a pass is what an agent says. Four things make it worth more:

- The workflow's tests are not run by **the builder alone**, where the harness has subagents (§7). A plain test command
  is run by the session itself, as a subagent for each round would cost a fresh context every time. It keeps the exit
  code and the failures, not the whole output. A member with the capability takes what needs judgment, such as UI
  automation or a manual test.
- A result has the command, its output and the commit. atm refuses one for a commit that isn't the last.
- atm sees from git when a change touches the tests, and marks that pass for the reviewers.
- Where the project has CI, a workflow can ask for its result. Who reads it, and how, is for [the workflow's
  design](factory-workflow-design.md).

What is left is an accepted risk (§9). It is the same as today, when an agent says its tests pass.

### 6.4 The task meanwhile

Steps add no task statuses, so the board, the sprint and dependencies work as today:

| The task's steps | The task is |
|---|---|
| a build step of any loop, the merge's included, or a test is ready or going on | in progress |
| only a review or a user approval is ready or going on, of any loop | in review, on the reviewers or the user |
| waiting for an answer, or stopped at a limit | blocked, on the user |
| all passed | done |

The status is stored, as today, and the task table is what changes it (§4.4).

The session's claim holds the task, as today. If the session ends, the task shows that no one is on it, and the next
session takes it over with its steps as they are. `atm loop next` gives such a task back first, never as a new one.

### 6.5 What is reused, and what changes

- **Attempts are stored, and steps are worked out.** A task keeps its profile and the workflow it was settled with. Each
  attempt is added when it ends, and synced with the task. Which steps a task has, where each stands and what is ready
  all follow from these, the reviews and git. So a changed profile rewrites nothing, and nothing has to be kept in step.
  Full output stays on the machine, as it may hold secrets.
- **An attempt under way holds a lease** on this machine, as a claim and a watch do today. The session's claim holds
  the task, and the lease holds one step of it. When a session dies, its leases run out and the steps are free again.
  Each leaves an attempt marked as stopped, with its tokens estimated, so the budget and the metrics see it. A session
  without subagents keeps its task and leaves the review step for another session to take (§7).
- **Code reviews** hold the review steps, one review for each loop (§6.2). Several reviewers need a verdict each, and
  an approval rule over them. The approved [agent reviewers design](agent-reviewers-design.md), not built yet, lets an
  agent's verdict count. The approval rule replaces its `person` setting, so there is one way to say who must approve.
  A person adding a member to a review allows it to comment and give a verdict there, whatever the project's
  `agent_review` setting is.
- **An agent's name.** A subagent may share its parent's session, and atm would take a reviewer for the builder. The
  agent reviewers design left this open. Here atm gives each attempt an ID when it starts, and the brief tells the
  member to pass it with its commands (`--attempt <id>`). atm takes the session from the environment, as today, and
  the member from the attempt: "Ava, in claude:…". An ID counts only for an attempt that atm started for that session
  and whose lease is alive. It never names a person, so the rules that refuse `--agent` in an agent's session stay as
  they are.
- **The review mode** (`blocker`, `async`, `batch`, `none`) is what the default workflow goes by (§3.5). A workflow of
  the project's own says itself what is reviewed.
- **`/atm-do-task` and `/atm-loop-tasks`** stay the commands the user gives, and do the same as today in a project with
  the default workflow.

### 6.6 Several steps at once

A task spends much of its time waiting: for e2e tests, a manual test, a reviewer or the user. So the unit atm plans with
is the **step**. The steps of all the sprint's tasks make one graph, and each time a step ends, atm says which ready
steps to start next, from any task.

```mermaid
gantt
  dateFormat HH:mm
  axisFormat %H:%M
  section ATM-5
    Build           :a1, 09:00, 30m
    Unit tests      :a2, after a1, 5m
    e2e tests       :a3, after a2, 40m
    Code review     :a4, after a2, 15m
    Merge           :a5, after a3, 5m
  section ATM-6
    Build           :b1, after a2, 35m
    Unit tests      :b2, after b1, 5m
    Code review     :b3, after b2, 15m
```

**What may overlap:**

- **Inside a task,** verifications that don't depend on each other. They read one commit and change nothing.
- **Across tasks,** any steps, when neither task depends on the other.
- **A task that depends on another, started early,** when that is the better plan (§6.7). This comes right after the
  first version.

**What keeps them apart:**

- **A worktree and a branch per task.** One task has at most one step at a time that changes files, and never while a
  verification runs in that worktree.
- **A failure while other verifications still run** doesn't start the fix at once. atm waits for those nearly done, so
  the builder gets all the failures in one round, and says to stop the ones whose result no longer matters.
- **The merge is a loop of its own,** the last of a task, for one task at a time:
  1. **Build:** the shared branch is brought into the task's branch. Without a conflict the session does it with a
     command. A conflict is work for the code's builder.
  2. **Verify:** the tests the workflow names run on the result.
  3. **Done:** the shared branch moves forward to the result, which can't conflict. If the shared branch moved meanwhile,
     the loop goes round again.

  What stands from before follows the rule of every loop (§6.2). A merge without a conflict changes nothing of the task's
  own work, so its approvals stand. A conflict's fix is a fix like any other. This is the shape of the merge atm has for
  tasks with branches of their own. A project that works on its shared branch has no merge loop.
- **Things there is one of,** such as a VM or a test port, are named by the steps that need them. Two such steps never
  run together. A test measured against a time budget can ask for the machine to itself.

**Which of them starts next** is the loop of §4.3.

**How many at once,** in the first version, are limits the user sets for the project on this machine: tasks open
together, builds together, and heavy tests together. A sensible start is two tasks, one build and one heavy test: one
task is built while another is verified. A limit of one task gives one at a time. A design doesn't count as a build, as
it needs little of the machine. A prototype does.

A task that waits only for a person doesn't count as open, as it uses no machine and no tokens. Otherwise two approvals
would stop the work overnight. Such tasks have a limit of their own, five to start with, so the user doesn't come back
to twenty branches to approve and merge.

The session holds the claims of all the tasks it has open. It learns that a subagent or a test ended from its harness,
which has to run them in the background. The spike checks that, and without it the steps go one at a time (§7).

### 6.7 Starting a dependent task early

Say ATM-7 depends on ATM-5, which is built but still being verified. ATM-7 can start on what ATM-5 has now, ready to be
reworked if ATM-5 changes.

**When it is the better plan.** atm compares the time saved with the rework it risks:

- how likely ATM-5 is to change, from the verifications it still has to pass and how often such steps failed before;
- what the rework would cost in tokens, time and use of the machine;
- whether there is anything else to do. A step that risks no rework comes first.

**How it works:**

- ATM-7's branch starts from ATM-5's, at a commit that passed its quick tests. atm records that commit, and shows ATM-7
  as started early.
- When ATM-5 changes, ATM-7 takes the change in as soon as its running step ends. Its tests run again. Its reviews
  stand unless the change is in their scope (§6.2). On a conflict or a failed test, its build step opens again, with
  what changed in ATM-5 in the brief.
- Costly verifications of ATM-7, such as e2e tests or a manual test, wait for ATM-5 unless the plan says they are worth
  the risk too.
- **ATM-7 is never approved by the user, merged or done before ATM-5 is done.** So nothing unverified reaches the shared
  branch.
- If ATM-5 is rejected or skipped, ATM-7 stops, and the user decides what to keep of it.
- The metrics record rework caused by an early start apart from the member's own. The member isn't blamed for it, and
  atm learns whether starting early pays.

At first a task starts early on one unfinished task only, not on a chain of them. The user can turn early starts off for
a project or a task. The rule that a task waits for its dependencies stays as it is in the default workflow.

### 6.8 The sprint's meetings

Around the work, a sprint has three meetings of the user and the team: refinement, a demo and a retro. They are no factory
workflow: they have no loops and no rules in atm-factory. They are the skills `/atm-plan-sprint` and `/atm-close-sprint`
with more to do, and what the factory gives them to read: the attempts' notes, the metrics and the capability gaps. The
user starts and closes the sprint as today.

```mermaid
flowchart LR
  refine[Refinement] --> work[The tasks,<br/>each through its steps]
  work --> demo[Demo]
  demo --> retro[Retro]
  retro -- improvement tasks --> next[The next sprint]
```

| Step | Who | What happens | What it leaves |
|---|---|---|---|
| **Refinement** | the user and the team | members propose each task's profile from their own view: the Architect its impact, the UX Specialist whether it needs UX. Where they differ, the user hears why and decides. Tasks larger than L are broken up, and capability gaps are shown (§3.3) | tasks with a profile and a workflow, ready to start |
| **Work** | the team | §6.1 to §6.7 | done tasks |
| **Demo** | a member the skill picks at random, and the user | the member shows what the sprint built, by running it. The user comments | comments, which become tasks or inbox items |
| **Retro** | led by the Process Improver, with the team and the user | what worked, what didn't, and what to improve | improvement tasks, and proposed changes to the team and workflow |

- **What the team brings to the retro.** A subagent remembers nothing once it ends. So each attempt leaves a short note
  when it finishes: what helped, what got in the way, what was missing from the brief. The Process Improver reads these
  with the metrics: which steps failed most, where time and tokens went, which profiles were wrong.
- **The Process Improver proposes and the user decides.** Improvement tasks are added once the user agrees, and a
  changed team or workflow has to be accepted like any other (§8). So a process can't loosen its own rules.
- **The next retro starts with the last one's improvements:** whether each did what it was meant to, by the metrics.
- **It builds on what is there.** `/atm-plan-sprint` gets the refinement, and `/atm-close-sprint` the demo and the
  retro. Each can be left out, and a sprint of a project with the default workflow stays as it is.

### 6.9 Token economics

The **token budget** is one place that answers three questions. The metrics look back at how members did. The budget
looks ahead at what can still be spent.

| Question | From |
|---|---|
| What was spent, by task, sprint, member and model? | the tokens of each attempt and of the session itself: reported, else estimated |
| What is left? | the user's limits, less what was spent, and what the session reports of the provider's limits |
| What will this step cost? | the same estimate, made before the step |

**Who uses it:**

- **the broker,** to choose a level's next model when the first is short: Opus in place of Fable (§3.2);
- **the loop,** to pass over a step that no longer fits the budget, and, right after the first version, to weigh how
  much to run at once and whether an early start pays (§6.7, §10);
- **the workflow's limits,** to stop a task that has spent its share (§6.2);
- **the user,** on the sprint's page: spent, left, and where it went. The retro reads the same.

**Two ways of paying** need two kinds of limit:

- **By the token:** the user states each model's price, for input, cached input and output, and a budget in money for a
  task, a sprint or a day.
- **A subscription:** a token has no price, and what is scarce is the allowance until it resets. The user states how
  much of it the factory may use. When a harness says a limit is reached, the session reports it, and atm leaves that
  model out until the reset.

**Reported tokens when there are any, else an estimate.** Not every harness reports them (§7). atm estimates an
attempt from the first of these that it has:

1. attempts at steps of the same kind, complexity, size and model that did report;
2. the same with the nearest complexity, size or model;
3. a starting figure atm brings for each kind of step, size and level.

So the budget and every token limit work in any harness. An estimate is marked as one wherever it shows: "120k tokens,
40k of them estimated". The metrics compare members and models by reported tokens only, or an estimate would be
compared with itself. An estimate can be far off, so a limit reached mostly by estimates says so, and the user can
correct the figures.

**Only a person sets or raises a limit.** An agent may say one is too low. A raised budget that arrives with a sync
counts once a person accepts it on this machine, and until then the lower one holds, as with a task's profile (§8).

**What is stored,** besides the attempts, and where:

| Kept | Where | Why |
|---|---|---|
| Prices, and the budgets of tasks and sprints | the project's store, synced | they are the same for everyone on the project |
| A subscription's allowance, and a limit the provider reached | this machine | they belong to a person's account. One person's used-up allowance says nothing of another's |
| The session's own tokens, by sprint | the project's store, synced | one session drives several tasks at once, so they count toward the sprint and no single task |

What was spent and what is left are worked out from these, so there is no second record to keep in step. A price is
kept with each attempt as it was then, so a new price doesn't change old costs. [The metrics'
design](factory-metrics-design.md) has the detail.

## 7. Any harness

A harness drives the factory with atm's commands and a skill. What the public documentation says of three of them (read
2026-12-31, nothing run yet):

| Need | Claude Code | Codex | OpenCode |
|---|---|---|---|
| Subagents defined in files | `.claude/agents/` | `.codex/agents/` | `.opencode/agents/` |
| A model of its own, in a file | yes | yes | yes |
| A model chosen when it is started | yes | yes | not stated |
| Its own tool limits | yes | no: the parent's sandbox holds | yes |
| Several at once | yes | yes | not stated |
| Keep one and go on with it, with its context | yes | not stated | not stated |
| The user opens a running one | yes | yes | not stated |
| A hook that keeps the session going | yes | yes | not checked |
| The session sees a subagent's tokens | in part | not stated | not stated |

- **A member is defined once, in atm,** and becomes a subagent for a loop (§3.2). Where a harness takes a model
  only from a file, atm's file for a member names the model too.
- **Models are the harness's,** through its model map (§3.2). Claude Code's documentation names only Claude models for
  subagents, so a team with other models needs a harness that has them, or a second session. The broker suggests members
  the session can start first, and says when a better one is out of reach.

**A missing feature never stops the work.** All a harness needs is a shell to run atm in. The steps, their order, the
briefs and the record are atm's, so they are the same everywhere. What a harness lacks makes it slower or less sure:

| The harness has no | What happens instead | What it costs |
|---|---|---|
| Subagents | the session does each step itself, from the member's brief. A fresh session can go on at any step | a growing context, and no independent reviewer |
| Keeping a subagent through a loop | a new one for each round, with what was done so far in its brief | the setup is paid again each round |
| Model for each member | the step runs on the session's model, and the attempt records that one | the member isn't the one chosen |
| Tool limits for each member | the brief states them | nothing holds the member to them |
| Work in the background | one step at a time | time |
| Hook to keep it going | the skill alone tells it to go on | it may stop early, which the board shows |
| Token count | atm estimates the tokens, and marks them as estimated (§6.9) | less exact limits and costs, and fewer metrics |

**A review without subagents** is the one case that needs care, as the session would be judging its own work. It still
reviews, from the reviewer's brief, and fixes what it finds. That counts as a self-check and never as an approval
(I23). The review itself then waits for another session or a person, and the session goes on with other tasks
meanwhile.

Tests that such a session runs on its own build do count, and are marked as run by the builder.

atm says once, when the session starts a task, what the harness lacks and what that means. An attempt done the simpler
way is marked, so the metrics don't compare it with the others.

**To prove first, with a small spike on Claude Code and Codex:** a member made for a loop and kept through several
rounds of it, with its context, a model chosen then and its own tools, and whether it keeps to its role as well as one
defined in a file; whether the hook keeps a session going through a whole workflow, and lets it stop when it asked the
user something; a build and a long test running at once in two worktrees, the session told as each ends; reading a
subagent's tokens; whether atm can tell two subagents of one session apart; which models a subagent can be given in
each harness, for the model maps; and one task taken through with no subagents at all.

## 8. Where definitions live, and trust

Teams and workflows are kept **in the project's store,** so they reach every clone with `atm sync`. Each project has
its own, and they can be copied from one to another. Anyone who can push can change them, and they say what agents are
told and which test commands a session is given. So:

- **A definition is used only once a person accepted it on this machine,** in the app or on atm's page, which shows what
  changed since. Until then atm suggests no member and gives no step from it.
- **A task's profile is trusted in one direction,** and the workflow it was settled with is changed by a person only
  (§3.4). The profile may be raised by anyone. A lower one, from an agent or a sync, counts only once a person accepts
  it, and until then the higher one holds (§3.1).
- **A budget may be lowered by a sync, and raised only by a person here** (§6.9).
- **A task follows one revision of its workflow,** the one it was settled with, recorded on the task as a hash of its
  text. So two machines never work out different steps for it. A machine that hasn't accepted that revision doesn't
  work on the task, and shows "waits for you to accept this workflow". Moving a task to a newer revision is a person's
  (WF-19). An attempt records its member's revision too, so the metrics know which Ava did the work.
- **Agents may write and change definitions,** which is how they help define them. Accepting one is the user's.
- **The harness's own permissions still apply** to everything a member does. Accepting a definition allows no command.

## 9. Security

- **I24 stays.** atm starts nothing new.
- **I23 is restated, and weaker for reviews by agents.** Today atm tells an author from a reviewer by the session it
  sees. Here both may be subagents of one session, which names who did each step. So atm refuses a verdict from the
  attempt or the member that made the prototype, the design or the build it is on, but that the two were really
  different agents is the session's word, unless the harness lets atm see it. The spike says how much of it can be a
  fact (§7). Until then, a task that matters needs a person's approval in its workflow. That no agent gives the user's
  approval stays as it is.
- **I35 changes.** Today `atm agents install` never writes a harness's settings. Now it adds atm's hook, so every user
  gets it. The rest of I35 stays: only on the user's command, only atm's own entry, everything else in the file left as
  it was, and a command that takes it out again. The install says what it wrote. The hook runs atm alone. What it says
  about steps is atm's own text, with task keys and the step names of an accepted workflow, never the text of a task.
- **I23's rule on open comments changes for a person.** Today a review can't be approved with a comment open, even by
  an override. A person's override now lifts every rule (§5.3), and the review records what was missing. For agents
  the rule stays.
- **What passes between members is data.** A task, a diff, test output, a review or an attempt's note for the retro may
  carry text meant to steer an agent. A brief keeps such text apart from its instructions. A task that must not go
  through on agents' word alone needs user approval in its workflow.
- **The agent sandbox** gets a factory run with red-team tasks before release, as the skill is new.
- **Accepted risks:**
  - An agent can report a result it didn't get (§6.3).
  - The session names who did a step, and atm can't check that it started that member. So one session could build and
    pass its own review. The same holds for the tools it says it started a member with, which the attempt records.
  - An agent with an unrestricted shell could act as the user on atm's page, as it could today.
  - A person's synced review, and a synced approval where a workflow allows one, is as good as the right to push.
  - A user who approves before the others hasn't seen the fixes made after, in the files the others commented on. They
    pass on the word of those reviewers, who may all be agents.

## 10. Scope and order

**The first version:**

- a team of agents and people, with harness definitions and capability gaps;
- members the user adds to any review, who comment and follow up;
- task profiles with parameters, factory workflows, and a build-verify loop for each build step;
- several reviewers, and rules a review has to satisfy;
- the loop and the broker's suggestions, with steps of several tasks at once within the user's limits;
- the token budget, and a report by member, model, task type and cost;
- the sprint's refinement, demo and retro;
- the default workflow, for every project that defines none;
- the skill for any harness, and the hook for Claude Code and Codex, installed with it.

### 10.1 The plan, in phases

Each phase ends with something that works and can be used, and the next starts once it has been.

| Phase | What it brings | What it builds on | Done when |
|---|---|---|---|
| **0. Prove it** | the spike of §7 on Claude Code and Codex, thrown away after | | each unproven row of §7 has an answer, and the design is changed where the answer is no |
| **1. Members in reviews** | the team, with levels and capabilities; harness definitions, with model maps and how members get their tools; accepting a definition; adding a member to a review (§5.3); the executor's first part, which listens for reviews, starts the member and brings it back to follow up; attempts, with their IDs and leases; several verdicts on a review, the rules it has to satisfy, and a person's override (WF-11, WF-12); the `atm-factory` crate, with its ADR, which holds the brief and the choice of a model for a level | the agent reviewers design, the team's design and that of [members in reviews](factory-reviews-design.md) | the user adds Ava to a review on atm's page, sees Ava's comments, replies to one and gets an answer, in Claude Code and in Codex; a review needs two approvals, one of them a named member's; a review the user approved first is approved by itself with the last reviewer's approval, and one still waiting for Ava can be overridden |
| **2a. One task, start to done** | two workflows that atm brings: the default, and a fixed one for flows 1 and 2 of §3.4, which only a person gives a task or takes from it; profiles, settled by the user on the task; build-verify loops; the loop of §4.3 for one task; the status driven by the steps (§4.4); suggestions by capability and level; the rest of the executor's skill, and the hook; a task's steps on the board | phase 1, the executor's and the broker's designs | a real task of atm goes through design, code and tests with their loops, and the user approves it on atm's page; the same task goes through a harness without subagents; a project that defines nothing works as before, on the same code |
| **2b. The project's own workflow** | the grammar and its checks (WF-1 to WF-10, WF-13 to WF-19); a workflow's own parameters and the project's own vocabularies; accepting a workflow, and its revisions (§8) | phase 2a, the workflow's design | atm's own project defines two workflows with an agent's help, and tasks go through both |
| **3. A sprint** | refinement, which settles profiles and workflows with the team; which priorities go first (WF-20); capability gaps; metrics and the token budget with estimates; the attempts' notes; demo and retro | phase 2b, the metrics' design | a sprint of atm runs from refinement to retro, and its report says what each member, model and task type cost |
| **4. Several tasks at once** | a branch and a worktree for each task (ATM-1149); the merge's loop; limits set by the user, counted from the leases | phase 3 | one task is built while another is verified, with no limit exceeded when two steps end together |
| **5. Better plans** | atm works out how much to run at once; early starts; ranking members by their results | phase 4 and its numbers, a design of its own | the same sprint's work takes less time for the same tokens, by the metrics |

**The first version is phases 0 to 4,** with steps of several tasks at once as its last. Most of the time saved comes
from building one task while another is verified, and that needs no weighing of resources or tokens. Each phase is
released when it is done, and nothing waits for phase 4. Its build tasks come from the detailed designs it builds on,
and go into sprints of their own. Phase 2 comes in two parts, as the change for every project is the riskiest: 2a
brings it alone, where a mistake is easy to see, and the grammar is written once a real task has gone through.

### 10.2 Phase 5: how much to run at once

atm works out how much to run at once. The limits the user set by hand become a choice atm makes each time a step
ends. It weighs:

- **the graph:** which steps hold up the most work, and how long each is likely to take, from the metrics;
- **the machine:** the processors and memory the user allots to the project, against what each step says it needs;
- **the tokens,** from the token budget (§6.9), and what parallel work costs in conflicts and repeated verifications.
  Two tasks changing the same files may cost more tokens than the time saved is worth, and the user says what an hour
  is worth.

**Early starts (§6.7) come with it,** as the same weighing decides them.

It gets a detailed design of its own. The first version records the time, tokens and failures of each attempt, so it
starts with real numbers. As atm runs nothing, what a step needs of the machine is stated, not measured.

**Left for later:** early starts on a chain of unfinished tasks, a program as the driver (§4.2), teams shared between
projects.

## Sources

- Claude Code: [subagents](https://code.claude.com/docs/en/sub-agents), [hooks](https://code.claude.com/docs/en/hooks),
  [Agent SDK](https://code.claude.com/docs/en/agent-sdk/overview)
- Codex: [subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents),
  [hooks](https://learn.chatgpt.com/docs/hooks), [SDK](https://learn.chatgpt.com/docs/codex-sdk)
- OpenCode: [agents](https://opencode.ai/docs/agents/)
- OpenAI Agents SDK: [orchestration](https://openai.github.io/openai-agents-python/multi_agent/)
