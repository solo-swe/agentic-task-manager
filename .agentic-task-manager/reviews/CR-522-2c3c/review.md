+++
id = "01a29673-8117-710f-914d-fda6b3652c3c"
number = 522
title = "Collections in the model and the JSON store, the rules reading the policy"
status = "approved"
tasks = ["ATM-1168"]
author = "claude:04883633"
worker = "claude:1e915263"
taken_from = "claude:04883633"
taken_at = 2026-12-22T06:42:20Z
reviewers = []
baseline = "cd28b0a6de88c3b13879ea908acc5d731cc1281a"
created = 2026-12-21T02:34:41Z
updated = 2026-12-22T06:46:03Z
+++

The first build task of [the inbox as a task store](docs/inbox-as-tasks-design.md) (§10.1): the task store holds two collections, `tasks` and `inbox`, and every rule asks the collection's policy instead of "is this the inbox". Nothing changes for tasks.

The range holds this task's three commits: 8feed33, 27db048, and the last one. Other tasks' commits interleave with them and are not this review's: 57ccca1 (ATM-1174, in CR-521), f4e8546 (ATM-1080, in CR-520), and the `chore:` ones.

## What to check

**The model (atm-common, `collection.rs`)**
- `Collection` (`tasks`, `inbox`), with its key infix (`IN`), its fixed statuses (`created` todo, `injected` done, `discarded` skipped) and its `Policy`.
- `Policy` lists the features (claims, sprints, reviews, types and priorities) and who may add, edit and restore.
- `Collection::require(feature)` gives every rule one refusal: "the inbox has no sprints or releases". `require_person` refuses an agent where only a person may act.
- `meta.collection` is read into `Vocabulary::collection`. The inbox's vocabulary has its fixed statuses whatever `meta` says, and no active kind.

**The stores (atm-db)**
- `open_store(config, collection)` opens json-git's `inbox.json` and `inbox-archive.json` as task files.
- No file, or today's inbox shape, reads as an empty collection and is never written over until the migration task.
- The memory scheme holds both collections. `Project::inbox()` and `inbox_mut()` are the second store. A copy of the project on another working copy's tasks has no inbox (`Refused`).

**The rules (atm-lib)**, each reading the policy:
- **State machine:** `Command::feature()` says what each command needs. Start, fail, release, block and unblock need claims. Review, approve, request changes, reject and drop need reviews. Done, reopen and skip are any collection's.
- **The loop:** `loop_order` refuses a collection without claims, so `next_task` does too.
- **Sprints:** every sprint change reads `sprints_vocabulary`, which refuses a collection without sprints.
- **Reviews:** opening a review that names tasks refuses a collection without reviews.
- **Add:** only a person adds to the inbox. A new item takes no type, priority, sprint, release or review mode.
- **Edit:** only a person edits an inbox item. An edit naming a sprint, release, review, type or priority is refused there.

**ADR-019** (proposed) replaces ADR-013 §1.1.

## Tests
- Each rule is tested on an inbox collection: refused, with nothing written.
- A person adding and editing an item works.
- The store per collection is tested on memory (`Project::inbox`) and json-git (`inbox.json` read, the old shape read as empty).
- Existing suites are unchanged: Rust 3483 passed, clippy clean, CLI suite run.

## Left for its first user
**One change on both collections under one lock** (inject: the item's status and the tasks' `from`) is not built here. Nothing writes both collections yet. Today's inject still runs in one change through `ChangeData::inbox`. Build task 3 (the inbox moved) replaces that, and builds the two-collection change with it, so the API is shaped by the one thing that uses it.
