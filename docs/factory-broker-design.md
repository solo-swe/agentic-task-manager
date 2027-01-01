# Software factories: the broker

ATM-1470, 2027-01-01. Draft. It details §3.3 and §4.1 of [the overall design](software-factory-design.md): how atm
suggests a member for each step, and why. The members are in [the team's design](factory-team-design.md), and what a
step needs comes from [the workflow](factory-workflow-design.md).

**Rules and examples.** The rules name no member. A name such as Omar or Ava is only part of an example, which is
marked as one, or is a quoted message, a code block or a wireframe. The examples use the team of §3.2 of the overall
design, with Nia from §11 of the team's design. Their answers come from a trial of the rules as a small program.

## 1. In short

1. **The broker is a rule and not an agent.** It is asked for a step, and answers with a ranking of members and a
   reason for each. It starts nothing and stores nothing (§2).
2. **First it leaves out** who can't or mustn't do the step, **then it sorts the rest** by five rules, one after the other
   (§3, §4).
3. **Capabilities come first, then the level.** Of those who can do the whole step, the one whose level is nearest to the
   task's complexity is suggested, a higher one before a lower.
4. **The reviewers of a loop are chosen together,** so that nobody is taken for one review who is the only one for another
   (§5).
5. **When nobody fits, it says so,** with what would help. A step is never dropped for it (§7).
6. **The same facts give the same answer,** however often it is asked. Some of the facts are the machine's, such as
   which members are accepted and which models it has.

## 2. What it is asked, and what it answers

| It is given | From |
|---|---|
| what the step needs: capabilities, abilities such as editing files, whether a specialist does it, a member or person it names | the workflow |
| the task's complexity | its profile |
| who did what in this loop, and who built the rounds that failed | the attempts |
| the members, and whether each is accepted and has its tools here | the team, and this machine |
| what the user set (§6) | the task and the project |
| the harness's models, and what is left to spend | the harness definition, the token budget |

**It answers with** the ranking, each member with its level, its model and one line of reasons; who would come first once
the user has set something up (§3); who was left out, and why; and what is missing when nobody fits well.

- **It is worked out each time and never stored,** as the steps are. What is stored is who did the step (§8).
- **It is asked for a step that is ready.** In refinement it is asked for the steps a task would get, so the user sees
  before the sprint starts who would do what, and where somebody is missing.

## 3. Who is left out

**Some can't do the step at all.** Nobody can start them for it, the user included:

| Reason | What is said, by example |
|---|---|
| it made what the step checks, in this loop | "Omar wrote the code" |
| it is retired, or its definition isn't accepted here or fails a check | "Annya changed, and isn't accepted yet" |
| its definition doesn't have an ability the step needs (below) | "Annya may not edit files" |

**Others are only not suggested.** The user can still choose them (§6):

| Reason | What is said, by example |
|---|---|
| the user left it out (§6) | "left out by Hakan" |
| its level is above the highest allowed (§6) | "above L3" |
| it has none of the capabilities the step needs | only in the full answer, as it is the usual case |
| it is a person | when neither the workflow nor the user named them, and an agent is left |

**Which abilities a step needs** follows from its kind. One that builds, whether a prototype, a design, code or tests,
needs `edit-files`, and a review needs none. A workflow can add others, for example `browser` for a manual test.

**Making and checking are kept apart by the attempts,** not by sessions, as two members may be subagents of one session.
Whoever added a commit to the loop's build can't review it, whichever round it was in. A workflow can ask for more, for
example that the tests are written by somebody who didn't write the code.

**A missing tool is something to fix, and no measure of who fits best.** It says something about the machine and nothing
about the member. It only means that the member can't start yet, and is flagged with what to do:

- **At the step:** when the member would come first with its tool, the answer starts with that. For example: "Annya would
  do this, and needs the skill `frontend-design`, which isn't set up here".
- **Before the sprint starts:** refinement asks for every step (§2), so it shows the same while there is time to fix it.
- **On the team's page,** beside the member's tools, whether or not a step needs it.

Until it is fixed, the ranking holds only who can start now, and the next one does the step, so the work doesn't stop for
a setup. The user can also choose the member without the tool, and its brief then says what is missing (§2.6 of the
team's design). When nobody else is left, the step waits for the user.

**A definition that isn't accepted is flagged in the same way,** as one click puts it right: "Annya would do this. Accept
its new definition, or Hakan can." Only nobody can start that member before, the user included.

## 4. The order of the rest

Each rule decides only between members the rules before it leave equal:

| | Rule | Why |
|---|---|---|
| 1 | **who did this step last in this loop,** unless the level was raised since (below) | its subagent is alive and knows the work |
| 2 | **the fewest capabilities missing** of those the step needs | |
| 3 | **the nearest level:** the one that suits, then the higher ones from the nearest up, then the lower ones from the nearest down | a level too low fails, and one too high costs |
| 4 | **the better results** at this kind of step (§9, from phase 3) | |
| 5 | **the fewest attempts** at this kind of step in this sprint, then the ID | work is spread, so a new member gets some, and there is never a draw |

**The level that suits** is the overall design's: Simple L1, Standard L2, Complex L3, Highly complex L4.

- **Three failed rounds raise it for the build,** to one above the level of the members who built them, until the loop is
  done. So whoever tried is then below it, also when they were above the task's own level. The next one starts with the
  failures in its brief, and keeps the step by rule 1. The workflow can set another number of rounds.
- **When nobody is above,** as the last level failed or a highest level is set, the answer says so first (§7).
- **A step for a specialist** has no suiting level. Members of a specialist level come first, and then all others alike.
- **In any other step,** a specialist comes after the members with an ordered level.

**For example,** with the answers of the trial:

| Step | The ranking | Left out |
|---|---|---|
| build, Simple, `svelte` | Dave L1, Lena L2, Julia L4 | |
| its code review | Lena L2, Julia L4 | Dave wrote it |
| build, Standard, `rust` | Omar L2, Ava L3, Julia L4, Nia L1 (below the level) | |
| the same, after three failed rounds by Omar | Ava L3, Julia L4, Omar L2 and Nia L1 (both below the level) | |
| the same, after three failed rounds by Ava | Julia L4, Ava L3, Omar L2 and Nia L1 (all three below the level) | |
| build, Simple, `svelte`, after three failed rounds by Lena, who had stepped in for Dave | Julia L4, Lena L2 (below the level) | Dave, by the user |
| design, Complex, `architecture` | Ava L3, Julia L4 | |
| code review, Complex, `rust`, written by Ava | Julia L4, Omar L2 and Nia L1 (both below the level) | Ava wrote it |
| build, Standard, `rust` and `svelte` | Julia L4, then Lena (lacks `rust`), Omar and Ava (lack `svelte`), Dave, Nia | |
| the same, with L3 as the highest level | Lena (lacks `rust`), Omar and Ava (lack `svelte`), Dave, Nia | Julia is above L3 |
| security audit | Sean S1 | |

**The row with `rust` and `svelte` shows what rule 2 costs:** one member can do the whole step, and it is the most
expensive. That is meant. A partial match hands in work with a part it can't judge. Who doesn't want it splits the
task, which refinement proposes, or sets a highest level.

## 5. The reviewers of a loop

A loop has one code review, and each of its review steps is a reviewer on it (§6.2 of the overall design). So they are
chosen together, and no member twice.

1. The reviewers who were on the review before stay.
2. Each place that names a member or a person goes to them.
3. The other places are filled in the workflow's order, each with the best of its ranking who isn't taken.
4. When a later place can't be filled, the broker goes back and takes the next best for an earlier one.
5. When no choice fills every place, it takes one that fills the most, and says which place stays empty.

**For example,** Omar wrote the code of a Standard task, its review asks for `rust` and for `architecture`, and the team
has no Julia. Ava is the best for `rust`, but also the only one for `architecture`. So Nia reviews the Rust, marked as
below the level, and Ava the architecture.

**A place that stays empty is a gap** (§7). The review can't be approved meanwhile, as the workflow's approval rule isn't
met. A workflow is checked for this before a task starts (WF-17), so it is rare: a member was retired or changed since.

## 6. What the user sets

| Setting | For | What it does |
|---|---|---|
| **This member does it** | one step of a task, or a kind of step in the workflow | the broker suggests it, and says what is missing or below the level |
| **Not this member** | a task, or the project until it is taken back | it isn't suggested |
| **The highest level** | a task, or the project | members above it aren't suggested. What may be spent is the token budget's (§6.9 of the overall design) |

- **A person sets them,** on the page or with a command. An agent that could leave out a reviewer would choose its own.
- **They belong to the task's profile.** One that lowers a task, such as a member below the level, counts on another
  machine only once a person accepted it there (§3.1 of the overall design).
- **The user can choose whoever is only not suggested, or misses a tool here,** and nobody of the first table in §3. The
  brief says what the member lacks.
- **A highest level doesn't touch specialists,** as their levels stand outside the order.

## 7. The model, and when nobody fits

**The model** follows from the member's level, by §5.2 of the team's design. When the level's first model isn't to be had
or the budget is short, the next one is taken, and the answer says so. When none of them is left, the member would run
on the session's own model. Then a member of the next rank that gets its level's model comes before it, when it lacks no
more of the capabilities.

**When nobody fits,** or nobody fits well, the answer starts with that:

| What is found | What is said, by example | What happens |
|---|---|---|
| no agent has any of the capabilities | "No agent on the team knows `kubernetes`" | a person who has them is suggested. Else the step waits for the user, who can also give it to any member |
| nobody has all of them | "Nobody has both `rust` and `svelte`. Lena lacks `rust`" | the best partial match is suggested, and its brief says what it lacks |
| nobody reaches the level | "Nobody at L4. Ava is the nearest" | the nearest lower is suggested, and the attempt is marked |
| three rounds failed, and nobody is above who built them | "Julia failed three times at L4, and nobody is above" | the user is told at once, and not only at the workflow's limit. The best of the ranking is still suggested |
| the only one left made it | "Only Omar knows `rust`, and Omar wrote it" | a partial match or a person is suggested, else the step waits |
| the step's needs come out empty | "The task names no coding capability" | all the task's capabilities are used |

Each of these is also a capability gap (§8 of the team's design). In phase 2 the answer says it where it happens. From
phase 3 on the sprint's page lists them all, with the tasks they touch.

## 8. What the session does with it

**It starts the first of the ranking,** or takes another and says why. atm records on the attempt who was suggested, who
did it, and the reason.

- **For a build, a test or a manual test** the session is free to choose anybody from the ranking. Of those who aren't
  in it, only the user can choose.
- **For a review it takes another only when the suggested one can't be started,** as the session may have written the
  change, and would pick its own reviewer. The user can choose another at any time (§6).
- **Whoever can't do the step isn't started.** atm refuses it, with the reason of §3.
- **A member the harness can't start** is passed over. The attempt says so, and the answer names it: "Ava would be
  better, but this session can't start it".
- **The broker doesn't learn from a skipped suggestion.** The retro shows them with their reasons, and the user changes
  the team, the workflow or a setting. A rule that changed by itself couldn't be explained.

## 9. With results, from phase 3

Until there are results, rule 4 is skipped. After that it reads one number for each member and kind of step, which
[the metrics' design](factory-metrics-design.md) defines: how often its attempts held.

- **The number becomes one of three bands:** *good* from 80%, *fair* from 50%, *weak* below. Members in one band are equal
  for this rule, so a difference of a few points decides nothing.
- **Fewer than ten attempts count as good.** So a new member, or one changed a lot, gets work and can show what it
  does. Rule 5 then spreads the work.
- **Only its own level is compared,** as rule 3 comes first. So results never send a Simple task to an L4 member.
- **The reason shows it:** "held 9 of 11 reviews".
- **The price decides nothing here.** Members of one level run on the same models. Cost is held by the level, the
  highest level and the budget.

**In phase 5** the plan weighs the time and tokens of the whole sprint (§10.2 of the overall design). It may then
prefer another of the ranking, and never one outside of it.

## 10. What the user sees

### 10.1 A step

```wireframe {alt="ATM-5's code review: Lena is suggested, with the reasons, the others in the ranking and who was left out"}
window "ATM-5 · Code review":
  section "Suggested":
    row justify=between:
      text "Lena (agent) · Senior Web Developer" bold
      text "L2, Sonnet" muted
    text "Knows svelte. One level above a Simple task, as Dave wrote the code" id=reason
  section "Instead":
    row justify=between:
      text "Julia (agent) · Problem Solver"
      button "Choose"
    text "Three levels above the task" muted
  section "Left out":
    text "Dave wrote the code" muted id=out
  footer:
    row justify=end:
      button "Not this member" id=not
annotation "One line, in words and without numbers" target="reason" position=right
annotation "Those without any of the capabilities are not listed" target="out" position=right
annotation "For this task, or for the project" target="not" position=right
```

### 10.2 Commands

| Command | Who | What it does |
|---|---|---|
| `atm factory next` | a session | the steps to start now, each with the first of its ranking and the reason |
| `atm factory who <task> <step>` | anyone | the whole answer: the ranking, who was left out, and what is missing |
| `atm factory who <task>` | anyone | the first for each step the task would get, for refinement |
| `atm factory assign <task> <step> <member>`, `--not <member>`, `--highest <level>` | a person | the settings of §6 |
| `atm factory start <task> <step> <member>` | a session | starts it. `--reason` is required when it isn't the first |

For example:

```text
$ atm factory who ATM-5 code-review
Lena   L2  Sonnet   knows svelte; one level above the task
Julia  L4  Fable    knows svelte; three levels above the task
Left out: Dave wrote the code
```

## 11. Where it lives

The broker is a module of **atm-factory,** and pure: it gets facts and returns an answer. atm-lib collects the facts.

| Type | What it is |
|---|---|
| `StepNeeds` | the capabilities and abilities the step needs, with the task's complexity and who built the failed rounds |
| `MemberFacts` | a member with what this machine knows of it: accepted, tools, model, attempts |
| `MemberSuggestion` | the answer: the ranking, who would come first after a fix, who was left out, and the gap |
| `MemberCandidate` | one of the ranking, with its model and its reasons |
| `ExclusionReason`, `RankingReason` | the reasons, as enums. Their words are written in one place, for the command, the page and the brief |
| `ReviewerChoice` | the members for all review places of a loop, with the places that stay empty |
| `StepAssignment` | a setting of §6, kept with the task or the project |

**It is fast enough to ask at every step:** a team has tens of members at most. Going back in §5 is limited by the number
of review places, and stops at the first choice that fills them all.

## 12. Security

- **The broker reads no text that a member or a task brings.** It goes by IDs, levels and counts, so a task's description
  can't talk it into a reviewer.
- **The capabilities a task names can change the answer.** They are part of its profile, which an agent may raise and only
  a person may lower.
- **A setting that came with a sync** can leave out a reviewer. The place is then filled by another or stays empty, and
  the review isn't approved without it. It is never dropped.
- **That the builder isn't the reviewer** rests on the attempts, and so on the session's word who did a step (§9 of the
  overall design). Restricting the session's choice in reviews (§8) doesn't change that, but leaves a trace when it goes
  another way.

The threat model gets one invariant: who added a commit to a loop's build is never suggested or started as its reviewer.

## 13. What it splits into

| | Task | Phase | Builds on |
|---|---|---|---|
| B1 | The types, leaving out and sorting, with a table of cases as in §4 | 2a | the team's T1, T2 |
| B2 | The reviewers of a loop (§5) | 2a | B1 |
| B3 | The facts from the stores and the machine, `atm factory who`, and the suggestion in `next` and `start`, with what is recorded | 2a | B1, B2, the executor's first tasks |
| B4 | The settings, their commands, and the rules on who may set them | 2a | B3 |
| B5 | A step's suggestion on the page | 2a | B3, B4 |
| B6 | Results in the ranking, and the gaps on the sprint's page | 3 | the metrics' tasks |

## 14. Open questions

1. **Do capabilities come before the level (§4)?** *Recommended: yes. One who can do the whole step is worth a higher
   level, and a highest level can be set where it isn't.*
2. **Is the session bound to the suggestion for a review, unless that member can't be started (§8)?** The overall
   design lets it choose freely everywhere. *Recommended: yes, as it may be the one who wrote the change.*
3. **Is the level raised after three failed rounds, to one above whoever built them, unless the workflow says another
   number (§4)?** *Recommended: yes. With five rounds as the limit, two are left for the stronger member.*
4. **Are three settings enough, with no "prefer this member" (§6)?** *Recommended: yes. A workflow can name a member for a
   kind of step, and a preference would often lose to the level anyway.*
5. **Does a member with fewer than ten results count as good (§9)?** *Recommended: yes. Otherwise new members never get
   work.*
