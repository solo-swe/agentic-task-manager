+++
id = "01a28b11-6d21-7516-8460-9c4af1a79353"
number = 456
title = "Design: live reviews without rounds"
status = "approved"
tasks = ["ATM-1123"]
author = "claude:04883633"
reviewers = []
created = 2026-12-18T21:31:44Z
updated = 2026-12-19T02:57:51Z
+++

The design for ATM-1123, before building it. A live review with no rounds touches the review record, comment placement, approvals, `done`, the CLI and the page. Four things the task leaves open decide that build, so here they are first.

- **§2, what is compared:** a worktree, and *against* a commit or a branch. `HEAD` is resolved to its commit when the review is opened (read live, it would empty the diff at each commit). A branch is compared from its merge base, worked out at each look.
- **§3, comments:** no round. Each is placed at each look by its quote: still at its lines, else found nearest them (`find_quote`), else outdated. The price: a quote no longer unique can land on the nearest copy.
- **§4, approval:** keeps `approved.diff` and its SHA-256, against the resolved commit. `done` compares as today, so the agent committing its work doesn't make the approval stale. A hidden ref is the alternative; it isn't pushed.
- **§5, ending:** an unapproved live review becomes round 1 of an ordinary review, its chains placed there.

Three questions at the end, each with what I propose. Once you've decided them, I build it in this task.
