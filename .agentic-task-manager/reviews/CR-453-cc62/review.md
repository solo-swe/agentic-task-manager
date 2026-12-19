+++
id = "01a28aed-bbed-71b2-85e3-7f236deacc62"
number = 453
title = "Review rounds and task branches: why the branch, and what follows"
status = "open"
tasks = ["ATM-1071"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T20:52:45Z
updated = 2026-12-19T00:08:21Z
+++

The class diagram in §3 is rewritten for the current model:
- grouped by area;
- a round holds only its commit, and the review derives where each round starts and the recipes;
- `LineOwner` and `DiffRecipe` are marked derived;
- `CommitOwners` links commits to tasks;
- the Rewrite classes move owners and anchors.
