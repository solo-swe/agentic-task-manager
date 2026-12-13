+++
id = "01a261d3-db11-76f0-9a57-3c5a8b78bf38"
number = 297
title = "The project settings a typed ProjectInfo"
status = "approved"
tasks = ["ATM-934"]
author = "claude:04883633"
reviewers = []
created = 2026-12-10T21:20:03Z
updated = 2026-12-10T22:00:01Z
+++

The task file's `meta` is now `ProjectInfo`, a struct of typed fields, read and written through `json_record`, as you asked in CR-287. The handoff's ATM-934 section has the full account.

## What to check

- `crates/atm-common/src/project_info.rs` (with `entries.rs` and `workflow.rs`):
  - Types for the project's own values:
    - `ProjectUid`: the project's own ID, `meta.id`. It is not the workspace's `ProjectId`.
    - `ProjectKey`, and `Creation`: a date or an instant.
    - `Workflow` with `WorkflowType` and `TrailerRule`.
    - `TermEntry` for the vocabulary lists, `LabelEntry`, `Tombstone`, `ArchivePolicy`, `LeaseMinutes`, `DashboardListing`.
    - The sprints, releases and components, which are already typed records.
  - The time fields are `Instant`s.
  - Fields atm doesn't know are kept in place. A field of the wrong type reads as absent and is written back as it was.
- `ProjectRecord` drops `meta()`, `setting`, `meta_mut` and `stored_meta` for `info() -> &ProjectInfo` and `set_info`.
  - Its setters take the types.
  - `from_value`/`to_value` are gone: it is read and written by serde.
- `Vocabulary::of_info(&ProjectInfo)` replaces `of_meta(&Map)`.
- The REST snapshot serializes `ProjectInfo`. The served `meta` and `vocabulary` JSON are the same, and svelte-check passes on the regenerated types.
- A pitfall worth a look:
  - Calling `T::deserialize` on a `json_record` type picks serde's remote reading, which skips the `Layout`.
  - `<T as Deserialize>::deserialize` is the right call.
  - The CLI suite caught this. A unit test now covers it, and the handoff explains it.

## Raw JSON kept on purpose

- `atm db doctor` and the merge driver read the document as it is: that is how doctor names a wrongly typed `meta` field.
- `Vocabulary::of_stored` serves the migrations and the strict read.
- `MemoryStore::new(.., &Map)` is the test seam about 58 test files use. It reads the map into `ProjectInfo` inside.
- `--meta-file` keeps its JSON document on the create path.

## Behavior

Task files are written back byte for byte, and the REST JSON is unchanged. The changes:

- **`meta.key`**: a key that isn't valid reads as none. `project key set` no longer moves it into `key_history`, and doctor still warns.
- **`meta.logo`**:
  - A logo that isn't text names no logo, so the usual places are searched.
  - `atm project logo --json` prints `"set": null` for it.
- **Lists**: a label or vocabulary entry that isn't an object or text is dropped once its list changes.
- **`--max-rounds`**: a value below zero is refused before the change starts, with the same message.

## Checks

| Check | Result |
|---|---|
| clippy | clean |
| tests | 2288 pass |
| repository checks | 838 pass |
| svelte-check | 0 errors |
| CLI suite | 0 failures |
