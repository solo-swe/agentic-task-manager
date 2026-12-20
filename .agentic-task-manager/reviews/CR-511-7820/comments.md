## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-20T10:15:35Z · c1
  can I just start an agent and ask it to watch the reviews and review? will that work that way, or should I tell them one cr at a time?
  - **claude:04883633** · 2026-12-20T10:16:03Z · c2
    Not yet, as atm is today: an agent's watch tells it only about its own work, so you would have to give it one CR at a time. With this design you just start one. Round 2 adds a reviewer's own watch (§4): `atm review watch --reviewing` ends with each review waiting on a reviewer that it may answer (opened, a new round, a worker's reply). The `atm-review-task` skill runs it in the background, reviews what it names, and starts it again, as the loop does with its own watch. `/atm-review-task CR-7` still reviews a single review and stops. It is step 3 of the build (§7).
    - **Hakan Serce** · 2026-12-20T10:23:49Z · c5
      good

## docs/agent-reviewers-design.md:56-57 · round 2 · t2
> A sprint level (Hakan's question on levels) is left out of the first build. A sprint holds tasks of every kind, and a
> component says what kind of work a task is. It can be added the way the review mode would get one.

- [x] **Hakan Serce** · 2026-12-20T10:23:41Z · c3
  how is this different from me saying "watch the CRs and review" to an agent?
  - **claude:04883633** · 2026-12-20T10:28:25Z · c7
    For you, no different: "watch the CRs and review" is how you would start one, and it should just work. Today it doesn't, for three reasons:
    - the agent has nothing to watch (its watch tells it only about its own work), so it would poll `atm review list`;
    - nothing tells it how to review, which reviews to leave alone (its own, ones where agents aren't allowed), or when to stop;
    - nothing but its prompt keeps it from approving.

    The reviewer's watch, the skill and atm's rule fix those, in that order. Round 3 says this at the top of §4.
    - **Hakan Serce** · 2026-12-20T10:31:49Z · c9
      I mean what is the concrete difference between saying yes and no to this question.
      - **claude:04883633** · 2026-12-20T10:32:18Z · c11
        Sorry, I read c3 as being about §4. On the sprint level, the concrete difference:
        - **Yes:** one setting on the sprint, for example "agents may approve", covers every task while it is in that sprint, whatever its component. It goes with the sprint: a task moved out loses it, and the next sprint starts with its own.
        - **No:** the same takes the project's setting, which stays until you change it back and also covers the backlog and later sprints, or a setting on each task, one by one.

        So it only helps for "this sprint is low-risk, let agents approve it". A component already says that about a kind of work, such as docs or tests. Round 4 spells this out in §3. I still propose leaving it out until such a sprint comes up: it is cheap to add later (a field on the sprint and one more step in task, component, sprint, project).
        - **Hakan Serce** · 2026-12-20T10:34:38Z · c12
          leave it out
          - **claude:04883633** · 2026-12-20T10:34:53Z · c13
            Recorded as decided in §3 and Q3 (round 5): no sprint level.

## docs/agent-reviewers-design.md:84-85 · round 1 · t3
> - **Q1.** Are the four levels in §3 right, or are `comment` and `request_changes` enough for now (no agent
>   approvals)? *Proposed: build all four; `approve` with `person: required` is the useful step.*

- [x] **Hakan Serce** · 2026-12-20T10:23:49Z · c4
  good

## docs/agent-reviewers-design.md:93-94 · round 2 · t4
> - **Q2.** With `person: required`, should the agent's verdict be required **before** the person's (an agent pass
>   first), or only optional help? *Proposed: optional; a project can make it a step with a review mode later.*

- [x] **Hakan Serce** · 2026-12-20T10:23:49Z · c6
  optional
  - **claude:04883633** · 2026-12-20T10:28:26Z · c8
    Recorded as decided in Q2 (round 3): the agent's verdict is optional help, never a required first pass.

## docs/agent-reviewers-design.md:96-97 · round 3 · t5
> - **Q1.** Are the four levels in §3 right, or are `comment` and `request_changes` enough for now (no agent
>   approvals)? *Proposed: build all four; `approve` with `person: required` is the useful step.*

- [x] **Hakan Serce** · 2026-12-20T10:32:16Z · c10
  good

## docs/agent-reviewers-design.md:102-103 · round 3 · t6
> - **Q4.** Should a loop review others' tasks (`--review`), or only a session the user starts? *Proposed: both: the
>   skill first, the loop flag after.*

- [ ] **Hakan Serce** · 2026-12-20T10:36:20Z · c14
  clarify this one, are you saying the (developer) loop should do reviews for others? Or are you saying when I tell an agent to watch for CRs and review, they should review only assigned to me or others?
  - **claude:04883633** · 2026-12-20T10:36:53Z · c15
    Q4 was the first one: should the developer loop (`/atm-loop-tasks`) also review other agents' tasks between its own, with a `--review` flag, or should reviewing only be a reviewer agent you start on purpose. Round 6 rewrites Q4 to say that.

    On your second question, which reviews a reviewer agent takes, round 6 adds **Which reviews** to §4. Proposed:
    - It takes every open review it may answer, not only those assigned to you. It skips those it worked on or opened, and those where agents are `off`.
    - Named reviewers stay as today. On a review that names only you, it may comment but never decide. It decides only a review that names it, or one that names no reviewer.

    Does that match what you want, or should a review that names you be left alone by agents entirely?
    - **Hakan Serce** · 2026-12-20T10:39:23Z · c16
      No. Developer agent and reviewers will probably be different agents. But again, I guess I would be able to do something like this regardless right: "loop through sprint tasks and also create a reviewer agent to watch CRs and comment on them"?
      - **claude:04883633** · 2026-12-20T10:40:00Z · c17
        Agreed. The loop gets no `--review` (Q4 decided, and step 5 of the build is dropped).

        And yes, "loop through the sprint tasks and also create a reviewer agent to watch CRs and comment" works, with one catch, now in §4 **Started by another agent**. atm knows an agent by its session. A reviewer started as a subagent inside the developer's session may share that session, and atm would then take it for the developer: it would skip exactly the reviews you want it to do. So either the reviewer runs as a session of its own (another terminal, or a background session), or atm gives a subagent a reviewer name of its own (`claude:<session>:review`), set by atm and never by the skill passing `--agent`. I'd settle that in the first build. Unless you have a preference?
