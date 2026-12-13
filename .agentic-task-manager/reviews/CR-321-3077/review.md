+++
id = "01a26457-1369-7675-bb7e-82631dc73077"
number = 321
title = "A task's files include the paths its text mentions"
status = "approved"
tasks = ["ATM-958"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T09:02:37Z
updated = 2026-12-11T09:18:44Z
+++

`Task::files()` now returns an owned list. It starts with the files listed on the task, then adds the project paths its description and notes mention, in the order they first appear, with no duplicates. `Task::listed_files()` returns only the stored list, the same as `files()` did before. Writing a task still stores only the listed files.

**What counts as a mention** (`crates/atm-common/src/task/mentions.rs`):
- Inline code, or a Markdown link's target, outside fenced code blocks.
- The place in the file is dropped: `#…`, `?…` and `:40`.
- It must read as a project path: a folder path or a file name with an extension that starts with a letter. That rules out commands, flags, keys, versions (`0.41.0`), names in code (`Task::files()`), URLs, and absolute or `..` paths.
- Known noise: a dotted name in backticks such as `task.files` reads as a file.

**Caller by caller** (please check these choices):
- **Full list:**
  - `task details` (text): lists the mentioned files after the listed ones.
  - Component suggestions: `task add` and `task edit --components auto`, and the suggestion line.
  - Assigning a new component's globs to tasks.
  - The review watch's mapping of files to tasks.

  Note that a task linking a design document under a component's globs (for example a `docs` component) now gets that component under auto.
- **Listed only:**
  - The `vcs commit --dir` refusal. It is a hard stop, and its message says the other task "lists" the file. A document that task only mentions shouldn't block your commit.
  - doctor's "its files match no component" warning and its check for missing files, because a mention may name a file the task deleted.
- **Unchanged:** the dashboard and `--json`. They serve the task as stored, so `files` is still the list as written. The mentions show in the description there anyway.

`docs/agent/tasks.md` now says this. Because that changes `docs/agent/`, the agent sandbox should run before the release PR.

**Checks run:**
- clippy and fmt.
- Every unit test.
- Coverage still at 100% in every crate.
- The CLI suite (959 pass) and `test:checks`.
