+++
id = "01a29527-9763-763b-899c-075557078a72"
number = 517
title = "Release 0.52.0: merged, tagged, published"
status = "approved"
tasks = ["ATM-1160"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T20:32:09Z
updated = 2026-12-20T20:32:19Z
+++

Release 0.52.0, after CR-515's approval: no code changed, only the release's bookkeeping.

- PR #89 (code-reviews-that-work into main) merged once CI was green, merge commit 022555bf.
- Tag v0.52.0 on origin/main, pushed; the Release workflow passed and drafted atm 0.52.0, which Hakan published.
- The commits in range record the PR on the tasks (atm vcs pr) and its merge (atm vcs pushed).

To check: the published release, and that the Homebrew and skills workflows ran from it.
