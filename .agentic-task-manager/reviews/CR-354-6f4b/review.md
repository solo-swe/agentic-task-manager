+++
id = "01a26da9-854a-76d0-bb7b-8efc9ebf6f4b"
number = 354
title = "Every path atm prints is tested in the form atm shows, and printed so"
status = "approved"
tasks = ["ATM-995"]
author = "claude:04883633"
reviewers = []
created = 2026-12-13T04:29:15Z
updated = 2026-12-13T04:53:08Z
+++

CR-348 mechanism S: every output atm makes that names a path gets the test that should have caught the mixed separators on Windows, a path joined from several parts, expecting `shown()`'s form (`/` between every part). Then each output those tests cover goes through `shown()`.

On Linux these tests pass before and after the fix, because `\` isn't a separator there; Windows CI is where they fail on the old code. That's why tests and fixes are in one commit.

## The outputs, each with its test

| Output | Where | Test |
|---|---|---|
| The hook's settings file: install, uninstall, status, and each refusal (not an object, `hooks` not one, unreadable) | `atm-lib/agent_hooks.rs` | `the_settings_file_is_named_in_the_form_atm_shows_a_path` (new); the install test's expected file fixed |
| `atm agents hooks install`'s line | CLI | `without_a_project_the_hook_and_the_skills_are_the_users`: expects `shown()` (Windows printed `C:/…\home\.claude\settings.json`) |
| The merge driver's refusals (an inbox or a review file it can't read) | `atm-lib/maintenance.rs` | the inbox and review-file merge tests: the refusal starts with the file's `shown()` |
| Starting a process: "can't start <program>", the log that can't be opened | `atm-fs/processes/start.rs`, and the fake's refusal reads the same | `a_program_or_a_log_that_cant_be_had_is_refused` |
| The note left in the old state folder, naming the new one | `atm-common/home.rs` | `the_legacy_folder_moves_once_and_leaves_a_note` |
| The drafts store's errors (can't be read, written, made) | `atm-db/draft_store/files.rs` | `drafts_that_cant_be_read_are_said_so`, `a_drafts_folder_that_cant_be_made_is_said_so` |
| Adding a folder: `no_project`'s `folder`, and "not a folder" | `atm-lib/workspaces/membership.rs` | `a_folder_without_a_project_says_so…`, `a_picked_folder_that_isnt_one…` (each refusal's text now checked) |
| `--dir: no folder '…'` | `atm-cli/cli.rs` | `atm_runs_in_the_current_folder_or_says_why_not`: `parent` joined with `child` |
| A folder's project address (`file://…`) | `atm-common/project_address.rs` | `a_folders_address_has_its_path_as_atm_writes_one` (new) |
| `agents install`'s refused folder and `uninstall`'s removed paths | already `shown()` | the two tests that expected `to_string_lossy` (Windows failures 49027842212) fixed |

## Left as they are, on purpose

- **The drafts and watch stores' keys** (`DraftKey::text`, `WatchKey::text`): hashed into file names, never shown. Changing them would lose a Windows user's drafts and cursors, and a project's root already comes in its `/` form (`pathtext::real`).
- **The app's folder dialog** (`choose_folder`): it passes on the system's own pick, and what atm answers about it (`no_project`'s folder, a refusal) is now in `shown()` form.

## Checks

- `cargo nextest` on atm-common, atm-fs, atm-db, atm-lib and atm-cli: 2145 pass.
- `cargo clippy --workspace --all-targets -D warnings`; atm-common, atm-fs and atm-db for `x86_64-pc-windows-gnu`; `cargo fmt`.
- Windows CI on the push: the new tests are where the old code would have failed.
