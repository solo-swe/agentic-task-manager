# ATM-918 handoff: where the domain-model rearchitecture stands

ATM-918 ("Improve the unit tests") includes a project-wide rearchitecture of the domain model, done inside the task and
not split into others. This note says what was decided, what is done, what is left and how the work is checked, so
the next agent can go on from the last commit (`1dc29164`, branch `simple-multi-user-ui-simplifications`).

## The design that was agreed

- **Entities own their stored JSON object and expose typed methods.** `Task`, `Sprint`, `Release`, `Component`,
  `ProjectRecord`, `Inbox`, `InboxItem`, `ProjectEntry` and `WorkspaceRecord` each keep the fields the file has, in
  their order, with what this atm doesn't know kept as it is. A record read and written again is unchanged.
- **No public by-name access at all.** No `get("field")`, no indexing. A generic need gets a narrow method of its
  own. By-name helpers that remain are `pub(crate)` in atm-common.
- **Plain serde structs only for data atm produces** (results of commands, served views).
- **The schemas stay the source** (`crates/atm-common/schema/`); no new dependency.
- **Raw JSON stays only in** the migrations, the merge drivers (`atm-db/src/jsongit/merge.rs`, `inbox_merge.rs`) and
  `atm doctor`'s unchecked read.
- **Entity types live in atm-common;** `Project` and `Workspaces` stay in atm-lib.
- Naming and test rules are AGENTS.md's: types are concrete nouns, no tautological doc comments, no abstraction only
  for a test, tests in their own files (`x/tests.rs`), split by theme.

## The agreed order, and its state

| Step | What | State |
|---|---|---|
| 1 | `ProjectRecord` owned by the store | done (`4c37d384`) |
| 2 | `Task` typed methods, by-name access removed | done (`99e23795`) |
| 3 | Sprints, releases, components and the project's settings typed | done (`2976c4c4`, `bc5d7409`, `a7d891aa`, `ef2459ce`) |
| 4 | Inbox, workspaces | done (`9fc867bb`, `1ea5b013`) |
| 5 | Review and document types in atm-common | done (`3709ecd6`) |
| 6 | Typed served views | in progress: two slices done (`9a26c622`, `1dc29164`) |
| 7 | Front ends take a `Project` / `Workspaces`, tested on the in-memory store | not started |
| then | Rename `document` to `record` (about 340 sites) | not started |
| then | Update `docs/layered-architecture.md` and AGENTS.md | not started |
| then | Unit coverage toward 99%+, all checks, coverage and timing report, open the code review for ATM-918 | not started |

## What exists now (atm-common)

- `task.rs` with `task/{reading,writing,editing}.rs`: `Task`, `TextField`, `ListField`. Free functions in `edits.rs`
  (`add_note`, `touch`, `set_sprint`, `back_to_todo`, `end_attempt`) are still free functions; they should become
  `Task` methods.
- `sprint.rs`, `release.rs`, `component.rs`: `Sprint`, `SprintState`, `SprintField`, `Release`, `ReleaseState`,
  `ReleaseField`, `Component`, `ComponentField`. Made only by the vocabulary (`checked(fields)` is `pub(crate)`), kept
  as the file has them; `to_value()` and `Serialize` fill in `state` (or `paths`) for what is served.
- `project_record.rs` with:
  - `lists.rs`: `set_sprints`, `set_releases`, `set_components`.
  - `settings.rs`: `project_id`, `project_name`, `description`, `created`, `on_dashboard`, `repository`, `logo`,
    `lease_minutes` (with `DEFAULT_LEASE_MINUTES`, `MAX_LEASE_MINUTES`), `key_history`, `set_key`, `next_number`,
    `next_id`, `set_archived_count`, `set_archived_at`, `stored_keep_days`, `has_phases`, the labels
    (`defines_label`, `label_text`, `drop_label`, `rename_label`), `bury` (a deleted task's tombstone), `workflow`,
    `stored_workflow`, `set_workflow`.
  - `terms.rs`: `VocabList`, `rename_term`, `set_terms`, `set_default_priority`.
  - `setup.rs`: `GIVEN_SETTINGS`, `settings_not_given`, `set_given` (what `atm db init --meta-file` may set).
  - `meta()`, `setting()` and `meta_mut()` are `pub(crate)`. `stored_meta()` is still public: the snapshot, the stats
    and `sprints/views.rs` serve the whole settings from it. It goes when those views are typed.
- `inbox.rs` with `inbox/{item,record,view}.rs`: `Inbox`, `InboxItem`, `NewReply`, `ThreadReply`, `ChangedItem` (an
  item after a move), `ShownItem` (listed or shown), `TaskState`.
- `project_entry.rs`: `ProjectEntry`. `workspace_record.rs`: `WorkspaceRecord`, `LookField`, and
  `workspace_record/changes.rs`: `Registration`, `ListedProject`, `ProjectList`, `AddedProject`, `RemovedProject`,
  `PrunedProjects`.
- `review.rs` (moved from atm-review's `model.rs`) with `review/edits.rs` (the `impl Review` edits) and
  `review/requests.rs` (`NewReview`, `NewRound`, `ReviewFilter`, `CommentFilter`). atm-review re-exports them
  (`pub use atm_common::review as model`), so `atm_review::model::…` and `atm_review::store::…` still resolve.
- `document.rs`: `Document`, `DocumentKind`, `DocumentSummary`, `DocumentList` (what atm-docs returns).
- `ids::is_object_id` (moved from atm-vcs, which re-exports it).

The pattern for a command that changes a list in atm-lib:

```rust
let vocab = Vocabulary::of_document(&work.document)?;
let at = sprint_place(&vocab, name)?;
let mut sprints = vocab.sprints.clone();
// change sprints[at] with its typed methods
work.document.set_sprints(&sprints);
Vocabulary::of_document(&work.document)?; // checked again before it is written
```

## Step 6: what is done and what is left

Done: the workspace's project listing and add, remove and prune results; the inbox's items as given out.

Where a front end still needs JSON, the typed result is turned into it at the edge with `to_value()`: atm-api's
adapter (`crates/atm-api/src/routes/source.rs`) and the app's commands (`app/src-tauri/src/commands/`). atm-api's
`Source` traits still return `Value`; typing them, and their fakes in `routes/test_support.rs`, is part of what is
left.

Left, roughly in the order I would take it:

1. ~~**Results that are just the entity after the change.**~~ Done: the component, release and sprint commands
   return `Component`, `Release` and `Sprint`; `list_components` gives `ListedComponent` (the component and its
   `tasks` count), `move_tasks` gives `TaskMove`; the CLI reads them with their methods. A sprint's close report is
   still a map (`Sprint::report`): a typed `SprintReport` goes with the timeline and the stats, which read it too.
2. ~~**Listings with figures.**~~ Done: `list_sprints` gives `SprintOverview`, `list_releases` `ReleaseOverview`
   (with `StageCounts`), both counting with atm-common's `KindCounts`; `sprint_views` gives `SprintViews` /
   `SprintView`, made of `SprintProgress` and `SprintDeadline`, which the summary's `sprint_numbers` uses too (the
   one percent and due-date rule); `release_notes` gives `ReleaseNotes` (`NoteDraft`, `NoteGroup`, `NoteTask`,
   `UnfinishedTask`), `release_views` `ReleaseView`. A note's outcome is now text or none (it was any value).
3. ~~**The inbox's reply and page.**~~ Done: `InboxItem::add_reply`, `inbox::reply` and `reply_to` give
   atm-common's `InboxReply`; `InboxPage` serializes itself, so atm-api and the app no longer build it by hand.
4. **The big views:** the project summary (`summary.rs`), the stats (`stats.rs`, `stats/*`), the task snapshot
   (`snapshot.rs`), the timeline (`timeline.rs`: `events_in`, `across`, `lines` work on JSON), `foreign.rs`'s lookups
   (`Lookup::view` returns `Value`), `workspaces.rs` (`summary`), `workspaces/listing.rs`, `workspaces/look.rs`,
   `leases.rs`, `work.rs`, `shown.rs`, `query.rs`, `review_pages/*`, `code/repository.rs`, `code/pull_requests.rs`.
   `crates/atm-common/schema/api.schema.json` describes these shapes and is the source for the structs.
   Done of it so far: `code/repository.rs` (`set_repository` gives `RepositoryMove`), `code/pull_requests.rs`
   (`record_merge` gives `MergeRecord`, its pending releases `PendingRelease`s served as the same map); a task's
   histories (`attempts`, `blocks`, `review_rounds`, `sprint_history`, `last_failure`) are atm-common's borrowed
   `HistoryEntry`, read by field, so `work.rs`, `stats/time.rs` and the sprints no longer parse them each their way.
   An attempt's `by` that isn't text now reads as nobody (it was its JSON text), as any wrong-typed task field does.
6. ~~**The claims store**~~ Done (`claims`, `completed`, `waiting`, `resolved`, `hints`): atm-common's
   `ClaimsStore` (`claims_store.rs`), its entries `Claim`, `Completion`, `WaitingEntry` and `Resolution`
   (`claims_store/entry.rs`; a wait and a decision are built from the borrowed `Wait` and `Decision`). atm-db's
   `read_claims`, `ChangeData::claims_store` and the memory store give it (`MemoryStore::with_claims` takes the file's
   object by reference); `leases::holder`, `live_claims` and `shown_claims` are gone (`Claim::holder`,
   `ClaimsStore::live`, `ClaimsStore::without_leases`); the loop's rules, the status report, the summary, the sprints,
   delete, commit's `--dir` check, the worktrees and the review links read it by method; `StatusChange.claim` and
   `NextTask.claim` are `Option<Claim>`, every `expired` a `Vec<Claim>`; atm-api's `ProjectSource::claims`, the CLI
   and the app serialize the claims whole, so what is served and printed is unchanged.

   The design (from an inventory of every access):
   - `atm_common::claims_store::ClaimsStore` owns the file's object. `ClaimsStore::from_map` is atm-db's
     `sections_of` moved there: all five sections, in their order, and unknown keys dropped. `to_value` and
     `Serialize` give the object back. `PartialEq` stays order-insensitive, which `store_changed` relies on.
   - Entries are owned entities over their stored object, each with `to_value` and `Serialize`, and each keeps the
     fields it doesn't know:
     - `Claim`: task, agent, branch, worktree, claimed_at, lease_expires_at, renewed_at; `holder(now)`, `renew`.
     - `WaitingEntry`: task, status, waiting_on, questions, review_state, worktree, branch, at.
     - `Resolution`: task, command, answers, reason, by, at, worktree.
     - A completion is only ever inserted, removed or checked by key.
   - A non-object entry reads as an entry with no fields: a claim with no lease, so it has expired.
   - The store's methods go by section:
     - by key: get, insert, remove, contains
     - iteration in insertion order
     - claims: take the expired ones
     - hints: `hint(name)` and `set_hint`
   - The constructors `claim_record`, `completion_record` and `waiting_entry` move from `leases.rs` onto the
     entities.
   - atm-db's `read_claims`, `load_store`, `write_store`, `ChangeData::claims_store` and the memory store take or
     give a `ClaimsStore`. The key migration (`to_keys_format`) keeps working on the raw object, as migrations do,
     through `to_value` and `from_map`.
   - What is served keeps its shape:
     - `list_claims` / `held_claims` / `Member::claims` give `Vec<Claim>`, serialized whole.
     - the snapshot file and the API's and the app's claims lists serialize the same objects.
5. **atm-db's registry** still returns `Map<String, Value>` for a workspace's look (`look`, `edit_look`) and for
   `read_recent` / `write_recent`.

To find what is left: `grep -rn --include="*.rs" -e "-> Result<Value>" -e "-> Value {" -e "Vec<Value>" crates/atm-lib/src`
(without `-c`, which prints every file).

## Behavior changes made on the way

Each was reported when it was made; none was objected to, and none was explicitly confirmed either.

- A field that should hold a list and holds a text reads as no list (five tests had pinned the Python-style reading
  of a text as its characters).
- `Task::rename_in` renames in place and keeps the first of `from` and `to` when a task had both.
- The timeline no longer reads an off-schema `name` on a sprint: a sprint's `id` is its name. The scenario fixture in
  `tests/scripts/scenarios/timeline.json` was changed to name its sprint by `id`.
- Clearing a workspace's name, icon or color keeps the order of the other fields in its file (`shift_remove`).
- The edit commands for sprints and releases return the entity as it is served (with `state`); the file is unchanged.
- Timeline inbox events always carry `key` (they did in production already; only test fixtures lacked it).
- The claims store, on data atm never writes: a section that isn't an object (even a truthy one) reads as empty; a
  claim that isn't an object reads as one with no fields (no lease: expired); a claim's or wait's field of the wrong
  type reads as absent (a `renewed_at` that isn't text falls back to `claimed_at` for the auto-heartbeat, an answer
  or question that isn't text is dropped, a branch that isn't text lists as `-`); `atm claim list` and the claims
  snapshot sort a claim without a task first (it sorted as "None"); an empty `{}` decision outside git is kept for
  its worktree rather than dropped.

## How each step is checked

One at a time, never two suites at once, and never rebuild the binary while the CLI suite runs:

1. `cargo fmt --all`
2. `cargo clippy --workspace --all-targets --message-format short --quiet -- -D warnings`
3. `cargo nextest run --workspace --no-fail-fast --status-level fail --final-status-level fail --cargo-quiet`
   (1,740 tests at `1dc29164`, all passing)
4. `cargo build --quiet`
5. `node tests/scripts/run.mjs`, in the background. Ten `not ok … # TODO` lines in `refusals.test.mjs` are expected;
   the exit code is 0 when everything else passes. One file can be rerun with `node --test tests/scripts/<file>`.

Two things seen in the CLI suite that were not regressions: a single `serve` test failing with `fetch failed` when
source was edited during the run, and `scenarios` and `serve` both killed by the watchdog after stalling together for
about ten minutes (both pass alone).

Commits go through `atm vcs commit ATM-918 --file <each file>`; it adds `tasks.json` and `inbox.json` itself.

## Left alone on purpose

- `.agentic-task-manager/reviews/CR-281-1e21/review.md` has an uncommitted change that isn't this task's. It was
  never committed with this work.
- `crates/atm-lib/src/workspaces/member.rs` has its own `is_object_id` (lower case only), stricter than
  `atm_common::ids::is_object_id`. Left as it is.
- The served-JSON test helpers `crates/atm-docs/src/served.rs` and the wrappers at the top of
  `crates/atm-lib/src/inbox/tests.rs` exist so the existing tests keep checking what the front ends are given.
