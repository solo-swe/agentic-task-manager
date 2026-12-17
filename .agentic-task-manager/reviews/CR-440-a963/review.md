+++
id = "01a28303-cc0c-71ae-ab3c-e4a84bcfa963"
number = 440
title = "Analysis: Code Reviews That Work"
status = "open"
tasks = ["ATM-1106"]
author = "claude:04883633"
reviewers = []
created = 2026-12-17T07:59:53Z
updated = 2026-12-17T07:59:53Z
+++

The sprint's analysis, `docs/code-reviews-analysis.md`: every task in the sprint read in detail, the causes found in the code, CRUX, Crit, GitHub pull requests, Google's Critique and Jira workflows compared, and one plan. Nothing is built and no task is changed.

**The executive summary (§1)** has the proposal and a table of 13 changes. Most of the problems come from four causes:
1. **A round isn't a commit.** A files round is rebuilt from an empty tree and its diff, so its images, data files and binary files are missing (ATM-1105, ATM-IN-44). Own commits are told from other work by the words in commit messages. Proposal: rounds as recipes (ATM-1071) plus a snapshot commit on top of `HEAD` for files and working rounds.
2. **The page anchors to the wrong thing.** A comment is anchored to one round while the page shows a view across rounds, so atm refuses it. A draft is placed by an index into the diff's blocks, so an update moves or drops it.
3. **Every action reads all 439 review folders, then reloads the whole review and recomputes its diff.** Measured here: 138 ms for a one-round review, 597 ms for CR-422 (the chart in §3.4).
4. **Ownership and approvals are tied to sessions and states, not facts.** Proposal: a review belongs to its task, and an approval counts until a new commit (GitHub's stale-approval rule).

**What to check**
- That the causes in §3 match what you've seen.
- The comparison in §4: what to take, what to leave. Public material on CRUX is thin, and the document says so.
- The build order and the proposed task changes in §6: three new tasks, changes to ATM-1071, ATM-1105 and ATM-745, and new dependencies.
- The five questions in §7.

It renders in the document viewer: five Mermaid diagrams, a wireframe of the proposed review page, and a chart. The repository checks pass (955).
