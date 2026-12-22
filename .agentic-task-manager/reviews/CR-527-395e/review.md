+++
id = "01a29d5d-d9d6-755d-a86c-460b1788395e"
number = 527
title = "Task editing in the dashboard, for both collections"
status = "approved"
tasks = ["ATM-1171"]
author = "claude:1e915263"
reviewers = []
baseline = "7c9fd26fec3915b5dd88614f42bb6dbf2c535ea4"
created = 2026-12-22T10:48:23Z
updated = 2026-12-22T17:05:14Z
+++

Task editing in the dashboard, for both collections (ATM-1171).

**What it adds**
- **Edit mode in the details.** An *Edit* button in the header opens a form in place of the sections. The form has:
  - the name;
  - the description, with a Write and a Preview tab (the preview is CompMD, as the details render it);
  - type and priority, for the tasks only;
  - labels, comma-separated;
  - dependencies, related tasks and files, one per line.

  Save sends only what changed, then reloads. Cancel or Escape leave without saving. atm's refusal is shown in the form, and the draft is kept. Showing another task leaves the form. The button appears only when the task can be edited: never for an archived task, and never for a decided inbox item.
- **The route.** `PATCH /api/v2/workspaces/<w>/projects/<p>/tasks/<key>`, in `takes_changes`, so it sits behind serve_request's guards (Host, Origin, session token, JSON, 1 MB). The body is an `EditForm` read with `deny_unknown_fields`, and the route acts as the user. Methods other than PATCH get 405.
- **The app command.** `edit_task` mirrors the route (I27). It is in build.rs, the capability and `app_commands!`.
- **atm-lib.** `edit_by_form` takes whole values and turns them into the existing `TaskEdit`:
  - a value equal to the current one is dropped;
  - each list becomes add/remove differences;
  - a blank name is refused;
  - references are resolved as `atm task edit` resolves them, and the cycle check still applies.
- **atm-common.** `Policy.edit_window` (`EditWindow::Always` for the tasks, `WhileOpen` for the inbox), checked by `require_editable` in `edit_with`. It applies to `atm task edit` too.

**Decisions to check**
- The "while open" rule for inbox items is enforced in atm-lib for the CLI as well, not only in the page.
- The form sends whole values, and the difference is worked out inside the same change. A stale page can't remove what it never saw, and the edit still lands as one change.
- An emptied list leaves `[]`, as `--remove-label` does today.
- Type and priority are sent only when they change, and never for the inbox.
- `project_as_user` (shared by the conversation and edit routes) now returns a boxed refusal, to satisfy clippy's `result_large_err`.

**Tests**
- atm-common: `a_finished_task_is_edited_only_where_the_window_is_always`.
- atm-lib: `edit/form/tests.rs`, covering each field, nothing sent, the diffing, a blank name and an unknown reference.
- atm-api: `routes/edits/tests.rs`, covering path matching, the user's edit, each refusal writing nothing, and an inbox item (403 when decided, 200 when open).
- App: `commands/edits/tests.rs` and `the_edit_command_writes_the_task_as_the_user_and_only_from_the_apps_page`.
- serve.test.mjs, "a task's edit (ATM-1171)…", checks that each of these is refused:
  - no token, or another token;
  - another origin;
  - a form body;
  - an unknown field (status, claimed_by);
  - a list;
  - a body over 1 MB;
  - a blank name;
  - an unknown dependency;
  - v1's path;
  - DELETE.

  It then checks that the edit is written and the status is untouched.
- Dashboard:
  - unit tests `task-edit.test.ts` and `api-task-edits.test.ts`;
  - component test `TaskEditor.component.test.ts`, for the form and the details' Edit button;
  - e2e `task-edit.spec.ts`, which saves an edit and shows a refusal. The fixture plays the PATCH.

**Docs**
- security-architecture.md: I11 covers the PATCH route and I27 the `edit_task` command, each with its checks.
- layered-architecture.md: `edit_by_form`, and the edit window on `edit_existing_task`.

**Checks run**
- nextest: 3645 passed.
- clippy (`-D warnings`): clean.
- fmt: run.
- Dashboard: unit 2412, integration 955, checks 1105. svelte-check and ESLint clean.
- Playwright on task-edit, detail and inbox: 47 passed.
- CLI suite: 1089 pass, 0 fail.
