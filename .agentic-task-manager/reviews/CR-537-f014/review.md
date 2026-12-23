+++
id = "01a2a0f5-93b9-701a-83fa-c2fe581af014"
number = 537
title = "The inbox’s add, discard and restore through the task routes"
status = "approved"
tasks = ["ATM-1182"]
author = "claude:1e915263"
reviewers = []
baseline = "72bdb81e19b8709e76ccd1faf4ac43f7f4cab576"
created = 2026-12-23T03:32:58Z
updated = 2026-12-23T05:30:18Z
+++

The inbox's add, discard and restore now go through the task routes, as docs/inbox-as-tasks-design.md §6 asks. The inbox has no routes or app commands of its own any more, except *Asked of you*.

**Routes (atm-api `routes/edits.rs`)**
- `POST …/projects/<p>/tasks` `{collection: "inbox", text}`: adds an inbox item as the user (atm-lib `inbox::add_from_page`, which calls `inbox::add`). A task of the tasks collection is refused (`atm task add` adds one).
- `PUT …/tasks/<key>/status` `{status: "discarded", reason}` or `{status: "created"}`: moves an inbox item (atm-lib `inbox::move_status`). The key is read as an inbox item's reference (`KEY-IN-n` or `IN-n`). A move to `injected`, a discard without a reason and a restore with one are refused (400).
- `PATCH …/tasks/<key>` is unchanged. `route()` maps a method and a resource to `Add`, `Edit` or `MoveStatus`; a known resource with another method gets 405, anything else 404.
- Removed: `GET …/inbox`, `POST …/inbox`, `PATCH …/inbox/<IN>`, `…/decisions` and `…/replies`. `routes/inbox.rs` keeps only `inbox/asked`.

**atm-lib `inbox.rs`**
- `NewItem`, `ItemEdit`, `ItemDecision(Kind)`, `decide`, `ItemReply` and `reply_to` are gone.
- They are replaced by `NewTask {collection, text}` and `StatusMove {status: InboxState, reason}`, both `deny_unknown_fields`.

**App**
- `project_inbox`, `add_inbox_item`, `edit_inbox_item`, `decide_inbox_item` and `reply_inbox_item` are gone.
- New commands `add_task` and `move_task_status` follow the routes (I27). The capability and the build manifest are updated to match.

**Dashboard**
- `api/inbox.ts` keeps `loadAsked` only.
- `task-edits.ts` gains `addInboxItem` and `moveItem`, used by `InboxView` and `ItemMoves`.
- `ipc.ts` no longer maps `…/inbox`. The changes' `area` is `reviews` or `tasks`.
- The e2e fixture plays the task routes and commands.

**Docs:** `multi-project-api.md` §2.10 is rewritten as the task changes; `security-architecture.md` I11 and I27, the reply entry and the checks are updated.

**What to check**
- That `move_status`'s refusals are the right kinds: a task's key is Invalid, a restore of an open item is Refused, an agent's restore is Refused.
- That the 405 message and `takes_changes` no longer list the inbox.
- A POST to `inbox/asked` is now 405, like any read, where it used to be 403.

**Checks run:** Rust tests (3678), clippy, fmt, svelte-check, vitest unit and integration (3314) and checks (1110); the CLI suite and the inbox and task-edit e2e specs (results in the round note if anything fails).
