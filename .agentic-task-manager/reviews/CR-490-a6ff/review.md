+++
id = "01a2918f-4287-702e-a058-1d134abba6ff"
number = 490
title = "What is behind a line: the model, the route, atm code annotate and the review page"
status = "approved"
tasks = ["ATM-1133"]
author = "claude:04883633"
reviewers = []
created = 2026-12-20T03:46:54Z
updated = 2026-12-20T04:27:43Z
+++

What is behind a line (ADR-018 §4.8): the tasks that wrote it, the review rounds it went through, the comments on it.

- **The model** (atm-review `code_review::annotation`): a line's owner and history from blame and `git log -L`, its rounds and its chains (on the line as it is, or on an earlier version).
- **The project** (atm-lib `reviews::annotations`): rounds and anchors from the review store; with `lines`, the tasks' names, reviews' titles and each comment's author and first line (120 characters). At most 200 lines in full at once.
- **Entry points**: `GET …/annotations?path=&at=&lines=` (v2 only), the app's `project_annotations` command, `atm code annotate <path>[:<a>-<b>] [--at REV] [--json]`. Security entry updated.
- **The review page**: an *Annotations* toggle in the document bar (off by default, kept with the layout). On, the line under the pointer shows a button for its tasks, its reviews and its comments, each only when it has some. One item opens at once in a tab of its own; several open a list. Text shows as text.
- The `atm-do-task` skill tells agents to run `atm code annotate` before changing lines whose history matters; `skills/claude-code.json` pre-approves it.

What to check: the buttons' place left of the + (the gutter is wider with Annotations on); a working or files round isn't annotated (its side is a tree); a live review's now is the working copy. Screenshots in `docs/test-reports/ATM-1133/`.

Not here: a line with no task doesn't name its commit's author; the CHANGELOG and What's new entries come with the sprint's version bump.
