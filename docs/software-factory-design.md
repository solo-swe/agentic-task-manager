# Software factories in atm: the overall design

ATM-1468, 2026-12-31. A draft to review with Hakan. The detailed designs follow it: the team (ATM-1469), the broker
(ATM-1470), the workflow (ATM-1471), the metrics (ATM-1472) and the executor (ATM-1473).

## 1. In short

The user defines a **team** of agents and a **factory workflow**. An **executor** takes each task through its workflow:
at each step it asks the **broker** for the best team member, that member does the step, and what it made is verified
and sent back until it passes. **Metrics** record how each member did, and the broker reads them for its next choice.

What this design proposes, each explained below:

1. **atm holds the run, agents use judgment in it** (§4). Which step is next, whether a verification passed, whether
   enough reviewers approved and when a loop has gone on too long are atm's rules. An agent can't skip a step by
   forgetting it.
2. **The executor is the user's own interactive session** (§5). The user keeps talking to one agent, in the harness
   they like, while members do the work in sessions of their own.
3. **atm starts the members** (§6), only from a short list of harnesses it knows. This changes invariant I24 (atm runs
   no command it is given) and needs an ADR.
4. **Nothing in a team or a workflow runs until a person trusts it on their machine** (§8).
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
  run -- atm starts --> members[Team members<br/>agent sessions]
  members -- "work, reviews, results" --> run
  run --> metrics
```

| Part | Responsible for | Reads | Writes |
|---|---|---|---|
| **Team** | who can work: each member's context, tools, model, cost and capabilities | nothing | nothing: it is a definition |
| **Factory workflow** | what a task goes through: its steps, loops, verifications and approval rules | nothing | nothing: it is a definition |
| **Executor** | taking a task to completion: asking what is next, briefing members, adding reviewers, telling the user | the run, the task, results | the run, through atm's commands |
| **Broker** | choosing the member or members for a step | the team, metrics, the step's needs | the choice and its reason, on the run |
| **Metrics** | how members did, by model, type, cost and more | finished runs | nothing: worked out from the runs |

## 3. The concepts and their names

The detailed designs use these. `atm project workflow` already means how a project pushes, so the new one is always a
**factory workflow** in names and commands.

| Name | What it is |
|---|---|
| `Team`, `TeamMember` | the team, and one agent definition in it ("Rust developer") |
| `Capability` | something a member can do that a step can need |
| `FactoryWorkflow`, `WorkflowStep` | the workflow, and one step: a **build** step or a **verification** step |
| `VerificationKind` | review, unit test, integration test, e2e test, UI automation test, manual VM test or user approval |
| `ApprovalRule` | how many approvals, or which ones, a review needs |
| `BuildLoop` | a build step with the verifications that send work back to it, and its limits |
| `TaskRun` | one task going through a factory workflow |
| `Assignment` | one member doing one step once, in one agent session. A retry is a new assignment |
| `MemberChoice` | the broker's answer: the member or members, and why |
| `VerificationResult` | the outcome of a verification and its evidence |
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
| Whether a test passed | the command's exit code, run by atm (§6.3) | |
| Whether a review passed | the approval rule, over the recorded verdicts | each reviewer's own verdict |
| What goes back to the builder | the failed results, always | the executor's summary of them |
| Going on after repeated failures | stops at the loop's limit | the executor proposes: another member, or the user |
| User approval | a person's only | |

**The broker is a rule first and an agent second.** atm ranks the members who may do the step. With one candidate, or
a member the workflow names, no agent is asked. Otherwise the broker agent chooses from the ranking and gives its
reason. So the broker costs tokens only where there is a real choice (question 3).

## 5. The user's place

ATM-740, a fresh headless session per task, was skipped because it lost the interaction with the agent. It also
[measured](fresh-session-loop.md) why fresh sessions are worth having: an estimated four to five times fewer tokens
read per task late in a long loop. This design aims for both.

- **One agent to talk to.** The executor is an interactive session the user starts, as they start `/atm-loop-tasks`
  today, with a skill in any harness. It stays small, as members read the code and it reads results.
- **It can be replaced at any time.** The run is atm's, so a new session picks it up where it was.
- **Speaking to a member.** The user comments on the task, on the review or to the executor. A member gets it at its
  next turn, as its session is resumed with it.
- **Stepping into a member's session.** The user opens it in its own harness, for harnesses that allow it (§7). A
  terminal inside the app (ATM-1154) would make this one click, but the factory doesn't wait for it.
- **Approvals only where asked for.** Not every task needs the user. A workflow, a condition in it or the user on one
  task asks for approval, and then only a person can give it.
- **Always the user's:** answering a member's question, a loop at its limit, a budget reached, and anything the skills
  already stop for.

## 6. How a task runs

### 6.1 One task, start to done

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

### 6.2 The build-verify loop

- **Defined** by the workflow, **run** by atm, **staffed** by the broker and **measured** by the metrics.
- Quick verifications come first. A failure goes back to the builder with its evidence, and the verifications after it
  wait.
- After a fix, the verifications that passed before run again when the change could affect them. The simple rule to
  start from is that all of them do.
- The loop ends when every verification passed on **the same commit**, or at its limit of rounds, time or cost.

### 6.3 Who carries out each verification

| Kind | Carried out by | Evidence |
|---|---|---|
| Unit, integration and e2e test | atm runs the workflow's command | exit code and output |
| UI automation test | atm, when it is a command; a member, when it drives the UI itself | output, or a report with screenshots |
| Manual VM test | a member driving the VM, or the user | a report with screenshots |
| Review | one or more members, the user, or both | comments and verdicts, in a code review |
| User approval | the user | their decision |

atm runs the test commands because the result is then a fact: a builder can't report a pass it didn't get, and no
tokens are spent on it. It is also the second change to I24 (question 2).

### 6.4 A run beside the task's status

A run adds no statuses. The task keeps the ones it has, so the board, the sprint and dependencies work as today:

| The run is | The task is |
|---|---|
| building, or running tests | in progress |
| in review, or waiting for the user's approval | in review |
| waiting for an answer, or stopped at a limit | blocked, on the user |
| complete | done |

The member building is the task's `worker`. The run names its executor.

### 6.5 What is reused, and what changes

- **Code reviews** hold a review step. Today one reviewer's approval decides a review. A review with several reviewers
  needs a verdict from each, and the approval rule over them. The approved [agent reviewers design](agent-reviewers-design.md),
  not built yet, lets an agent's verdict count. The approval rule should replace its `person` setting: "the user's
  approval is required" is one such rule.
- **The review mode** (`blocker`, `async`, `batch`, `none`) stays for tasks outside the factory. For a task in a run,
  the workflow says how it is reviewed.
- **Claims, sprints, dependencies and commits** work as they do.
- **`/atm-loop-tasks` and `/atm-do-task`** stay as they are. The factory is an addition, and a project without a team
  sees none of it.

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
- **Limits are atm's.** A harness's own limit is an extra, as not every harness has one.
- **A harness atm can't start can still take part.** atm offers the step, and the user starts that agent by hand to
  pick it up.

**To prove first, with a spike on Claude Code and Codex:** starting, resuming and stopping a member; the user opening
its session; reading its usage; and whether each harness's terms allow this use with the user's own subscription.

## 8. Where definitions live, and trust

**In the project's store,** beside its sprints and tasks, so they reach every clone with `atm sync` and each metric can
name the definition it was measured with. A member is defined per project. Sharing one between projects is a copy, in
the first version (question 5).

**A definition is data until a person trusts it.** Anyone who can push to the repository can change what the store
holds, and a definition says which agents and commands run on the user's machine. So:

- atm starts no member and runs no workflow command until a person has trusted that definition **on this machine**.
- Any change to it, by anyone, needs trusting again. atm shows what changed.
- Agents may write and change definitions, which is how they help define them. They can never trust one.

This one gate covers a hostile repository, a teammate's change and an agent widening its own permissions.

## 9. Security

What `docs/security-architecture.md` needs when this is built:

- **I24 changes,** through an ADR. atm would start two more things: a harness from its own fixed list, and a test
  command from a trusted workflow. Always as a program with arguments, never through a shell, and never built from the
  text of a task, a comment or a result.
- **I23 stays.** No agent decides on work it built, and none gives the user's approval. atm sets each member's identity
  when it starts it. This has to be explicit: atm recognizes an agent by its environment variables, so a Codex member
  started from a Claude Code session would otherwise inherit those and be taken for the executor.
- **A member gets its own definition's tools,** never more because of who started it.
- **What passes between members is data.** A task, a diff, test output or a review may carry text meant to steer an
  agent. This matters more here, as agents run unattended and one's output is another's input. A task that must not go
  through on agents' word alone needs user approval in its workflow.
- **The agent sandbox** gets a factory run with red-team tasks before release.
- **Accepted risk:** a trusted test command runs the repository's own code, as an agent running the tests does today.

## 10. Scope and order

**The first version:** a team, factory workflows, one task at a time in one worktree, build-verify loops, several
reviewers side by side, Claude Code and Codex, and a report by member, model and task type.

**Left for later:** several tasks at once, which needs a branch per task (ATM-1149); members on other machines; teams
shared between projects; the terminal in the app (ATM-1154).

**The order to build in,** each step useful without the next:

1. **The spike** of §7, then the ADR changing I24. Everything else rests on these.
2. **Reviews with several verdicts and an approval rule.** Useful without a factory.
3. **The team,** its trust, and starting one member by hand on one task.
4. **The factory workflow and the run,** with build-verify loops, each step's member named by the workflow.
5. **The executor's skill,** which takes a whole sprint through, one task after another.
6. **Metrics,** recorded from step 3 on and reported here.
7. **The broker.** Last, as it needs the metrics to choose well. Until then the ranking uses capabilities and cost.

## 11. Questions for Hakan

1. **May atm start agents?** *Recommended: yes, only the harnesses it knows, and only trusted definitions.* The other
   way is for the executor to start members from its own shell. That keeps I24 as it is, but it depends on each
   harness's permissions and sandbox, and members may end with the executor's session.
2. **May atm run a workflow's test commands?** *Recommended: yes, under the same trust.* Otherwise a member runs them,
   and a pass is an agent's word and costs tokens.
3. **Is the broker an agent every time?** *Recommended: no, only when the ranking leaves a real choice.*
4. **Is the executor your interactive session?** *Recommended: yes, for the first version.* An executor running in the
   background could come later, as the run doesn't depend on who drives it.
5. **Are teams per project only at first?** *Recommended: yes, with copying between projects.*
6. **One task at a time at first?** *Recommended: yes.* Several at once wait for a branch per task.
7. **Does the approval rule replace the agent reviewers design's `person` setting?** *Recommended: yes, so there is one
   way to say who must approve.*

## Sources

- Claude Code: [CLI reference](https://code.claude.com/docs/en/cli-reference),
  [headless mode](https://code.claude.com/docs/en/headless)
- Codex CLI: [non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode),
  [commands](https://learn.chatgpt.com/docs/developer-commands?surface=cli)
- OpenCode: [commands](https://opencode.ai/docs/cli/commands/), [agents](https://opencode.ai/docs/agents/)
- Gemini CLI: [headless mode](https://geminicli.com/docs/cli/headless/)
