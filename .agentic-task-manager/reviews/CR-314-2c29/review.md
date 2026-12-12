+++
id = "01a263d8-b016-7453-a32f-e15fee922c29"
number = 314
title = "Unit coverage: the CLI's ordinary commands"
status = "approved"
tasks = ["ATM-951"]
author = "claude:04883633"
reviewers = []
created = 2026-12-11T06:44:34Z
updated = 2026-12-11T06:51:58Z
+++

Step 6 of the plan to 100% unit coverage: the CLI's ordinary commands. atm-cli from 78.47% to 83.39% unit line coverage, atm-lib to 98.77%, floors raised.

What to check:

- **Folder projects in a test folder.** `test_project::project_folder_in` runs `db init`, `db migrate` and the workspaces on a folder project in an atm of memory parts whose state folder and home are the test's own. `folder_in_repository` puts a project on a `FakeRepository` for `vcs commit`.
- **The agent hook's settings through the runtime.** `agent_hooks` takes the settings file. `Harnesses::hooks_file` names it: the project's, else the one in the runtime's home. Before, `atm agents hooks` without `--project` read the process's real home.
- **A key's other users through the runtime.** `check::key_users` opens the other projects the runtime lists. It replaces `Workspaces::key_users`, which read the state folder's files and so missed memory projects.
- **Thin seams:**
  - `labeled` is now `relabeled`, on a labeler given to it;
  - color is `clean_styled` and `painted`, with the setting passed in;
  - `db init`'s text is `init_lines`;
  - `release edit` splits on whether a mark is given, so no branch is unreachable;
  - `loop next` reuses `report_expired`;
  - `option_file` checks the size once, after reading at most a byte past the limit.
- **Fixed on the way:**
  - "1 task use it" now says "1 task uses it", in the unit test and the CLI scenario;
  - "relabelled" is now "relabeled";
  - the CLI suite's layer rule now allows atm-vcs on atm-fs. ATM-949 made atm-vcs depend on it but didn't update the rule, so `layers.test.mjs` was failing.
- **Left for later tasks:**
  - the review commands' git paths: ATM-952;
  - listen and the claim watcher: ATM-953;
  - the service, `process.rs`, `detach.rs` and claim hold: ATM-954;
  - `main.rs`, `output::init`, and the process-folder reads in `labeled` and completion: ATM-955.

Checks run:
- `cargo fmt`;
- workspace clippy (`--all-targets --all-features -D warnings`): clean;
- every crate's tests: 2595 passed;
- coverage gate: passed;
- vitest checks: 838 passed;
- CLI suite: passed, apart from its known TODO lines.
