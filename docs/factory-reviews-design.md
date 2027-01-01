# Software factories: members in reviews

ATM-1486, 2026-12-31. Draft. It details §5.3 and §6.5 of [the overall design](software-factory-design.md), and is the
first part of the executor: what phase 1, *Members in reviews*, needs beside [the team](factory-team-design.md). The
rest of the executor is in [its own design](factory-executor-design.md).

**Rules and examples.** The rules here hold for every member, person and review, and name none. A name, such as the
members Ava and Sean, the person Hakan or the review CR-7, is only ever part of an example. An example starts with "For
example" or "Example", or is a quoted message, a code block or a wireframe.

## 1. In short

1. **A person adds a member to a review,** and a session of theirs starts the member as a subagent (§2, §4).
2. **atm works out when a member has something to do:** when just added, after a new round, or after an answer to its
   comments (§3).
3. **Starting takes a lease and gives an attempt's ID,** so a member never does one review twice at once, and its comments
   carry its name (§5).
4. **A member stays on its review until it is decided,** with the same subagent wherever possible and with what it
   built, so that no costly work is done twice (§5.3).
5. **Each reviewer has a verdict of their own.** The review is approved by itself when its rules hold, and a person can
   override them (§6).
6. **Agents alone never approve a review** in phase 1. A person's approval is always one of the rules. From phase 2 on,
   the workflow decides for each task whether it is (§6.1).
7. **Nothing runs without a session,** and the review says so when it waits for one (§8).

## 2. From adding to the verdict

The diagram shows one member on one review of three rounds. **A subagent lives from its first box to its second.** The
bar on its line shows when it works, and the line without a bar when it waits idle, which takes no tokens.

```mermaid
sequenceDiagram
  actor U as User
  participant A as atm
  participant S as User's session
  U->>A: add the member to the review
  Note over A,S: Round 1: the subagent is made
  A-->>S: the watch ends: the member has a job
  S->>A: start the job
  A-->>S: an attempt's ID, the whole brief, the model
  create participant R as Member's subagent
  S->>R: start, with the whole brief
  activate R
  R->>R: builds what it needs
  R->>A: comments, and asks for changes
  R-->>S: done
  deactivate R
  S->>A: end the attempt, with its tokens
  Note over R: alive, idle
  Note over A,R: Round 2: the same subagent goes on
  A-->>S: the watch ends: the member has a job
  S->>A: start the job
  A-->>S: an attempt's ID, and what is new
  S->>R: go on, with what is new
  activate R
  R->>R: builds only what changed
  R->>A: comments, and asks for changes
  R-->>S: done
  deactivate R
  S->>A: end the attempt, with its tokens
  destroy R
  S-xR: lost, for example as the session was restarted
  Note over A,S: Round 3: a new subagent, only as the first is gone
  A-->>S: the watch ends: the member has a job
  S->>A: start the job
  A-->>S: an attempt's ID, the whole brief, the worktree
  create participant N as New subagent
  S->>N: start, with the whole brief and the same worktree
  activate N
  N->>N: builds only what changed
  N->>A: verdict: approved
  N-->>S: done
  deactivate N
  S->>A: end the attempt, with its tokens
  U->>A: approves, and the review is decided
  A-->>S: the watch ends: let the member go
  destroy N
  S-xN: let go
```

| The subagent | When |
|---|---|
| **is made** | at the member's first job on the review |
| **stays alive** | between rounds, also after its own approval, until the review is decided or the member taken off |
| **is made again** | only when the old one is gone, another session took the job, the harness can't resume one, or the member's definition changed (§5.3) |

**A job is what one member has to do on one review now.** Everything that is new for a member on a review is one job,
however many comments and rounds it holds. **An attempt is one go at a job.** In phase 2 a workflow's review step is
such a job, and its attempts are the same records.

### 2.1 Where a reviewer stands

```mermaid
stateDiagram-v2
  [*] --> waits: added by a person
  waits: Waits for a session
  reviewing: Reviewing
  asked: Asked for changes
  approved: Approved
  cannot: Can't start
  waits --> reviewing: a session starts the job
  reviewing --> approved: verdict: approved
  reviewing --> asked: verdict: asks for changes
  reviewing --> waits: the attempt stopped
  asked --> waits: the author answered, or a new round
  approved --> waits: a new round
  waits --> cannot: not accepted here, or a tool is missing
  cannot --> waits: put right
```

**None of these is stored.** atm works them out from the reviewers, the verdicts, the comments, the rounds and the leases,
as it works out a task's steps. So nothing has to be corrected after a sync.

**A question doesn't take an approval back.** When a person replies to a member or names it after its approval, the
member has a job, and the approval counts meanwhile. The page shows both: "Approved, has a question to answer".

## 3. When a member has a job

| What happened | Is it a job? |
|---|---|
| The member was added and has given no verdict | yes: the first review |
| A round came after its verdict | yes: it looks again. Without a workflow a member has no scope, so any round counts |
| A person replied in a thread the member started | yes, at once |
| A person's comment names it, with `@` and its ID (for example `@ava`) | yes, at once |
| The author's agent replied in a thread the member started | yes, once the author has answered everything (below) |
| Another reviewer wrote something | no |
| Anything, after the review was decided | no, except a person's reply or a comment naming it |

**An author's replies wait for the last of them.** An agent answers comments one by one, and then posts a round.
Starting the member at the first reply would show it a change half made. So the job is there when a round is posted,
or when no open comment is left without an answer from the author.

**Two agents can't go on forever.** After a number of rounds with no word from a person, a member gets no further job on
the review, and the user is asked: go on, decide, or take the member off. **The workflow sets the number, and five is the
default.** In phase 1 every review goes by the default. From phase 2 on a workflow can set its own, for the whole workflow
or for one of its review steps.

## 4. Which session gets the job

### 4.1 The machine

**A job starts on the machine where the session that answers the review runs,** wherever the person added the member. The
machine they used may have no session at all. Only one session answers a review, so there is one such machine, and a job
doesn't start twice.

**The machine knows it from its own record:** a session opened the review or took it over by a command that ran there. The
name in the synced review isn't enough, as anyone who can push could have written it. It has to name that session still,
though. So when a session on another machine takes the review over, this one stops as soon as it hears of it.

**An addition made on another machine comes with a sync.** On sidedb, `atm service` syncs on a schedule while it runs.
Two things are new: adding or removing a member syncs at once, and a watch syncs every five minutes where no service
runs. The page says where the job will start, and that it can take a few minutes. A project that keeps its reviews in
git gets the addition with a push and a pull, as everything else.

### 4.2 The protocol

On that machine, each job is offered to one session first, and to the others only when that one doesn't take it within
the **waiting time**. The workflow sets the waiting time, and ten minutes is the default. In phase 1 every review goes by
the default.

```mermaid
sequenceDiagram
  participant A as atm
  participant F as First session
  participant O as Other sessions
  actor U as User
  Note over A: a job comes up
  A-->>F: offer: the watch ends with the job
  alt it starts the job within the waiting time
    F->>A: start the job
    A-->>F: it has the lease, and gets the brief
  else it doesn't
    A-->>O: offer: their watches end with the job
    alt one of them starts it within the waiting time
      O->>A: start the job
      A-->>O: the first has the lease, the rest are told who has it
    else none does
      A-->>U: the review counts as needing the user
    end
  end
```

1. **A job comes up** by the table in §3. The machine notes the time, and the protocol's times count from there.
2. **The first session** is the one that has the member's subagent, so that it goes on from there. Where none has it, as
   for the member's first job, it is the session that answers the review.
3. **The offer** is a line of `atm review watch`, which already runs in every working session and ends when it has
   something to tell. For example:

   ```json
   {"review": "CR-7", "task": "ATM-12", "kind": "job", "member": "ava", "name": "Ava", "why": ["round 2", "2 replies"]}
   ```

   A session whose watch ended for another reason gets the offer when it starts its watch again.
4. **Taking it:** the session runs `atm factory start` (§5.1). atm gives the lease to the first that does, under one
   lock. Any other is refused, is told who has the job, and drops it.
5. **The other sessions** are those that listen on the project on the same machine. They are offered the job, all
   together, when the first session:
   - didn't start it within the waiting time after it came up. It gets that long as it can be busy, for example with a
     test run;
   - isn't listening;
   - can't start the member, as its harness has no subagents and it wrote the change itself (§8);
   - or had the job and gave no word for an hour (§5.4). It isn't offered the job again, as its member may still be at
     work. Its next command goes on with the attempt, if nobody took the job meanwhile.

   Only the first of these waits. For the rest the others are told at once.
6. **The user** is called when nobody took the job: a waiting time after the others were offered it, or after it came
   up where no session listens at all (§8). The offers stay open, so a session that starts later still gets it.
7. **An offer ends** when the job is started, or when there is no job any more, as the review was decided or the member
   taken off. Starting it then is refused, with the reason.
8. **A job whose attempt ended without a verdict** comes up again, and the protocol starts anew with the same first
   session. After two such attempts in a row only a person starts it again (§5.4).

**A session listens** while its watch runs, and for a waiting time after it ended. A watch ends each time it has
something to tell, and the session starts it again when it has read that. Without that time a job would pass on for
nothing.

**No program hands the jobs out.** Each watch works out from the machine's records whether its session is to be offered a
job now, and all come to the same answer. So the protocol works with the app and the service closed.

**A person can step in at any time:** with *Start it elsewhere* on the page, a job is offered to the other sessions at
once. The page says that the member then starts anew (§5.3).

### 4.3 When no session runs there any more

The job waits, and no other machine starts it by itself, as two could then do so at once. It moves in two ways:

- a session elsewhere takes the review over, as it can today (`atm review adopt`), and its jobs come along;
- a person uses *Run it here* on the page of another machine. A review that a person opened has no session that answers
  it, so there the page offers this when the member is added. The first session is then any that listens there.

### 4.4 Two more rules

**The session that wrote the change may start its reviewer.** The member's subagent has a context of its own and
doesn't see the builder's. That it was really a subagent is the session's word (§9 of the overall design), which is
one more reason why a person's approval stays among the rules.

**atm's hook makes the offer as well,** for a session that forgot its watch, as it tells unread comments today. It holds a
session's turn only for a job on a review that session answers. It reads only the open reviews that its session answers
or that a person runs here, never all reviews, as it runs at the end of every turn.

## 5. An attempt

### 5.1 Starting

`atm factory start <review> <member>` checks, takes the lease and answers with all the session needs. For example,
`atm factory start CR-7 ava` starts Ava's job on CR-7.

| In the answer | What it is |
|---|---|
| the attempt's ID | the member passes it with every command: `--attempt <attempt>` |
| the brief | §3.1 of the team's design, as text to hand over unread and unchanged |
| the model | for the member's level (§5.2 of the team's design) |
| the worktree | the path of the member's worktree for this step, and whether it is there already (§5.2) |
| the subagent | the file atm wrote for the member's reviews, where the harness takes tools from a file |
| go on or start anew | whether this session had this member on this review before (§5.3) |

**It refuses,** naming the reason, when the member isn't accepted here, a check fails (§6.3 of the team's design), the
job is taken, or there is no job. In phase 2 the same command takes a workflow's step in place of the review,
`atm factory start <task> <step> <member>`, and gives the same answer.

### 5.2 What the member does with it

| Command | What for |
|---|---|
| `atm review show`, `comments` | reading the review, its rounds and threads |
| `atm review comment`, `reply` | saying what it found, or answering |
| `atm review resolve` | closing a comment of its own, once it checked the fix or the answer |
| `atm review submit --approve` or `--request-changes` | its verdict, which ends its part |

- **With `--attempt`, atm writes the member's name** and that it is an agent, for example "Ava (agent)". It takes the
  session from the environment as today, and refuses an ID that isn't that session's, or whose job another session
  took (§5.4).
- **These are all it can do.** Any other change with a review attempt's ID is refused.
- **On an open review every job ends with a verdict,** a job of one reply too. After a reply alone the verdict often
  stays what it was, and giving it again says that the member considered it. On a decided review the job ends with the
  reply.
- **After several rounds it reads the whole change again** before it approves, and not only what is new.
- **The author hears of its comments when the attempt ends,** all together, with a verdict or without. Otherwise the
  author's session would start fixing the first while the member still writes the second.
- **What is the session's stays the session's.** A subagent runs in its session's name, so atm would show it the
  session's unread comments and count them as read. With `--attempt`, atm prints no reminder and leaves the inbox
  alone. The hook does the same where the harness tells it that a subagent is at work, which the spike checks.

**It works on the round's commit,** never on the files as they lie there, as the author may be changing them. The
brief names the commit. To build or run something, the member uses a worktree at that commit. The session
makes it, at the path that the answer to the start names. Without one it reads through git and runs nothing.

- **One worktree for each task, step and member,** moved to the new commit with each round. What was built in it stays, so
  the next round builds only what changed. It is always cleaned up in the end (below). atm's lists of worktrees show it
  as a reviewer's, and not as somebody's work.
- **Its name is `<task>-<step>-<member>`,** by their IDs, so it is the same in every phase (the table below). It isn't
  named after the attempt, as it stays through all of the member's attempts on the step. Each part has a fixed form,
  which atm checks before it makes a path of them. Two reviews can have the same number until a sync tells them apart.
  So atm's record holds the unique IDs, the path stays as it was first made, and a name that is taken gets a suffix.
- **It lies in `.agentic-task-manager/worktrees/` of the project's main checkout,** so it stays when the author's own
  worktree goes. atm adds the folder to the `.gitignore` it keeps there. The spike checks that each harness lets a
  session in another worktree use it without a prompt.
- **atm's own watches leave that folder out.** Today `atm review watch` follows all of `.agentic-task-manager/` with its
  subfolders, for the one file at its top. It would follow every build in there, and wake each session when a worktree
  moves to another commit.
- **It has no branch,** only the round's commit checked out, as a reviewer commits nothing.
- **A round of uncommitted changes has no commit.** There the member reads the change through atm and runs nothing.
  The page says so when a member is added.

| The work | The step in the name | Example |
|---|---|---|
| a workflow's review step (phase 2) | the step's ID in the workflow | `ATM-12-security-audit-sean` |
| a review without a workflow (phase 1) | the review, which is the step there | `ATM-12-CR-7-ava` |
| a review of several tasks | the review, with the first of the tasks | `ATM-12-CR-7-ava` |
| a review of no task | the review alone, as there is no task to name | `CR-7-ava` |

**Only a member who reviews gets one here.** The author may be changing the task's worktree meanwhile, and several
members can review side by side. Steps that build work in the task's worktree, on its branch, and tests and manual tests
run there too, as the overall design has it (§4.3 and §6.6). Whether some of those are better off in a worktree of their
own, at the cost of a build for each, is for [the executor's design](factory-executor-design.md). The name fits them as
it is.

**Every such worktree is removed, with its build:**

| When | Who removes it |
|---|---|
| the review is approved or closed, or the member taken off | the session that has the member, as soon as the watch tells it (§5.3) |
| the same, and that session is gone | the next session that listens on the project on this machine |
| the same, and it is still there a day later | atm itself, from its service or the next `atm sync` |
| the review is open, but the member had no job for two weeks | atm itself. A later job makes it again, and builds again |

In phase 2 the end of the step's build-verify loop takes the place of the review's approval. The rest stays the same.

atm removes only what is in its own record of this machine, at a path it gave itself, and never while an attempt is
running. Nothing of value is lost, as a reviewer's findings are its comments.

### 5.3 Going on, or starting anew

**A member's subagent stays until its review is decided,** as the overall design has it (§6.2). It keeps what it learned
about the change and what it set up to check it, for example a test app it built. So the session doesn't end the
subagent with an attempt, but leaves it idle between rounds. *Decided* means approved or closed. A review sent back for
changes isn't decided, as its next round follows.

**The watch says when to let it go,** as no attempt may be running when a person decides, or takes the member off. The
session that has the subagent gets a line for it, then ends the subagent and removes the worktree. For example:

```json
{"review": "CR-7", "task": "ATM-12", "kind": "let_go", "member": "ava", "name": "Ava", "why": "approved", "worktree": "…/.agentic-task-manager/worktrees/ATM-12-CR-7-ava"}
```

- **When that session is gone,** its subagent is gone too, and only the worktree is left to remove (§5.2). Until then
  atm's lists of worktrees show it as one that can go.
- **atm only ever names a worktree at a path it gave itself,** from this machine's own record and never from a synced one.
  So nobody's work can be removed by it.
- **A job that comes later,** for example by a question on a decided review, starts anew.

The answer to a start has one of two briefs:

- **Go on:** this session had the member on this review before. The brief is short: the new round, the replies, and
  what to do.
- **Start anew:** another session did, the harness can't resume a subagent, or the member's definition changed since,
  as the old subagent still has the old one. The brief is the whole one, with the member's earlier comments, the
  answers to them and its last verdict. It also names the member's worktree where this machine has one, so even a new
  subagent goes on from what was built.

When the session was told to go on and the subagent is gone, `atm factory brief <attempt> --whole` prints the other one.

### 5.4 Ending

- **The session ends it** with `atm factory end <attempt>`, with the tokens where the harness tells them. The attempt
  is then stored and synced: the member and its revision, the review and round, the model, the times and the outcome.
- **The lease lasts ten minutes** and is renewed by every command with the attempt's ID, and by the session's watch
  while it runs. A session that died loses it.
- **A lease that ran out isn't the end of the attempt.** It goes on with the member's next command, as long as nobody
  else took the job, as a task's lapsed claim is given back today. So a member can read or test for an hour, and its
  verdict still counts. Only when the job was taken is it refused.
- **Another session is offered the job after an hour without a word,** and not when the lease runs out. atm can't tell
  a session that is gone from one that waits for its member's test suite. A person who knows better starts it again at
  once, on the page.
- **An attempt that ends without a verdict,** or whose job was taken, is stopped. The job is there again, and the next
  brief says what was already written. Its comments stay.
- **After two stopped attempts in a row** the job isn't offered by itself any more. The review says so, and a person
  can start it again.

## 6. When a review is approved

### 6.1 The rules

A review has a list of rules, and is approved by itself when all of them hold. Without a workflow of the project's
own, these are:

| Rule | Holds when |
|---|---|
| **Comments** | every comment that starts a thread is resolved |
| **Reviewers** | everyone added as a reviewer has approved, and the approval still stands (§6.3) |
| **A person** | a person who isn't the author has approved. When people are named as reviewers, it is one of them |

**From phase 2 on the last two are dynamic.** The workflow brings rules of its own in their place, and they can differ
from task to task. So it also decides whether a review needs a person, or whether members' approvals are enough (§3.3
of the overall design). For example: two approvals, one of them the Architect's, and a person's only for a change with
high impact.

**Naming members leaves people's part as it is.** Today, once somebody is named as a reviewer, only those named decide
and resolve others' comments. That stays so for the people named. With only members named, any person but the author
decides and resolves, as if nobody were named.

**What changes for everyone,** also in a project without a team:

| | Today | With the rules |
|---|---|---|
| Several people are named | one of them decides | all of them approve |
| Nobody is named | anyone but the author and the worker decides, and the rule doesn't ask whether that is an agent | a person does |
| A person overrides | only who may decide. Open comments still stand in the way | every rule (§6.4) |

**What stays:** a person can't approve while a comment is open (§6.2). The usual case feels the same: one person
approves a review without open comments, and it is approved.

### 6.2 Verdicts

**Each reviewer has one verdict that counts,** the last they gave: *approved* or *asks for changes*, with the round it
was given on. Earlier ones stay in the review's history.

**A person approves once no comment is open,** as today. The page lists those that are, and the person can resolve them
there, a member's too, and then approve.

**They don't have to wait for the other reviewers.** When a member hasn't finished, the person's approval is kept, and
the page says what is missing, for example "Approved by you. It waits for Ava". When the member approves, so is the
review, with nobody having to come back. Comments that come after the person's approval don't undo it. They have to be
resolved before the review is approved, and §6.3 says what a fix for them does to the approval.

**A member's approval is refused while a comment of its own is open.** Those of others don't stand in its way, as it
can't resolve them.

**Changes asked for go back together.** When one reviewer asks for changes while another still reviews, the author
isn't sent off yet. The review becomes *changes requested* once nobody is reviewing or has a job, so one round answers
everybody. A person's request for changes goes back at once.

### 6.3 After a new round

| Whose approval | Stands when |
|---|---|
| a member's | never without a scope: it looks again, which is cheap for one that knows the change |
| a person's | the round changes only files that a comment since their approval is on. Else they are asked again, and shown what changed |

**That is for a review still open.** Once it was approved, a round starts afresh for everybody: the review waits
again, and no earlier approval counts, as today. Otherwise a fix made after the approval could pass without anyone
being asked.

A person can take their approval back until the review is approved. **A comment on the review as a whole** is on no
file, so a fix for it asks the person again. That errs on the safe side, and a comment that should not do so can be
made on a file.

### 6.4 Overriding

A person can approve whatever is missing, with a reason. Today an override lifts only who may decide. This one lifts
every rule, and leaves comments open as they are. The review records which rules didn't hold. A member still reviewing
is told with its next command, and atm refuses what it writes after. An agent can never override.

### 6.5 The task

Nothing changes in the task table. The review's decision reaches its tasks as it does today, only it may now be the
rules' own. The note on the task then says so, for example "Approved: by the rules of CR-7 (Hakan, Ava)".

## 7. Changing the reviewers

- **Only a person adds or removes one,** on the page, in the app or with a command. atm refuses it from an agent.
- **A member taken off** no longer counts, and what it wrote stays. A person closes its open comments, as nobody else
  is left to.
- **A retired member** counts as taken off when it had approved. Otherwise the review says that it waits for one who
  can't come.
- **A changed member** finishes the attempt it is in. Its next job waits until a person accepts the change. An
  approval it gave before stands.
- **Every kind of review can have members** but a live one, which is a talk about work in progress and is never approved.

## 8. When something is missing

| What | What happens | What the user sees, by example |
|---|---|---|
| No session listens on the review's machine | the job waits for the next one that listens there, or moves to another machine (§4.3) | "Waits for a session", with how to start one, and *Run it here* |
| Nobody took the job by the end of the protocol (§4.2) | it counts as needing the user (below) | the same, and the project's count goes up |
| The member isn't accepted here, or a tool is missing | no job is offered | "Can't start: Ava changed", with a link to accept |
| The harness has no subagents | a session that didn't write the change takes the member's part itself. The one that wrote it is refused | "Waits for another session" |
| The harness can't listen in the background | the session asks at its next turn, or when told to look | as without a session |
| The lease ran out | nothing yet, and after an hour the job is offered again (§5.4) | "No word from Ava for 12 min", with *Start again* |
| A review had twenty attempts here in a day | no further job is offered here until a person says so (§12) | "CR-7 had 20 attempts today", with *Go on* |
| The attempt takes over an hour and still gives signs of life | nothing is stopped | "Reviewing for 1 h 10 min" |
| The review was decided and the session that had the member is gone | the next session here removes the member's worktree, or atm itself after a day (§5.2) | the worktree, listed as one that can go |
| Two machines ran the same job, as *Run it here* was used on both | both verdicts are kept, and the later one counts | both, in the history |

**How the user hears of it.** atm has a count of what needs the user, with a badge on the app's icon, a count on the
title bar and the project's tab, and a desktop notification when it goes up while the app isn't in front. Each can be
turned off in Settings. *A member that can't go on* becomes one more kind of thing in that count, with its own switch.
A review is counted once, whatever the reason:

- **no session took the job.** Where none listens, it counts after the waiting time (§4.2), which is ten minutes
  unless the workflow sets another. Where others listen on that machine, they are told after that time, and it counts
  when none of them took it in the same time again. A session that just ended its watch starts it again within
  moments, and one that is busy for some minutes takes the job after. Counting at once would call the user for
  nothing;
- the member isn't accepted here or a tool is missing, or it stopped at the limit of rounds (§3) or of attempts (§12).
  These count at once, as only the user can settle them.

A notification needs the app to run. In a browser the count is on the title bar and the tab.

## 9. What the user sees

The wireframes are examples, with Ava, Sean and Omar as the members and Hakan as the person.

### 9.1 The reviewers of a review

```wireframe {alt="The reviewers of CR-7: Hakan approved, Ava is reviewing, Sean waits for a session, and what is missing before the review is approved"}
window "CR-7":
  section "Reviewers":
    row justify=between:
      text "Hakan" bold
      text "Approved round 1" id=person
    row justify=between:
      text "Ava (agent) · Architect" bold
      text "Reviewing round 2, 4 min" muted id=reviewing
    row justify=between:
      text "Sean (agent) · Security Auditor" bold
      text "Waits for a session" muted id=waits
    combo "Add a reviewer" value="Omar (agent) · rust"
  section "Before it is approved":
    text "Ava and Sean haven't approved"
    text "2 comments are open"
  footer:
    row justify=end:
      button "Take my approval back"
      button "Override and approve" id=override
annotation "Stands, as round 2 changed only files with comments" target="person" position=right
annotation "Says which session runs Ava, so the user can open it there" target="reviewing" position=right
annotation "Says how to start a session" target="waits" position=right
annotation "Asks for a reason, and records what was missing" target="override" position=right
```

### 9.2 A thread with a member

```wireframe {alt="A comment by Ava on a line, the author's answer, a question by Hakan, and that Ava will answer it"}
window "CR-7 · crates/atm-lib/src/loop.rs, line 42":
  panel:
    text "Ava (agent)" bold
    text "This rule belongs in atm-factory. The front end would decide it twice."
    separator
    text "claude:1a2b3c4d" bold
    text "Moved, in round 2."
    separator
    text "Hakan" bold
    text "Would a function in atm-lib do as well?"
    separator
    text "Ava answers when a session starts the job" muted id=next
  footer:
    row justify=end:
      button "Resolve"
      button "Reply" primary
annotation "What happens next is said where the user asked" target="next" position=right
```

**In the lists,** a review shows who it waits for, for example "waits for you", "waits for Ava", "waits for a
session". A review waiting only for members isn't counted as needing the user, unless a member can't go on (§8).

### 9.3 Commands

| Command | Who | What it does |
|---|---|---|
| `atm review reviewers <review> --add <member>`, `--remove <member>` | a person | who reviews (§9.4 of the team's design) |
| `atm review jobs` | anyone | the jobs here, who has them, and what the others wait for |
| `atm factory start <review> <member>` | a session | takes the job (§5.1) |
| `atm factory brief <attempt> --whole` | the attempt's session | prints the brief again |
| `atm factory end <attempt>` | the attempt's session | ends the attempt |
| `atm review submit <review> --approve --attempt <attempt>` | the member | its verdict |

## 10. Beside what atm has

- **`agent_review`** of [the agent reviewers design](agent-reviewers-design.md) isn't built and isn't needed for
  members: a person adding one is the permission. What that design has for an agent that goes through all reviews by
  itself is left for when workflows add reviewers (phase 2).
- **An agent that isn't a member** can comment on a review, as today, and gives no verdict that counts.
- **The review modes** stay. A task's mode says when a review is needed, and its reviewers say by whom.
- **The skills:** `atm-do-task` and `atm-loop-tasks` tell a session to watch its reviews already. They get one line on
  what to do with a job, and the detail is a topic of `atm docs`. So any harness can do it.

## 11. Where it lives

| Part | Crate |
|---|---|
| `ReviewerRecord`, `ReviewerVerdict`, `ReviewRule`, and whether the rules hold | atm-review |
| `MemberJob`, when there is one, and the brief | atm-factory |
| `JobNote`: a review's jobs run on this machine, as a session here opened it or took it over, or a person chose *Run it here*, with the attempts of the day | atm-db, on the machine |
| `StepAttempt`, `AttemptId`, `AttemptOutcome` | atm-common; stored by atm-db with the project |
| `JobOffer`: when a job came up on this machine, and which sessions were offered it, when | atm-db, on the machine |
| `AttemptLease` | atm-db, on the machine, beside the watches' leases |
| `MemberWorktree`: the unique IDs of the task, the step or review, and the member, the path atm gave, and the session that has the subagent | atm-db, on the machine |
| Starting, ending, and the jobs of this machine's sessions | atm-lib, its `factory` module |

**Verdicts are added and never changed,** each a record of its own, so two that come together from two clones don't
undo each other. The review's decision is written by the call that made the last rule hold. When two calls find that
together, the second finds the review approved already, and does nothing.

**A sync can make the last rule hold with no call that did.** A person approves on one clone and a member on another,
and only together is it enough. So whoever syncs, `atm sync` or the service, asks the rules again for the reviews the sync
changed. The decision's time is that of the last verdict or resolved comment it rests on, and not the time of writing.
So two clones that find it at once write the same decision, and it stays one.

**An attempt's ID is unique across clones.** People read a short one, for example `a1`, as they read `CR-7` for a
review. The record holds the unique one, and a command takes either.

**A review from an older atm** has names as reviewers and no verdicts. They count as people, and a decided review
stays decided.

## 12. Security

- **A person's approval is always needed** in phase 1. So a change that talks a member into approving gains nothing by
  it alone.
- **Adding a member is a person's.** The addition may come with a sync, and then starts work on the machine of the
  session that answers the review (§4). What it can do there has three limits, and each rests on that machine's own
  record, never on a synced one:
  1. the review is one that a session there opened or took over, or that a person runs there;
  2. the member is one that a person accepted there, with the tools they saw (§6.1 of the team's design);
  3. a review gets at most twenty attempts a day there. Then the page asks the user whether to go on. The limit of rounds
     of §3 doesn't serve for this, as a person's comment that came with a sync counts as a word too.
- **An attempt's ID is good for one review,** from one session, until the attempt ends. It isn't synced before the
  attempt ended, and never stands for a person.
- **What a member reads is data:** the change, the task and the comments, its own earlier ones too. The brief says so.
- **A change from outside** is only read, by a member without web, browser and servers (§5.3 and §10 of the team's
  design).
- **atm deletes a folder by itself,** a member's worktree (§5.2), in which a build of the change may have run. So it
  takes the path from its own record of this machine only. Just before it deletes, it checks that the path is a worktree
  of this project inside `.agentic-task-manager/worktrees/`, and that neither it nor a folder above it is a link to
  somewhere else. If a check fails, it deletes nothing and says so.
- **What stays a risk:** anyone who can push can add a member to such a review, or a round with a commit of theirs,
  and so spend tokens there and have the commit built, within those limits; the session's word that the member was a
  subagent; a verdict that came with a sync, which anyone who can push could have written; and a person's approval
  before the other reviewers', which stands for fixes they haven't seen in files with comments.

The threat model gets an entry point (a request for a member that came with a sync) and four invariants:

1. An agent's verdict approves a review only as far as the review's rules let it. In phase 1 these always ask for a
   person.
2. No agent's verdict counts without an attempt.
3. A synced record starts a job only within the three limits above, each by this machine's own record.
4. atm deletes only a worktree that it recorded on this machine, checked again just before.

I23 changes twice: an agent may give a verdict as a member, by an attempt, and a person's override lifts every rule.

## 13. What it splits into

These go with the team's tasks (§12 there, T1 to T11) into phase 1:

| | Task | Builds on |
|---|---|---|
| R1 | Reviewers and verdicts as records, and the rules, asked again after a sync, with the changes for everyone of §6.1 | |
| R2 | Approving before the other reviewers, being asked again after a round, and overriding the rules | R1 |
| R3 | Attempts and their leases | T1 |
| R4 | When a member has a job, and the brief for a review | R1, R3, T2 |
| R5 | `atm factory start`, `brief` and `end`, and `--attempt` on the review commands, with the refusals and the threat model | R4, T6 |
| R6 | The job and letting a member go in the watch, the inbox and the hook, cleaning up worktrees, atm's watches without the worktrees' folder, syncing when a member is added and from the watch where no service runs, and the skills' line | R5 |
| R7 | The page: reviewers, what is missing, threads, and the lists | R2, R5, T7 |
| R8 | A member that can't go on, as a kind of what needs the user, with its switch in Settings | R6 |
| R9 | An end-to-end trial in Claude Code and Codex, with a change that tries to talk its reviewer into approving, and a second round where the member goes on with its subagent and its build | all |

R1 and R2 are useful without any member: two people can review one change.

## 14. Decided

1. **Can a person approve while comments are open (§6.2)?** Decided: no, as they can resolve the open ones easily.
2. **On which machine does a job start by itself (§4)?** Decided: where the session that answers the review runs, as the
   machine on which the member was added may have no session.
3. **Which session on that machine gets a job (§4.2)?** Decided: the one that has the member's subagent, else the one that
   answers the review, and the machine's other sessions when it doesn't start the job within the waiting time or can't.
4. **When does a review count as needing the user, as no session took a member's job (§8)?** Decided: after a waiting time
   the workflow sets, ten minutes by default.
5. **When do members stop without a word from a person (§3)?** Decided: after the number of rounds the workflow sets, five
   by default.
