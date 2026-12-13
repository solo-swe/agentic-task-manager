+++
id = "01a261ae-8c4c-71ad-bb94-e27de22425ac"
number = 296
title = "CR-295 round: typed status commands, a typed new task, typed questions and review links"
status = "approved"
tasks = ["ATM-932"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T20:39:18Z
updated = 2026-12-10T20:42:52Z
+++

The round CR-295 agreed: c1, c3 and c5. CR-295 approved round 1, and this is its follow-up, so it gets a review of its own.

What to check:

**c3: `StatusCommand`** (`crates/atm-lib/src/state.rs`). It replaces `Options`, `CommandTexts`, `check_arguments` and `check_resolution`; each command carries its own typed arguments.
- `RequestChanges` and `Reject` require a `NoteText` reason.
- `Block` takes `BlockedOn` (user or agent) and a `BlockCause`: questions and/or a reason, never neither.
- `Skip` takes a `SkipResolution`; a duplicate carries the task it duplicates.
- `Command` stays the plain discriminant, so the guards and the transition table are unchanged.
- The name is `StatusCommand`, not `StatusChange`, because `changes::StatusChange` (the result struct) already exists.
- The CLI's `atm task state` and `atm task review` build it.

**c5: `NewTask`** (`crates/atm-lib/src/edit/new_task.rs`). It replaces `NewTaskFields = Map<String, Value>`.
- It holds `TaskReference` (text, or a placeholder of any JSON type), `ComponentChoice` (auto, or a list of `ComponentId`s), `SprintId` and `ReleaseId`.
- serde reads `--json-file` entries; the CLI builds it from flags.
- `edit.rs` has no `Value` left.

**c1:** `WaitState`, `BlockedTask` and the coordination entries keep `Question`, `Answer` and `NoteText`. `ReviewLink` holds the task's `CodeReviewLink` (flattened) with its status.

Behavior:
- **Refusal order:** a bad option value is refused (exit 2) before the task's state and guards, as agreed, and in a dry run too. The message texts are unchanged, and no CLI scenario needed changing.
- **`task add --json-file`:**
  - a name, type, priority, description, review or `with` that isn't text is refused as `<field> <repr>: expected a text` (it used to be converted to text);
  - a list field given as a string or object is refused as `expected a list` (it used to be split into characters or keys);
  - an invalid sprint, release or component ID gets that ID type's message.
- **Empty reasons:** an empty reason on reopen or skip now notes "Reopened: None" or "Skipped: None".
- **Review links:** a review link without `ref` is served without it (it used to be `""`).

Checks:
- clippy clean
- 2266 tests pass
- repository checks 838
- CLI suite: 0 failures
