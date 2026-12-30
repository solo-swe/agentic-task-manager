# Rules audit: every refusal atm makes, its reason, and what to do with it

ATM-1020, 2026-12-20. Rules without a real reason make edge cases hard: a session ends, a computer restarts, a task
changes hands, and atm refuses what should just work. This lists every rule atm enforces that refuses a workflow step,
as the code has it today, sorted into three classes:

- **(a) keep:** it protects data or security, or it is a fact the workflow rests on.
- **(b) change:** it has a reason, but a cheaper rule would serve it.
- **(c) remove:** it has no real reason.

Rules already settled (built, or decided in an ADR) are recorded as **settled**, with where. Plain input checks are
left out: a malformed ID, an empty text, a note over 500 characters, an unknown option value. They refuse a request
that is wrong as written, never a step at the wrong time or by the wrong person.

"Person" and "agent" are atm's actor: an agent session (`claude:<session>`, `ATM_AGENT`), else git's user name.

## 1. Task states (`crates/atm-lib/src/state.rs`, `changes.rs`)

The table itself ([states](agent/states.md): which kinds each move goes from) is the workflow's shape: **(a)**. Its
guards:

| # | Rule | For | Reason | Class | Recommendation |
|---|---|---|---|---|---|
| T1 | `start` needs every dependency done (or skipped as a done task's duplicate) | everyone | the loop takes work in order | (a) | Keep, for everyone (Hakan, CR-512 c1). A task that shouldn't wait has the dependency removed (`atm task edit <id> --remove-dep <dep>`), by an agent too where it is needed: the dependency, not the rule, was wrong. |
| T2 | `start` from review only once the review asks the agent for something (approved, changes requested) | everyone | a review waiting is the reviewer's turn | (a) | Keep. |
| T3 | An agent's `done` on a `blocker` or `async` task is refused: it opens a code review | agent | the review mode is the project's | (a) | Keep: the fact atm enforces on ([ATM-977](#6-for-atm-977-rules-kept-only-by-the-harness)). |
| T4 | `done` from review needs an approval | everyone | the review decides | **(b)** | Keep for agents. A person's `done` of a task in review approves the review it waits on, by that review's rules (not its author, every comment resolved), and finishes the task: one step, as blocking and skipping from review already are (ATM-1111). Today it takes `atm task review approve` and then `done`. |
| T5 | `done` from blocked is a person's | agent refused | a block waits on someone's answer | (a) | Keep (ATM-1150). |
| T6 | `review` from review only once changes were requested (a round) | everyone | a review waiting or decided isn't asked for again | (a) | Keep. |
| T7 | `review` from to do is a person's | agent refused | an agent starts its task before its work is reviewed | (a) | Keep (ATM-1112). |
| T8 | An agent's `in_review` needs a code review waiting on the task | agent | the dashboard decides a task only through its review | (a) | Keep (ATM-770). |
| T9 | `block` from review is a person's | agent refused | an agent's work in review waits on its review | (a) | Keep. **Settled** the ATM-1017 case: a person blocks a task in review in one step (ATM-1111). |
| T10 | `skip` and `drop` from review need a rejection; a person skips in one step | agent | skipping is a decision | (a) | Keep. **Settled** by ATM-1111. |
| T11 | A decision on a task with several reviews waiting is refused: pick the review | everyone | which review decides is the person's to say | (a) | Keep. |
| T12 | A skip as a duplicate of itself, or of a task that doesn't exist | everyone | data | (a) | Keep. |

## 2. Claims and leases (`crates/atm-lib/src/leases.rs`, `reviews/linking.rs`, `code/commit.rs`, `sprints.rs`)

All of these are **settled by [ADR-017](adr/ADR-017-atm-on-sidedb.md) §4**: claims and their lease give way to owner,
worker and heartbeat, which inform and never refuse ("a person is never blocked by an agent"). Recorded here because,
until that is built, they are the edge cases this task was opened for.

| # | Rule | For | Reason | Class | Recommendation |
|---|---|---|---|---|---|
| C1 | Every status command on a task another agent claims is refused until its lease runs out (two hours, or as long as an `atm claim hold` shell lives) | **everyone, people too** | two agents never work one task | **(b)** | ADR-017 §4: taking it over is one step, recorded. A person has no way today to move a task a crashed session claimed: no `atm claim` command releases another's claim. Not built yet: `check_holder` (`leases.rs`) refuses anyone but the claim's agent, a person too, as the test `a_task_another_agent_holds_is_refused_to_every_command_that_changes_it` checks. What is built: a claim another working copy's start overtook (ATM-900), which a person may finish, and an approved task done from where it is (ATM-1112, the CMD-639 case). What is decided: the claim as information, never a lock, in the analysis (`code-reviews-analysis.md` §3.5) and ADR-017 §4. What is planned: ATM-1079 splits claims into the worker and heartbeat with no behavior change, leaving the lock's semantics to "ATM-974's own build tasks"; those (ATM-1155 to ATM-1159) built the review's worker, not this. **Built in ATM-1161:** a status change takes the task over, with a note; the agent it was taken from is told. |
| C2 | Your own lease run out: refused with exit code 4, start it again and repeat | agent | the task went back to to do | **(b)** | ADR-017 §4: an idle worker is shown as idle, nothing refuses. **Built in ATM-1161:** the command takes the task back and goes on. |
| C3 | Opening a review of a task another agent claims | agent | it opens its own review | (b) | ADR-017 §4. **Built in ATM-1161:** the review takes it over. |
| C4 | `atm vcs commit --dir` over a file another agent's claimed task lists | agent | another agent's unfinished work | (a) | Keep, read from the worker once ADR-017 is built. |
| C5 | Closing or deleting a sprint with a task in progress | everyone | a claimed task would be moved under its agent | **(b)** | A person closes it; a task in progress is carried like any unfinished one, keeping its worker. Follows ADR-017 §4. **Built in ATM-1161.** |
| C6 | Moving a task someone works on to another sprint (`atm sprint move`) | everyone | the same | **(c)** | Its sprint changes nothing about the work in hand. Allow it. **Built in ATM-1161.** |

## 3. Reviews (`crates/atm-review/src/rules.rs`, `rules/table.rs`; `crates/atm-lib/src/lifecycle.rs`)

| # | Rule | For | Reason | Class | Recommendation |
|---|---|---|---|---|---|
| R1 | A review is decided by its reviewers; with none named, by anyone but its author and its worker | everyone | no one decides work they answer for (I23, ATM-1155) | (a) | Keep. A person may override it, saying why, recorded in the review (`atm review submit --override`, built; ATM-1116 designs overrides for every rule). |
| R2 | Approving needs every top-level comment resolved, a reviewer's drafts counted | everyone | nothing asked for is left open | (a) | Keep: put back by ATM-1135 (**settled**). An override never lifts it. |
| R3 | Changes are requested only on a review waiting (not one sent back already) | everyone | further words are a comment | (a) | Keep: a comment does the same. |
| R4 | A round is its worker's, else its author's; never a reviewer's | everyone | the round answers the comments | (a) | **Settled** (ATM-1155, ATM-1156): whoever takes the task takes its reviews, and `atm review adopt` takes one without its task. This was "only a review's first author can add a round". |
| R5 | `atm review adopt` refuses a live review and an ended one | agent | a live review follows its working copy; an ended one has nothing to answer | (a) | Keep. |
| R6 | A comment is edited only by its author; a poke never | everyone | it is theirs | (a) | Keep. |
| R7 | A comment is resolved by a reviewer or its own author; a reply isn't resolved alone | everyone | §3.4's resolving | (a) | Keep. |
| R8 | A review is closed, and its tasks changed, by its worker or author or a reviewer | everyone | it is theirs | (a) | Keep. |
| R9 | Its summary is its worker's or author's to change | everyone | it says what to check | (a) | Keep. |
| R10 | Reopening without a round is a person's; an agent reopens with its next round | agent refused | reopening is a decision | (a) | Keep (ATM-1111). |
| R11 | Skipping a review's tasks is a person's | agent refused | skipping is a decision | (a) | Keep (ATM-1111). |
| R12 | A closed review whose task was skipped isn't reopened by a round | agent | the skip was a person's decision | (a) | Keep. |
| R13 | A live review has no round, no approval, and is never adopted; only a live review has a baseline | everyone | ATM-1123's design | (a) | Keep. |
| R14 | An event that can't reach every task it moves is refused whole | everyone | a review and its tasks never disagree (ATM-594, ATM-670) | (a) | Keep. |
| R15 | Opening an agent's review of a task: not one it never started, not a blocked, done or skipped one, not one another review waits on (add a round to it) | agent | opening puts the task in review | (a) | Keep. |
| R16 | A comment's anchor: a round the review has, lines from line 1 forwards, no control character in a path | everyone | data and I31 | (a) | Keep. |
| R17 | A comment on a file that isn't one of its round's files | everyone | | — | **Settled**, removed by ATM-1130 ([ADR-018](adr/ADR-018-reviews-redesign.md) §4.4) for rounds ending at a commit. Kept only for the working-copy rounds of reviews opened before ATM-1123, read as they were. |
| R18 | Comments, replies and edits on an ended review | — | | — | **Settled**, allowed by ATM-1111. A review following its task's decision: ATM-1111; closing a waiting review from its page: ATM-747 (the stale reviews case). |
| R19 | A person drafts comments; an agent comments at once | agent refused | drafts are a person's batch, sent with a decision | (a) | Keep. |
| R20 | A person pokes; an agent answers pokes | agent refused | a poke wakes the review's agent | (a) | Keep, for ATM-577's reviewer agents too (Hakan, CR-512 c3). |
| R21 | An approval counts until a new commit on the task | everyone | | — | **Settled** (ATM-1112, the CMD-697 case). |
| R22 | An approved or closed review's tasks don't change | everyone | a task added after the decision was never decided on | (a) | Keep (Hakan, CR-650, 2026-12-30): adding a task to a decided review is worth a person's look. Reopen it with a round, name the task, and it waits on its reviewers again. Missed by this audit at first. |

## 4. The inbox (`crates/atm-lib/src/inbox.rs`)

| # | Rule | For | Reason | Class | Recommendation |
|---|---|---|---|---|---|
| I1 | Adding to its own project's inbox, editing and restoring an item are a person's | agent refused | the inbox is the user's input: an agent filling it is a channel for injected instructions | (a) | Keep. |
| I2 | A question in an item's thread is answered by its requester, or a person here, or anyone from the project it came from | everyone | the answer is theirs | (a) | Keep. |
| I3 | From another project a reply only answers a question | everyone | the thread is this project's | (a) | Keep. |
| I4 | An item is edited, discarded or injected only while open; restored only when discarded | everyone | an injected item is final | (a) | Keep. |
| I5 | At most 200 replies an item | everyone | size | (a) | Keep. |

## 5. Sprints, version control, the server

| # | Rule | For | Reason | Class | Recommendation |
|---|---|---|---|---|---|
| S1 | One sprint active at a time; a closed sprint isn't started or closed again | everyone | the vocabulary's invariant | (a) | Keep. |
| S2 | Closing a sprint needs its sprint-review tasks reviewed (`--reviewed`) and somewhere for its unfinished tasks | everyone | the close-sprint review | (a) | Keep. |
| S3 | A closed sprint with tasks isn't deleted; an open one with history needs `--force` | everyone | its report | (a) | Keep. |
| S4 | A finished task isn't moved to another sprint | everyone | the sprint's report | (a) | Keep. |
| V1 | `atm vcs commit` names its files: never `.`, `-A` or the repository's root | everyone | another agent's work in the same tree | (a) | Keep. |
| V2 | A commit message is never empty; the workflow's trailer rule applies | everyone | I36 | (a) | Keep. |
| W1 | The server answers its own host names only, reads come from its own page, and it never serves a hidden, ignored or key file | everyone | the security invariants (`docs/security-architecture.md`) | (a) | Keep. |
| W2 | A write with a stale `If-Match` is refused (customization, workspaces) | everyone | two writers never overwrite each other | (a) | Keep. |

## 6. For ATM-977: rules kept only by the harness

These are the workflow's rules that atm doesn't check on a fact: an agent can skip them, and only its skill or its
harness's permission prompt holds them. ATM-977 takes them.

- **An agent's decision on a task with no code review** (`atm task review approve|request-changes|reject`, or
  `atm task state` with them): atm refuses an agent nothing here; the rule that decisions are the user's is the skills'
  and the harness's (never pre-approved). A fact atm has: the task's worker, `started_by`, its commits' agent.
- **An override** (`atm review submit --override`): "a person's call", held by the harness asking each time. atm
  records who used it, but an agent can name itself.
- **Who decides a review that names no reviewers** (R1): anyone but its author and worker, another agent too. With
  agent reviewers coming (ATM-577's design), which reviews an agent may decide is that design's rule to build.

**What only a person may do, with the user's consent as proof** (Hakan's example): no harness we know of hands a
command anything atm could check as the user's consent. Claude Code's permission prompt is the user's consent, but
the command it allows can't tell it was asked. So a person's step stays one of two things: run by the person, or run
by an agent through a command the harness never pre-approves, so it asks the user each time, with atm recording that
an agent ran it (as `--override` does). Rules that need a person are kept that way, not with a consent token.

## 7. Questions for Hakan

1. **T1:** answered (CR-512 c1): refused for everyone; a dependency that is wrong is removed instead.
2. **R20:** answered (CR-512 c3): no, a reviewer agent doesn't poke; only a person does.
3. **C1, C2, C3, C5, C6:** answered (CR-512 c9): built in this sprint, as ATM-1161.

## 8. Build tasks, in order

Proposed, not created; each once Hakan confirms it.

1. **A person's `done` of a task in review approves its review and finishes the task, in one step** (T4).
2. **The claim informs, never refuses** (C1, C2, C3, C5, C6): **ATM-1161**, in this sprint (CR-512 c9), the sprint
   rules C5 and C6 with it.
3. ATM-977 takes §6.

## 9. Decided, not built

Hakan asked (CR-512 c9) for every decision made and not built, all to be built in this sprint. Checked against the
code: the accepted ADRs, the designs approved in reviews, and the analysis this sprint was built from
(`code-reviews-analysis.md` §1's 22 changes, of which 20 are built).

### 9.1 Decided, with no task

| # | Decision | Where | What is there | What is missing |
|---|---|---|---|---|
| D1 | A claim informs, never refuses | ADR-017 §4, analysis §3.5 | refused (C1) | **ATM-1161**, added |
| D2 | A reviewer's drafts are comments in the review, in the `Draft` state, and one approval rule (`CodeReview::approval`) replaces ATM-1135's joined one | ADR-018 §3, §11 task 3 | the model: `CommentState`, `CodeReview::approval`, tested (ATM-1130, increment 1) | not wired: drafts are kept in the user's state folder (`review_drafts.rs`), and approval still joins them in (`rules/table.rs`); `CodeReview::approval` is called only by its tests. ATM-1130's description left the step out |
| D3 | Round keeps are pushed with the review; a clone without them says so and offers the fetch | ADR-018 §7, ATM-1071 | kept locally under `refs/atm/rounds/CR/N`, surviving gc | never pushed or fetched: another clone can't show a round whose commit it lacks (ATM-1071's note: "keeps pushed and fetched (a question for Hakan)") |
| D4 | The Code Reviews list says how many threads went outdated since the last visit; a task's details list its reviews and how many of its lines each round holds | review page design §10 | the branch chip in the details | neither is built: no ATM-1136 to ATM-1142 task listed them (§14) |
| D5 | The release is timed against the 10-minute target, reusing what CI built | ADR-016, ATM-1006, `ci-timings.md` | thin LTO and the Release dry run workflow | "Not measured yet" (`ci-timings.md`): the dry run waits for `main`; the reuse of CI's builds wasn't built (ATM-1006 took LTO instead) |
| D6 | ADRs say where they stand | `docs/adr/`'s rule | | ADR-018 says *proposed* though approved in CR-453 and built; ADR-009, ADR-010 and ADR-013 say *proposed* and are built |

### 9.2 Approved designs whose build tasks aren't created

| Design | Approved | Build tasks |
|---|---|---|
| Agents as reviewers (`agent-reviewers-design.md`) | CR-511 (ATM-577) | its §7 |
| atm enforces its workflow on facts (`agent-enforcement-design.md`) | CR-513 (ATM-977) | its §8: H1 and H2 with F4, the rules' frame, F1, F2, F3, the other harnesses, the security document |
| This audit | (CR-512) | §8: T4 |
| Overrides for every rule (analysis row 18) | decided to be designed on its own | ATM-1116 is the design, in the backlog |

### 9.3 Decided, deferred on purpose

Each was put later by a decision; listed so that "all in this sprint" is a choice made knowingly.

| Decision | Tasks | Why it waits |
|---|---|---|
| atm on sidedb (ADR-017) | ATM-1079 to ATM-1090, the sprint *atm on sidedb* | a sprint of its own, thirteen tasks |
| A task's history and undo | ATM-1120 | waits for sidedb's undo of one commit (SDB-IN-3) |
| The claim, round and merge wiring of a branch per task | ATM-1149 | no task branches on the JSON store (Hakan, ATM-1132); waits on sidedb |
| The signal ref is the JSON store's detail | ATM-1072 | ADR-017's header says it amends ADR-012 §5.2, but ADR-012 isn't changed yet |
| Sprints, Releases and Forecasts switches | ATM-969 | settings design §3.4: marked *soon* |
| The review routes typed from Rust | ATM-1121 | a refactor left for later (ATM-1114) |
| The repository view | ATM-1128 | a design of its own, later (CR-453 d49) |
| The agent sandbox before the release | — | not run this release (Hakan, 2026-12-20) |
