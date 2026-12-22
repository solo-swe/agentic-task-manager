+++
id = "01a29d4e-17f8-70e7-b294-509102fc03d1"
number = 526
title = "Notes, the conversation, from and from_project on every task"
status = "approved"
tasks = ["ATM-1169"]
author = "claude:1e915263"
reviewers = []
baseline = "19cc91498a4c77bd31969dbf540e317f0299aa1c"
created = 2026-12-22T10:31:10Z
updated = 2026-12-22T16:48:01Z
+++

The inbox's features on every task (docs/inbox-as-tasks-design.md §4, §10.2), ahead of ATM-1170's migration.

## What to check

- **Notes:** `MAX_NOTE` is 20,000 (questions, answers and reasons share it). Tests that assumed 500 now use the constant.
- **The conversation** (`atm-common` `task/conversation.rs`): a flat `comments` list of entries `{id: c<n>, at, by, reply_to?, text?, issue?, resolved?, from_project?}`, folded into threads by `Task::threads()`.
  - A thread is an issue while its latest `issue` tick says so. A resolution is an entry `{reply_to, resolved: true}`, with no text.
  - `may_resolve`: whoever started the thread, or any person. An agent never resolves another's.
  - Waiting on is derived: an open issue started by someone other than `created_by` waits on the requester. One started by the requester waits on the project. Discussions never wait.
  - Nothing is edited or deleted.
- **Who may write:** the collection's policy has a new `comment` rule, `Anyone` for both collections, checked in atm-lib's `changes/conversation.rs`. Writing on an archived task is refused.
- **`from`:** `Source` is an inbox item (IN-n, until ATM-1170) or a task reference. `atm task details` shows *made from* and *made into*; the second is read from the other tasks' `from`. `from_project` is a task field.
- **CLI:**
  - `atm task comment <id> --body|--body-file [--reply-to c3] [--issue|--no-issue] [--agent] [--json]` and `atm task resolve <id> <thread>`. With `--json`, each prints the thread as it is now.
  - `atm task details` shows the conversation section, and its JSON has `threads` and `made_into`.
- **Routes:** `POST …/tasks/<key>/comments` `{text, reply_to?, issue?}` and `POST …/comments/<thread>/resolution` `{}`.
  - Both are in `takes_changes`, so they sit behind the same checks as the inbox's (token, Origin, JSON, 1 MB), as the user.
  - The body is atm-lib's `CommentRequest`: `deny_unknown_fields`, and `from_project` is skipped, so a page can't write as another project.
  - `docs/security-architecture.md` I11 is updated. `serve.test.mjs` tests the guards.
- **Schema:** `from` items are any string now (task references or IN-n). `from_project`, `comments` and a `Comment` $def are added.

## Decisions to look at

1. **Comment IDs are `c<n>` per task.** Two branches can both add `c3`, and a merge of `tasks.json` would then hold two entries with the same ID. That's fine on the items store (one writer per item). On json-git it is the same risk as review comments. Say if you want UUIDs instead.
2. **No app commands yet** for the two routes. The dashboard calls neither until ATM-1172, so I left a note there: they need build.rs's manifest, the capability and the bindings (I27).
3. **`from_project` on a comment** has no CLI flag yet. It is set by whatever adds across projects (ATM-1170 and ATM-1171).
4. **The skills don't pre-approve** `atm task comment` or `atm task resolve` (`skills/claude-code.json`): adding a permission felt like your call. The only skill change is the notes limit in `atm-do-task`, which means **the agent sandbox must run before the release PR**.
5. **Dashboard views:** the derived task views (query/view.rs) don't carry `threads` or `made_into` yet. They come with ATM-1172.

## Checks

- nextest: 3632 passed. Clippy is clean, and fmt has been run.
- CLI suite: 1088 pass, 0 fail.
- Dashboard: `test:checks` 1100 passed, svelte-check 0 errors.
- `ast-grep scan` flags one type, `Written` in `crates/atm-review/src/folder/tests/committed.rs`. That file was already there and this change doesn't touch it.
