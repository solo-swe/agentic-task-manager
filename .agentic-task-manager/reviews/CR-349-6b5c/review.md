+++
id = "01a26d3c-2e5e-717d-907a-c57ae0e86b5c"
number = 349
title = "Printed lines labeled by the command project or folder, no process-wide labeler"
status = "approved"
tasks = ["ATM-991"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T02:29:50Z
updated = 2026-12-13T03:36:55Z
+++

Every line atm prints for people that can name a task is now labeled by the command's own project or folder. Nothing process-wide is kept.

## What changed
- **Labeling is the project's**: `atm_lib::Project::labeled(text)` (`project/references.rs`) shows each task UUID in a text by its key. A UUID it doesn't know is kept. Finding a UUID is atm-common's `ids::first_task_uuid`, with a unit test of its own.
- **The macros** (`crates/atm-cli/src/macros.rs`):
  - `say!(by, …)` prints a line, `esay!` prints it on stderr, and `put!` prints it without the line end. `by` is the command's `Project` or its `WorkingFolder`.
  - `WorkingFolder::labeled` opens the project only when the text has a UUID in it, and leaves the text as it is when there's no project.
  - `println!`, `print!`, `eprintln!`, `eprint!` and `output::emit` only clean now.
- **Gone**:
  - `LABELING`, the process-wide `OnceLock` in `output/process.rs`
  - `LABELER`, the thread-local cache
  - `label_in`, `labeled_with`, `relabeled`, `Labeler`, `task_file_stamp`, `uuid_labels`
  - `output::for_people`
- **Every command** prints such lines through `say!`/`esay!`/`put!`: task, loop, claim, vcs, release, db, inbox, sprint, project, label, component, doctor, the review commands, and the reminders in `cli.rs`.
  - `report_expired` takes the project now.
  - `inbox show` labels by the project the item is in.
- **A repository check** (`dashboard/tests/checks/no-unlabeled-prints.test.ts`) refuses a plain print with arguments, or a bare `output::emit`, in the CLI's files. The exceptions are listed, each with why nothing it prints names a task: workspace, agents, meta, project settings, the service lines in maintenance, `cli.rs`'s help and clap errors, and `Context::dry`.

## A change from the task's text: lines go through the project, not only the folder
The task says every command prints through its `WorkingFolder`. Most commands hold `let project = folder.project()?`, a `&mut` borrowed from the folder, across their prints. So `folder.say(…)` can't compile there. Those lines are printed by the project (`say!(project, …)`). It's the same project the folder opened, so the labels are the same. Lines printed before the project is opened, or after it is released (dry runs, deps, rename, start), go through the folder.

## Please check
- `Context::dry` prints the caller's words, cleaned only. The one caller whose words come from the store (`task state`, which shows the stored ID) labels them first.
- `review show --round` labels its diff, as before (the old global labeled every print).
- `atm project status` still labels inside `status_lines`, and `say!` checks each line again. That's cheap: a line with no UUID isn't looked up.

## Checks run
- atm-cli unit tests: 332 passed, including `a_line_said_names_tasks_by_their_keys_and_a_plain_one_is_only_cleaned` and `a_folder_without_its_project_leaves_lines_as_they_are`.
- atm-lib and atm-common unit tests: passed.
- clippy (atm-cli, atm-lib, atm-common, all targets): clean.
- Repository checks: 891 passed.
- The CLI suite (`node tests/scripts/run.mjs`), the whole of it: every file passed (fail 0). Its only `not ok` lines are the refusals it already marks as known gaps (`# TODO`).
