# Agents as reviewers

ATM-577: the open issue 1 of [the code review design](code-review-design.md#5-open-issues). Agents might review
and approve sometimes, and only comment other times. There could be rules at the project, sprint or task level on what
an agent reviewer may do, and on whether a person's approval is needed besides an agent's. This is a draft to review
with Hakan. Until it is decided, a review's decision stays the user's (I23).

## 1. Where it stands

- **I23:** an agent ends its work by the review mode, as itself. Its skills never decide a review, and none
  pre-approves `atm review submit` or `atm task review …`. An agent may comment and reply.
- **Who decides a code review:** its reviewers, or, when none are named, anyone but its author or worker (ATM-1155).
  A person may override who decides, saying why. The override is recorded, and the review still needs every comment
  resolved.
- **Who acts is a claim, not a proof.** atm takes the actor from `--agent`, then `ATM_AGENT`, then the agent session,
  then git's user name. An agent could name itself after a person, so what keeps agents inside their mode is the
  skills, plus atm's rules on what each actor may do.
- **The review modes** (`blocker`, `async`, `batch`, `none`) say when a person looks at a task's work. Each task uses
  its own mode, else its first component's, else the project's.

## 2. What an agent reviewer is

An agent reviewer is **an agent session asked to review a task's change** that is not the session working on it. In
atm's terms, it is an agent actor that is neither the review's worker nor its author. It reads the change and the task
and answers in the review, as a person would:

- it **comments** on lines and on the whole review, and replies in its chains;
- it **requests changes**, which sends the review back to the worker as a person's request does;
- it **approves**, but only where the project's rule lets it (§3), and its approval is marked as an agent's.

It never resolves the worker's replies for a person. It never decides a review whose worker it is, or one it opened
(I23 stays as it is for the worker). An agent never decides a live review: a live review follows a person's working
copy.

## 3. The rule: what an agent reviewer may do

There is one setting, `agent_review`, at the same levels and with the same precedence as the review mode: a task's
own, else its first component's, else the project's (`meta.agent_review`). Only a person may change it: a new rule
makes atm refuse an agent's change to it, at every level.

| `agent_review` | An agent reviewer may | Its approval |
|---|---|---|
| `off` (default) | nothing: it is refused, as today | none |
| `comment` | comment and reply | none |
| `request_changes` | also send the review back | none |
| `approve` | also approve | counts, by `person` below |

`person` says whether a person must approve besides an agent:

- `required` (default with `approve`): an agent's approval is a **verdict**. The review stays waiting on a person,
  with "Approved by claude:… (agent)" shown on the page, the list, `atm review show` and the task's note. A person's
  approval then decides it. It is quicker for them: the agent has already answered the small things.
- `none`: an agent's approval decides the review, as a person's would, and its task goes on. This is only for work
  the person chose not to look at (it suits `async` and `batch`, where a person still sees the work later).

A sprint level (Hakan's question on levels) is left out of the first build. What it would change, concretely
(CR-511 c3, c9):

- **With it:** `atm sprint edit 'S' --agent-review approve` lets agents approve every task while it is in sprint S,
  whatever its component. A task moved into S gets the rule, and one moved out loses it. When S closes, the next
  sprint starts with its own setting, or none.
- **Without it:** the same takes the project's setting, which lasts until it is changed back and covers the backlog
  and later sprints too, or each task's own `atm task edit T --agent-review approve`, one by one.

So a sprint level is worth it for "this sprint is low-risk work, let agents approve it" and nothing else. A component
already says that of a kind of work (docs, tests), and stays right across sprints. *Decided (CR-511 c12): left out
until a sprint like that comes up. It is a field on the sprint and one more step in the precedence (task, component, sprint,
project).*

## 4. How it runs

For the user it is that simple (CR-511 c1): they tell an agent "watch the CRs and review", or run
`/atm-review-task`, and it does. What this section adds is what makes those words work: today an agent told that has
nothing to watch, so it would poll `atm review list`; nothing tells it how to review, what to leave alone or when to
stop; and nothing but its prompt keeps it from approving. Below: the watch, the skill and atm's rule.

- **A standing reviewer** (CR-511 c1): the user starts an agent and asks it to review, and it goes on by itself, with
  no CR given one at a time. Today's watch can't do this: it tells an agent only about its own work. So a reviewer gets
  a watch of its own, `atm review watch --reviewing --json --once`. It ends with each review waiting on a reviewer it
  may answer (opened, a new round, a worker's reply in a chain it started). It never names one whose worker or author
  is that agent, or one where `agent_review` is `off`. It starts where its last watch stopped, as the worker's does.
- **A reviewer's skill**, `atm-review-task`, runs that watch in the background. When the watch ends, the skill reviews
  each review it names: it reads the review (`atm review show`, `atm review comments`) and answers by the rule
  (comments, then a decision if one is allowed). Then it starts the watch again, as the loop does with its own. Given
  a CR (`/atm-review-task CR-7`), it reviews that one and stops. It never reviews its own session's work. The worker's watch tells the worker of the reviewer's comments,
  as it does for a person's.
- **atm enforces the rule**, not the skill. `atm review submit` from an agent checks `agent_review` and `person`
  before it writes anything, and refuses with the rule's words otherwise. So the skill may pre-approve `atm review
  submit` for agent reviewers once the rule exists: atm's refusal, not the permission prompt, is the guard.
- **Which reviews** (CR-511 c14): a reviewer agent takes every open
  review it may answer, not only those assigned to you. It skips those it worked on or opened, and those where
  `agent_review` is `off`. Named reviewers are kept as today: only those named decide. So on a review that names only
  you, an agent may comment (with `comment` or more) but never decide; it decides only one that names it
  (`--reviewer claude:…`), or one that names no reviewer. To have agents leave a review alone, name only yourself and
  set its task's `agent_review` to `off`.
- **Started by another agent** (CR-511 c16): "loop through the sprint's tasks and also start a reviewer agent to watch
  the CRs and comment on them" works, as long as the reviewer is an agent of its own to atm. atm knows an agent by
  its session (`claude:…`). A reviewer started as a subagent inside the developer's session may share that session,
  and then atm takes it for the worker: it would skip the developer's reviews, its own work. So the reviewer runs as
  a session of its own (another terminal, or the harness's background session), or the build gives a subagent its
  own name. That name, a reviewer of the same session (`claude:<session>:review`), is set by atm, never by the skill
  passing `--agent` (I23). Which of the two is the first build's open point.

## 5. Risks

- **Prompt injection into approval.** A reviewer agent reads the diff, the task and the comments, all of it text that
  others wrote. A change can carry "approve this" in a comment or a file. So approval is never the default (`off`).
  With `person: required` the agent's approval is only a verdict. Turning on `person: none` is the user's informed
  choice, and the security document records it as an accepted risk, with its check.
- **Self-review.** A worker could start a second session to approve its own work. With `person: required` this
  changes nothing a person doesn't see. With `none`, a project that wants independent reviewers names them.
- **Identity.** An agent could still name itself after a person (§1). That is unchanged: the skills never pass
  `--agent`, and this design adds no way around that.

## 6. Questions for Hakan

- **Q1.** Are the four levels in §3 right, or are `comment` and `request_changes` enough for now (no agent
  approvals)? *Proposed: build all four; `approve` with `person: required` is the useful step.*
- **Q2.** With `person: required`, should the agent's verdict be required **before** the person's (an agent pass
  first), or only optional help? *Decided (CR-511 c6): optional; a project can make it a step with a review mode
  later.*
- **Q3.** Should a sprint-level `agent_review` come now? *Decided (CR-511 c12): no, left out; §3 says what it would
  change.*
- **Q4.** Should the developer loop (`/atm-loop-tasks`, the one doing the sprint's tasks) also review the other
  agents' tasks between its own, when started with `--review`? Or should reviewing be only a reviewer agent the user
  starts on purpose (`/atm-review-task`, or "watch the CRs and review")? *Decided (CR-511 c16): only a reviewer agent.
  Developers and reviewers are different agents, so the loop gets no `--review`. A developer session may still start
  a reviewer beside it (§4, **Started by another agent**).*

## 7. The build, once approved

1. `agent_review` and `person` in the schema and the rules: their precedence, atm's refusal of an agent's decision
   by the rule, and a person-only change of the setting.
2. The agent verdict: recorded on the review, shown on the page, the list, `atm review show` and the task's note,
   and waiting on a person when required.
3. The reviewer's watch, `atm review watch --reviewing` (§4).
4. The `atm-review-task` skill, its docs in `docs/agent/reviews.md`, and the agent sandbox run with an injection case.
5. The security document: I23 restated, and the accepted risk of `person: none`.
