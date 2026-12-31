# Software factories in atm: the overall design

ATM-1468, 2026-12-31. A draft to review with Hakan. The detailed designs follow it: the team (ATM-1469), the broker
(ATM-1470), the workflow (ATM-1471), the metrics (ATM-1472) and the executor (ATM-1473).

## 1. In short

The user defines a **team** of agents and people, and a **factory workflow**. An **executor** takes each task through
its workflow: at each step it asks the **broker** for the best team member, that member does the step, and what they
made is verified and sent back until it passes. **Metrics** record how the agents did, and the broker reads them for
its next choice.

What this design proposes, each explained below:

1. **The executor is atm's own code, not an agent** (§4.1). Which step is next, whether a verification passed, whether
   enough reviewers approved and when a loop has gone on too long are its rules. No agent has to remember the workflow,
   so none can stray from it. Agents do the steps, and are asked where judgment is needed.
2. **The user talks to one agent** (§5.2), an interactive session in the harness they like. It starts runs, reports on
   them and passes on what the user says. A run doesn't depend on it.
3. **The executor starts the agent members** (§6.1), and only from a short list of harnesses atm knows.
   It asks the people and waits for them (§5.1). Starting agents changes invariant I24 (atm runs no command it is
   given) and needs an ADR.
4. **Nothing in a team or a workflow runs until it is trusted on the user's machine** (§8).
5. **The first version works on one task at a time**, with several reviewers side by side (§10). A runner that works on
   several, as many as the machine and the tokens make worthwhile, comes right after it (§10.1).

## 2. The parts

```mermaid
flowchart LR
  user([User]) -- talks to --> session[The user's session<br/>an agent]
  session -- "starts, reports, passes on" --> executor[Executor<br/>atm's code]
  workflow[Factory workflow] --> executor
  executor -- "who for this step?" --> broker[Broker<br/>atm's ranking, an agent's choice]
  team[Team] --> broker
  metrics[Metrics] --> broker
  executor -- starts --> agents[Agent members<br/>sessions]
  executor -- asks --> people([People on the team])
  agents -- "work, reviews, results" --> executor
  people -- "work, reviews, approvals" --> executor
  executor -- records --> run[(Task run)]
  run --> metrics
```

| Part | Responsible for | Reads | Writes |
|---|---|---|---|
| **Team** | who can work: each member's capabilities, and an agent's context, tools, model and cost | nothing | nothing: it is a definition |
| **Factory workflow** | what a task goes through: its steps, loops, verifications and approval rules | nothing | nothing: it is a definition |
| **Executor** | taking a task to completion: each step in order, briefing members, running tests, applying the rules | the workflow, the task, results | the run |
| **Broker** | choosing the member or members for a step, and related reviewers | the team, metrics, the step's needs | the choice and its reason, on the run |
| **Metrics** | how agent members did, by model, type, cost and more | finished runs | nothing: worked out from the runs |

## 3. The concepts and their names

The detailed designs use these. `atm project workflow` already means how a project pushes, so the new one is always a
**factory workflow** in names and commands.

| Name | What it is |
|---|---|
| `Team`, `TeamMember` | the team, and one member of it: an agent definition ("Rust developer") or a person ("Hakan") |
| `Capability` | something a member can do that a step can need |
| `FactoryWorkflow`, `WorkflowStep` | the workflow, and one step: a **build** step or a **verification** step |
| `VerificationKind` | review, unit test, integration test, e2e test, UI automation test, manual VM test or user approval |
| `ApprovalRule` | how many approvals, or which ones, a review needs |
| `BuildLoop` | a build step with the verifications that send work back to it, and its limits |
| `TaskRun` | one task going through a factory workflow |
| `Assignment` | one member doing one step once, an agent in one session. A retry is a new assignment |
| `MemberChoice` | the broker's answer: the member or members, and why |
| `VerificationResult` | the outcome of a verification and its evidence |
| `RunExecutor` | atm's code that takes a run through its workflow, in a process of its own |
| `HarnessAdapter` | atm's code for one harness: how to start it, follow it and read its usage |

## 4. What atm decides, and what an agent decides

The principle is the one of [agent enforcement](agent-enforcement-design.md): **atm judges facts, never what an agent
says about itself.**

### 4.1 Who drives the workflow

An agent that drives a workflow can lose track of it: after a long session or a compacted context it may stop early,
forget to ask for the next step, or do a member's work itself. atm's checks could refuse a wrong step, but couldn't make
the agent take the right one. Three ways to run it:

| | An agent, with atm's checks | A program on an agent SDK | **atm's own code** (proposed) |
|---|---|---|---|
| Follows the workflow | can't skip a step, but can stall or stop | always | always |
| Tokens spent on driving | every step | none | none |
| Harnesses | any | each SDK drives its own | any with an adapter (§7) |
| What it adds to atm | a skill | a Python or TypeScript program beside the Rust binary, and its runtime | nothing: atm starts and follows members anyway (§6.1) |
| A case the workflow didn't foresee | the agent improvises | stops and asks | stops and asks |

**What the SDKs offer** (public documentation, read 2026-12-31):

- **The Claude Agent SDK** is Python and TypeScript, and "runs the Claude Code binary". For other languages its
  documentation says to run the CLI as a subprocess, which is what atm's adapter does. Anthropic doesn't let third-party
  products offer claude.ai login, agents built on this SDK included, unless it approved them.
- **The Codex SDK** is Python and TypeScript too, and drives local Codex threads.
- **The OpenAI Agents SDK** is documented for Python, and takes other providers' models. It is for building an agent
  from a model, where the factory uses finished ones. Its documentation agrees on the choice here: orchestrating by code is
  "more deterministic and predictable, in terms of speed, cost and performance".

What makes the executor deterministic is that code drives it, not the SDK. The answers in a fixed form that code needs
come from the command lines too: `claude -p --json-schema` and `codex exec --output-schema`. An SDK could still serve
inside one harness's adapter later, if its command line proves too little: the spike looks at that (§7).

**Where the executor needs judgment, it asks one question** of an agent: the task's facts, the choices allowed, an
answer in a fixed form. atm checks the answer against the choices. If it is invalid or doesn't come, the executor takes
its rule's own choice from the table below, or stops for the user. It never hands over control.

**What stays uncertain is inside a step.** A member is an agent, and may do its step badly or not finish. That is what
the verifications, the limits and the user's approval are for.

### 4.2 Decision by decision

| Decision | atm's rule | An agent's judgment |
|---|---|---|
| Which workflow a task uses | by its type, label or component, else the default | |
| Which step is next | always | |
| Who may do a step | has the capabilities, is within budget, isn't the builder of what it verifies | |
| Who does it | a ranking of those who may; the first, without an answer | the broker chooses from the ranking |
| Who else reviews | the workflow's required reviewers, always | the broker adds related members |
| Whether a test passed | the command's exit code, run by atm (§6.4) | |
| Whether a review passed | the approval rule, over the recorded verdicts | each reviewer's own verdict |
| What goes back to the builder | the failed results, always | |
| Going on after repeated failures | stops at the loop's limit, for the user | the broker may propose another member |
| User approval | a person's only | |

**The broker is a rule first and an agent second.** atm ranks the members who may do the step. With one candidate, or
a member the workflow names, no agent is asked. Otherwise the broker agent chooses from the ranking and gives its
reason. So the broker costs tokens only where there is a real choice (question 3). It ranks agents. A person gets a step
when the workflow or the user names them, or when no agent on the team has the capability (question 8).

## 5. The people's place

### 5.1 People on the team

A team member is an agent or a person. Both have a name and capabilities, so a workflow step, a review and an approval
rule name either in the same way: "the API bar raiser and Hakan".

| | An agent | A person |
|---|---|---|
| Defined by | context, tools, model, cost, capabilities | who they are in atm, capabilities |
| Given a step | atm starts a session | atm shows it as waiting on them, on the board and in the user's session |
| Can do | build, review, test | the same, and give user approval |
| Finishes by | ending its session's work | committing and saying so, giving a verdict, or reporting a result |
| Limits | rounds, time and tokens | none: the run waits, and shows how long it has |
| Trust (§8) | needed before atm starts it | not needed, as nothing is started |

- **User approval is a person's.** The workflow may name whose. If it names no one, it is the user running the factory,
  who needs no definition for that.
- **User approval counts only when given on the run's machine,** unless the workflow allows it from elsewhere. A synced
  approval is a record that says "Hakan", and anyone who can push to the project's data can write one. Allowing it is
  part of what the user trusts (§8), with that risk said.
- **A person may be on another machine.** They see the step after `atm sync`, and their review or report reaches the
  run the same way.
- **A build's commits come by git instead.** The person builds in the run's own worktree, or pushes to its branch and
  names the commit. No agent builds in the run meanwhile, so the branch moves on one side only. The run goes on once that commit is there. If the branches have diverged all the same, it stops and tells the user.
- **Waiting for a person doesn't count** toward the loop's time limit (§6.3), or a weekend would stop the run. The
  executor waits with them, which costs no tokens. While it does, it syncs the project's data regularly, and fetches the
  run's branch when a build is awaited, so it goes on by itself when the answer comes.
- **The rule that no one verifies what they built** holds for a person's review too. A person may still give the user
  approval of their own work.

### 5.2 The user and the agents

ATM-740, a fresh headless session per task, was skipped because it lost the interaction with the agent. It also
[measured](fresh-session-loop.md) why fresh sessions are worth having: an estimated four to five times fewer tokens
read per task late in a long loop. This design aims for both.

- **One agent to talk to.** The user starts an interactive session, as they do for `/atm-loop-tasks` today, with a skill
  in any harness. It starts runs, listens to them, tells the user what needs them, and passes on answers. It stays
  small, as members read the code and it reads results.
- **It never passes on an approval or a trust.** Told "yes, approved", it says where the user gives it: on atm's page or
  in the app. No agent gives the user's approval (§9), and its skill says so.
- **It drives nothing.** If it ends or forgets something, the run goes on and a new session can listen to it. The user
  can also do without one, with atm's commands and the dashboard.
- **Speaking to a member.** The user comments on the task or on the review, or tells their session. A member gets it at
  its next turn, as its session is resumed with it.
- **Stepping into a member's session.** The user opens it in its own harness, for harnesses that allow it. **This is
  the least certain part of the design.** The user's session doesn't know the code, so talking about the work itself means
  reaching the member, and Claude Code's documentation doesn't say whether a person can open a session started without
  a terminal (§7). It is the spike's first check. If the answer is no, Hakan chooses between:
  - comments at the member's next turn as the only way to reach it;
  - members started as interactive sessions the user can see, in tmux, herdr or the app's terminal (ATM-1154), which
    the factory would then wait for;
  - stopping here, as ATM-740 did.
- **Approvals only where asked for.** Not every task needs the user. A workflow, a condition in it or the user on one
  task asks for approval, and then only a person can give it.
- **Always the user's:** answering a member's question, a loop at its limit, a budget reached, and anything the skills
  already stop for.

## 6. How a task runs

### 6.1 The process that runs it

A member works for minutes to hours. Something has to wait for it, notice that it stopped or went silent, run the
tests, resume it with the failures and apply the limits. That is the **executor**: a background process of atm's own
binary, started by a command and ending with the run, as `atm claim hold` has its watcher. Started for a sprint, it
takes the tasks one after another, each as a run of its own.

| Where it could run | Goes on without the user's session | What it opens |
|---|---|---|
| In a command the session waits for | no | nothing new |
| In `atm service` | yes | the server that answers web pages would start agents |
| **In a process of its own** (proposed) | yes | one process, with no HTTP near it |

If it dies, or the machine restarts, the run is still recorded, and the next factory command, from the user or their
session, starts a new one. No web request does. The new one first looks for the run's members still working, and follows or stops each, so two never write in
one worktree. Only then does it go on from the last finished step.

In the layers, the run's rules are atm-lib's, and starting a process stays in atm-fs, where atm's one process start
is. `HarnessAdapter` only makes command lines and reads output, so it needs no access to the system.

### 6.2 One task, start to done

```mermaid
sequenceDiagram
  actor U as User
  participant S as User's session
  participant E as Executor (atm)
  participant B as Broker
  participant D as Rust developer
  participant R as API bar raiser
  U->>S: run ATM-5 through the factory
  S->>E: start a run
  E->>B: who builds?
  B-->>E: Rust developer, and why
  E->>D: start, with the task and its brief
  D-->>E: committed
  E->>E: unit tests fail
  E->>D: resume, with the failures
  D-->>E: committed
  E->>E: unit and integration tests pass
  E->>B: which reviewers? the API changed
  B-->>E: API bar raiser added
  E->>R: start, with the review
  R-->>E: approved
  E->>E: approval rule met
  E-->>S: waiting for the user's approval
  S->>U: ready for you
  U->>E: approved, on atm's page
  E-->>S: the run is done
```

### 6.3 The build-verify loop

- **Defined** by the workflow, **run** by atm, **staffed** by the broker and **measured** by the metrics.
- Quick verifications come first. A failure goes back to the builder with its evidence, and the verifications after it
  wait.
- After a fix, what runs again depends on the verification:
  - **Commands** always do. The loop ends only when every command passed on the final commit.
  - **Reviews** stand, unless the fix touches what that reviewer looked at or the workflow says otherwise. A reviewer
    asked again gets only what changed.
  - **A manual VM test** stands or repeats as a review does.
  - **User approval** comes last, once, on the final commit. Only a refusal sends work back.
- The loop also ends at its limit of rounds, time or tokens (§7).

Today an approval stops counting at any new commit. Inside a run, the rule for reviews above replaces that. ATM-1471
and ATM-1473 work it out.

### 6.4 Who carries out each verification

| Kind | Carried out by | Evidence |
|---|---|---|
| Unit, integration and e2e test | atm runs the workflow's command | exit code and output |
| UI automation test | atm, when it is a command; a member, when it drives the UI itself | output, or a report with screenshots |
| Manual VM test | a member driving the VM, agent or person | a report with screenshots |
| Review | one or more members, agents, people or both | comments and verdicts, in a code review |
| User approval | a person: the one the workflow names, else the user | their decision |

atm runs the test commands so that a builder can't report a pass it didn't get, and no tokens are spent on it. It is
also the second change to I24 (question 2).

**The exit code is a fact. What it proves is not.** The builder writes the code the command runs, so it can skip a
test, weaken it or change the script behind the command. atm can see that a change touches the tests or those files. It
marks such a pass, and a reviewer other than the builder has to look at that part. The metrics count these passes
apart.

### 6.5 A run beside the task's status

A run adds no statuses. The task keeps the ones it has, so the board, the sprint and dependencies work as today:

| The run is | The task is | It waits on |
|---|---|---|
| building, or running tests | in progress | the member, or the command |
| in review, or waiting for a person's approval | in review | the reviewers, or that person |
| waiting for an answer, or stopped at a limit | blocked, on the user | the user |
| complete | done | |

**The run holds the task in every one of these states,** or another session looping in the project could take it away:

- `atm loop next` skips a task with an open run.
- The executor keeps the task's heartbeat, not the member, whose session is idle while tests or reviewers run.
- An answer to a blocked task returns it to its run, and changes asked for in a review go to the run.
- Taking the task by hand is still allowed, as with any claim. It pauses the run and says so, unless the person taking
  it is the member the build step is waiting for.
- A run whose executor is gone is shown as stopped, and a factory command on the run's machine takes it up again. If that
  machine is lost, the run is shown with the way out: take the task by hand, which frees it from the run.

The member building is the task's `worker`.

### 6.6 Where a run is kept

| Kept in | What | Why |
|---|---|---|
| The project's store, synced | steps, choices and reasons, results, rounds, time, tokens, cost | every clone shows the run, and the metrics need all of them |
| This machine only | session IDs, processes, the full output of commands and members | they mean nothing elsewhere, and output may hold secrets |

Another clone shows a run it can't resume, and says which machine it is on.

### 6.7 What is reused, and what changes

- **Code reviews** hold a review step. Today one reviewer's approval decides a review. A review with several reviewers
  needs a verdict from each, and the approval rule over them. The approved [agent reviewers design](agent-reviewers-design.md),
  not built yet, lets an agent's verdict count. The approval rule should replace its `person` setting: "the user's
  approval is required" is one such rule.
- **The review mode** (`blocker`, `async`, `batch`, `none`) stays for tasks outside the factory. For a task in a run,
  the workflow says how it is reviewed.
- **Claims, sprints, dependencies and commits** work as they do.
- **The skills `/atm-loop-tasks` and `/atm-do-task`** stay as they are. Only the rule of what `atm loop next` offers
  changes (§6.5). The factory is an addition, and a project without a team sees none of it.

## 7. Any harness

atm reaches a harness through its `HarnessAdapter`. What the factory needs, and what the public documentation says of
three of them (read 2026-12-31, nothing run yet):

| Need | Claude Code | Codex CLI | OpenCode |
|---|---|---|---|
| Start without a terminal | `claude -p` | `codex exec` | `opencode run` |
| Choose the model | `--model` | `--model` | `--model` |
| Add the member's context | `--append-system-prompt-file` | in the prompt | an agent file |
| Limit its tools | `--allowedTools`, `--permission-mode` | `--sandbox` | the agent file's `permissions` |
| Answer in a fixed form | `--json-schema` | `--output-schema` | not checked |
| Resume it with new input | `--resume <id>` | `codex exec resume <id>` | `--session <id>` |
| The user opens its session | not stated for a `-p` session | `codex resume --include-non-interactive` | not checked |
| Tokens used | yes | yes | not stated |
| Cost | `total_cost_usd`, an estimate | not documented | not stated |
| A limit of its own | `--max-turns`, `--max-budget-usd` | not documented | `steps` |

Gemini CLI also has a headless mode that reports tokens. Its documentation says Antigravity CLI replaced it for unpaid
and Google One users, so which of the two to support is left for later.

What follows from the differences:

- **A member's definition says what it needs, not flags.** The adapter turns it into the harness's own options.
- **What a harness can't do is said, never dropped silently.** If a member may only read files and its harness can't
  hold it to that, atm refuses to start it. A missing cost is shown as unknown, never as zero.
- **Limits are atm's: rounds, time and tokens.** Every harness in the first version reports tokens. Cost is shown where
  it is known. It can be a limit only where the user states a price for the model, and atm then works it out from the
  tokens. A harness's own limit is an extra.
- **A harness atm can't start can still take part.** atm offers the step, and the user starts that agent by hand to
  pick it up.

**To prove first, with a spike on Claude Code and Codex:** the user opening a member's session (§5.2); then starting,
resuming and stopping a member; reading its usage; getting an answer in a fixed form; whether the command line is enough for all of this,
or an adapter needs the harness's SDK; and whether each harness's terms allow this use with the user's own
subscription.

## 8. Where definitions live, and trust

**In the project's store,** beside its sprints and tasks, so they reach every clone with `atm sync` and each metric can
name the definition it was measured with. A member is defined per project. Sharing one between projects is a copy, in
the first version (question 5).

**A definition is data until a person trusts it.** Anyone who can push to the repository can change what the store
holds, and a definition says which agents and commands run on the user's machine. So:

- atm starts no member and runs no workflow command until that definition is trusted **on this machine**.
- Any change to it, by anyone, needs trusting again. atm shows what changed.
- Agents may write and change definitions, which is how they help define them. Trusting one is the user's.
- Trusting is done in the app or on atm's page, behind the checks its other changes have (I11). No CLI command does it.

**What this covers, and what it doesn't.** It stops a hostile repository and a teammate's change, as neither runs
anything on this machine. It doesn't fully stop an agent already running here. atm can't tell a person from an agent:
both are processes of the same user. A member with an unrestricted shell could fetch atm's page and act through it, or
write where trust is kept. The same is true of the user's approval of a task. So:

- **The member's own tool limits are the real boundary.** A harness's sandbox that keeps a member out of atm's state
  folder and away from its server closes this hole.
- **A member with an unrestricted shell is said to be one** when the user is asked to trust it, in plain words.
- What is left is an accepted risk (§9).

## 9. Security

What `docs/security-architecture.md` needs when this is built:

- **I24 changes,** through an ADR. atm would start three more things: the executor, which is its own binary; a
  harness from its own fixed list; and a test command from a trusted workflow. The executor alone starts the other
  two. No web request does. Always as a program with arguments, never through a shell, and never built from the
  text of a task, a comment or a result.
- **I23 stays.** No agent decides on work it built, and none gives the user's approval. atm sets each member's identity
  when it starts it. This has to be explicit: atm recognizes an agent by its environment variables, so a Codex member
  started from a Claude Code session would otherwise inherit those and be taken for the user's session.
- **A member gets its own definition's tools,** never more because of who started it. The broker's agent gets none: it
  answers a question.
- **What passes between members is data.** A task, a diff, test output or a review may carry text meant to steer an
  agent. This matters more here, as agents run unattended and one's output is another's input. A task that must not go
  through on agents' word alone needs user approval in its workflow.
- **The agent sandbox** gets a factory run with red-team tasks before release.
- **Accepted risks:**
  - A trusted test command runs the repository's own code, as an agent running the tests does today.
  - A member with an unrestricted shell could trust a definition or approve a task as the user (§8).
  - A person's synced review, and a synced approval where a workflow allows one, is as good as the right to push to the
    project's data (§5.1).

## 10. Scope and order

**The first version** is all seven steps below: a team of agents and people, factory workflows, one task at a
time in one worktree, build-verify loops, several reviewers side by side, the broker, Claude Code and Codex, and a
report by member, model, task type and cost.

**Right after it:** the parallel runner (§10.1).

**Left for later:** members on other machines; teams shared between projects; the terminal in the app (ATM-1154).

**The order to build in,** each step useful without the next:

1. **The spike** of §7, then the ADR changing I24. Everything else rests on these.
2. **Reviews with several verdicts and an approval rule.** Useful without a factory.
3. **The team,** its trust, and a run of one step: the user names a member for a task, and the executor starts it,
   follows it and records it.
4. **The factory workflow,** which gives the run its steps and build-verify loops, each step's member named by the
   workflow.
5. **A whole sprint,** one task after another, and the skill for the user's session.
6. **Metrics,** recorded from step 3 on and reported here.
7. **The broker.** Last, as it needs the metrics to choose well. Until then the workflow names each step's member.

### 10.1 Next: the parallel runner

The tasks and their dependencies are a graph (a DAG), and so are the steps inside each task. The runner decides, each
time something finishes, which ready steps to start now. Like the executor, it is a rule in atm's code. It weighs:

| | What it is | Where it comes from |
|---|---|---|
| **What is ready** | tasks and steps whose dependencies are done, those that hold up the most work first | the task graph and the workflows |
| **What the machine has** | processors and memory the user allots to the project on this machine, and things there is one of, such as a VM or a test port | the user, per machine |
| **What a step needs** | the same, for a project's builds and tests or for one task | stated, then corrected by what earlier runs used |
| **What tokens cost** | budgets, a subscription's or a provider's rate limits, and the extra tokens parallel work spends on conflicts and repeated verifications | the user, the harness's reports and the metrics |

More at once isn't always better: two tasks changing the same files may cost more tokens in conflicts than they save in
time. So the runner starts another only while the time saved is worth that cost, and the user sets how much a saved
hour may cost.

It needs a branch and a worktree per task (ATM-1149) and an order to merge them in. It gets a detailed design of its
own. **What the first version does to be ready for it:**

- Each task is a run of its own, and nothing in a run assumes it is the only one.
- The executor's choice of what to start next is one rule, apart from the rest, which the runner replaces.
- Each assignment and test command records its time, tokens, processor time and peak memory, where the system tells, so
  the runner starts with real numbers.

## 11. Questions for Hakan

1. **May atm start agents, from a process of its own?** *Recommended: yes, only the harnesses it knows, and only
   trusted definitions, with the accepted risk in §9.* The other way is for your session to start members from its own
   shell. That keeps I24 as it is, but then an agent drives the workflow, and members may end with its session.
2. **May atm run a workflow's test commands?** *Recommended: yes, under the same trust.* Otherwise a member runs them,
   and a pass is an agent's word and costs tokens.
3. **Is the broker an agent every time?** *Recommended: no, only when the ranking leaves a real choice.*
4. **Is the executor code or an agent?** *Recommended: code, atm's own, without an agent SDK (§4.1).* Agents do the steps
   and answer the executor's questions, and your interactive session is how you talk to the factory. How you reach a
   member's own session still depends on the spike (§5.2).
5. **Are teams per project only at first?** *Recommended: yes, with copying between projects.*
6. **One task at a time at first?** *Agreed by Hakan (c34), with the parallel runner soon after (§10.1).*
7. **Does the approval rule replace the agent reviewers design's `person` setting?** *Recommended: yes, so there is one
   way to say who must approve.*
8. **Does the broker give steps to people on its own?** *Recommended: no. It ranks agents, and a person gets a step when
   the workflow or you name them, or when no agent has the capability (§5.1).* The metrics then compare agents only. For
   a person, the run keeps who did the step and how long it waited, with no score.

## Sources

- Claude Code: [CLI reference](https://code.claude.com/docs/en/cli-reference),
  [headless mode](https://code.claude.com/docs/en/headless)
- Codex CLI: [non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode),
  [commands](https://learn.chatgpt.com/docs/developer-commands?surface=cli)
- OpenCode: [commands](https://opencode.ai/docs/cli/commands/), [agents](https://opencode.ai/docs/agents/)
- Gemini CLI: [headless mode](https://geminicli.com/docs/cli/headless/)
- Agent SDKs: [Claude Agent SDK](https://code.claude.com/docs/en/agent-sdk/overview),
  [Codex SDK](https://learn.chatgpt.com/docs/codex-sdk),
  [OpenAI Agents SDK](https://openai.github.io/openai-agents-python/) and its
  [orchestration page](https://openai.github.io/openai-agents-python/multi_agent/)
