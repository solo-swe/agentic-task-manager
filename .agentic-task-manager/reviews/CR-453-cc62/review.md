+++
id = "01a28aed-bbed-71b2-85e3-7f236deacc62"
number = 453
title = "Review rounds and task branches: why the branch, and what follows"
status = "changes_requested"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:52:45Z
updated = 2026-12-18T23:30:10Z
+++

The analysis you asked for in the loop: why we wanted a branch per task, before deciding how agents work once every round is a commit range. This round is the document only, `docs/review-rounds-and-branches.md`. No code has changed yet.

**What it finds**
- On a shared branch a task's change is never one commit's tree, so every model has to pick commits and rebuild a tree. Rebuilding is the root of §3.1's problems. The branch removes the picking, and a refusal is only a guard for when no branch was used.
- Merging the task branch into the sprint branch never touches its rounds, so "merge at once" or "merge on approval" is about what the sprint branch means, not about rounds.
- The case the branch doesn't settle is the base moving (the sprint branch merged in, or a rebase). It is solved as GitHub and Gerrit do: a round's base is the merge base with the target branch, and between rounds the hunks that came from the base are marked, as Gerrit's "rebase edits" are.
- A worktree per agent, reused across tasks, instead of one per task: a fresh worktree here costs a full Rust build and a pnpm install. atm already handles worktrees for task data (T-204).

**To decide (§7)**
- Merge on approval (recommended) or at once.
- A worktree per agent (recommended) or per task.
- The target branch a round's base is measured against.
- Plus a proposed new task, for atm to create the task branch on claim and merge it on approval.

Once you've decided, ATM-1071 goes on with the changes §7 lists.
