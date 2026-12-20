# atm enforces its workflow on facts, for agents

ATM-977, 2026-12-20. From ATM-IN-48; follows [the review ownership design](review-ownership-design.md) (ATM-974) and
[the rules audit](rules-audit.md) (ATM-1020).

## 1. The problem

Skills and docs are advice, and an agent can skip advice. In the CMD project an agent took over a project, never
opened a skill, and worked from `atm docs commands` by hand: it set a task in progress without doing it, never started
its review watch, and left reviews no one was listening to (ATM-IN-48). ATM-976 made the right path likely (the resume
skill, docs that lead with skills, triggers on situations). This design makes the parts that matter certain.

The usual answer for agents is a deterministic layer: the agent proposes an action, and a runtime that holds the
workflow's state allows or refuses it. atm is that runtime already for some steps: it refuses an agent's `in_review`
without a code review (ATM-770), an agent's `done` on a reviewed task, and an agent deciding its own review (I23).

**The principle: atm judges facts, never what the agent says about itself.** A fact is something atm reads without
taking the agent's word: the watch's lease, a commit in git, who started the task, the files git sees changed. A
marker a skill sets (`atm skill begin do-task`, ATM-IN-48's idea) was left out for this reason: the agent asserts it,
so it enforces nothing.

**What it can't do:** atm sees only atm commands. An agent that edits `tasks.json` with a text editor, or never runs
atm at all, is outside it. That part is the harness's (§5), and no layer is watertight: they raise the cost of the
wrong path until the skill is the easy one.

## 2. The CMD incidents, each traced to the rule that would have caught it

| Incident | What happened | Caught by |
|---|---|---|
| CMD-332 set in progress, nothing done | The agent ran `atm task state CMD-332 in_progress` because `atm docs states` named the command, and did no work | **F2**: its `done` needs a commit made since it started, so a start with no work can't be finished as if it were done. ATM-1155: taking a task now takes its review, so the take-over itself is right |
| No review watch | The agent never started `atm review watch`; comments on its reviews reached no one | **F1**: an agent's claim and its review's opening need its watch running |
| CR-413, CR-415 no one listening | A new session's watch ignored its predecessor's reviews | Built: ATM-1155 to ATM-1157 (a review's worker, adopt, "no one listening"). **F1** keeps a new worker's watch running |
| CMD-639, CMD-697 | An approved task lost its approval on the way to done; a person was refused by an agent's claim | Built: ATM-1112 (an approval counts until a new commit). ADR-017 §4 removes the claim's refusal (rules audit C1) |
| Hand edits of the task files | Agents read or edited `tasks.json` with their own tools, against the rule | **H1**: a harness rule that refuses the read or edit (§5) |
| The CLI was the easier path | Nothing named the skill when a command was refused | **F5**: every refusal of an agent names the skill and the step |

## 3. New rules on facts

Each is an agent's rule: a person is never held to it (§6). Each starts as a warning on stderr for one release, then
refuses (ATM-IN-48's suggestion), so agents and skills in the field have a release to catch up.

**F1. An agent's claim and an agent's review need its review watch running.** `atm task state <id> in_progress`,
`atm loop next --claim`, `atm review create` and `atm review round`, run by an agent, are refused while that agent
has no live watch. The fact: the watch's lease (`review_listen/lease.rs`), renewed every minute while
`atm review watch` runs, which `atm loop next --json` already reports as `watch.running`. A watch started after the
claim is too late to be told the first comment: so the order is watch first, then claim. Exempt: `--dry-run`, and an
agent the project marks as unattended without reviews (a project whose review mode is `none` everywhere: there is
nothing to listen to).

**F2. An agent's `done` needs the task's work committed.** Refused when either is true:
- no commit was recorded on the task since it was started (`atm vcs commit` records it; the fact ATM-1112 reads), and
  the command gives no `--no-commit '<why>'`;
- a file the task lists (`files`) has changes git hasn't committed.

`--no-commit '<why>'` is the agent's own word, but it is a choice made in the open: it is written as the outcome note
and shown on the dashboard, so the user sees every task finished without a commit. The same check holds for a done
reached through a review (`done` from approved): its review's round commit counts.

**F3. An agent never decides a task it worked on.** `atm task review approve|request-changes|reject <id>` and the
same through `atm task state`, run by an agent that started the task (`started_by`), holds its claim or worker, or
made a commit recorded on it, are refused, as deciding its own code review already is (R1). The rules audit's §6:
today only the skills and the harness hold this. An agent reviewing another agent's task is ATM-577's to build. "Decides"
is a review's decision only: which task an agent works on is never a rule here. An agent starts any task it is given
(`atm task state <id> in_progress`, `atm loop next --tasks …`), in any order, as today.

**F4. An agent's identity is the session's, not a name it gives.** `--agent <name>` and `ATM_AGENT` let any caller act
under another name, a person's too, and every rule above keys on who acts. atm can't tell an agent from a person
typing (both are a process running atm), so this one is the harness's (**H2**, §5): the harness refuses an agent's
command that sets `--agent` or `ATM_AGENT`. atm adds what it can see: a command with `--agent <a person's name>` run
inside an agent session (the environment atm already reads to name the session: `CLAUDE_CODE_SESSION_ID`,
`CLAUDECODE`, Codex's thread, `actor.rs`) is refused.

**F5. Every refusal of an agent names the skill and the step.** Today they name a command (`atm review create
--task …`). They will name the skill first: "ATM-5 isn't started: your review watch isn't running. The atm-do-task
skill starts it (Step 2): `atm review watch --json --once` in the background, then `atm task state ATM-5
in_progress`." One table maps each agent refusal to its skill and step, and a test checks that every agent refusal
has a row, so a new rule can't ship without one.

Rules considered and left out:
- **An agent working on one task at a time:** ADR-017 §4 keeps it as a warning (one code-changing agent per working
  copy, C2), not a refusal: a person sometimes asks for two.
- **`in_progress` only through `atm loop next`, or in its order:** the user often starts an agent on a specific task
  (the do-task skill starts a named task with `atm task state`); what matters is that the started task is done with a
  commit (F2), not how or in what order it was started. Only its dependencies being done holds, as today (rules audit
  T1).

## 4. How a rule is kept

Each rule is a check in atm-lib, beside the task table's guards (`state.rs`) and the review table
(`atm-review/src/rules/table.rs`): a pure function of the facts (the actor, the task, the watch's lease, git's
answer), unit-tested per case, so every front end keeps it. A rule has an ID (`watch-before-claim`,
`commit-before-done`, `no-self-decision`), named in its refusal, in `atm docs rules` and in the table F5 tests.

**Levels, for user-defined workflows.** ATM-974 leaves room for a project's own workflow. A project sets each rule's
level in `meta.enforce`: `refuse` (the default once its warning release is over), `warn`, or `off`. A project with
agents that can't run a background command (a harness without one) sets `watch-before-claim` to `warn`. Changing
`meta.enforce` is a person's (atm refuses it from an agent, as it refuses an agent's own inbox items): otherwise the
agent would turn off its own rules. Further rules of a project's own (a check it writes) are left for later: they
need a rule language, and ADR-017's CEL rules may be it.

## 5. Harness rules

atm can't see a tool call that isn't an atm command. The harness can. `atm agents hooks install`, which today adds
the review-events hook to Claude Code's settings (ATM-708, I35), gains rules, written the same way: only on the
user's command, its own entries only, removed by `uninstall`.

- **H1. The task files are atm's.** Reading or editing `.agentic-task-manager/*.json` (tasks, archive, inbox,
  inbox archive) with the agent's own tools is refused, saying `atm` reads and writes them (`atm docs rules`).
- **H2. No acting under another name.** An agent's shell command that sets `--agent` or `ATM_AGENT` is refused (F4).

Per harness:

| Harness | How | Status |
|---|---|---|
| Claude Code | `permissions.deny` for `Read` and `Edit` on the files; a `PreToolUse` hook for `Bash` lines that name them or set `--agent`/`ATM_AGENT` (a deny rule matches a command's start only) | atm writes Claude Code's settings already (ATM-708) |
| Codex, Copilot, Cursor, OpenCode, Gemini CLI | Each has some form of permission rules or hooks before a tool runs | To be read from each harness's public docs in the build task, and written only where it has a documented way |

A `Bash` rule matches the command line, so `python -c 'open(".agentic-task-manager/tasks.json")'` or a script gets
past it. That is accepted: the rule makes the wrong path an effort, and the skill the easy one. Nothing here is a
security boundary, which stays the sandbox and the invariants of `docs/security-architecture.md`.

## 6. People

A person is never held to an agent's rule: every rule in §3 reads the actor, and a person's command passes. This
matches atm's other rules (the rules audit: a person blocks or skips a task in review in one step, decides a blocked
task, overrides a review's rules with a reason). F4's hole is the one that matters: an agent naming itself a person
gets a person's freedom, which is why H2 and atm's own check on `--agent` inside an agent session go first in the
build.

What a person may do with an agent running it, the user's consent as proof, stays as the rules audit (§6) says: no
harness hands atm a consent it can check, so a person's step is run by the person, or by an agent through a command
the harness never pre-approves (it asks the user each time), recorded as run by that agent.

## 7. An MCP server, as an option

An MCP server (`atm mcp`) would give agents atm's commands as tools.

For:
- **Typed arguments:** no shell line, so no quoting mistakes and no `$(…)` in a note; a harness rule can allow the
  tools and deny `Bash(atm …)`, so the agent has no way around them but a script.
- **One process per session:** the session's identity is the process's, not `ATM_AGENT` (F4 closes for agents that
  use it), and the server can hold the review watch itself and push its events, so no background command to forget
  (F1 holds by construction).

Against:
- **Context:** every tool's schema sits in the agent's context in every session; atm has dozens of commands, and even
  a workflow subset is thousands of tokens, where a skill loads only when used.
- **A fourth front end** beside the CLI, the REST API and the app, each kept in step with atm-lib.
- **Not every harness runs an MCP server**, and those that do still have a shell, so the CLI's rules (§3) are needed
  anyway.

**Recommendation:** not now. The rules in §3 and the harness rules in §5 close the incidents at a fraction of the
cost. Revisit once they are in, if agents still go around them: then a small server with the workflow's dozen
commands (claim, commit, done, block, review create, round, reply, watch), not all of atm.

## 8. Build tasks, in order

Proposed, not created; each once Hakan confirms it.

1. **H2 and F4 first:** `atm agents hooks install` writes Claude Code's rules (H1, H2); atm refuses `--agent <a
   person>` inside an agent session. Everything else keys on who acts.
2. **The rules' frame:** rule IDs, `meta.enforce` levels (a person's to change), warn-then-refuse, the refusal table
   with its test (F5), `atm docs rules` listing them.
3. **F1:** the watch before an agent's claim and review.
4. **F2:** a commit before an agent's done, `--no-commit '<why>'`, the task's files clean.
5. **F3:** no agent decision on a task it worked on.
6. **The other harnesses' rules** (§5), each from its public docs, where it has a documented way.
7. **`docs/security-architecture.md`:** each rule as it is built, with its check (the agent rules are workflow rules,
   not security invariants; H1 and H2 are listed with I35's hook).

## 9. Questions for Hakan

1. **F1's exemption:** is warning enough for harnesses that can't keep a background command, or should an agent
   there poll `atm review inbox` instead and atm accept that as listening?
2. **F2's escape:** `--no-commit '<why>'`, or should an agent's done with no commit always be blocked on the user?
3. **The warning release:** one release of warnings before each rule refuses, or refuse at once (this repo's agents
   follow the skills already)?
