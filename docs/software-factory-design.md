# Software factories in atm: the overall design

ATM-1468, 2026-12-31. A draft to review with Hakan. The detailed designs follow it: the team (ATM-1469), the broker
(ATM-1470), the workflow (ATM-1471), the metrics (ATM-1472) and the executor (ATM-1473).

## 1. In short

The user defines a **team** of agents and people, and a **factory workflow**. An **executor** takes each task through
its workflow: at each step it asks the **broker** for the best team member, that member does the step, and what they
made is verified and sent back until it passes. **Metrics** record how the agents did, and the broker reads them for
its next choice.

What this design proposes, each explained below:

1. **atm holds the run, agents use judgment in it** (§4). Which step is next, whether a verification passed, whether
   enough reviewers approved and when a loop has gone on too long are atm's rules. An agent can't skip a step by
   forgetting it.
2. **The executor is the user's own interactive session** (§5.2). The user keeps talking to one agent, in the harness
   they like, while members do the work in sessions of their own.
3. **atm starts the agent members, from one process per run** (§6.1), and only from a short list of harnesses it knows.
   It asks the people and waits for them (§5.1). Starting agents changes invariant I24 (atm runs no command it is
   given) and needs an ADR.
4. **Nothing in a team or a workflow runs until it is trusted on the user's machine** (§8).
5. **The first version works on one task at a time**, with several reviewers side by side (§10).

## 2. The parts

```mermaid
flowchart LR
  user([User]) -- talks to --> executor[Executor<br/>an agent]
  executor -- "next step?" --> run[(Task run<br/>held by atm)]
  workflow[Factory workflow] --> run
  executor -- "who for this step?" --> broker[Broker<br/>atm's ranking, an agent's choice]
  team[Team] --> broker
  metrics[Metrics] --> broker
  broker -- choice --> run
  run -- atm starts --> agents[Agent members<br/>sessions]
  run -- atm asks --> people([People on the team])
  agents -- "work, reviews, results" --> run
  people -- "work, reviews, approvals" --> run
  run --> metrics
```

| Part | Responsible for | Reads | Writes |
|---|---|---|---|
| **Team** | who can work: each member's capabilities, and an agent's context, tools, model and cost | nothing | nothing: it is a definition |
| **Factory workflow** | what a task goes through: its steps, loops, verifications and approval rules | nothing | nothing: it is a definition |
| **Executor** | taking a task to completion: asking what is next, briefing members, adding reviewers, telling the user | the run, the task, results | the run, through atm's commands |
| **Broker** | choosing the member or members for a step | the team, metrics, the step's needs | the choice and its reason, on the run |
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
| `RunSupervisor` | the process that starts and follows a run's members and test commands |
| `HarnessAdapter` | atm's code for one harness: how to start it, follow it and read its usage |

## 4. What atm decides, and what an agent decides

The principle is the one of [agent enforcement](agent-enforcement-design.md): **atm judges facts, never what an agent
says about itself.**

| Decision | atm's rule | An agent's judgment |
|---|---|---|
| Which workflow a task uses | by its type, label or component, else the default | the executor suggests one when none matches |
| Which step is next | always | |
| Who may do a step | has the capabilities, is within budget, isn't the builder of what it verifies | |
| Who does it | a ranking of those who may | the broker chooses from the ranking |
| Who else reviews | the workflow's required reviewers | the executor adds related members |
| Whether a test passed | the command's exit code, run by atm (§6.4) | |
| Whether a review passed | the approval rule, over the recorded verdicts | each reviewer's own verdict |
| What goes back to the builder | the failed results, always | the executor's summary of them |
| Going on after repeated failures | stops at the loop's limit | the executor proposes: another member, or the user |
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
| Given a step | atm starts a session | atm shows it as waiting on them, on the board and to the executor |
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
  names the commit. No agent builds in the run meanwhile, so the branch moves on one side only. The executor pulls, and
  the run goes on once that commit is there. If the branches have diverged all the same, it stops and tells the user.
- **Waiting for a person doesn't count** toward the loop's time limit (§6.3), or a weekend would stop the run. The
  supervisor ends while only people are awaited. The run still holds its task, and the executor's next command after
  the answer starts a new one (§6.1).
- **The rule that no one verifies what they built** holds for a person's review too. A person may still give the user
  approval of their own work.

### 5.2 The user and the agents

ATM-740, a fresh headless session per task, was skipped because it lost the interaction with the agent. It also
[measured](fresh-session-loop.md) why fresh sessions are worth having: an estimated four to five times fewer tokens
read per task late in a long loop. This design aims for both.

- **One agent to talk to.** The executor is an interactive session the user starts, as they start `/atm-loop-tasks`
  today, with a skill in any harness. It stays small, as members read the code and it reads results.
- **It can be replaced at any time.** The run is atm's and its members don't end with the executor's session (§6.1), so
  a new session picks it up where it was.
- **Speaking to a member.** The user comments on the task, on the review or to the executor. A member gets it at its
  next turn, as its session is resumed with it.
- **Stepping into a member's session.** The user opens it in its own harness, for harnesses that allow it. **This is
  the least certain part of the design.** The executor doesn't know the code, so talking about the work itself means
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
tests, resume it with the failures and apply the limits. That is a **supervisor**: one background process of atm's own
binary per run, started by the executor's command and ending with the run, as `atm claim hold` has its watcher.

| Who could do it | Members outlive the executor's session | What it opens |
|---|---|---|
| A command the executor waits for | no | nothing new |
| `atm service` | yes | the server that answers web pages would start agents |
| **A supervisor per run** (proposed) | yes | one process, with no HTTP near it |

The supervisor does what atm's rules decide (§4). It stops and waits where a choice is the executor's, the broker's or
the user's. If it dies, or the machine restarts, the run is still recorded, and the executor's next command starts a
new one. That one first looks for the run's members still working, and follows or stops each, so two never write in
one worktree. Only then does it go on from the last finished step.

In the layers, the run's rules are atm-lib's, and starting a process stays in atm-fs, where atm's one process start
is. `HarnessAdapter` only makes command lines and reads output, so it needs no access to the system.

### 6.2 One task, start to done

```mermaid
sequenceDiagram
  actor U as User
  participant E as Executor
  participant A as atm
  participant B as Broker
  participant D as Rust developer
  participant R as API bar raiser
  U->>E: run ATM-5 through the factory
  E->>A: start a run
  A-->>E: step: build
  E->>B: who builds?
  B-->>A: Rust developer, and why
  A->>D: start, with the task and its brief
  D-->>A: committed
  A->>A: unit tests fail
  A->>D: resume, with the failures
  D-->>A: committed
  A->>A: unit and integration tests pass
  A-->>E: step: review
  E->>B: which reviewers? the API changed
  B-->>A: API bar raiser added
  A->>R: start, with the review
  R-->>A: approved
  A->>A: approval rule met
  A-->>E: step: user approval
  E->>U: ready for you
  U->>A: approved
  A-->>E: the run is done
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
- The supervisor keeps the task's heartbeat, not the member, whose session is idle while tests or reviewers run. While
  only a person is awaited there is no heartbeat, and the open run alone holds the task.
- An answer to a blocked task returns it to its run, and changes asked for in a review go to the run.
- Taking the task by hand is still allowed, as with any claim. It pauses the run and says so, unless the person taking
  it is the member the build step is waiting for.
- A run waiting for a person is shown as waiting for them.
- Any other run whose supervisor and executor are both gone is shown as having no one on it, and any executor on the run's
  machine may take it up. If that machine is lost, the run is shown with the way out: take the task by hand, which
  frees it from the run.

The member building is the task's `worker`. The run names its executor.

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
resuming and stopping a member; reading its usage; and whether each harness's terms allow this use with the user's own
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

- **I24 changes,** through an ADR. atm would start three more things: a run's supervisor, which is its own binary; a
  harness from its own fixed list; and a test command from a trusted workflow. The supervisor alone starts the other
  two. No web request does. Always as a program with arguments, never through a shell, and never built from the
  text of a task, a comment or a result.
- **I23 stays.** No agent decides on work it built, and none gives the user's approval. atm sets each member's identity
  when it starts it. This has to be explicit: atm recognizes an agent by its environment variables, so a Codex member
  started from a Claude Code session would otherwise inherit those and be taken for the executor.
- **A member gets its own definition's tools,** never more because of who started it.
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

**The first version** is all seven steps below: a team of agents and people, factory workflows, one task at a time in one worktree,
build-verify loops, several reviewers side by side, the broker, Claude Code and Codex, and a report by member, model,
task type and cost.

**Left for later:** several tasks at once, which needs a branch per task (ATM-1149); members on other machines; teams
shared between projects; the terminal in the app (ATM-1154).

**The order to build in,** each step useful without the next:

1. **The spike** of §7, then the ADR changing I24. Everything else rests on these.
2. **Reviews with several verdicts and an approval rule.** Useful without a factory.
3. **The team,** its trust, and a run of one step: the user names a member for a task, and the supervisor starts it,
   follows it and records it.
4. **The factory workflow,** which gives the run its steps and build-verify loops, each step's member named by the
   workflow.
5. **The executor's skill,** which takes a whole sprint through, one task after another.
6. **Metrics,** recorded from step 3 on and reported here.
7. **The broker.** Last, as it needs the metrics to choose well. Until then the workflow names each step's member.

## 11. Questions for Hakan

1. **May atm start agents, from a supervisor process per run?** *Recommended: yes, only the harnesses it knows, and
   only trusted definitions, with the accepted risk in §9.* The other
   way is for the executor to start members from its own shell. That keeps I24 as it is, but it depends on each
   harness's permissions and sandbox, and members may end with the executor's session.
2. **May atm run a workflow's test commands?** *Recommended: yes, under the same trust.* Otherwise a member runs them,
   and a pass is an agent's word and costs tokens.
3. **Is the broker an agent every time?** *Recommended: no, only when the ranking leaves a real choice.*
4. **Is the executor your interactive session?** *Recommended: yes, for the first version,* knowing that how you reach
   a member's own session depends on the spike (§5.2). An executor running in the background could come later, as the run
   doesn't depend on who drives it.
5. **Are teams per project only at first?** *Recommended: yes, with copying between projects.*
6. **One task at a time at first?** *Recommended: yes.* Several at once wait for a branch per task.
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
