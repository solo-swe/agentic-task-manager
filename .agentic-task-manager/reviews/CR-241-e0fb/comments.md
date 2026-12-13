## (the review) · round 1 · t1
- [ ] **Hakan Serce** · 2026-12-03T00:37:26Z · c1
  can we move this one to the multi user workflows sprint
  - **claude:c8e6a7cf** · 2026-12-03T00:37:42Z · c2
    Moved ATM-838 to Multi-user Workflows. It stays in review there; the review goes on with it.

## docs/multi-user-design.md:111 · round 1 · t2
> ### 5.1 Claims stay per clone; assignment is the signal between machines

- [ ] **Hakan Serce** · 2026-12-03T19:34:06Z · c3
  This parts needs some more details. Are we using main branch, or separate branches for sharing task file updates? How does this work with the other changes ongoing on the same repo by each person, by PRs, CI?
  - **claude:c8e6a7cf** · 2026-12-03T19:35:59Z · c4
    Added §5.2, *Where the task file’s changes travel: branches, PRs and CI*. In short: (1) the record travels with the work, on each person’s own branches, through their PRs and CI as today, never to main directly; a `tasks.json` conflict in a PR is resolved by merging main into the branch locally, where atm’s merge driver does it (GitHub’s merge button can’t run it), with a new `atm vcs sync` for that; CI may ignore task-file-only changes, and PRs fold `tasks.json` as generated. (2) A signal, before anything merges: on start, finish, block, hand back or assign, atm pushes a tiny commit of the person’s open tasks to `refs/atm/people/<person>`, a ref of its own (not a branch: no PR, no CI, no branch protection), which others’ loops and dashboards fetch to leave each other’s tasks. It is a cache, never the record. Also: the alternatives (committing to main, one shared `atm/tasks` branch, branches only), a security row (a false signal can only hold work back, visibly), and two implementation tasks (the signal, `atm vcs sync`).

## docs/multi-user-design.md:109 · round 2 · t3
> ## 5. Sharing the task file

- [ ] **Hakan Serce** · 2026-12-03T19:37:45Z · c5
  As atm abstracts the db layer in a way that different options can be plugged in later, I would want to see some offline/online/sync abstractions explained here that would be meaningfull for this generic db layer.

  We should probably try to think about this in terms of offline-first databases, and we should be clear about when the last sync was, which changes are not synced yet, what to do if we see any conflicts, or if there is an update to a task that we are working on. We need to think deeper and analyze further this aspect of the design. Maybe dedicate a whole new section just for this.
  - **claude:c8e6a7cf** · 2026-12-03T19:55:42Z · c6
    Added a whole section, **§6 Offline-first: sync, changes not yet shared, and conflicts** (the later sections renumbered). It frames every copy as a local replica atm always works on, with changes as per-task operations and the remote state as *the last one seen*; adds a `Sync` interface beside atm-db’s `Store` (`status`, `pull`, `push`), with what `jsongit` does for each today and what a server-backed store would, the merge rules living above the backend; says what a person sees (a sync line: last synced, changes not shared, new from others; offline; when it syncs); classifies conflicts (merges, resolved by a rule, needs a person: kept on the task as `conflicts`, never lost, resolved with Keep mine / Take theirs, never by an agent); and what happens when a task your agent works on changes elsewhere (told at its next command; a reassignment or finish elsewhere ends its claim). Also alternatives (a CRDT document, last writer wins, cross-machine locks), an implementation task, and a question on two choices in it (§11.8).

## docs/multi-user-design.md:59-60 · round 3 · t4
> - **Adding people:** `atm people add <id> --name '…' --email …`, `atm people list`, and the dashboard's project
>   settings. The first person is added for you, from git, when a second one is.

- [ ] **Hakan Serce** · 2026-12-05T06:53:28Z · c7
  This is good, and we can use the Vcs abstraction to get user information, rather than git directly.
  - **claude:c8e6a7cf** · 2026-12-05T06:54:06Z · c8
    Done in §3.1: the working copy’s user (a name and an email) comes from the project’s `Vcs` in `atm-vcs`, the only crate that runs git; `user_identity` in `atm-lib` asks it instead of running `git config` itself, so another version control gives its user the same way. Matching by that email, then the name, is unchanged. §12’s first task and §11’s first question now say so too.

## docs/multi-user-design.md:78 · round 4 · t5
> ## 4. Assignment

- [ ] **Hakan Serce** · 2026-12-05T07:10:17Z · c9
  We need to think more about this section. I think there is a missing layer in this document: workflows, and workflows define how the mechanisms work. For instance, we can support the following multi-user workflows:
  1- Team owned sprints: multiple users working on a single sprint, by assigning tasks to people in the beginning of a sprint. then the dashboard can toggle full sprint vs a users perspective (their tasks only). Atm and agents/skills only loop/do tasks owned by user, etc. I guess this is what is described in section 4 here.
  2- Individual owned sprints: In this workflow, we assign not tasks but sprints to people. Then there can be multiple active sprints on a project at any given time each owned by a different user. Each sprints works similar to single-user sprints.
  3- Pod owned sprints: It is a hybrid of the two above, instead of whole team owning a sprint, now a few people own a sprint, and there are multiple active sprints at any given time. Within each sprint we operate similar to Team owned sprints with task assignments. 

  there can be other workflows as well. We should do a research to see what other workflows can be added to our list.

  I would like this document to first define in detail, with flow (and other) diagrams as necessary. Then we need to define how these workflows are supported by atm, and then we need to propose a *single* model that supports all of these workflows. That single model will talk about task ownership, sprint ownership, offline operation, data synchronization model, conflict resolution, all in the technical solution proposal part. Actually let's do this even better. Let's have two docs: ADR-N: Supported Multi User Workflows (this is just the details of each workflow supported, not a design doc, more like scenarios, requirements), ADR-N+1: ATM Changes to Support Multi User Workflows
  - **claude:c8e6a7cf** · 2026-12-05T07:13:21Z · c10
    Done: the design is now two ADRs, and `docs/multi-user-design.md` is removed. ADR-011 holds the workflows only: your W1–W3, and W4 to W7 from research (pull, swarming, maintainers and contributors, hand-over), each with a diagram and requirements, plus the requirements they share and a matrix of what each needs. ADR-012 proposes one model for all of them: optional people, pods, sprint owners and task assignees and helpers, and a single rule for what is mine that drives the loop, the Mine view and notifications. It also covers several active sprints, offline operation and sync, conflicts, reviews, the dashboard and security.

## docs/adr/ADR-011-supported-multi-user-workflows.md:45 · round 5 · t6
> - **W1.2** A person's loop takes only their own tasks, and unassigned ones only if they say so.

- [ ] **Hakan Serce** · 2026-12-05T07:26:41Z · c11
  unassigned ones are assigned to them first if they start looping on them
  - **claude:c8e6a7cf** · 2026-12-05T07:27:04Z · c12
    Done: W1.2 now says an unassigned task a person’s loop starts is assigned to them first, before any work begins. ADR-012 §3.2 makes that the rule in every workflow: `atm task state … in_progress` and `atm loop next --claim` write the assignment with the start, so it reaches the other machines.

## docs/adr/ADR-011-supported-multi-user-workflows.md:33 · round 6 · t7
> ```mermaid

- [ ] **Hakan Serce** · 2026-12-05T07:27:33Z · c13
  Review doesn't have to be by named people, just call it Review in the diagram
  - **claude:c8e6a7cf** · 2026-12-05T07:27:52Z · c14
    Done: the W1 diagram’s step is now just Review.
    - **Hakan Serce** · 2026-12-06T05:24:08Z · c21
      actually, I think what this review step is is not clear. So during their runs, both Ada and Bob already peform reviews. So, what is this final review here? Also I think it is not clear when they  push/pull/merge. Maybe use boxes inside boxes to show the details of Ada's loop as well as Bob's loop.  Inside the box I think there is a loop of do task, review and then push/pull/merge, thoughts?
      - **claude:c8e6a7cf** · 2026-12-06T05:24:51Z · c22
        Agreed, and redrawn that way. W1's diagram now has a box per machine, each holding that person's loop: pull (merge main into their branch), take their next task and push the signal, do it and commit it on their branch, the task's review, then push the branch, PR and CI, and merge into main, back to pull.

        The review at the end was unclear, so the text above the diagram now names the two reviews:
        - **The task's review**, inside each loop: each task's code review, by its review mode (`blocker` before the loop goes on, `async` while it goes on). That is the review Ada and Bob already do as they go.
        - **The sprint review**, once, at the end: only the `batch` tasks (done without a review of their own) and the sprint's report. It is today's end-of-sprint review, held by the team. W1.4 says so too.

        A paragraph under the diagram says when they push and merge: how often the loop goes round that step is the person's choice (each task, every few, or at the end, as the loop's push options are today). The less often, the longer a branch drifts and the more there is to merge. The signal is pushed at every start and finish anyway, so others always know who holds what.
        - **Hakan Serce** · 2026-12-06T05:28:10Z · c23
          Good. Does this workflow require using feature branches (one remote branch per sprint?), or remote branch per person per sprint?
          - **claude:c8e6a7cf** · 2026-12-06T05:28:39Z · c24
            A remote branch per person per sprint (`dev/<sprint>/<person>`), not one shared sprint branch. Two people pushing to one branch would have to pull before every push and would run into each other's half-done work. A branch per task works too; the rule is only that one person pushes to a branch. Added under W1's diagram as **Branches**, and as W1.5 (atm requires no particular naming). The W1 sync row now says "each person's branch".

            Where those branches merge depends on how the team releases:
            - **Into main**, each through its own PR and CI, when main is always releasable.
            - **Into the sprint's branch** (`dev/<release>`), when the sprint ships as one release. Each person's branch merges there through a PR, and the sprint's branch reaches main through one PR at the release. That is how this repository works today with one person.
            - **Hakan Serce** · 2026-12-06T05:31:20Z · c25
              I think this workflow is defined in well enough detail now, with loop details, push/pull/merge timings, and branch usage. Can you now think through each of the other workflows in the sections below that and define these for those workflows as well.
              - **claude:c8e6a7cf** · 2026-12-06T05:32:52Z · c26
                Done: W2 to W7 now each have a diagram of their loops (boxes per machine, the loop inside), and the same four points as W1: reviews, pull, push and merge, branches.

                - **W2, personal sprints:** each owner runs W1's loop alone on `dev/<sprint>`, which only they push to. Main is merged into it at each round, so other sprints' work arrives early. It merges into main once, when the sprint ends, or in pieces. The sprint review and close are the owner's own. The plan is pulled before planning and pushed right after, since the backlog is shared.
                - **W3, pod sprints:** the boxes nest a level deeper (pod, then machine, then loop). Inside a pod it works as W1: `dev/<sprint>/<person>` branches merge into the pod's `dev/<sprint>` by PR. Across pods it works as W2: each pod's sprint branch merges into main at the end. The pod holds its sprint review together, and one member closes the sprint.
                - **W4, pull:** the loop first checks the person's limit, then pulls a fresh signal, starts the next task nobody holds and pushes the signal at once. Each task gets its own branch, `task/<key>` from main, merged into main as soon as its review passes: the shortest drift. There is no sprint review unless the pool is run as a sprint.
                - **W5, swarming:** the lead owns `task/<key>`; helpers work on `task/<key>/<person>` and send each part by PR. There are two review levels: the lead reviews each helper's PR, and the task's review covers the whole. Only the lead changes the status and merges into main.
                - **W6, maintainers:** two loops. Maintainers plan and push the plan, then decide and merge PRs. Contributors pull main, take a task assigned or open to them, and work on `<person>/<key>` (or a fork). Every contributor task is reviewed by a maintainer whatever its review mode, and contributors never merge their own work.
                - **W7, hand-over:** a sequence diagram. The giver hands over (the signal and the plan go at once) and pushes their branch with the work in progress committed. Their agent stops at its next command. The receiver pulls, merges the giver's branch into their own and goes on. An open review moves with the task to the receiver. The giver's branch is deleted once merged, so every branch still has one person pushing to it.

                The sync table's W4 row now says each task is merged on its own.

## docs/adr/ADR-011-supported-multi-user-workflows.md:33 · round 6 · t8
> ```mermaid

- [x] **Hakan Serce** · 2026-12-05T07:28:02Z · c15
  How does closing the sprint together works? In the end one of them will tell the agents to close, right?
  - **claude:c8e6a7cf** · 2026-12-05T07:28:25Z · c16
    Right: one person closes it. W1.4 now says the team may go through the report together, but one person closes the sprint for everyone (they ask their agent, as today): any team member, or a maintainer. The diagram says so too. ADR-012 §3.1 already has the rule: a team sprint’s close is anyone’s, an owned sprint’s its owner’s (a pod’s member’s), and a maintainer may close any.

## docs/adr/ADR-011-supported-multi-user-workflows.md:28 · round 8 · t9
> ### W1. Team-owned sprint

- [ ] **Hakan Serce** · 2026-12-05T07:31:02Z · c17
  the one part we need to clarify in each workflow is when the push and pull, as this will decide how much conflict tolerant we are and how much time do we want to spend confict resolving vs how long do we go without syncing
  - **claude:c8e6a7cf** · 2026-12-05T07:34:07Z · c18
    Added. ADR-011 has a new section, *When each workflow pulls and pushes*: a row per workflow (what can collide, when it pulls, when it pushes the signal and the record, how long a copy can go without syncing), and SR1–SR4. ADR-012 §5.4 makes that one rule instead of a setting per workflow: how fresh a copy must be follows *what is mine*. A start on a shared, unassigned task first pulls the signal if it is over a minute old. A task assigned to me, or in my own sprint, needs no pull. The signal is pushed at once on every change of who holds what (cheap, never conflicts). The record is pulled only where it is shared: before planning, with planning pushed right after, and before every push.

## docs/adr/ADR-011-supported-multi-user-workflows.md:162 · round 9 · t10
> | **W2** personal sprints | the backlog, when two people pull tasks into their sprints | before planning a sprint | as W1 | with the work | longest: a sprint is one person's |

- [ ] **Hakan Serce** · 2026-12-05T07:39:44Z · c19
  longest without syncing, but if the sprints touch same files, then it probably will create the most rework (not even merge at this point, maybe whole rewrites). So, W2, requires making sure that sprints do not work on the same files. Maybe this actually gives us a clue that, ownership boundary in W2 is components, so if two sprints touch the same component we should rather not do them using W2 and in parallel. Maybe ATM can help with this by checking upfront and suggesting a different sprint to parallelize or using a different workflow at that specific time?
  - **claude:c8e6a7cf** · 2026-12-05T07:42:20Z · c20
    Agreed, and added. ADR-011’s W2.6 makes the component the boundary between parallel sprints: two sprints worked apart on one component end in rework, not a merge. The W2 sync row says so too. ADR-012 §3.1 adds the check. `atm sprint start` and `/atm-plan-sprint` compare a sprint’s tasks with every other active sprint’s: by component, and by files where a task has none. An overlap is reported before the start, naming the sprints, components and tasks, with three ways out: start it after the other, move the overlapping tasks into one sprint, or run the two as one pod’s sprint (W3). It warns and the person decides (`--overlap-ok`, recorded), since a shared component can be fine for small changes; `atm project status` keeps warning while it lasts. It is part of implementation task 3.
