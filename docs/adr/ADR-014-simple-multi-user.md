# ADR-014: Simple multi-user, several people on one shared branch

- **Status:** accepted, 2026-12-11 (ATM-900); a first step before [ADR-011](ADR-011-supported-multi-user-workflows.md)
  and [ADR-012](ADR-012-atm-changes-for-multi-user-workflows.md), which stay the advanced design (sprint *Advanced
  Multi-user*, ATM-838)
- **Context:** a few people, each with their own agents, work on one project and one sprint. atm records who acts as
  an agent session (`claude:0f56a916`) or a person's git name, keeps claims per clone (in the git common dir), and
  merges `tasks.json` task by task with its merge driver (the side whose status is further along wins a task's
  progress fields, else the newer `updated_at`)

## Decision

### 1. The workflow

1. The team works on **one shared branch** for the sprint (for example `team/<sprint>`). *Replaced by
   [ADR-015](ADR-015-ci-on-every-branch.md): it was named outside CI's `dev/**` so a push ran no CI; now CI runs on
   every branch, except a push that changes only the task folder.* The project says so: `atm project workflow set <type> --shared true`
   (`meta.workflow.shared`), which the skills read.
2. Each person's loop **pulls before taking a task and pushes its start at once** (`tasks.json` alone, committed), and
   **pushes its done status with its work**: `tasks.json` is committed once more before each push, so the others'
   dependents become ready after their next pull. Conflicts stay small and are resolved locally as they come:
   `tasks.json` by atm's merge driver, which every clone registers with `atm db init`.
3. At the end, one person pulls once more and merges the branch into the release branch (pull-request workflow:
   push, PR, CI, merge) or into `main` locally (direct workflow), resolves conflicts and pushes.

### 2. The person, recorded at start and at done

From now on (no backfill), a start (`atm task state … in_progress`, `atm loop next --claim`) records
`started_by_person`, and a done `completed_by_person`: `{name, email}`, the working copy's version-control user, beside
the actor (`started_by`, `completed_by`) atm records today. An agent's start records its session and the person whose
agent it is; a person in a terminal is both. Without a configured user nothing is recorded (the actor still is).

- It comes from the **`Vcs` abstraction** (`VersionControl::user`, git's `user.name` and `user.email`), not from git
  directly; `atm_lib::actor::user_identity` asks it too.
- A new start keeps the start's person and drops the done's; going back to to do drops both, with the rest of the
  attempt. The merge driver moves them with the status (they are progress fields).
- `atm task details` shows the person by name after the actor (`by claude:0f56a916 (Ana Lima)`), its `--json` the
  whole field; the dashboard's details panel shows the name. The email is what identities match on later
  (ADR-012 §4): it is **personal data in the repository** ([security-architecture.md](../security-architecture.md)),
  as it already is in every commit's author.
- A start's person is the first step towards assignment: ADR-011's W4.1 (starting a task makes it yours) and
  ADR-012's `assignee` start from it.

### 3. The problems it solves

1. **Two loops starting the same task.** `atm loop next` picks deterministically, and a start lives only in the local
   `tasks.json` until it is pushed. The loop pulls before taking a task and pushes the start at once. A rejected push
   means pull: if the merge gave the task to the other start (the newer one wins its progress fields), atm drops the
   local claim the next time it reads the claims (`drop_overtaken_claims`), so its lease can't later send the other's
   task back to to do, and refuses the overtaken agent's own commands on it (done, block, release, fail, heartbeat;
   a review's moves cover their tasks whoever started them) with a message saying whose it is now; the loop
   takes the next task. Its commits stay; the user decides what becomes of them.
2. **Done pushed a task late.** The done status goes into `tasks.json` after the task's commit, so it would wait for
   the next task's commit: the loop commits `tasks.json` once more before each push.
3. **Code reviews of a range on a shared branch** include the others' commits. What works: `batch` (the end-of-sprint
   review, of the sprint's tasks), `none`, and `async` or `blocker` reviews of a document (`--file`) or of a range a
   task's commits alone make (`BASE..HEAD` with no one else's commit in between, which a person checks before
   opening it). A review of a task's own commits among others' (a list of commits instead of a range) is left for
   later (ADR-012 §7).
4. **Claims on another clone.** Checked in the code: atm never sends back to to do a task in progress whose claim is
   another clone's. Expiry (`drop_expired_claims`) acts only on the local store's claims, and a task with no local
   claim passes the holder check (`check_holder`). The gap was the other way round (problem 1): a local claim whose
   task a merge gave to another start, now dropped.
5. **Smaller points.**
   - *Archiving* (`atm db archive`) is done by one person only, at the end of the sprint, so two archives don't move
     the same tasks twice; the others leave `meta.archive.auto` false or relay the hint.
   - *`blocked --on user`* means any of the people: whoever answers first answers (`atm task state … todo --answer`),
     after a pull.
   - *Shared files* (the changelog, `WHATS-NEW.md`, the version) are written once, in the release task, not by every
     task, so they don't conflict on every merge.

### 4. Left out, for ADR-011 and ADR-012

A people roster and pods (ADR-012 §1), task ownership and assignment (§2, §3.2), several active sprints (§3.1), "the
user" meaning a given person (§3.3), reviews asked of a given person (§7), a sync interface in atm (§5.3: the skills
run git here), and the claims shared over git (§5.2).

## Consequences

- A team can share a sprint today with no new concepts: one flag, the skills' steps, and the person on each task.
- `tasks.json` holds people's names and emails; the security document says so.
- Two starts of one task are caught at the first pull, not prevented: the loser's agent may have done some work. The
  start pushed at once keeps that window to the time between a pull and a push.
- The skills, not atm, pull and push: a harness without git access can't follow the workflow.
