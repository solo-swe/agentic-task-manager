+++
id = "01a26383-7529-7090-af55-3bf356cc5767"
number = 311
title = "atm-lib unit-tested case by case, to 98.67%"
status = "approved"
tasks = ["ATM-948"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T05:11:29Z
updated = 2026-12-11T05:12:29Z
+++

atm-lib's cases unit-tested, from 96.69% to 98.67% unit line coverage (floor raised; atm-common 99.68 and atm-vcs 100 on the way). Two commits: 0340109 (review pages, the listener, review commands, doctor, check, edit, summary, task details, lifecycle, time spans) and 1265c74 (the rest).

What to check:

- **One behavior change:** `StoreMaintenance::migrate` takes the state folder whose default workspace it joins (`Option<&Path>`) instead of a bool. Before, `atm db migrate` registered the project in the user's own state folder read from the environment, whatever the project's runtime said. Now the CLI passes the project's `state_dir()`. Same folder in production, and a test's own in tests.
- **Seams:** the working copy's reviewable paths are a function of their own (`reviews::live::reviewable`). Folder projects are opened in unit tests on a `MemoryRuntime` with a state folder in a `TestDir`; this covers joining the default workspace and the agent at work in a folder.
- **Each case tested, case by case,** listed in the handoff's "ATM-948: atm-lib's cases" section. Among them:
  - decisions made in another worktree, for every command;
  - a finished task's missing files;
  - code reviews' standing per task;
  - the timeline's reviews;
  - time waiting on you (blocks on the user, a review waiting now, periods with no work).

**Left, each with its task:**

| What | Task |
|---|---|
| The listing in every working copy | ATM-952 |
| The real file watcher | ATM-953 |
| `actor.rs` | ATM-955 |
| Another project's dependency from a memory project, which hangs | ATM-957 |
| The merge driver's base branch from git, and single lines | ATM-956 |
