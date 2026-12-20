+++
id = "01a292aa-bfd0-750b-b503-17b91978b08e"
number = 506
title = "Agents find the skills: atm-resume, docs that lead with skills, situation triggers"
status = "approved"
tasks = ["ATM-976"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T08:56:33Z
updated = 2026-12-20T08:58:19Z
+++

An agent took over a project and ran atm by hand without noticing the skills (ATM-IN-48). This makes the skills the obvious path.

**A new skill: `atm-resume`** (`skills/atm-resume/SKILL.md`)
- Triggers on "where are we", "take over", "continue" and "resume", on a new session in an atm project, and before running `atm task state` by hand.
- Steps:
  1. `atm status`.
  2. Start the review watch, then read `atm review inbox`.
  3. Take over the earlier session's work. A task whose claim ran out is taken through do-task or the loop, which takes its open reviews too (ATM-1155). A task held by a live claim is left alone and named to the user. Tasks handed back from review come first.
  4. Hand off to `/atm-do-task`, `/atm-loop-tasks` or a planning skill.
- Pre-approved for reads and the watch only, with no status change. The do-task and loop skills make the changes, under their own rules.
- It needs atm 0.52.0, the release that ships taking reviews with a task.
- **Not yet:** `atm review adopt` does not exist yet (ATM-1156). A note on ATM-1158 says to add the adopt step to Step 3 once it does.

**Docs lead with skills**
- `docs/agent/commands.md` now opens with "Start with the skills". Each section (Reading, Working on a task, Pushing, Defining work) names its skill first.
- atm suggests no AGENTS.md text today, so the rules every agent reads (`docs/agent/rules.md`, `atm docs rules`) gain "Work through the skills" in its place.

**Situation triggers** in the descriptions:
- do-task: before running `atm task state` or `atm loop next` yourself, when a review of your task is decided or a comment arrives, or when a task comes back from review.
- loop-tasks: when asked to keep working through the sprint.
- push: before running `git push` or `gh pr create` yourself.

**Security:** this adds an entry in `docs/security-architecture.md` (a written skill review). The agent sandbox still has to run before the release PR merges.

**Tests:** `skills.test.ts` now expects nine skills. New tests cover the resume skill's rules and pre-approvals, the triggers, and the reference leading with skills. test:checks 1097 passed, nextest 3428, CLI suite fail 0.
