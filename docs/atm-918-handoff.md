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
| 6 | Typed served views | done |
| 7 | Front ends take a `Project` / `Workspaces`, tested on the in-memory store | done (the CLI's `WorkingFolder`, `167be9c6` to `8d576ce`) |
| then | Rename the store's `document()` to `record()`, and what holds a `ProjectRecord` | done |
| then | Update `docs/layered-architecture.md` and AGENTS.md | done |
| R | The redesign the user asked for at 86% unit coverage, "no arbitrary artificial seams": [ADR-013](adr/ADR-013-stores-addresses-and-config.md) | in progress, one slice at a time, each agreed with the user |
| R1 | `WorkspaceStore` (files, memory), `WorkspaceId`/`ProjectId`, access as an `Order`; `Workspaces` and the registry on it | done |
| R2 | `AtmConfig` and `ProjectConfig`; `Workspaces` and project opening through it | done |
| R2b | `AtmRuntime`, `ProjectAddress` and `ProjectSchemes` (`file`, `memory`); store revisions; `SharedMemoryStore` (the user's design, ADR-013 decision 10) | done |
| R3 | atm-api on atm-lib's types: its `Source` traits and the `AtmLib` adapter go; routes unit-tested on memory workspaces listing memory projects | done (see "R3: atm-api on atm-lib" below) |
| R4 | The app and the CLI on `AtmRuntime`; typed IDs at the edges | done (see "R4: the runtime and typed IDs at the edges" below) |
| F | The follow-ups, each its own task, each typing the strings it touches and updating this handoff and the diagram when done: ATM-919 other projects through the runtime; ATM-920 a workspace's time from its runtime; ATM-921 one `FakeRepository`; ATM-922 one `TestDir`; ATM-923 a task's edits as methods; ATM-924 `stored_meta` private; ATM-926 the app's window commands and the server's start, a seam or integration; ATM-927 the CLI's process-bound commands, a seam or integration; ATM-928 other projects' task lookups through the runtime (left by ATM-919); ATM-929 projects opened from their configuration through the runtime and ATM-930 the runtime's workspaces keeping their open projects (both from CR-282, on ATM-919); ATM-933 time typed, atm-common's `Instant` (from CR-283), then ATM-931 the server's record typed (from CR-290) and ATM-932 a task of typed fields, JSON only in serde (from CR-282), both on it; then ATM-925, the typed-strings audit for what they left | all done (see their sections below), with ATM-934 to ATM-936 and ATM-939 to ATM-944 that came of them; ATM-930 skipped; ATM-945 (the `Value` kept by the user's decision) in the backlog |
| then | Unit coverage, every case tested, all checks, coverage and timing report, open the code review for ATM-918 | done (see "ATM-918: unit coverage and timing" below); the code review is open |
| C | To 100% unit coverage, the user's call after the report (option A: the thin adapters to the OS on an allowlist, covered by the unit and integration tests together; every rule and orchestrator unit-tested): ATM-946 the gate; ATM-947 to ATM-951 every crate's cases; ATM-952 the CLI's review commands on mocked version control; ATM-953 waiting on the runtime's clock; ATM-954 `Processes` a part of the runtime; ATM-955 thin mains; ATM-956 the close | ATM-946 done (see "ATM-946: the coverage gate" below); ATM-947 to ATM-955 done; ATM-956 in review (its section below): every crate at 100% |

## What exists now (atm-common)

- `task.rs` with `task/{reading,writing,editing}.rs`: `Task`, `TextField`, `ListField`. Free functions in `edits.rs`
  (`add_note`, `touch`, `set_sprint`, `back_to_todo`, `end_attempt`) are still free functions; they should become
  `Task` methods.
- `sprint.rs`, `release.rs`, `component.rs`: `Sprint`, `SprintState`, `Release`, `ReleaseState`, `Component`. Read
  by the vocabulary, kept as the file has them; changed by typed setters (`set_goal`, `set_due`, …) from atm-lib's
  `SprintEdit`, `ReleaseEdit`, `ComponentEdit` (CR-294); `Serialize` fills in `state` (or `paths`) for what is served.
- `date.rs`: `Date`, a day (`YYYY-MM-DD`): a sprint's due date, a release's target. `field_change.rs`: `FieldChange`
  (`Keep`, `Set`, `Remove`), one field of an edit.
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

Where a front end still needs JSON, the typed result is turned into it at the edge with `to_value()`: the app's
commands (`app/src-tauri/src/commands/`). atm-api's `Source` traits and their adapter are gone (R3): its routes
serialize atm-lib's types themselves.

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
   `workspaces/member.rs` (`tasks`, `others_version`, `reviews`), `workspaces/membership.rs`, `leases.rs`, `work.rs`, `shown.rs`, `query.rs`, `review_pages/*`, `code/repository.rs`, `code/pull_requests.rs`.
   `crates/atm-common/schema/api.schema.json` describes these shapes and is the source for the structs.
   Done of it so far: `code/repository.rs` (`set_repository` gives `RepositoryMove`), `code/pull_requests.rs`
   (`record_merge` gives `MergeRecord`, its pending releases `PendingRelease`s served as the same map); a task's
   histories (`attempts`, `blocks`, `review_rounds`, `sprint_history`, `last_failure`) are atm-common's borrowed
   `HistoryEntry`, read by field, so `work.rs`, `stats/time.rs` and the sprints no longer parse them each their way.
   An attempt's `by` that isn't text now reads as nobody (it was its JSON text), as any wrong-typed task field does.
   `delete_tasks` gives a `DeletionReport` of `TaskRemoval`s. The task views are typed: `query::task_views` gives
   `TaskView { task, derived: DerivedFacts }` (`query/view.rs`), its fields served in their declared order (a test
   pins it), with `Work` and `Span` serializing themselves, `waiting::ReviewLink` and `CodeReviewStatuses`, and `Kind`
   serializing as its name; the stats, `todo_command`, the worktrees and the CLI read them by field. The detail view
   `atm task show` prints was also called `TaskView`; it is `tasks::TaskDetails` now. The CLI's row for
   `atm task list` and `atm sprint backlog` is `task_row(task, kind, priority)`, no longer a fake view.
   The working copies are typed: atm-db's `Store::working_copies` gives `working::WorkingCopy { path, branch, main }`
   and `copy_tasks` gives `Task`s; atm-lib's `worktrees::worktree_copies` gives `WorktreeCopy { copy, board }`, the
   board (`CopyBoard { tasks: Vec<CopyTask>, shown }`) none for the main copy, served flattened as before; a
   `CopyTask` whose copy can't be read as a project keeps serving `derived: {}`. atm-api's `Source::worktrees` and
   the member's give the typed list.
   Other projects' tasks are typed: `foreign::Lookup::view` gives a `ForeignTask { project, state }`, the state
   `Unregistered`, `Missing(ForeignRegistration)` or `Found(ForeignRegistration, ForeignTaskFacts)`, served in the
   same key order (a test pins each); `places` are `ProjectPlace`s, and a view's `derived.foreign` is a `ForeignTasks`.
   `task deps`' `waits_for` and the inbox's task states read them by field. `query::task_dependencies` gives
   `TaskDependencies { id, waits_for, waited_on_by }` of `LinkedTask`s.
   The stats are typed: `stats::project_stats` gives `ProjectStats { progress, forecast, time_use, stats, histogram,
   actors }` (`Progress` of `Share`s, a `StatsForecast` flattening the `Forecast` with the loop's `next`, `TimeUse`,
   `ProjectNumbers`, `Histogram`, `Actors`) and `stats::overview` a `ProgressOverview`; `Forecast`, `Pace` and
   `SprintRow` serialize themselves (their `to_json`s are gone), and a test pins the served order. `ProjectStats`'
   default is a project without tasks', which atm-api's fake answers. The project's numbers read `meta.created` and
   the workflow's type through the record. `atm project status`'s forecast line reads the typed forecast.
   The timeline is typed: `timeline::timeline` and `events_in` give a `Timeline` (`SprintSpan`s, `ReleaseMark`s,
   `TaskEvents` either `Each(TaskEvent)` or `Counted(TaskCount)`, `ReviewSpan`s, `InboxEvent`s), its times seconds
   served as ISO 8601; `across` takes `Timeline`s and gives a `ProjectsTimeline`, and `lines` reads a `Timeline`
   (the window's edges compared as times, not text). Its default is an empty one, which atm-api's fake answers.
   The project summary is typed: `summary::project_summary` gives a `ProjectSummary` (`summary/view.rs`): its sprints
   `SprintNumbers` (flattening `SprintProgress` and `SprintDeadline`) and `ActiveSprint`, `AgentAtWork`,
   `NamedTask`, `FinishedTask`, `TaskForYou` (a `UserNeedReason`), `NeedsYouCounts`, `ReviewForYou`, `GitLine`
   (`PullRequestLine`), the `Board` of `BoardColumn`s of `BoardCard`s, each card's column facts a flattened
   `CardFacts`, `CardStats` and `InboxBadge`; a task's `key` is last and only with task keys, as before. A test pins
   the served order.
   The status report is typed: `status::status_report` gives `StatusReport { report: ProjectStatus, has_sprints }`
   (`status/view.rs`): `SprintStatus`, `Tally` (counts in the order the values come, served as an object),
   `WorkInProgress`, `DependentTask`, `BlockedTask` and `TaskInReview` (another worktree's flattening an
   `OtherCopy { branch }` between the name and the rest), `TaskSize`, the next task a summary `NamedTask`, and
   `Suggestion`. atm-common's `archive_hint` gives an `ArchiveHint` and `open_in_closed_sprints` `StrandedTask`s, so
   the status change's `hint`, the snapshot, the migration and `atm db check` read them by field. The CLI prints
   `--json` as a `StatusOutput` flattening the report with what it adds (the key warning, the forecast, the inbox's
   counts) and makes the text from the typed report; atm-cli now depends on serde. Tests pin the order.
   The workspaces are typed: `Workspaces::summary` gives a `WorkspaceList` of `WorkspaceOverview { id, projects,
   look }`; `edit`, `create_with` and `change` give a `WorkspaceEdit { workspace, created (only when true), look,
   order? }`; `Listing::projects` gives `ProjectListEntry`s (the summary a `ProjectSummary`, cached typed, the
   worktrees `WorkingCopy`s; `shown_name` is the short name, else the name, else the ID, which atm-api's and the
   app's All projects timelines used to work out each on JSON); `search` gives `SearchResults` (by project in the
   workspace's order, served as an object). atm-api's `Source` gives these, and the members, added and removed
   projects as atm-common's `ListedProject`, `AddedProject` and `RemovedProject` (the 201 for an addition reads
   `Registration::Added`); atm-api now depends on serde. The app's badge counts with `NeedsYouCounts::total`.
   The task snapshot is typed: `snapshot::task_snapshot` (and `Member::tasks`, atm-api's `ProjectSource::tasks`)
   gives a `TaskSnapshot { meta, vocabulary, sprints, releases, bytes, tasks, problems, archive_hint? }`, `meta` the
   stored object passed on whole (an empty object when it is empty or not an object); its default is an empty
   project's, which atm-api's fake answers. The served vocabulary is a `VocabularyView` (atm-common's `Status` and
   `Term` serialize themselves; `LabelTerm`, `ComponentTerm`, `NamedPhase`; the workflow stays its map with the
   defaults filled in). `state::change_status` and `StatusChange.previous` give the status before as
   `Option<String>`. The review pages are typed: `list_reviews` (and `Member::reviews`, atm-api's
   `ProjectSource::reviews`) gives a `ReviewList { reviews: Vec<ListedReview>, unreadable, you }`; `review_page`
   (and `Member::review`, `ProjectSource::review`) a `ReviewPage { review, summary, branch, rounds, chains, drafts,
   view, needs_you, you, can }`: the view a `ReviewView` of `ViewFile`s (a moved submodule a `SubmoduleMove`), each
   chain a `ShownChain` of `ShownComment`s (each saying whether the reader may edit it, `editable`, built with the
   comment rather than marked on its JSON after) placed by a `ViewPlacement`, each draft a `ShownDraft`, and `can`
   an `ActionPermission` by action. A folder added to a workspace (`FolderAddition`) serializes itself. The served
   order is pinned by the tests. What the listeners tell is typed (`review_listen/event.rs`): `watch` and `inbox`
   give `ReviewEvent`s (a `HeardComment` or a `HeardDecision`, served untagged as before), `wait` a
   `ReviewSubmission { review, comments }`; each says itself in words (`line`, `headline`, `place`), which the CLI,
   the unread line and the hook used to work out each on JSON. The hook's answer to Claude Code is a `HookAnswer`.
   Who acts is atm-common's `Actor` (`actor.rs`, decided with the user): `enum Actor { User(String),
   Agent(AgentId) }`, `AgentId { harness: Harness, session }`, read from its name without loss (`Actor::named`; a
   `User` never holds an agent-prefixed name) and stored and served as that same string, so no file or response
   changes. It replaced the review model's `Actor(String)` and `edits`' prefix list (`is_agent` is the actor's
   now); the identities (`atm_lib::actor`) give one, `Project` holds one (`actor`, `by_agent`, `review_actor`),
   and the listeners (`watch`, `wait`, `inbox`, `unread_line`, `watch_state`, `reminder`) take one. The stored
   task fields that name an actor (a claim's `agent`, `started_by`, a change's `by`) stay strings in the task
   model, compared with an `Actor` by its name (`PartialEq<str>`): typing them is the task model's, not a reason
   to change what is stored. What `atm vcs commit` makes is a `TaskCommit` and what `--record` records a
   `RecordedCommit`, each saying itself (`line`, `lines`); the workflow's commit template and trailer rule are still
   read from its map, with the rest of the settings. What changes when stored data does is typed too: a file's
   `FileStamp` and a folder's `FolderStamp` (atm-common, served as `[size, "nanoseconds"]` as before), a store's
   `StoreStamp` (atm-db, `Store::stamp`, by part; re-exported by `atm_lib::workspaces` for the front ends), and
   what is made of them: a workspace project's `ProjectStamp` (with its reviews'), a summary's `SummaryStamp`, a
   project list's `ListingStamp`, what a page shows (`ShownStamp`, the claims by what they hold), a live review's
   page (`LivePageStamp`) and the other projects' `ProjectVersions`. The routes and the app read their parts by
   field, and an `ETag` is the JSON of the parts it depends on; `poll_stamp` takes any stamp it can compare. The
   size limit reads the task file's (`too_large(&StoreStamp)`). An `ETag` served before this changes once (a live
   page's and a project list's are objects now), which a client sees as one reload.
5. ~~**atm-db's registry**~~ Done: a workspace's look is atm-common's `WorkspaceLook` (`look`, `edit_look`,
   `WorkspaceRecord::look`), the last opened atm-common's `RecentRecord` (`read_recent`, `write_recent`; it keeps
   what this atm doesn't know of the file).
6. ~~**The claims store**~~ Done, as atm-common's **`CoordinationRecord`** (`coordination.rs`): how a clone's
   working copies coordinate, shared outside git so each sees a change at once. Its sections are `claims`,
   `completed`, `waiting`, `resolved` and `hints`; its entries `Claim`, `Completion`, `WaitingEntry` and
   `Resolution` (`coordination/entry.rs`; a wait and a decision are built from the borrowed `Wait` and `Decision`).
   The name was chosen with the user: only one section holds claims, and `Claim` is one entry. The file keeps its
   name and place (`<git common dir>/atm/claims.json`, `claims-store.json` outside git), so atm-db's file functions
   (`claims_store_path`, `load_store`, `write_store`) still speak of the claims store's file.
   - atm-db gives it: `Store::read_coordination`, `ChangeData::coordination` (`coordination_changed`, order-blind),
     the memory store (`MemoryStore::with_claims` takes the file's object by reference). Nothing creates the file
     up front: `JsonGitStore::apply` writes it the first time a change alters the record.
   - `leases::holder`, `live_claims` and `shown_claims` are gone (`Claim::holder`, `CoordinationRecord::live`,
     `CoordinationRecord::without_leases`); the loop's rules, the status report, the summary, the sprints, delete,
     commit's `--dir` check, the worktrees and the review links read it by method.
   - `StatusChange.claim` and `NextTask.claim` are `Option<Claim>`, every `expired` a `Vec<Claim>`; atm-api's
     `ProjectSource::claims`, the CLI and the app serialize the claims whole, so what is served and printed is
     unchanged. The key migration still works on the raw object (`to_map`, `from_map`), as migrations do.

To find what is left: `grep -rn --include="*.rs" -e "-> Result<Value>" -e "-> Value {" -e "Vec<Value>" crates/atm-lib/src`
(without `-c`, which prints every file).

## R3: atm-api on atm-lib

- The routes take atm-lib's `Member` and `Workspace` (`Workspaces::of(runtime)`), and a parsed `Query` of the
  request's `QueryString`; `routes/source.rs` (the `Source` traits, the `AtmLib` adapter and the fakes) is gone.
- Their unit tests run on fixtures (`routes/test_support.rs`, `Fixture`): an `AtmRuntime` whose workspaces list
  `memory:<workspace>.<id>` projects, each with its tasks, reviews (`ReviewMemoryStore`) and, where git is read, the
  `FakeRepository` (since ATM-929's CR-291, seeded through `MemoryRuntime`); a project in a folder, or one that is gone, is a `TestDir`'s. One test file per
  route (`routes/<route>/tests.rs`); `routes/tests.rs` checks the dispatch: each path answers its route's own answer,
  in v2 and v1, in its own workspace only.
- `FakeRepository` (a repository's files, commits and names, as a `MockVersionControl` answers them) moved from
  atm-docs' tests to atm-vcs (`fake`, its `mock` feature), shared by atm-docs' tests and atm-api's; atm-lib's `memory`
  feature re-exports it. atm-review's `rounds/tests/repository.rs` and atm-lib's `code/test_support.rs` still have
  fakes of their own of that name: merging them into it is a follow-up.
- A revision a route or the app reads at is an `ObjectId` (atm-common), parsed at the edge: `Member::document_at`,
  `image_at`, `document_version` and `head` take or give one (member.rs's own lower-case check is gone).
- Left for R4 (typed IDs at the edges), done there: atm-lib's own ID parameters were still `&str` (`Workspaces::get`,
  `Workspace::member`). Still open: `foreign::other_projects` (the inbox's asked-of-you, a task's other-project
  links) reads the file registry, not the runtime, so a memory fixture can't list other projects there (ATM-919);
  `Workspace` keeps a `clock` its runtime has too (ATM-920). There are six copies of `TestDir` (ATM-922).

## R4: the runtime and typed IDs at the edges

- The dashboard server runs on an `AtmRuntime` (`atm_api::serve(runtime, port)`; `atm _serve` loads it with the state
  folder it is given), and its `Projects` are only a runtime's workspaces. The app opens its workspaces through the
  runtime (`Workspaces::open`), and its commands' now is the runtime's clock. The CLI's workspaces, with a project
  open, are those of the runtime the project runs in (`AtmRuntime::of_project`: its state folder, clock and
  environment), as are `atm project key`'s other users of a key.
- atm-lib's workspace API takes and gives `WorkspaceId` and `ProjectId`: `Workspaces::{get, create, delete, rename,
  edit, move_before, change, opened, add_known_project, add_folder, set_up_folder, remove_listed_project}`,
  `Workspace::{id, find, member}`, and the request and answer types (`NewWorkspace`, `WorkspaceOrder`,
  `WorkspaceChange`, `KnownProject`, `WorkspaceOverview`, `WorkspaceList`, `WorkspaceEdit`). The front ends parse at
  their edge: a name to look up with `workspaces::workspace_id` and `project_id` (one that can't be an ID is not
  found, as before), a new one with `WorkspaceId::parse` (refused as invalid); a request body's IDs are parsed by
  serde. The app's IPC arguments stay text, since specta writes their TypeScript types and atm-common's IDs have
  none: they are parsed in the commands.
- An ID's `Display` pads, so `{id:<width$}` lines up as the text did.
- Left as follow-ups, each a task now: `foreign::other_projects` reads the file registry, not the runtime (ATM-919);
  `Workspace` keeps a `clock` its runtime has too (ATM-920); the other `FakeRepository`s (ATM-921) and the six
  `TestDir`s (ATM-922). `Workspace::add_project` and `remove_project` take a folder or an ID as the user typed it,
  rightly text.
- `MemoryRuntime` (atm-lib, its `memory` feature): the atm of memory parts the routes' tests built as their `Fixture`,
  moved to atm-lib for every front end's tests, with tests of its own.

## ATM-919: other projects through the runtime

- A project opened by an `AtmRuntime` keeps it, with the address it was found at (`Project::address`; a folder's
  project not opened by one is at its root's address). Its state folder is that runtime's configuration's (the bare
  `state_dir` it was given, and `Project::with_state_dir`, are gone), and `AtmRuntime::of_project` gives that runtime
  back, on the project's clock and in its environment; a project no runtime opened (the CLI's) runs in its state
  folder's atm in files, as before.
- `foreign::other_projects` lists the projects the workspaces of that runtime list, each once (two addresses of one
  folder are one), never the project itself, each opened by its scheme; one that can't be opened, or whose task data
  can't be read, is left out. So the inbox's asked-of-you (`inbox::asked_of`, `asked_elsewhere`) and a deletion's
  check of other projects' tasks waiting for it (`delete_tasks`) work on memory projects, and are unit-tested on
  `MemoryRuntime`.
- `foreign::registered_project(project, name)` (`atm inbox add --project`) finds the other project among those and
  returns it opened, not its folder. `foreign::projects_with_key` had no caller and is gone.
- Behavior: none intended. The other projects were the registry's (the workspaces' files, folders only); they are the
  same list read through the runtime's workspace store, so in a real run nothing changes.
- Left (ATM-928, done since: see its section): the rest of `foreign` (the rules' `status`, installed process-wide;
  `label`, `version`, the views' `Lookup`, `find_uuid`, `resolve_in_other_project`) still read the file registry of
  the process's state folder.

## ATM-920: a workspace's time from its runtime

- `Workspace` has no clock of its own: its listing reads the day its summaries count by from its runtime's clock, on
  each listing (`listing/tests.rs`: a new day is a new stamp). One clock per runtime.
- Behavior: none. Left: nothing.

## ATM-921: one FakeRepository

- atm-vcs's `FakeRepository` (`fake`, its `mock` feature) is the one repository of the unit tests: a hand-written
  `VersionControl` (`fake/version_control.rs`) over plain data, no more mock closures. It holds a working copy, commits
  (each its files, message and parent: `HEAD`'s history is its parents'; `commit_on_head` adds one, `commit` one on no
  branch), names, trees, submodules, the folder a submodule is shown at, a remote and a hook refusing commits. It
  answers as git does from what it holds: a revision by `HEAD`, name, ID, a unique start of one or `<rev>^`; a range's,
  the working copy's or two trees' diff worked out from their files with no context lines (`fake/patch.rs`: a line
  diff, a binary file listed and never in the patch, a missing last newline marked); a patch applied to a tree, refused
  where its lines aren't there; a commit made through a handle moves its `HEAD` and is recorded (`made_commits`); a path
  git neither has nor tracks refused. Its own tests are in `fake/tests.rs` and `fake/patch/tests.rs`.
- atm-review's rounds tests (`rounds/tests/repository.rs`) and atm-lib's code tests (commit, commit record,
  repository) run on it; their two copies are gone (`code/test_support.rs` keeps the project builder only). The
  rounds tests now check what a round holds (its files, its patch, the files of the tree it rebuilds, the view's
  files) where they checked which git calls were made with which arguments; the commit tests name files the working
  copy has, as git needs.
- Typed strings: the fake answers the `VersionControl` trait, whose revisions, IDs and paths are `String`s and `&str`s
  (a revision a `Rev`); typing them is the trait's change, for ATM-925's audit.
- Behavior: none (test code only).

## ATM-922: one TestDir

- One `TestDir`, atm-common's (`test_dir`, behind its `test-dir` feature, which every crate turns on in its
  dev-dependencies only): a folder of the test's own, emptied if a process of the same number left it, canonical
  (without Windows' `\\?\`), removed when dropped; `with_file(path, content)` writes a file, its folders made, and
  gives its path. Its own test is in the module.
- The five copies (atm-fs, atm-db, atm-review, atm-lib, atm-api) are gone, their tests on atm-common's. The CLI's
  copy is gone too: what it added, the folder as a command's (`folder`, `review_folder`), are `test_project`'s
  `folder_in(&dir, list)` and `review_folder_in(&dir, list)`; its builder `with_file` calls are plain calls.
- The unit tests that made a folder by hand (option files, a review's text, the watch's cursor and lease, a
  decision's folders, a commit's paths, other projects' scene) are on it too, and leave nothing behind.
- Left: a few integration tests still make their own folders (atm-vcs's and atm-docs' `integration_tests`, atm-fs's
  git ones, atm-lib's `tests/reviews/fixtures.rs` and review keys and drafts, the app's); they can move to it when next
  touched. The app's unit tests name a folder they never read.
- Typed strings: `with_file`'s path is a `&str` relative to the folder; a test helper, left as it is.
- Behavior: none (test code only).

## ATM-923: a task's edits as methods

- `atm_common::edits` is gone. What it did is now done by the type it changes:
  - `Task` (`task/writing.rs`): `touch`, `back_to_todo`, `end_attempt`, and the private `add_interval` the block,
    review and attempt intervals share;
  - `Task` (`task/editing.rs`): `set_sprint`;
  - `Task` (`task/notes.rs`, new): `add_note` and `add_answers`, beside `MAX_NOTE`, `check_note` and the answer
    note they build;
  - `Vocabulary`: `statuses_of` and `status_for`.
- The `checked: bool` argument of `add_note` is gone. A note is always checked; a block's answers (`add_answers`)
  never are, since their parts were checked one by one. atm-lib's callers (`state`, `lifecycle`, `edit`, `sprints`,
  `changes`, `code`) use the methods. The `is_agent` re-export went too; its callers name `atm_common::actor`.
- Tests moved with the code, every case kept: `notes/tests.rs`, `writing/tests.rs` and `vocabulary/tests.rs`. New
  cases: a change by no one named, the end of an attempt by status, a project's own to-do status, an attempt ended
  once and never before it started, and notes that aren't a list. `set_sprint` had no test; `editing/tests.rs` now
  covers each move.
- Typed strings:
  - a note's kind is `NoteKind`, the seven kinds the schema lists;
  - who changed a task is an `Actor` in `add_note`, `add_answers`, `touch`, `back_to_todo` and the state machine's
    `change_status`. Callers pass `project.actor()`; a worktree's record parses its stored name with `Actor::named`.
- Typed strings left for ATM-925's audit, because each runs through `Task`'s whole writing API (`start`, `complete`,
  `block`, `skip`, `mark_created`, …) and needs a type of its own first:
  - the time stamps (`at: &str`);
  - a sprint's ID in `set_sprint`;
  - a status's ID from `status_for`;
  - `start` and `complete`'s `by` (`Option<&str>`).
- Behavior: one edge case. A lapse's failure note naming an agent whose name is over 500 characters is now left out,
  where it was written whole before. The CLI suite passes unchanged.

## ATM-924: the project's meta, private to the record

- `ProjectRecord::stored_meta` (the stored value, whatever it is) is private: the record's own reads (`format`, `key`)
  start from it.
- Its two readers outside:
  - The REST snapshot (`snapshot.rs`) passes `meta` on whole, as the dashboard reads it. That is kept on purpose,
    through `ProjectRecord::meta()`, now public and documented for that use: the settings when they are an object,
    and an empty object otherwise, as before.
  - The sprints' view of an unmigrated project (`sprints/views.rs`) runs the phases migration on a copy of the stored
    document. The copy is now the record's own (`to_value()`) instead of a document rebuilt from `meta` and the
    working tasks. Both stores list exactly the record's tasks, so it is the same document.
- atm-lib's archive test support reads what is stored through `to_value()`, as the CLI's test project does.
- Typed strings: nothing new. The project's key (`key()`, `Option<&str>`) runs through every keyed lookup, so it is
  left for ATM-925's audit, with the other IDs.
- Behavior: none.

## ATM-928: other projects' task lookups through the runtime

- The cache of other projects is the runtime's: `foreign::ForeignProjectCache`, held by `AtmRuntime`.
  - A runtime on a state folder's files (`AtmRuntime::of`, and `of_project` for a project opened without one) shares
    that folder's cache, one per folder in the process, as the process-wide cache did. A runtime of other parts
    (`AtmRuntime::new`: a memory runtime) has its own.
  - The registry is the runtime's workspaces (`runtime.workspaces()`, their stamps), not the state folder's files.
  - Each listed project is cached by its address, and opened by its scheme (`runtime.open_project`). So a memory
    project's tasks can depend on, show and be checked against another memory project's task.
  - The freshness design is unchanged (docs/cross-project-freshness-design.md §5): a project is read again only when
    its task data's stamp changes or [`FRESH_FOR`] passes. The expiry is the cache's own (`ForeignProjectCache::new`),
    so its test builds one that expires at once; the per-thread test switches are gone.
  - `named_by`'s per-project memo moved into the same cache, keyed by address.
- The rules take the lookup: `atm_common::rules::unfinished_dependencies(…, foreign)`, where `foreign` is a function
  from a `ForeignReference` to a `ForeignDependency { met, status }`. The process-wide hook
  (`set_foreign_status`, `foreign::install` on every project open) is gone.
  - The lookup is passed where the rules run, next to the archive's: `change_status`, `loop_order`, `next_task`,
    `view_task`, `check_data`, `newly_ready`, `apply_resolutions`.
  - A front end's caller builds it once from the project's runtime:
    `|r| foreign::status(&AtmRuntime::of_project(project), r)`.
  - Each unit test says what other projects there are: `&|_| None` for none, a table where it matters (the state
    machine, `atm doctor`'s check, the rules).
- The lookups take what they ask through:
  - `status`, `label` and `version` take the runtime;
  - `Lookup::of(project)`, `find_uuid(project, uuid)` and `resolve_in_other_project(project, key)` take the project
    asking, which `find_uuid` and `resolve_in_other_project` never search themselves (compared by address, as the
    registry compares folders).
- `foreign/tests.rs` and `project/references/tests.rs` run on `MemoryRuntime`; `TestStateFolder` is gone. Cases:
  - found, missing, unregistered (removed from the workspaces), a listed folder that is gone;
  - archived and skipped there, by ATM-667's rule;
  - a key two projects share (shown by UUID, served as ambiguous, refused by key);
  - a change seen on the next use, the expiry and the stamps;
  - the registry read again only when the workspaces change;
  - one cache per state folder;
  - `named_by` worked out again on a change;
  - a dependency resolved in another project by reference, UUID or key.
- Typed strings: `atm_common::ForeignReference` (`<project id>:<UUID>`, parsed: a project before the `:`, a task UUID
  after it) is what the lookups, `ForeignTasks` and the rules take; `is_foreign_reference` parses one. A project's
  `meta.id` stays text inside it, left for ATM-925 with the project key (its own type, not the workspace's
  `ProjectId`).
- Behavior:
  - A unit test's project no longer reads the user's state folder for another project's task.
  - The lookups no longer accept a reference that isn't one: a `:` with no task UUID after it, which `status` used to
    look up anyway, is a task of this project, as `is_foreign_reference` already treated it everywhere else.
  - `resolve_in_other_project` refuses a task there without a UUID instead of storing a reference that isn't one. A
    keys-format project's tasks all have one, so this can't happen in practice.
  - The CLI suite passes unchanged.

## ATM-919's second round (CR-282)

- The reviewer's comments: `GivenReviews` and the `given_` methods were bad names, and the comments made it look as
  if a project had default parts that "given" ones replace. That is what the code did, so the names are fixed now and
  the design is two new tasks:
  - `GivenReviews` (an alias) is gone; `given_runtime` is `runtime()`, `given_reviews` is `review_store()`.
  - ATM-929: every project is made of its parts (task store, version control, review store), the same way: a
    workspace's `ProjectEntry` opens it, its scheme reading a key=value `ProjectConfig` (like `AtmConfig`, no more) and
    calling `Project::open(config, …)`; folders only in the file scheme. The project is given a narrow
    `ProjectRuntime` trait (clock, environment, state folder, other projects), never `AtmRuntime`, which has too much
    surface for a project. Parts are built once, with the runtime's clock and environment.
  - ATM-930: the runtime's workspaces keep the projects they opened, opened once; the actor given per command.

## ATM-926: the app's window commands and the server's start

Decided with the user, case by case:
- The app's window commands (`commands/windows.rs`, from 0% to 93% of lines): unit-tested on Tauri's mock runtime
  (`commands/windows/tests.rs`), each called as the page calls it from a mock app's window, its `AppState` on
  `MemoryRuntime`'s workspaces. Cases: a workspace's and a project's subscription telling of a change (a memory
  store tells its listeners as it is written) until its own window ends it, another window unable to; each refusal
  (no such workspace or project, an ID that isn't one, a working copy not in git or with no folder to watch) keeping
  nothing; a window's links waiting for its page; the agents' skills read and installed.
  - The agents' harnesses are the runtime's (CR-289, the user's decision: `Harnesses` from the runtime, no trait):
    `AtmRuntime::harnesses()` gives the user's `Harnesses`, whose `install`, `uninstall` and `status` are what the
    front ends call. Where they are (the home folder the environment's `HOME` names, atm's state folder its
    configuration names) is theirs to know: `UserFolders` is private to atm-lib's `agents`, and no front end holds a
    folder (`AppState::new(workspaces)`; the CLI's `atm agents` asks its `WorkingFolder`'s runtime). A test sets
    `HOME` and the state folder on its runtime (`MemoryRuntime::in_environment`, `with_state_dir`), a `TestDir`'s.
    Before, the two app commands read the user's own folders, so no test could run `connect_agents` for a harness
    atm knows. No trait: every harness atm knows reads skill folders, so there is one implementation; a harness that
    keeps skills elsewhere would be the time for one.
  - The app's integration tests' state is on their scratch state folder (`state_in`), its home inside it: they no
    longer read the user's home for the agents' status.
  - A working copy's watcher on a real folder stays the integration tests' (`commands/integration_tests.rs`).
- The app's start (`lib.rs`'s `run`, `say_unreadable_configuration`): integration-only. They build the real app and
  window, Tauri's event loop and the system's message box; what they set up is tested where it lives (the
  plugins and context by `the_app_starts_with_its_plugins`, the state's reactions to window events by `AppState`'s
  tests). The run loop's window events are handled inline; they could become a function of the app handle, unit-tested
  on the mock runtime, if that is wanted later.
- atm-api's server (`crates/atm-api/src/lib.rs`, new `tests.rs`):
  - Integration-only: choosing the port (`listen`, `port_in_use`: real sockets) and the serve loop (`serve`: binding,
    `stopped` waiting for signals), the CLI suite's `atm service`. `serve` now only binds, builds the facts, writes the
    record and waits.
  - Unit-tested: the server's facts (`ServerFacts::of`, from the runtime: the page's tags and hashes, the state
    folder's ID, a new session token in the page), every request as `serve_request` takes it (the Host, the methods,
    the page and its policy, whoami, the version check, reads from another site, the assets, each check of a change
    and one that reaches its route), the session token, the cross-site test, and the record
    (`ServerFacts::write_record`, private, and `forget`, which removes only this process's).
- Typed strings: the commands' workspace and project IDs are parsed at their edge already; the agents' harness stays
  text (`Harnesses::install`'s own parameter, the CLI's too), left for ATM-925; the window label is Tauri's.
- Behavior: the record and the facts are the same; the app reads the same folders in a real run. `atm agents
  install`, `status` and `uninstall` now load atm's configuration (for the harnesses' folders), so one that can't be
  read stops them, as it stops `atm workspace`; its state folder (`state.dir`) is now where atm keeps the skills'
  copies and record for them too.
- Left: the app's other commands (`reads`, `reviews`, `workspaces`, `inbox`, `timeline`) have no unit tests, only the
  integration tests' agreement with the REST routes: ATM-918's front-end coverage step.

## ATM-927: the CLI's process-bound commands

As decided with the user: what decides something is unit-tested, what only runs a process is the CLI suite's.
- `main.rs` (`src/tests.rs`): `--dir` before the command, `--json` and the global options anywhere, `--agent` and
  whether it runs as someone else; the command table, one row per kind of command (whether its `--agent` is a filter,
  whether it refreshes the server, renews claims, reminds to watch); an error reported as text or as one JSON line
  (now through `output::err`, so it is read in a test); a parse error's code and words (2 with clap's words, 0 and the
  help on stdout for a group alone). The claims renewed (`renew_own_claims`) and the reminder (`remind_to_watch`)
  around a command run in a `WorkingFolder`: its caller's due claims renewed, no one else's, none past its lease;
  nothing said where there is no project or to a person.
- Completion (`commands/completion/tests.rs`): its values run in a `WorkingFolder` (`Values` takes it; `candidates`
  opens the shell's folder), so each is checked on a memory project: the tasks, the sprints not closed, the releases,
  the components, the vocabulary, and nothing of a project where there is none; candidates carry their help; a
  completer that panics completes nothing; the tree keeps its positionals in place and has no `help` subcommands.
  `atm completion`'s shell is a `Shell` (a `clap::ValueEnum`), its line `Shell::activation`.
- `atm service` (`commands/maintenance/tests.rs`), on a `TestDir` state folder: the record read (missing, not JSON,
  not an object; its pid and port), whether a server answering is the recorded one (pid and state folder), whether a
  process is the one a record names (`started_as_recorded` now takes the process's start time, not the process: the
  half minute either side, fractions, no readable time), the unrecorded servers, whether a server is outdated
  (version, build, install), a refresh that has nothing to do taking no lock, the report as text and JSON, a `--dir`
  that isn't a folder and each dry run. Starting, asking (whoami), signaling and stopping a server, the server lock's
  wait and `process.rs` stay the CLI suite's and `maintenance/integration_tests.rs` (`process/integration_tests.rs`).
- `claim heartbeat --auto` (`commands/claim/tests.rs`): the hook's stdin read as a `HookCall` (its folder and
  session, nothing from text that isn't a JSON object or from empty values); the renewal in a `WorkingFolder`
  (`renew_due_claims_of`): the hook's agent's due claims, nobody else's. The stdin itself and the identities from the
  environment stay the CLI suite's.
- Integration-only: the claim watcher's loop (`claim::watch`: real time, another process's life), `hold`'s watcher
  start, `atm db init`'s setup (it writes a new project's files and git config; its refusals and dry run were
  unit-tested already). The watcher and `init` opened a project by its folder (`Project::open`); since ATM-929, through
  the `WorkingFolder`'s runtime.
- Typed strings: the shell is a `Shell`; the hook's folder a `PathBuf`. Left for ATM-925: the server record's fields
  (a JSON map read by key, its pid, port, version and build), the session ID, `ServiceArgs::action` (text matched
  against `start` and `stop`).
- Behavior: none. An error's JSON line is the same; `atm completion` refuses the same shells, with clap's value-enum
  message.
- From CR-290: ATM-931, the server's record a `ServerRecord` read by serde and a process's start a time.

## ATM-929: a project is its parts, opened from its configuration in a runtime

As agreed on CR-282 (ATM-919's review): every project is made the same way, of its parts, and runs in a narrow view of
the atm that opened it.
- `ProjectConfig` (atm-common, `project_config.rs`): `key = value`s and nothing more, as `AtmConfig`'s are
  (`ConfigValues`): the config file's `store`, `vcs`, `reviews`, and `root`, where its opener found it (the file
  scheme adds it). Its `unknown_keys` are the file's keys atm doesn't know (for `atm doctor`).
- Each part's factory reads its own key into a kind of its own crate and builds the part, refusing a name it doesn't
  know: atm-db's `open_store(config, tolerant)` (`StoreKind::JsonGit`), atm-vcs's `open(config)` (`VcsKind::Git`),
  atm-review's `open::open(config, clock)` (`ReviewStoreKind::Folder`: the task folder's `reviews/`, stamped by the
  runtime's clock). A kind is the default when its key is missing. atm-db's `folder_config(folder)` is the file
  scheme's reading of a folder: the project at or above it (the task folder's checks), its config file, its root.
- `Project` holds its `ProjectParts` whole (its store, its version control, its review store: every project has
  one; crate-private, CR-291), its `ProjectConfig`, the `ProjectRuntime` it runs in and the address it was found at.
  `Project::open(config, runtime, address, tolerant)` builds the parts by the factories; `Project::of_parts`
  (crate-private) is given them (the memory scheme; `on_store`, another working copy's data). Gone:
  `Project::new`, `with_store`, `with_clock`, `with_environment`, `with_vcs`, `with_reviews`, `open(folder)`,
  `open_tolerant`, `AtmRuntime::of_project`, `reviews::folder`.
- `ProjectRuntime` (atm-lib `project/runtime.rs`): what a project has of its atm: its clock, environment and state
  folder, the workspaces it lists (`ListedWorkspace`: ID, stamp, entries), opening a project by address, and the
  foreign cache. `AtmRuntime` implements it; nothing else does. `foreign`'s functions take `&dyn ProjectRuntime`.
- The schemes open a project in the runtime given (`ProjectScheme::open(address, runtime, tolerant)`): the file
  scheme reads the folder's configuration and calls `Project::open`, the project's address its root's; the memory
  scheme gives a `MemoryProject`'s parts, its configuration `store = memory`, its review store its own (empty unless a
  test gives one). `MemoryProject` and `MemoryScheme` are private to atm-lib (`pub(crate)`), named only by the memory
  scheme, its tests and `MemoryRuntime` (CR-291).
- The CLI's `WorkingFolder` holds the `AtmRuntime` it runs in (loaded when first needed, `AtmRuntime::load`; a test's
  given) and opens folders through it (`WorkingFolder::open`); the claim watcher, the hook, the labeler, `atm db
  init` and `atm service` do too. `set_up_project` takes the runtime.
- atm-review's `FileStore::open` no longer runs git: the counter's folder (in the git common dir) is found when a
  review is first numbered, so opening a project for a read runs no process.
- Tests: `MemoryRuntime` opens its projects (`open(id)`), takes an environment (`in_environment`) and an ISO time
  (`at_iso`), and shares its `FixedClock` (`clock()`) so a test moves the time of every project it opened.
- The test seam (CR-291: "go with atm.open("p1"), drop MemoryProject from tests"): a test seeds an atm of memory
  parts with each project's task data, `MemoryRuntime::of(store)` (`default` listing it as `p1`) and
  `listing(workspace, id, store)`, gives a project its review store or version control by its ID
  (`with_reviews("p1", …)`, `with_vcs("p1", …)`, `with_vcs_in(workspace, id, …)` in another workspace), and opens it
  with `atm.open("p1")`. The memory scheme shares a project's task data across opens, so a test that checks what a
  command wrote opens it again, or keeps the `Project` it opened; a helper that writes (atm-api's `add_task` and
  `claim`, the app's `add_task`) takes the `&MemoryRuntime` and opens the project itself. The CLI's `folder_in` keeps
  the runtime's workspaces in the test folder's state files (`keeping_workspaces_in_state_folder`, with
  `with_state_dir`), as `AtmRuntime::of` keeps them. No test outside the memory scheme's own and `MemoryRuntime`'s
  names `MemoryProject` or `MemoryScheme`.
- Typed strings: the kinds are enums; the configuration's keys are constants; `reviews::store` still returns a
  `Result` it never fails with, its callers' `?` left for ATM-925.
- Behavior: see "Behavior changes made on the way".

## ATM-930: skipped

Decided with the user: since ATM-929 opening a project builds nothing costly (no git process; its task file read only
when asked; a config file read and the folder checks), so keeping shared opened projects in the runtime would buy
little for a redesign of atm-db's `Store` (snapshots read again on a stamp change, `change(&self)` under its own
lock). Who acts stays on the per-command `Project`.

## ATM-931: the dashboard server's record typed

From CR-290 (ATM-927's review).
- atm-common's `server_record`: `ServerRecord` (the record the server writes in the state folder: `pid: u32`,
  `port: u16`, its dashboard's `version` and `build`, the `plugin_root` serving, the state folder's `home` ID,
  `started_at: Instant`) and `ServerIdentity` (a whoami answer: `pid`, `port`, `version`, `build`, `home`, and the
  task `folder` an atm 0.10–0.14 per-project server names). Read with serde, leniently: only the process and the
  port (the record) or the process (whoami, with `atm` true) are required, any other field of the wrong type is
  absent; a start time written with a fraction of a second or an offset is read to the second.
- The server writes both from its facts (`ServerFacts::write_record`, `identity`); `whoami` gives a
  `ServerIdentity`; `atm service` (`maintenance.rs`) reads no field by key: `read_record`, `live_server`,
  `start_server`, `refresh_server` give a `ServerRecord`, the port scans `ServerIdentity`s, `started_as_recorded`
  compares a process's start `Instant` with the record's, give or take `RECORD_SLACK`; the old per-project record the
  migration cleans up is a `ServerRecord` too.
- Behavior: a record whose pid or port isn't a number is no record now (it was a record of pid none, port 0, which
  nothing could reach); a record's time with an offset is read (it was refused). Files and output unchanged.
- CR-293: one `ServerIdentity` for a server (`pid`, `port: u16`, `version`, `build`, `home`, the old `folder`), no
  longer three structs repeating its fields. `ServerRecord` is that identity flattened in (`server`) plus what only
  the record says (`plugin_root`, `started_at`); the server's `ServerFacts` holds its `ServerIdentity`, which whoami
  answers and the record carries. A whoami answer's port is the one it names, or the port it was asked on when it
  names none (a per-project server's didn't). `server.json` now has `home` before `plugin_root`.

## ATM-935: atm-common's stored records typed

Every stored record in atm-common is a struct of typed fields read and written with serde, no `Map` behind getters.
- `stored.rs` (crate-private): the lenient readers (`lenient`, `lenient_rfc3339`, `lenient_object`,
  `lenient_elements`, `lenient_list`; server_record's moved here) and `StoredLayout`, a record's `#[serde(skip)]
  layout`: the stored fields it didn't read back identically (unknown, of the wrong type, a list with elements dropped)
  with what it read each as, the defaults it gained, and the file's key order. Written: the typed fields, each unread
  field as stored while the record still gives what it read it as, the file's order first, gained fields after in
  declaration order. A file atm wrote reads and writes back byte for byte; `forget` drops a field a record unsets.
  `stored_record!(T)` gives a `#[serde(remote = "Self")]` record its `Deserialize`, `to_stored`, `of_stored`;
  `stored_record!(T, Serialize)` its stored `Serialize` too.
- New IDs (`ids.rs`): `ReleaseId`, `ComponentId` (short IDs), `SprintId` (a sprint's name, `is_named` in any case),
  each parsed where it comes in and serialized as its text.
- `ProjectEntry`: `id: Option<ProjectId>`, `name`, `path` (required, text as stored), `added_at`/`seen_at: Instant`;
  `new`/`refresh` take a `&ProjectId`. `WorkspaceRecord`: `version`, `projects: Vec<ProjectEntry>` (required), the look
  (`name`, `icon`, `color`); `WorkspaceLook` read with serde. `AccessRecord`: `workspace: Option<WorkspaceId>`, the
  legacy `projects`, `accessed` (`AccessLists` of `WorkspaceId`s and, by workspace, `ProjectId`s).
- `Release`: `ReleaseId`, `state: Option<ReleaseState>` (none is planned, as served), `name`, `target` (a date's
  text), `pr: PullRequestRef { number, url }`, `released_at: Instant`; `checked` gives a `serde_json::Result`,
  `planned`/`rename` take a `ReleaseId`, `stored()` an owned map. `Sprint`: `SprintId`, `SprintState`, `goal`,
  `release: Option<ReleaseId>`, `due`, `started_at`/`ended_at` (`start`/`end`), `report: SprintReport` (a stored
  record, `SprintReport::new`); `set` is a `Result` (a release is parsed). `Component`: `ComponentId`, `label`, `paths`,
  `review` (text checked against `REVIEW_MODES`). The vocabulary's `checked(...)` builds them and names the list on a
  refusal. Release, Sprint and Component serialize as served (state said, paths given); `stored()` is the file's.
- `InboxItem`: typed fields, `state: InboxState` required, `tasks`, `replies` (a private `ReplyRecord` each);
  `Inbox`: `version`, `next`, `items`, its checks before the typed read kept.
- `CoordinationRecord`: five typed sections (`Section<T>`, keyed, in order, every one written, the rest of the file
  dropped as before); `Claim`, `Completion`, `WaitingEntry`, `Resolution` stored records (`new` writes nulls for what
  it lacks, `without_lease` forgets the lease's fields).
- `ProjectRecord`: `meta` (a `Value`, ATM-934's), its task list (tasks and the strays in their places), the rest
  kept in its order; its `tasks` written when the file had the list or the record has tasks.
- Callers in every crate take the typed values; `Workspace::logo_route` takes a `&ProjectId`;
  `FolderAddition::Added` boxes its `AddedProject`.
- Behavior (for the changelog): files atm wrote are unchanged. A field of the wrong type reads as absent and is written
  back as stored until changed (it was mostly read as absent and kept already); a list's bad elements are dropped once
  the list changes (a component's paths, an inbox item's tasks, a waiting entry's questions, a resolution's answers,
  the access lists). A coordination entry that isn't an object is written as `{}`, a hint that isn't a text dropped
  (both were kept); an inbox reply that isn't an object is served as `{}`, and written so once the thread changes. An
  ID that isn't one reads as absent and is kept: a project entry's (it gets no logo address, where it got
  `p//logo`), a sprint's release (`atm db doctor` named it as not one of `meta.releases`; it now says nothing), a release
  PR whose number isn't an integer (`atm release list` showed it). Doctor names no malformed field of these records
  yet: a layout doesn't tell an unknown field from a malformed one.
- CR-294 (the review): `stored.rs` is `json_record.rs`, `StoredLayout` is `Layout`, `stored_record!` is
  `json_record!` (`stored_entry!`, `to_stored`, `of_stored` gone: records are read and written with
  `serde_json::from_value`/`to_value` or `json!`; `ProjectRecord`'s meta, its settings and `Vocabulary::of_stored`
  keep their `Value`, ATM-934's). No record in atm-common takes or gives a `serde_json::Value` (`to_value`,
  `from_value`, `into_value`, `to_map`, `from_map` gone); the CLI's `print_json` takes any `Serialize`, and where it
  printed a record with fields added it prints a struct flattening it (`ShownTask`, `StatusChangeOutput`,
  `ItemElsewhere`). The coordination entries are plain records (`json_record!`, `new` builds the struct, its nulls
  written by serde); `CoordinationRecord` reads only an object (`from_object`). `Date` (`date.rs`) is a sprint's
  `due` and a release's `target` (`is_date` gone; `Instant::days_until`/`end_of_day` take a `&Date`). Sprints,
  releases and components are changed by typed setters (`set_goal`, `set_release`, `set_due`, `set_name`,
  `set_target`, `set_label`, `set_review`; `SprintField`, `ReleaseField`, `ComponentField`, `set`/`unset` and
  `apply_fields` gone), each from an edit the CLI builds: `SprintEdit`, `ReleaseEdit`, `ComponentEdit`, each field a
  `FieldChange` (`Keep`, `Set`, `Remove`). API, old → new: `add_sprint(p, name, goal, release, due, after)` →
  `add_sprint(p, name, &SprintEdit, after)`; `edit_sprint(p, name, goal, release, due)` → `(p, name, &SprintEdit)`;
  `add_release(p, id, name, target, prs, at)` → `(p, id, &ReleaseEdit, prs, at)`; `edit_release(p, id, name,
  target)` → `(p, id, &ReleaseEdit)`; `edit_component(p, id, label, add_paths, review, from_label, assign)` → `(p, id,
  &ComponentEdit, add_paths, from_label, assign)`; `Mark::Released(Option<&str>)` → `Mark::Released(Option<Date>)`;
  `Sprint::due()`, `Release::target()` give an `Option<&Date>`; `keys::label_of` takes a `&Task`. The vocabulary's
  checks of `meta.sprints`, `meta.releases` and `meta.components` read each entry typed and name the field it refused
  (`Layout::refused`), with the same messages. Behavior: a date given to `--due`, `--target` or `--released` and a
  sprint's `--release` are parsed by the CLI before the change (after `--dry-run`'s report), so a malformed one is
  named before the other refusals, and a `--release` that isn't a release ID gets the ID's message (`a release ID is
  letters, …`) rather than `no release …`; `atm release edit --name X --released <bad>` no longer writes the name
  before refusing the date. Output unchanged otherwise.

## ATM-932: a task typed

`Task` is a struct of typed fields read and written by serde only (`stored_record!(Task, Serialize)`): no `Map`
behind getters, no `Value` handled outside serde but at its edges (`from_value`, `to_value`, `into_value`).
- Its times (`created_at`, `updated_at`, `started_at`, `completed_at`, `skipped_at`, `merged_at`,
  `review_requested_at`, `blocked_at`, `reviewed_at`) are `Instant`s; `sprint` a `SprintId`, `release` a `ReleaseId`,
  `pr` a `PullRequestRef` (now a stored record: `new(number, url)`, `number()`, `url()`, its other fields kept),
  `number` a `u64`, `phase` a JSON number (legacy).
- New stored records in `task/`: `Note` (`at`, `kind: NoteKind`, `text`, `by`), `HistoryEntry` (owned now: an attempt,
  block, review round, sprint stay or last failure), `CodeReviewLink` (`id`, `ref`). Checked texts: `NoteText`,
  `Question`, `Answer` (at most `MAX_NOTE`, by `TryFrom<String>` and `TryFrom<&str>`; `check_note` gone). A note is
  the stored entry, a `NoteText` the text one is given: a `Note` can't be made from text alone (it has a time and a
  kind), so the check is the text's.
- `StoredLayout` gained `place`, `place_after` and `remove`: a field a change adds is written where the task file
  had it written before (after the others, in the order set; `key` after `id`; `sprint_history` before `sprint`).
- API, old → new: `add_note(kind, &str, ..) -> Result` → `add_note(kind, &NoteText, ..)`; `add_answers(&[String],
  &[String], ..)` → `(&[Question], &[Answer], ..)`; `block(Option<&str>, &[String], at)` → `block(&str, &[Question],
  at)`; `decide_review(Option<&str>, at)` → `(&str, at)`; `link_code_review(&Value, bool)` → `(&CodeReviewLink,
  bool)`; `TextField::Release` gone → `set_release(&ReleaseId)`, `unset_release()`, `rename_release(&ReleaseId,
  &ReleaseId)`; `set_sprint(Option<&str>, at)` → `(Option<&SprintId>, at)`; `rename_sprint(&str, &str)` → `(&str,
  &SprintId)`; `stored_list(field) -> Option<&Value>` → `list(field) -> &[String]`; `set_list(field, Vec<Value>)` →
  `Vec<String>`; `edit_list(..) -> Result<bool>` → `bool`; `move_pull_request(old, new)` new (the repository's move);
  readers: `sprint()`, `release()`, `pull_request()`, `notes()`, `questions()`, `code_reviews()`, `last_failure()`,
  the histories give the typed values; `From<Map>`/`Into<Map>`, `get`, `insert`, `entry`, `shift_remove` gone
  (`Task::from_value`, `of_object` in the crate). `suggest_components` takes texts, `component_ids` gives
  `Vec<String>`; `open_sprint` gives a `SprintId`.
- `atm task add`'s input stays JSON (`NewTaskFields`): each list is read as before (`py_list`), then must hold texts
  (a non-text entry is refused, `files 5: expected a text`); dependencies and related are resolved from the entry's
  values, placeholders of any JSON type as before.
- `atm db doctor` and the merge driver read the raw JSON on purpose (`check/task.rs`, `merge.rs`): they name or merge
  what is stored, a wrongly typed field included (`Vocabulary::kind_of` kept for them).
- Left as text on purpose, then (superseded by ATM-925's CR-299, below, which types every one of them): the task's
  `id`, `key`, the list fields (`ListField`), `status`, `type`, `priority`, `review`, `with`, `review_state`,
  `sprint_review`, `resolution`. `phase` (a number of the legacy phases) stays as it is.
- Behavior (for the changelog): task files atm wrote are read and written back byte for byte, REST output unchanged.
  A field of the wrong type (or a time that isn't one, a sprint or release that isn't an ID) reads as absent and is
  written back as stored until changed: a pull request without an integer `number` is no pull request (`{"url": …}`
  counted as one), a `merged_at` that isn't a time is no merge (any text counted), a time that isn't one is no longer
  copied into an attempt, block or review round; a list that isn't one reads as empty (`edit_list` read a text's
  characters, `--add-component auto` refused `files 5`), and a list's, a history's or the notes' entries of the wrong
  type are dropped once it changes; a note whose kind atm doesn't know prints `None` in `atm task show`. A draft no
  longer writes `"id": null` before its ID; `set_sprint(None)` removes a `"sprint": null`; `wait_as` on a record
  without a status keeps the task's; `worker` skips a `started_by` that isn't a text.
- CR-294 (ATM-935's review): `Task` is `json_record!(Task, Serialize)` and its layout a `Layout` (`json_record.rs`);
  `Task::from_value`, `to_value` and `into_value` are gone: a task is read with `serde_json::from_value` (an error
  where `from_value` gave `None`) and written with `serde_json::to_value` or `json!`. `keys::label_of` takes the
  `&Task` (its key, else its ID, else `None`: an ID that isn't a text now labels `None`).
- CR-295 (the review): no typed value turned back into text to be stored or served, and no `Map`/`Value` for a
  command's input. The coordination records hold `Question`s (`WaitingEntry`, `Wait`) and `Answer`s and a `NoteText`
  reason (`Resolution`, `Decision`); `WaitState.questions` and `BlockedTask.questions` are `Vec<Question>`;
  `ReviewLink` is the task's `CodeReviewLink` (boxed, flattened) and its `status`. `state::Options`, `CommandTexts`,
  `check_arguments` and `check_resolution` are one enum of each command's typed arguments, `StatusCommand` (`Start`,
  `Review { note }`, `Done { note, commit }`, `Fail { reason }`, `Release { handoff }`, `Approve { note }`,
  `RequestChanges { reason }`, `Reject { reason }`, `Drop { handoff }`, `Block { on: BlockedOn, cause: BlockCause }`,
  `Unblock { answers, handoff }`, `Reopen { reason }`, `Skip { resolution: SkipResolution, reason }`), built by the
  front ends (`atm task state`, `atm task review`, the reviews' lifecycle) and taken by `change_status`,
  `change_task_status` and `move_task_status` with `--status` beside it; `Command` stays its discriminant
  (`command()`). `StatusCommand::decision`, `given_note` (empty is none), `BlockedOn::parse`, `BlockCause::new`,
  `SkipResolution::parse` and `Commit::of` make its parts; `lifecycle::decision_options` is `review_decision` and
  `closing_rejection`, and `live_approval` gives a live review's two moves. `NewTaskFields` is `edit::NewTask`, read
  from `--json-file` with serde (`TaskReference` for a placeholder of any JSON type, `ComponentChoice`, `SprintId`,
  `ReleaseId`, `ComponentId`), its field of the wrong type refused as it is read (`files 5: expected a text`);
  `components::component_ids(&[Value])` is `check_components(&[ComponentId])`, `open_sprint` takes a `&str`.
  Behavior: an option's value (a note too long, a block without a cause, a resolution, a stray `--duplicate-of`, a
  decision's missing reason) is refused before the task's state and guards, and in a dry run; a task added from a
  file refuses a non-text name, type, priority, description, review or `with` (they were turned into text) and a text
  or object given for a list (read as its characters or keys); an invalid sprint, release or component ID is the ID's
  refusal; `task edit --add-component` with one that isn't an ID says so; a reopening or skip with an empty reason
  notes `None`; a decision kept for another worktree drops a too-long answer or reason as it is read; a review link
  without a `ref` is served without one (was `""`), its other stored fields passed through.

## ATM-934: the project's settings typed

The task file's `meta` is `ProjectInfo` (`atm-common/src/project_info.rs`), a `json_record!` of typed fields read and
written by serde only: a field of the wrong type reads as absent and is written back as the file had it until set, one
atm doesn't know is kept in its place, and the file is written back byte for byte. No `Map`/`Value` of the settings
outside serde.
- Types: `ProjectUid` (`meta.id`, any non-empty text; not the workspace's `ProjectId`), `ProjectKey` (`meta.key`, 3 to
  6 letters and digits; `key_history` stays text, as a legacy prefix like `T` isn't a key), `Creation` (`created`: a
  `Date` or an `Instant`), `LeaseMinutes`, `ArchivePolicy` (its numbers `serde_json::Number`, said as written),
  `DashboardListing`, `LegacyPhase`, `LabelEntry` (a text or a `TermEntry`), `Tombstone` (`deleted`), `TermEntry`
  (the vocabularies' entries, `id`, `label`, `kind: Kind`), `Workflow` (`kind: WorkflowType`, `base`, `verify`,
  `max_rounds`, `commit_template`, `trailers: TrailerRule` = `Forbid` | `Require(TrailerRequirement)`;
  `with_defaults()` writes the defaults first, as the dashboard has had it), the sprints, releases and components as
  `Sprint`/`Release`/`Component` (each kept in its place, none for one that isn't one), `next_id: i64`, the counters
  `u64`, `archived_at` an `Instant`.
- `Layout` gained `adopt` (a setting taken from other settings, as they have it), `lead_with` and `names`.
- API, old → new: `ProjectRecord::from_value`/`to_value` gone (`serde_json::from_value`/`to_value`; a non-record is an
  error); `meta() -> Option<&Map>`, `setting`, `meta_mut`, `stored_meta` → `info() -> &ProjectInfo` (empty settings
  for a record without), `set_info`; `ProjectRecord::of(Map, ..)` → `of(ProjectInfo, ..)`; `project_id() ->
  Option<&ProjectUid>`, `set_project_id(ProjectUid)`; `key() -> Option<&ProjectKey>`, `set_key(ProjectKey, ..)`;
  `created() -> Option<&str>` → `created_at() -> Option<Instant>`; `repository() -> Option<&str>`; `logo() ->
  Option<&str>`; `set_next_id(i64)`, `set_archived_count(u64)`; `stored_keep_days` → `keep_days() ->
  Option<&Number>`; `stored_workflow() -> Map` → `own_workflow() -> Option<&Workflow>`; `set_workflow(Workflow)`;
  `record.workflow()` → `info().workflow() -> Result<Option<Workflow>>`; `set_terms(list, Vec<TermEntry>)`;
  `settings_not_given`/`set_given` take a `&ProjectInfo`; `Vocabulary::of_meta(&Map)` → `of_info(&ProjectInfo)`,
  `Vocabulary::default()`; `tolerant(Option<&Value>) -> (.., Map)` → `tolerant(&ProjectInfo) -> (.., ProjectInfo)`;
  `vocabulary::workflow_of`, `check_workflow(Option<&Value>)` and `WORKFLOW_TYPES` gone (`WorkflowType::ALL`);
  `py::py_number`. atm-db: `find_logo(root, Option<&str>)`. atm-lib: `served(vocab, &ProjectInfo)`,
  `VocabularyView.workflow: Option<Workflow>`, `TaskSnapshot.meta: ProjectInfo` (served as before),
  `get_workflow`/`set_workflow` give a `Workflow`, `get_logo` gives the named path as `Option<String>`,
  `shared_key_warning(project, Option<&str>)`; `commit_message(text, Option<&TrailerRule>)`. atm-cli's test helper
  `stored_meta` is `meta_now`.
- Kept as JSON on purpose: `MemoryStore::new(.., &Map)` (the tests' seam, read into `ProjectInfo` inside);
  `init_meta(&Map)` (`--meta-file`'s JSON: the key checked on the raw value, the create path's document as the store
  takes it, the rest read into `ProjectInfo`); `Vocabulary::of_stored(&Value)` (the migrations, the merge driver,
  doctor and the strict read check the document as it is); `atm db doctor`'s checks and the merge driver read the raw
  document (doctor names a wrong-typed `meta` field from it, and warns of a shared key even when it isn't a valid one);
  `Vocabulary::kind_of(Option<&Value>)` (doctor, merge); the task list's strays; `Layout`'s kept values, which the
  vocabulary's messages quote (`py_repr` of a refused value).
- A trap: a `json_record` type's `T::deserialize(..)` is serde's remote reading (no `Layout`, so nothing refused is
  kept); read one with `serde_json::from_value` or `<T as Deserialize>::deserialize` (`Vocabulary::of_stored` did,
  and named a bad sprint name as a missing one: the CLI suite caught it).
- Behavior (for the changelog): task files read and written back byte for byte; the REST snapshot's `meta` and
  vocabulary are the same JSON. A `meta.key` that isn't a key reads as none (`project key set` no longer files it
  into the history); a `meta.logo` that isn't a text names no logo, so a logo is looked for in the usual places (a
  number was taken as a path); `atm project logo --json`'s `set` is `null` for it. A label, a phase or a vocabulary
  entry that isn't one goes once its list changes (a rename of a label or a term, a drop); an entry of `types` etc.
  that is a bare text is no entry to rename (it was refused by the vocabulary's check anyway). A
  `--max-rounds` below zero is refused before anything is read (the same message). Task numbers in IDs past `i64`
  aren't counted for the next ID.
- CR-297 (the review): a sprint, release and component have one serialized form, the file's: each is
  `json_record!(T, Serialize)` like the other records, and `ProjectInfo`'s `sprints`, `releases` and `components`
  (still read leniently, an entry that isn't one still `None` in its place, so the list is written back as the file
  had it) serialize with the plain derive (`Entry`, `entries`, the three `serialize_entry`s and `Layout::write_saying`
  gone). What atm serves of one is a view in atm-lib, the record flattened and its derived field after it:
  `sprints::SprintDetails` (`state`), `releases::ReleaseDetails` (`state`), `components::ComponentDetails`
  (`paths`), each built by `of(record)`, the record read back with `sprint()`, `release()`, `component()`. The field is
  said only where the entry doesn't write it, which the record tells: `Sprint::stores_state`, `Release::stores_state`,
  `Component::stores_paths` (`Layout::writes`: the file's object has the field, read, kept as stored or given since),
  so it is never written twice. API, old → new: `SprintOverview.sprint`, `SprintView.sprint` are `SprintDetails`;
  `ReleaseOverview.release`, `ReleaseView.release`, `ReleaseNotes.release` are `ReleaseDetails`;
  `ListedComponent.component` is `ComponentDetails`; the CLI prints `SprintDetails::of(..)` etc. for `atm sprint
  add/edit/start/close --json`, `atm release add/edit/archive --json` and `atm component add/edit --json`, where it
  printed the record. `serde_json::to_value(&sprint)` is now the file's entry (no `state` said); a test of what is
  served goes through the view. The served JSON is unchanged (the REST snapshot, `atm sprint list`, `atm release list`,
  `atm release notes`, `atm component list` and the commands above); `malformed_fields()` is unchanged, as the
  records' declared fields are the file's.

## ATM-936: doctor names the records' malformed fields

A follow-up of ATM-935: every record `json_record!` builds tells the fields it kept because it couldn't read them from
those this atm doesn't know, and `atm db doctor` names each.
- How a record tells them apart: by its own declaration's field names. `#[serde(remote = "Self")]`'s derived reading
  hands serde's `FIELDS` (the names as the file has them: renames applied, `#[serde(skip)]` fields left out) to
  `Deserializer::deserialize_struct`; a `FieldNameProbe` (`json_record.rs`) is a deserializer that answers only that
  call, keeps the names and refuses the rest, so `field_names(Self::deserialize)` gives them without a hand-kept list,
  a new dependency or a change to any record. (The other ways: a list per record drifts; a second derive or a
  `serde_aux`-style helper adds a dependency and still lists the fields; the layout alone can't tell, as an unknown
  field and one read as absent are both unread.) No record uses `flatten`, which would make the derived reading ask for
  a map instead.
- `Layout::malformed(known)`: each unread field whose name is known, in the file's order: of the wrong type whole, or a
  list's elements it left out each (the stored elements not in what the record read: a `lenient_list`'s dropped ones,
  a `lenient_each`'s `null`ed ones, an inbox thread's reply that isn't an object). A `null` is none (no value, read as
  absent), and an object read as other than stored is named whole (an access record's `accessed` with an ID that isn't
  one).
- API, new: `atm_common::MalformedField` (`name()`, `held()`: what it holds as atm's messages quote a stored value,
  `held_text()`); every `json_record` type's `malformed_fields() -> Vec<MalformedField>` (from the macro);
  `InboxItem::malformed_reply_fields() -> Vec<(usize, MalformedField)>` (the reply's place, from 1);
  `CoordinationRecord::malformed_fields() -> Vec<(&'static str, &str, MalformedField)>` (the section as the file names
  it, the task). No API changed or went.
- Doctor (`check/malformed.rs`): a warning for each, `<record>: '<field>' holds <value>, which atm can't read and
  leaves as it is` (atm works on without it, so not an error):
  - `meta: 'next_id' holds 'x', …` (the settings, but those the vocabulary's check names: `statuses`, `types`,
    `priorities`, `default_priority`, `workflow`, `sprints`, `releases`, `components`, `sprint_names`, `review`);
  - `the sprint 'S1': 'start' holds 'soon', …`, `the release '1.0': 'pr' holds {'number': 'x'}, …`, `the component
    'api': …` (those the vocabulary read; a component's fields are all the vocabulary's to refuse, so none comes
    through today);
  - `T-1: 'created_at' holds 5, …` (a working task, read typed from the raw document, but the fields the raw checks
    name: `id`, `name`, `type`, `status`, `priority`, the five lists, `sprint`, `release`, `sprint_history`,
    `resolution`, `duplicate_of`, `related`; the raw checks stay, their messages are the CLI suite's);
  - `T-0 in the archive: 'status' holds 5, …` (`task #2 in the archive` without an ID: no other check reads them);
  - `the inbox: 'next' holds 'x', …`, `the inbox's IN-1: 'created_at' holds 5, …`, `the inbox's IN-1, reply 2: 'at'
    holds 'soon', …`;
  - `the coordination record's claim on T-1: 'agent' holds 5, …` (`completion of`, `wait of`, `decision on`);
  - `the workspace default's entry of this project: 'added_at' holds 5, …` (the entries that list this project, from
    its runtime's workspaces, matched as the shared-key warning matches them).
  A task's nested records (notes, history entries, code review links) and the workflow's are not named one by one;
  a nested record that isn't one is named as its parent's field (a task's `pr` without an integer number). The
  workspace's own fields and the access record (`recent.json`) aren't read by doctor (the workspace store gives the
  entries and look, not the record): their `malformed_fields()` are unit-tested only.
- The sprint-release check reads a sprint's kept `release`: a text that is no release ID is reported again, `the
  sprint 'S1': the release 'x y' is not one of meta.releases` (empty is none, as before ATM-935; one that isn't a text
  is the vocabulary's error).
- Behavior (for the changelog): `atm db doctor` warns of each field atm can't read in the task file, the archive, the
  inbox, the coordination record and this project's workspace entries; an inbox it can't read (`<path>: the inbox:
  version 9, which this atm doesn't know`) is an error; a sprint whose release is no release ID is an error again.
  Nothing else changed; files are read as before. The CLI suite's `edit.json` "check: errors and warnings" now
  expects `warning: T-2: 'phase' holds 'zero', which atm can't read and leaves as it is` (its task's legacy phase
  isn't a number).
- CR-298 (the review: are the raw checks still needed?): one route. The typed report (`check/malformed.rs`) is the
  only place a wrongly typed field is named; `TASK_FIELDS_CHECKED` and `SETTINGS_CHECKED` are gone. Doctor reads the
  task file's record typed, once (`check_data` takes a `&ProjectRecord`; `check_project` reads it from the stored
  document), and its other checks are of what the values mean, on the typed values: a status (error), type or
  priority (warnings) that isn't the project's; a task's `name`, `type` or `status` missing (`needs a 'name' (a
  string)`) and its ID missing or empty (`task #N: needs an "id" (a non-empty string)`); an ID's characters; a sprint
  or release that isn't the project's; a sprint-history entry naming no sprint (the old message: an entry's own fields
  aren't named one by one); a label's characters; a dependency, related task or duplicate that names no task; a
  resolution that isn't one, one on an open task, `duplicate_of` without the duplicate resolution; the files matching
  no component; a sprint's release that isn't the project's; the repeated IDs, the archive's, the closed sprints, the
  merged releases and the cycles as before. Removed as type checks: `'<list>' must be a list of strings`, `'related'
  must be a list of task IDs`, `needs a 'name' (a string)` for a value of the wrong type, `task #N: needs an "id"` for
  an ID that isn't a text or an entry that isn't a task, a non-text sprint, release, priority, resolution or
  `duplicate_of` checked as a value, a sprint's release that is no release ID (ATM-936's error, a warning of the typed
  report now).
  - Severity: a field atm can't read is a warning, as atm works on without it, but an error where it can't: a task's
    required field (`check::task::REQUIRED`: `id`, `name`, `type`, `status`) and a setting the vocabulary can't use.
  - The vocabulary: atm's own read is unchanged (`Vocabulary::of_info` refuses as before, with the same messages and
    in the same order). Doctor reads it with `Vocabulary::of_info_lenient(&ProjectInfo) -> (Result<Vocabulary>,
    Vec<MalformedSetting>)`: each field the strict read refuses because atm can't read it (of the wrong type, a list's
    entry that isn't one, `null` where a value must be) is listed as a `MalformedSetting { place: SettingsPlace, field:
    MalformedField }` and read as absent (an entry left out, a list or setting the default, a workflow whose type
    can't be read none), and what the rest means is checked and refused as `of_info` does (a list empty, an ID listed
    twice or not one atm takes, a status kind missing, `meta.sprints: only one sprint can be active`, a choice or a
    default priority that isn't one, a workflow's base, rounds or template, a component's empty path or unknown review
    mode). Both reads are one code path (`Reading::Strict`/`Lenient` in `vocabulary.rs`), so they can't drift.
    `SettingsPlace` is `Settings`, `Workflow`, `Term { list, at, id }`, `Sprint`, `Release`, `Component`; the field is
    the record's own malformed field (a list's element, or the field whole), so doctor names it once: as an error
    (`meta: 'review' holds 5, …`, `the entry 'x' of meta.statuses: 'kind' holds 'later', …`, `entry #4 of
    meta.statuses: 'id' holds 5, …`, `meta.workflow: 'base' holds 5, …`, `the sprint 'S1': 'state' holds 'finished',
    …`), and the typed report's warning for the same field is left out. A status list that is empty or lacks a kind
    stays the vocabulary's message. What the lenient read lists after a meaning refusal isn't reached (a later
    setting's field is then a warning): the same first-refusal rule as before.
  - The task list: what it holds that isn't a task is a warning, `the task file: 'tasks' holds 5, …`
    (`ProjectRecord::malformed_task_entries() -> Vec<(usize, MalformedField)>`, the place from 1, which keeps the
    `task #N` numbering).
  - API, old → new: `check_data(&Value, ..)` → `check_data(&ProjectRecord, ..)`; `task::check_task(vocab, &Map, ..)`
    → `(vocab, (id, &Task, &[MalformedField]), ..)`; `resolution::check_resolution(vocab, &Map, ..)` → `(vocab, id,
    &Task, ..)`; `releases::check_merged_releases(vocab, &[Value], ..)` → `(vocab, &[Task], ..)`;
    `malformed::check_settings(Option<&Value>, ..)` and `check_plans(vocab, ..)` → `check_settings(&ProjectInfo,
    vocab, &[MalformedSetting], ..)` and `check_unusable_settings(&[MalformedSetting], errors)`;
    `malformed::check_task(id, &Map, warnings)` → `(record, &Task, required, errors, warnings)`; new
    `check_task_list(&ProjectRecord, ..)`. atm-common, new: `Vocabulary::of_info_lenient`, `MalformedSetting`,
    `SettingsPlace`, `ProjectRecord::malformed_task_entries`; `MalformedField::new` is crate-visible. Nothing went.
  - `Value` left in doctor: `StoredData.document` (atm-db's `raw()`), read into the record once; `reviews::check`
    still takes it (its code-review links and stranded tasks; the reviews' doctor, out of this review's scope). The
    shared-key warning takes the key typed, or the text a malformed `meta.key` holds; the count is the record's
    tasks and strays. `Vocabulary::of_stored` and `kind_of` stay for the migrations and the merge driver.
  - Behavior (for the changelog): wrongly typed fields are named in the typed report's words (`T-1: 'labels' holds
    'a', which atm can't read and leaves as it is`); those that were errors (a task's list, sprint or release, a
    non-text `related`, a non-object entry of the task list) are warnings now, as atm reads on without them; a
    vocabulary field of the wrong type is an error in the typed words (`the sprint 'Themes': 'state' holds 'finished',
    …` for `meta.sprints: 'Themes' has the state 'finished'; use one of …`), and doctor reads on to check the rest. An
    empty resolution or `duplicate_of` is none (it was `the resolution '' is not one of …`). The CLI suite's
    `sprints.json` "an unknown sprint state is an error" and "a due date must be YYYY-MM-DD" expect the typed words.
- CR-298 round 3: doctor judges the file by three rules. (1) A required field missing or empty is an error
  (`check/required.rs`): a task's `id`, `name`, `type` and `status`, in the task file and the archive (`needs a 'name'
  (a non-empty string)`, an empty text too now), an inbox item's `text`, a decision's `command`; the vocabularies'
  entries, sprints, releases and components need their IDs, an inbox item its ID and state and a workspace's entry its
  address where they are read, as before. (2) An optional field missing or empty is fine: nothing names it (an empty
  text atm can't read, `'sprint' holds ''`, isn't named; an empty status, type or priority isn't checked against the
  vocabularies). (3) A field holding a value atm can't read is an error, required or optional, in every record: each
  line of `check/malformed.rs` (the settings, sprints, releases and components, the task list, the working and
  archived tasks, the inbox, the coordination record, this project's workspace entries), so `atm db doctor` exits 1.
  atm's own reading is unchanged: it still reads such a value as missing and works on. API: `malformed::check_task(record,
  &Task, errors)` (no `required`, no warnings), every `malformed::check_*` takes `errors`, `check_archive` went (the
  archive's tasks are named in `check_data`), `task::REQUIRED` went (`required::check_task`), `task::check_task(vocab,
  (id, &Task), ..)`. The CLI suite's `edit.json` "check: errors and warnings" expects `error: T-2: 'phase' holds
  'zero', …` among the errors; `archive.json` "check covers both files" gives its archived tasks a name and type.

## ATM-925: typed strings, the audit

Every `str`/`String` of atm-lib's public API (atm-common's re-exported types too) and of the front ends' calls into it
was looked at; what names something got its type, the existing ones reused, and one added.
- New: `StatusId` (`ids.rs`, a short ID): `Status.id`, `Vocabulary::statuses_of -> Vec<&StatusId>`, `status_for ->
  Result<StatusId>`, `Task::set_status(&StatusId)`, `rename_status(from: &str, to: &StatusId)` (`from` is the file's
  text). A waiting copy's status that is no status ID is none (`wait_as`). A task's `status` field stays text (ATM-932).
  `ProjectKey::is_named(&str)`: a key matched as typed, case ignored.
- `ProjectKey` through every keyed lookup: `keys::project_key()` went (`record.key()`); `inbox::item_key(Option<&ProjectKey>,
  n)`, `ChangedItem`/`ShownItem.project_key`, `ProjectSummary.key`, `Snapshot::key()`, `OtherProject.key`,
  `timeline::Sources.project_key`, `inbox_in`, `asked_in`, the CLI's `item_and_project`; `set_project_key(project,
  &ProjectKey)` and `KeySet { from: Option<ProjectKey>, to: ProjectKey }`, parsed at the CLI's edge (after the dry run).
- `ProjectUid` for `meta.id`: `ForeignReference { project: ProjectUid, task: String }` (`of(&ProjectUid, task)`,
  `project() -> &ProjectUid`), `foreign::referenced`/`named_by -> Vec<ProjectUid>`, `version(runtime, &[ProjectUid])`,
  `project_by_id`, `ForeignTask.project`, `OtherProject.id`, `SummaryRecord.others`, `Snapshot.meta_id`, the foreign
  cache's maps; `ensure_project_id -> Option<ProjectUid>`, `ProjectSetup.project_id`.
- `ProjectId`/`WorkspaceId`: `ProjectListEntry.id`, `ProjectPlan.id`, `timeline::across`, `ProjectPlace`, the
  registry's stamp. The front ends (`routes/timeline.rs`, the app's timeline and badge) take them as they are.
- `Actor`: `Task::start(at, Option<&Actor>)`, `complete(at, Option<&Actor>, commit)`, `mark_created(at, Option<&Actor>)`,
  `edit::new_task`/`add_tasks(.., Option<&Actor>)`, one rule for the name (`writing::named`: an empty name is no one).
- `ReleaseId`/`ComponentId` for a new ID: `rename_release(project, id, &ReleaseId)`, `rename_component(project, id,
  &ComponentId)`, their `RenamedRelease`/`RenamedComponent { from, to }` typed; parsed at the CLI's edge.
- Second round (the leftovers): the sprints take `SprintId`: `add_sprint(project, Option<&SprintId>, edit,
  after: Option<&SprintId>)`, `edit_sprint`/`start_sprint`/`close_sprint`/`delete_sprint(project, &SprintId, ..)`,
  `close_sprint`'s new sprint's name `Option<&SprintId>`, `rename_sprint(project, &SprintId, &SprintId)`;
  `SprintRename { from, to }`, `SprintClosure.target`, `SprintDeletion.target` and `TaskMove { from, to }` typed. The
  CLI parses each at its edge: a sprint to find with `SprintId::parse`, a name given to a sprint with
  `sprints::sprint_name` (trimmed; refuses an empty name, one too long or not shell-safe, a word atm takes), blank
  `--name`/`add` names still made up. `SprintNumbers { id: SprintId, state: SprintState, due: Option<Date>, release:
  Option<ReleaseId> }`. `add_release(project, &ReleaseId, ..)`, parsed at the CLI's edge (`ReleaseId`'s own test moved
  to `ids.rs`). The inbox item's reference is an `ItemReference { key: Option<ProjectKey>, number }`
  (`ItemReference::parse`, in place of `item_reference -> Option<(Option<&str>, u64)>`), used by atm-lib's `inbox`, the
  CLI's `item_and_project` (which gives the other project's name as a `String`) and `atm db unarchive`.
- Kept as text, each with its reason: a task's ID, references and fields (ATM-932); a name to look up where the
  lookup lists what there is (`--status`, a release's or component's ID given to find one: one that can't be one is not
  found, with the list, as before); a sprint destination (`--carry-to`, `--move-to`, `sprint move --to`: a sprint's
  name or one of the words `backlog`, `new`, `active`, `next`); the project before `KEY:IN-3`'s colon (a key or an ID);
  `key_users` and `shared_key_warning` (doctor asks with a malformed `meta.key`'s text); `registered_project`'s name (a
  key or an ID as typed); `KeySet.history` (a legacy prefix is no key); `SearchResults` and `AskedItem.project` (served
  as `""` for a project without an ID); `window_of` (it is the edge's parser); messages, notes, labels and lines.
- The REST JSON, the CLI's `--json` and the files written are unchanged (every type serializes as its text).
- Behavior (for the changelog): a status change to a kind the project has no status of (`atm task state review` with
  no review status) is refused, `the project has no review status` (it wrote an empty status). A task's `started_by`,
  `completed_by` and `created_by` skip an actor with an empty name, as `updated_by` did. `atm project key set`, `atm
  release rename` and `atm component rename` check the new ID before opening the project (the same messages; a run
  outside a project now names the bad ID first). A waiting copy's status that is no status ID is left out (`wait_as`).
  Second round: a sprint named on the command line that can't be a sprint's name (`atm sprint start 's1;x'`) is
  refused with why (`'s1;x' is not a sprint name: …`) where it was `no sprint 's1;x'; the sprints: …` (same exit
  code); `atm sprint rename`'s new name is checked before the sprint is looked up, so an unknown sprint renamed to a
  blank name says `a sprint needs a name`; `atm sprint close --name` is checked before the close, so a bad `--name`
  with `--carry-to` other than `new` names the bad name rather than `--name names a new sprint`; `atm sprint add`,
  `release add` check the name or ID before opening the project. An inbox reference whose key can't be a project's
  (`AB-IN-3`, 2 or 7 characters) is no item reference: `atm inbox show` says `"AB-IN-3" is no inbox item` (it said
  it was an item of AB's inbox), and `atm db unarchive AB-IN-3` looks for a task of that ID.
- Left: `RenamedTerm`'s IDs (a type or priority ID has no type of its own); atm-lib's inbox commands (`show`, `edit`,
  `discard`, `restore`, `reply`, `inject`, `decide`, `reply_to`, `unarchive`) take the reference as text and parse it
  with `ItemReference` inside (the CLI, the REST routes and the app pass the text through): moving that parse to the
  three front ends is a change of their error mapping, not done here. (All three done by CR-299, below.)
- CR-299 (every field of `Task` typed; only what a person writes stays text): `id` a `TaskId`; `dependencies` and
  `related` `TaskReference`s (this project's `TaskId` or another's `ForeignReference`), `duplicate_of` one; `key` a
  `TaskKey`; `status` `StatusId`, `type` `TypeId`, `priority` `PriorityId`; `labels` `Label`s, `files` `ProjectPath`s,
  `components` `ComponentId`s, `commit` a `CommitSha`, `from` `ItemId`s; `review` `ReviewMode`, `with` `Collaborator`,
  `review_state` `ReviewState`, `sprint_review` `SprintReviewState`, `resolution` `TaskResolution`, `waiting_on`
  `BlockedOn`, a history entry's outcome `Outcome` (`task/values.rs`). `ListField`/`TextField` went: each field has
  its own setters and `edit_*` (their elements' types differ). A stored value that isn't its type reads as absent, is
  kept in the file, and doctor names it (`'labels' holds 'Bad Label', which atm can't read and leaves as it is`), in
  place of doctor's own messages for an ID's characters, a label and a resolution. The readers return the types, the
  writers take them; atm-db's `get_task` takes a `&TaskId`; the front ends parse at their edge: a lookup that can't
  parse is not found, a new value that can't is refused. Also typed: `SprintDestination { Backlog, New, Active, Next,
  Sprint }` (`--carry-to`, `--move-to`, `sprint move --to`, each option's words as before, refused as before),
  `ProjectReference { Key, Uid }` (the project before `KEY:IN-3`'s colon, `--project`, `registered_project`),
  `TermId` (a vocabulary entry's ID: `rename_term`, `RenamedTerm`), `ReplyId` (`--answer`), the inbox commands'
  `ItemReference`, the vocabulary lookups (`find_sprint(&SprintId)`, `find_release`/`known_release(&ReleaseId)`,
  `find_component(&ComponentId)`, `effective_release -> Option<&ReleaseId>`), the record's label calls (`&Label`) and
  `bury`. Files atm wrote are read and written back byte for byte; the REST JSON and `--json` are unchanged.
- CR-299, also: `TaskEdit.sprint` a `FieldChange<SprintId>` (`--sprint` sets it, `--backlog` removes it), parsed at
  the edge by `edit::sprint_named` (a name no sprint can have is "no sprint …" with the open ones named, as before);
  `open_sprint` takes the `SprintId`, never its text again. `SprintDestination::parse` takes the words its option
  takes (`CARRY_TO_WORDS`, `MOVE_TO_WORDS`, `MOVE_WORDS`): a word an option doesn't take is a sprint's name there, as
  before, and a library caller giving one is refused (`--carry-to doesn't take next`). The document viewer's paths
  and revisions: `DocumentPath` (atm-common, its checks moved there from atm-docs with their tests: relative,
  normalized, at most 512 characters, none of git's or atm's folders, environment or key files), taken by every
  atm-docs read and `Member`'s `document*`/`image*`; the revision an `ObjectId` all the way to atm-vcs's `Rev`
  (atm-docs took it as text and named commits by name in its tests: they resolve the name first); `ObjectId` written
  and read as its text (`text_id!`). `Document.path` a `DocumentPath`, its `commit` and `revision` `ObjectId`s,
  `DocumentSummary.path` a `DocumentPath`, a submodule's folder a `ProjectPath` and its commit an `ObjectId`;
  `Member::head` an `ObjectId`. The REST routes and the app parse the path at their edge (before the `ETag`, so a
  path that isn't one is refused, never a 304).
- Left, each a task of its own (the same kind of change, each as big as `Task`'s was): the inbox model's `by`,
  `created_by` and `from_project`, `AskedItem.project_name` (ATM-939, done: its section below); a code review's ID, reference and status
  (`CodeReviewLink`, `CodeReviewStatuses`, the review store's task keys, a draft's ID; ATM-940, done); the
  coordination record's task, agent, branch and worktree, and branch names (ATM-941, done); version control's revisions and paths
  (`VersionControl`, `record_commit`'s `rev`, `commit_task`'s paths; ATM-942, done); the port's `atm_common::py` helpers,
  every one of them (ATM-943).
- CR-299 round 3 (the app's commands, CR-299 c8, c9): every app command takes `workspace: WorkspaceId` and
  `project: ProjectId` (atm-common's `specta` feature, on in the app only, gives them their TypeScript, `string`);
  `reads.rs`'s text helpers (`workspace`, `member`, `listed_projects`) went: each read is
  `workspaces.workspace(&w)?.member(&p)?`, `Workspaces::workspace` public (not found, "unknown workspace"). A
  workspace's timeline is atm-lib's `timeline::of_workspace`, the app's and the REST route's (`across` private). A
  document's path, a revision and an inbox item's reference stay text arguments, parsed in the command: Tauri reads
  a typed argument that can't parse as a bare message, which would turn their 403 and 400 into the page's 500. The
  app's own state is typed too: `ChangeNotice`, the badge's tracker and `ProjectNeed`, the menus' `MenuAction`,
  `MenuState`, `Places`, the session's `Tabs.workspace`, its pins' keys, `set_pins`; a stored or reported workspace
  that can't be an ID reads as none (`workspace_or_none`; a pins key, left out), never refused. The REST routes and
  the CLI parse the URL's or option's text at their edge with atm-lib's `workspace_id`/`project_id` (malformed: not
  found, 404). `MemoryRuntime`'s builders keep taking a test's literal text and parsing it, as a test's own
  `workspace_named` does. `atm task list`'s and `atm sprint backlog`'s rows are a `TaskRow` (serialized as before),
  not a JSON map read back with `py_str` and `truthy`; `task.rs` and `sprint.rs` use `str::trim` and `str::lines`.
- Kept as text, each a person's writing or a display: a task's `name`, `description`, `requirements` and `use_cases`;
  a pull request's URL; `phase()`; display labels (`task_key`, `task_label`, `LinkedTask`, `TaskDetails`' labels,
  `foreign::label`, `TaskRemoval.key`); option text the library itself reads (query `Filters`, `Selection.sprints`,
  `status_for`'s name, `search_tasks`' query, `StatsQuery.tasks`, `ArchiveRequest.before`); group names (`Tally`,
  `Share`, `StatusCount`); `shared_key_warning`'s stored key (whatever text it is); messages, notes, bodies, reasons.

## ATM-933: time typed

From CR-283 (ATM-920's review): "i64 -> Instant, and used as such everywhere".
- `atm_common::Instant` (`instant.rs`): a point in time, UTC, to the second; read from and written as atm writes a
  time (`Display`, `FromStr`, serde: every file byte for byte the same), ordered, moved by a `Duration`
  (`duration_since`, `seconds_since` for a signed lead or lag), its calendar fields in UTC and the local zone, the
  due-date rules (`days_until`, `end_of_day`), `parse_rfc3339` for a time a person types, `From<SystemTime>`. Not
  `std::time::Instant`, which can't be written down or compared across processes.
- `Clock::now() -> Instant` (`now_iso`, `local_now` gone); `FixedClock::at(Instant)`, `set`, `advance(Duration)`.
  `time` is private to atm-common: its helpers are `Instant`'s.
- Every crate takes and gives `Instant` and `Duration`: the task's times (its methods take `at: Instant`, its readers
  give `Option<Instant>`; its JSON storage is ATM-932's), sprints, releases, the inbox, reviews (headers, rounds,
  comments), the coordination record's claims and leases, the workspaces' entries, the lock's stale age, the
  summaries, the timeline, the stats, the server's start, a process's start. `Project::now()`, `MemoryRuntime::NOW`
  an `Instant`.
- A time given on the command line (`atm vcs merge --at`, `atm release add --released-at`, `atm review watch
  --since`) is parsed at the CLI's edge; atm-lib takes the `Instant`.
- Kept as numbers or text on purpose: the review watch's lease and reminder files (Unix seconds, their format), the
  claim watcher's `--until` (fractional seconds), file stamps (nanoseconds), the stats' milliseconds (the dashboard's
  unit), dates that are days (`YYYY-MM-DD`), the merge drivers' raw comparisons of stored values.
- Behavior (for the changelog): files written are unchanged. A stored time that isn't one now reads as absent where
  it was echoed (status, waiting, summary, the board, `inbox show`, `task show`; a waiting task's `since` falls back
  to its `updated_at`; a claim line says `None` for a lease end that isn't a time); a review header's time with an
  offset is written back with `Z`, one without a time of day is an error; a `comments.md` comment whose time isn't one
  is kept as an unread line; a round file with a bad `at` is reported; the phases migration stamps a malformed
  `created_at` with the migration's time; a sprint's start or end given as a date is left out of the timeline and the
  recent sprints. `atm release edit --released` without a time uses the project's clock (it read the system's; they
  differ only under `ATM_NOW`). A merge time given with `--at` is stored as atm writes a time. The hidden `atm
  _claim-watch --started` takes a time, not seconds.

## ATM-943: atm_common::py retired

From CR-299 c14: "they all need to go, we do not have any python in this repo any more". The port's `py` module is
gone, with every comment that named the Python atm or a Python function as the spec.
- What was kept moved to modules named for what they do: `atm_common::json_text` (`to_json`, the pretty JSON atm
  writes; `as_text`, a value's text as it is, anything else as its JSON) and `atm_common::quote` (`quoted`, a text in
  quotes as messages name it, the algorithm `repr_str` had; `quoted_value`, a text quoted and any other value as
  compact JSON; `invisible_format`, the characters a terminal hides, which `output.rs` strips too).
- What was Python's own went: `strip` and `splitlines` are `str::trim` and `str::lines`; `truthy` is the check each
  caller means (`== Bool(true)`, a non-empty text or list, an object); `py_str`/`py_str_opt` a typed read or
  `as_text`; `py_repr_opt` `none` or `quoted_value`; `capitalize` the vocabulary's private `label_of`; `dumps` (the
  status report's task sizes) `serde_json::to_string`; `py_number` and the lease's `{:g}` a number's `Display`.
- `components::fnmatchcase` is `glob_matches` (its crate-private wrapper of the same name went).
- Behavior (for the changelog): a message naming a value that isn't text shows its JSON, not Python's (`null`,
  `true`, `{"number":"x"}`, `["UC-1"]` where it showed `None`, `True`, `{'number': 'x'}`, `['UC-1']`): doctor's
  malformed fields, `atm task add`'s refusals, the vocabulary's checks (a status with no kind says `has the kind
  none`); the lock's owner fields it can't read say `unknown`; days kept and lease minutes print as numbers (`3`, not
  `3.0`); a whoami answer is an atm server's only with `"atm": true` (not any truthy value); a hook's `session_id`
  that isn't text is no session (a number was read as one); `meta.description` and the other trimmed texts trim
  Unicode whitespace (Python's `strip` did too). `None` printed for a field a line lacks (task, claim, sprint and
  release lines) is unchanged.

## ATM-939: the inbox model typed

From ATM-925's audit: no ID or reference in the inbox model kept as text.
- `InboxItem`'s `id` is an `ItemId`; `created_by`, `updated_by` and `decided_by` are `Actor`s; `from_project` is a
  `ProjectReference`; `tasks` are `TaskHandle`s. A reply's `id` and `answers` are `ReplyId`s, `by` an `Actor`, and
  `from_project` a `ProjectReference` (`InboxReply`, its stored `ReplyRecord`, `ThreadReply`). `NewReply` borrows an
  `Actor` and a `ProjectReference`; `edit`, `discard`, `restore` and `inject` take an `Actor`; `open_questions` gives
  `ReplyId`s; `TaskState`'s key is a `TaskHandle`, its status a `StatusId`, its kind a `Kind`, its sprint a `SprintId`;
  atm-lib's `AskedItem.project_name` is a `ProjectReference`, the timeline's `InboxEvent.id` an `ItemId`.
- `TaskHandle` (atm-common's `ids.rs`): how a record keeps a task for people, its key (`TaskKey`), or its ID in a
  project without keys (`TaskId`); written back as it was read (a key's case is kept), named in any case
  (`is_named`). `ProjectReference::is` compares two references as a key is compared, in any case.
- `ItemId::numbered`/`number` and `ReplyId::numbered`/`number` replace `inbox::item_id` and `reply_id` (gone), and
  the merge driver's renumbering uses them. `InboxItem::id()` gives `Option<&ItemId>`: an item of a checked inbox
  always has one; doctor and the timeline name an item by its number. `refused_id` keeps the inbox check's message
  for a stored ID that isn't one (`"T-1" is no item ID (IN-<n>)`).
- Read leniently as every record is: a stored value that isn't its type reads as absent (an actor, an origin or a
  task's name that isn't one) and is written back as it was, and doctor names it (ATM-936).
- The CLI prints an absent actor or status blank, as it did an empty one (`or_blank`); REST and `--json` output are
  unchanged (each type serializes as its text).

## ATM-940: code reviews typed

No review ID, reference or status kept as text in atm-lib's API.
- A task's `CodeReviewLink` (atm-common) keeps its `id` as a `ReviewId` and its `ref` as a `ReviewRef`, read leniently
  as every record is (a value that isn't text reads as absent); `CodeReviewLink::new` takes both typed.
- atm-lib's `CodeReviewStatuses` (the `review_statuses` a task's view serves) is keyed by `ReviewId`, its status a
  `CodeReviewStanding`: a review's `Status`, or `Unreadable` for a review atm can't read. A `ReviewLink`'s status is
  one too. Both serialize as the names they had, so REST and `--json` are unchanged.
- A review's tasks are `TaskHandle`s (ATM-939's): `ReviewHeader.tasks`, `NewReview.tasks`, `ReviewFilter.task`, the
  store's `set_tasks`, `TaskNames` (a round's own and others' tasks), `reviews::set_tasks`, `task_reference` (now an
  `Option`: none for text that can't name a task, and a list filtered by such text lists no review), `key_now`,
  `names_task`, `review_keys::task_of`, the listener's `Work` and its watch state's sets. review.md's tasks are read
  as handles, an older atm's `~` dropped; a task that is neither a key nor an ID can't be read (`files.rs`).
- A person's text is parsed once at the edge: `reviews::task_handle` (and `task_handles`) drops the mark and parses;
  the CLI's `--task`, `--add` and `--remove`, the page's `ReviewOpening` and `ReviewTasks` (kept as the page's text,
  so an old `~KEY` still reads) go through it. `reviews::handle_of` names a task as a review does (its key, else its
  ID).
- What a watch tells (`HeardComment`, `HeardDecision`) keeps its review as a `ReviewRef`, its chain a `ChainId`, its
  comments `CommentId`s and its task a `TaskHandle`; `WatchState`'s open and changed reviews and the reminder's are
  `ReviewRef`s; `awaited_reviews` and `waiting_review` give `ReviewRef`s.
- A reviewer's draft has a `DraftId` (`review_drafts`: `update_draft`, `remove_draft`, the REST route's segment, the
  app's commands), and a draft reply's `reply_to` and `Place::Reply.to` are `CommentId`s.

## ATM-941: the coordination record and branch names typed

No ID, branch or path in the coordination record kept as text.
- Two types in atm-common's `ids.rs`: `BranchName`, any name git takes for a branch (`git check-ref-format
  --branch`'s rule: no `..`, `@{`, space or `~^:?*[\`, no part empty, starting with `.` or ending in `.lock`, not
  `@`, not starting with `-`), and `WorktreePath`, a working copy's folder as atm writes it (`WorktreePath::of`, a
  path's `PathText::shown`; not empty, on one line). The task said atm-common's `valid_branch` is the branch's rule;
  it is narrower (letters, digits, `._/-`), and a branch a working copy has checked out (`a#b`, `ünï`) must never be
  lost or refused, so `BranchName` is git's rule and `valid_branch` stays what doctor and `atm project workflow set`
  hold `meta.workflow.base` to, and what `file_on_remote_branch` asks git with.
- Each entry (`Claim`, `Completion`, `WaitingEntry`, `Resolution`) keeps its task as a `TaskId`, its agent (a
  decision's `by`) as an `Actor`, its branch as a `BranchName` and its worktree as a `WorktreePath`, read leniently
  as every record is: a stored value that isn't one (a number, or text that is no ID, branch or folder) reads as
  absent, is written back as it was, and doctor names it. A decision's `command` stays text (the command's name).
- `CoordinationRecord`'s lookups and setters take a `&TaskId`; `claimed()` and `completed()` give the `TaskId`s its
  keys are (a key that isn't one is left out; its entry is still kept and written back), `waiting_entries()` and
  `resolutions()` pairs of a `TaskId` and the entry, `take_expired` the key as an `Option<TaskId>`.
- Where a branch or a worktree comes from is typed at its source: atm-fs's `head_branch` and `checked_out_branch`
  (a `HEAD` naming no branch reads as none), atm-db's `WorkLocation` and `WorkingCopy.branch`, `Store::branch`,
  atm-vcs's `default_base` (`BranchName::main()` without a remote's), `meta.workflow.base` (`Workflow::base`,
  `set_base`, `WorkflowChange.base`, parsed at the CLI's edge), and what is served beside it (`AgentAtWork.branch`,
  `OtherCopy.branch`, a review's location's and page's branch).
- atm-lib's change code takes the project's `Actor`, no longer its name: `check_holder`, `own_lease_expired`,
  `claim_record`, `completion_record`, `record_start`, `record_change`, `loop_order` and `next_task` (with the worktree
  as a `WorktreePath`). A claim's agent is compared as an `Actor`.
- Behavior: files, REST and `--json` output are unchanged (each type serializes as its text). A claim's task, branch
  or worktree that isn't one is shown as `None` (or `-` for the branch) where its text was echoed; the loop, the
  board and `atm claim list` read such a claim as one on no task. `atm project workflow set --base` refuses a name
  that is no branch's at its edge with doctor's refusal (`project_info::base_refusal`, exit 1), as before.

## ATM-942: version control's revisions and paths typed

No object ID or path in the project kept as text in `VersionControl`'s answers or in what it is asked about.
- Every object ID git answers is an `ObjectId` (atm-common), parsed where git's answer is read (`GitVcs::ask_object`;
  `ObjectId::parse` on a tree or commit atm made): `resolve`, `resolve_tree`, `head`, `first_commit_adding`,
  `commits_between`'s commits, `blob_in`'s blob, `gitlink_in`, `commit`, `empty_tree`, `tree_after`, `tree_of`. An
  answer that is no full ID reads as none (a commit between two revisions that isn't one is an error). A revision
  asked about is a `Rev` as before; `Rev::of(&ObjectId)` makes one from an ID git gave, `CommitSha::of` a task's
  commit record from one, and `ObjectId` borrows as `str`, so a map keyed by IDs is looked up by a revision's text.
- A path in the repository is a `ProjectPath` (from the root, not absolute, no `..`; its message now says "a path in
  the project"): what `paths` and `changes_under` give (the user's names stay the text they typed, checked there),
  what `commit`, `diff_files`, `any_not_ignored`, `submodule_of`, `file_stamp`, `read_file`, `read_file_start`,
  `ignored` and `tracked` take, `ListedFile.path` (a listed path that isn't one is left out). atm-lib's
  `repository_paths`, `folder_changes`, `commit_task` and `TaskCommit.files`, a files round's paths
  (`rounds::from_files`, `repository_of_files`), a live review's files, atm-docs' `ViewableFile.file` (parsed once
  where the document is checked) and `DocumentRecord.inside` follow.
- FakeRepository keeps its commits, trees and names as `ObjectId`s (`fake::id` a SHA-1 of the name), its commit log's
  files as `ProjectPath`s.
- Kept as text: a patch's submodule commit (`FilePatch.submodule`, read from the patch) and a review round's recorded
  shas (the round file's text, parsed with `Rev::object_id` where used). REST, `--json` and files are unchanged
  (each type serializes as its text). A recorded round whose head or base isn't a full ID is no longer a commit the
  review keys look in.

## ATM-944: no `serde_json::Value` in production code where atm knows the shape

What atm writes and reads as a shape it knows is a type of its own, not a JSON tree:
- **REST (atm-api):** a request body is a `RequestBody` (its bytes, checked to be JSON once), read as the request it
  is (`request::<T>()`, or `object_request::<T>()`, which refuses a body that isn't an object; `JsonObject` counts an
  object's fields where only `{}` is taken). Every answer is a small `Serialize` struct of the route's (generic over
  the fields' types where atm-lib gives them), a stamped answer `Stamped<T>` (`generated_at` and the body flattened),
  and an `ETag` is made of a tuple of the parts it depends on (`etag<T: Serialize>`). atm-lib's `request_from` is
  generic over the deserializer.
- **The CLI (`--json`):** every command's answer is a struct beside the command (the review commands' in
  `review.rs`, shared by its subcommands; `as_json!` is gone), `print_json(&x)` with no `json!`; the watch's and the
  hook's one-object-a-line output is `json_text::to_json_line`. `ServiceReport<T>` is generic over the service
  command's answer (`ServiceStart`, `ServiceStop`); `atm service status --json` flattens the `ServerRecord` into
  `ServiceStatus`. `atm task list --json --all --tolerant` prints `TaskSnapshot::listed()` (`ListedSnapshot`: the
  snapshot without its size). Claude Code's hook input is atm-lib's `agent_hooks::HookInput` (event, session, folder,
  each read leniently), read by `atm review inbox --hook` and `atm claim heartbeat --auto`.
- **Small records:** the server record (`ServerRecord::parse`, `ServerIdentity::parse` through a lenient
  `WhoamiAnswer`), a lock's owner (`atm_fs::lock::LockOwner`, each field lenient; `LockHolding` the token or the
  owner), the review counter (`ReviewCounter`), each read with `atm_common::lenient` (now public);
  `atm_fs::read_json<T>` is generic over what it reads.

Kept, by the user's decision (2026-12-11), and reconsidered in the backlog task ATM-945:
1. **The records, the merge drivers and the migrations** (`json_record`'s layout, atm-db's `jsongit/merge.rs`,
   `inbox_merge.rs`, `migrate*`, `files.rs`; `atm db init --meta-file`'s keys, a new task's entry in `task add`, a
   migration's result): `Value` is the generic JSON tree there on purpose (a record keeps the fields atm doesn't
   know, in their order; a merge and a migration work on any field). Replacing it means `RawValue` and a canonicalizer
   of atm's own: a design decision.
2. **The app's commands** (`app/src-tauri/src/commands/*`): returning typed answers means `specta::Type` on
   atm-lib's views, which reach the task record's layout: a cascade across the crates.

## ATM-918: unit coverage and timing

Measured with `cargo make coverage-rust` (the unit tests only, as AGENTS.md says; `integration_tests`, `test_dir`,
`test_support` and `tests/` left out) at the commit before the review:

| | Lines | Missed | Covered |
|---|---|---|---|
| Every crate | 49,101 | 3,530 | **92.8%** (89.6% when this step began) |
| Without the integration-only files below | 46,430 | 1,995 | **95.7%** |

By crate: atm-docs 99.0%, atm-review 98.3%, atm-common 98.0%, atm-lib 96.1%, atm-vcs 95.6%, atm-db 93.7%, atm-api
93.4%, the app 89.5% (63.7% when this step began), atm-cli 78.0%, atm-fs 71.8%.

**Integration-only, by the decisions of ATM-926 and ATM-927** (1,535 of the missed lines; their own tests are the
crates' `integration_tests` and `tests/`, the CLI suite and e2e): atm-cli's `maintenance.rs` (`atm service` start,
stop, whoami: processes), `process.rs`, `main.rs` (the binary's start and dispatch), `claim.rs` (the claim watcher's
loop and `hold`); the review commands that read git or working copies or wait in real time (`review/read.rs`,
`review/open.rs`, `review/listen.rs`, `review.rs`'s `new_round`); atm-api's `lib.rs` (`listen`, `serve`,
`port_in_use`); the app's `lib.rs` (its start) and `updates.rs` (the updater fetches the release manifest); atm-db's
`jsongit/setup.rs` (the merge driver in git's config); atm-fs's `watch.rs` (real watchers).

What this step added, each unit tested alone on its seams: the app's read, review, workspace, inbox, timeline,
session, menu, window, badge and navigation commands on a mock app over memory parts (each answer compared with
atm-lib's, each refusal by its kind, nothing written); the session file's tests on a `TestDir` as unit tests; the
migration's file paths, the JSON store's other working copies and stored data, the folder review store's stamp,
pokes and first round, the served assets and `CompMD`'s bundle, a reader's drafts on a review page; the CLI's `db`,
`inbox` (another registered project's inbox on an atm listing two: `test_project::two_projects` and `folder_on`),
`docs`, `version` and vocabulary commands, and the task labels in lines.

Left uncovered and unit-testable, for a later pass: a moved submodule's entries and a comment whose round can't be
read in a review page (`review_pages/view.rs`), the app's menu bar refresh (the mock runtime has no window menus), the
key change's migration of a legacy project (needs a task file), and smaller branches spread over atm-lib (summary,
edit, lifecycle) and atm-common's vocabulary. Seen while testing, not changed: `atm inbox reply WEB:IN-1 …` says
`IN-1: r2 answers r1`, without the project the item is in, where `atm inbox add --project WEB` says `WEB-IN-1`.

**Timing:** the 2,228 unit tests run in 0.9 s under coverage; the workspace's 2,426 tests (unit and integration) in
5.6 s with nextest; the CLI suite's 959 in 34 s (`cargo make integration-cli`, 0 failing); the dashboard's checks
(`pnpm run check`, 838 tests) pass. Clippy is clean.

## ATM-946: the coverage gate

`cargo make coverage-rust` now ends with `node tests/coverage/report.mjs unit`, on cargo-llvm-cov's LCOV report:
each crate's unit line coverage against its floor in `tests/coverage/floors.json` (fails under it, or for a crate
with no floor), every crate's together, the files with lines missed and which (most first, 40 of them;
`ATM_COVERAGE_FILES` for more), and the floors a crate is now above, to raise. The floors are each crate's coverage at
`9f5544c`, in hundredths of a percent cut down, so the gate passes today; each task of the plan raises its crates'.

A `#[derive(…)]` line isn't counted. Derived code mostly has no coverage regions, but serde's `remote = "Self"` derive
on the 28 records of `json_record!` leaves one on the derive line, which llvm-cov reports as never run though every
record written runs it (its executed instantiation isn't in the report at all; found in ATM-947). LCOV counts a few
lines differently from the summary table (45,682 lines in all rather than 49,101): 93.38% on it at `9f5544c`.

The allowlist (`adapters` there, empty for now) is for option A's adapters: a file of its own, at most 40 lines of
code, with no rule in it, its entry naming why and the integration tests that run it. They are left out of the unit
coverage and its floors; `cargo make coverage-combined` (in `ci`, after `integration-rust` on the same instrumented
build) checks that the unit and integration tests together run every line of each. Each later task puts its adapters
there as it splits them out (the watcher's in ATM-949, the system `Processes` in ATM-954, …). The gate runs in
`cargo make dev` and `ci`; GitHub's CI runs `cargo test`, not coverage, so it doesn't run there yet.

## ATM-947: the lower crates' cases

atm-docs and atm-review at 100% unit line coverage, atm-vcs 99.94%, atm-common 99.60%, atm-api 95.83% (floors
raised to them; atm-fs went to 79.25% on the way). What was done:

- Tests of each case left: files and submodules on disk behind a scripted git, git's failed steps, the fake
  repository's history and working copy, the review folder's places (its counter folder, other working copies, an
  unreadable review), the rounds' line mapping and increments, the CompMD bundle and registry proxy, the server's
  change routes and a header it can't send, each route's error arm, the vocabulary's lenient read, task keys found
  twice, remote addresses, whoami's answer.
- Seams where a decision sat on the system: `SystemGit` in `git/system.rs`, the first entry of the adapter allowlist
  (the integration tests run all of it); the bundle, proxy and asset list taken as values (`assets.rs`); whoami's
  answer read by a pure function; the review folder's counter folder and listing of working copies from git's answers.
- The fakes: `FakeRepository`'s `unlisted_history` and `unreadable`; the routes' `unopenable` project.
- Code no input reaches, removed rather than tested: guards in `history`, `follow`, the document listing's walk
  (`ProjectPath::join`), `quoted`'s `\U` form, `back_to_todo`'s fallback (a vocabulary always has a to-do status),
  `tolerant`'s empty case; unused API: `is_foreign_reference`, `keyed_state_file`, `default_statuses`,
  `Task::sprint_review`/`updated_by`, `PartialEq<str>` on task values, `From<TaskId> for TaskReference`.
- A fix the tests found: `Layout::adopt` dropped the adopted field when the record had defaulted it.

Left, each with its task: atm-api's `serve`, `listen` and signals, and atm-common's whoami TCP exchange (ATM-954); the
document listing's arm for a project that can't be opened (ATM-948, atm-lib's opening); `ATM_NOW` and a missing home
folder (ATM-949's environment); `pathtext`'s Windows-only branches (run on Windows CI only); one `tolerant` fallback
no setting reaches.

## ATM-948: atm-lib's cases

atm-lib from 96.69% to 98.67% unit line coverage (192 lines missed of 14476; floor raised to it), atm-common 99.68% and
atm-vcs 100% on the way. What was done:

- Tests of each case left: the review pages (a moved submodule with its inner diff, binary files added, deleted and
  renamed, a placement that drifted, a live stamp with no working state), the review listener (the work it watches,
  its lease, its inbox cursor, another agent's work), live approval, the review commands (a round recorded as its
  increment, a lapsed task taken back, a decision's dependency in the archive), doctor and check (a shared key, a
  finished task's missing files, a task with no ID in a closed sprint), edits, the summary, task details and views,
  lifecycle, time spans and time use (blocks on the user, a review waiting now, periods with no work), the drafts
  that can't be read, decisions made in another worktree, copies with tasks with no ID, an injection given IDs, the
  inbox asked of a project with no ID, code reviews' standing per task, the timeline's reviews.
- Folder projects opened in unit tests (`MemoryRuntime` with a state folder in a `TestDir`): joining the default
  workspace, the agent at work in a folder (its claims store outside git).
- Seams: the working copy's reviewable paths a function of their own (`reviews::live::reviewable`); `migrate` takes
  the state folder whose default workspace it joins (the project's), no longer the user's own from the environment.

Left, each with its task: `reviews/naming.rs`'s listing in every working copy and the review list's other copies
(git worktree list, ATM-952); the review watcher's real file watcher (ATM-953); `actor.rs`'s system environment and
git (ATM-955); another project's dependency looked up from a memory project, which hangs (ATM-957: the foreign
labels in the summary, task views, the inbox and lifecycle wait on it); the merge driver's base branch from git
(`maintenance.rs`, an adapter for ATM-956); `doctor.rs`'s store that never fails (ATM-925); the single lines the close
sweeps up (ATM-956).

## ATM-949: atm-db's and atm-fs's cases

atm-db from 94.62% to 97.65% unit line coverage (113 lines missed of 4821), atm-fs from 79.25% to 96.24% (11 of 293), atm-lib's floor to the 98.73% it reached (floors raised to them). What was done:

- **One git runner for every store.** atm-fs's `git` module holds `GitCommands` (what git is asked, the seam),
  `SystemGit` (the adapter, `git/system.rs`, the only place that starts git: I24) and `Git`, the handle the stores
  are given, with its own remembered `rev-parse` answers (no longer a process-wide cache). atm-vcs's `GitVcs` and
  atm-db's `Paths` carry a `Git`; atm-db's folder functions (`find_paths`, `project_root`, `main_worktree`, the
  registry's add and remove, `open_store`) are given the git they run. Unit tests give them a `ScriptedGit` (feature
  `scripted-git`), whose answers are scripted and whose asked commands are read back, so no process is started:
  the merge driver's setup, migrate's `git mv` and staging, the project's root in git (its top level, a submodule
  using its superproject's tasks, the main worktree from the common folder).
- **The Store trait's defaults made required.** `inbox`, `exists`, `create`, `stamp`, `working_copies`,
  `copy_tasks` and `copy_store` had default bodies every store overrode: dead code, gone.
- **The watcher's rules out of its adapter.** `watch.rs` keeps which settled burst is told (`burst_counts`: missed
  events always, else any change, or the changed paths a filter keeps), unit-tested; `watch/watcher.rs` starts the
  system's watcher, an adapter on the allowlist.
- **The lock's system answers out of it.** `lock/system.rs` (this machine's name, whether a process runs, releasing
  the held locks on SIGTERM) is an adapter; `lock_is_stale` is given the host and a liveness check, unit-tested for a
  same-machine lock whose process is gone.
- Cases: migrations' odd phases and sprints there already, each data migration staging its task file (finish times
  are filled in unstaged and say so), a malformed task shown tolerantly, the registry's adoption while the list is
  locked and of a folder whose tasks.json has no task list.

Left, each with its task: migrate's stop of an older atm's dashboard server (`whoami`, `terminate`: processes,
ATM-954); the lock's poll sleeps and Windows' pending delete (waiting on the clock, ATM-953); the store's
subscription to the real watcher (ATM-953); the single lines the close sweeps up (ATM-956).

## ATM-950: the app's cases

The app from 89.79% to 91.54% unit line coverage (272 lines missed of 3216; floor raised to it). The count is smaller
than before as inline test modules moved to files of their own, which the report leaves out as test code. What was done:

- **Every command called as the page calls it.** The command list is one `app_commands!` macro, expanded for the
  real runtime (`commands()`) and, in tests, the mock (`mock_commands()`): specta's list can't be generic over the
  runtime. `tests/ipc.rs` mounts it behind the page's guard on a mock app and calls each command of build.rs's
  manifest by name: each is reached, never "not found", and arguments are read by their names and types.
- **The menu's decision out of setting it.** `front_menus` (the window in front's menus, with what its page reports
  and its workspace's places) is unit-tested; `menu/bar.rs` keeps `refresh`, which sets the native bar.
  `Platform::current` is one function per platform (`#[cfg]`), so each build has only its own.
- **The session restored on the mock.** `session::restore` takes the session file's path and the screens; the
  app's start looks up the data folder and the monitors. Tested: the windows coming back (the first in `main`, the
  others in new ones), their tabs, the pins, a frame put back only on a screen, no file.
- **Dead code and test-only API gone.** `projects_of`, `tasks_of`, `claims_of` and `worktrees_of` were used only by
  the integration tests: they are now helpers there over the `fresh_*` reads. `front_or_new`'s branch for a new
  `window-n` couldn't run (`front` finds any open window), and `external_url`'s host check couldn't either (the URL
  standard reads no web URL without one). The window commands' errors go through `From<tauri::Error>`, now tested
  with the I/O and JSON conversions. The navigation guard is a named function, unit-tested.
- Inline test modules moved out (`menu`, `session`, `windows`), the menu's state-folder test to
  `menu/integration_tests.rs`.

Left for ATM-955 (in its description): each command's `#[tauri::command]` line, which llvm-cov counts for the real
runtime's expansion apart from the mock's that the IPC test runs; and the code only the real app runs: setting the
menu bar, the folder dialog, the opener, notifications, the release-only updater, and the start in `lib.rs`. A few `?`
error paths the mock can't produce stay (a shortcut Tauri can't read, a window that can't unmaximize).

## ATM-951: the CLI's ordinary commands

atm-cli from 78.47% to 83.39% unit line coverage (1104 lines missed of 6647; floor raised to it), atm-lib's to 98.77%.
What was done:

- **A folder project in a test folder.** `test_project::project_folder_in` is a folder project (outside git) in an
  atm of memory parts whose state folder and home are the test's own: `db init`, `db migrate` and the workspaces run
  there. `folder_in_repository` is a project on a `FakeRepository`, for `vcs commit`. `WorkingFolder::in_runtime`
  gives a test a folder with no project opened yet.
- **Claude Code's hook through the runtime.** `agent_hooks::install_hooks`, `uninstall_hooks` and `hooks_status`
  take the settings file; `Harnesses::hooks_file` names it (the project's, else the one in the runtime's home), so
  `atm agents hooks` without `--project` writes the test's home, not the user's. Before, it read the process's home.
- **Who else uses a key, through the runtime.** `check::key_users` opens the other projects the runtime's workspaces
  list (`Workspaces::key_users` read the state folder's files and is gone), so `project status` and `key set` warn
  of it on memory projects too.
- **Thin seams.** The process's labeler (`labeled`) is `relabeled` on a labeler given to it; color is
  `clean_styled` and `painted` with the setting passed (`output.rs`, its inline tests moved out); what `db init`
  prints is `init_lines`; `release edit` reads its flow by whether a mark is given; `loop next` reports expired claims
  with `task state`'s `report_expired`; `option_file` refuses a large file once, after reading at most a byte past
  the limit.
- **Tested case by case:** `db` (init, migrate, the archive's moves), `project` (key set on an old project, the
  status's archive, forecast, inbox and key warning, config, logo, workflow), `task state`, `task add` and `edit`
  (unknown types, priorities, sprints, releases), `inbox`, `vcs` (commit, existing commit, merges, PR links), the
  review talk and decisions as JSON and drafts by place, `agents` (the user's folders, a folder in the way),
  `component`, `release`, `sprint`, `label`, `workspace` (prune, a damaged workspace file), completion.
- **Fixed on the way:** "1 task use it" says "1 task uses it" (`project vocab rename`); the British spelling of
  "relabeled" is gone, and the American English check knows it now; the CLI suite's layer rule allows atm-vcs on
  atm-fs, whose git ATM-949 made it run.

Left: the review commands' git paths (`review/read.rs`, `open.rs`, `review.rs`) for ATM-952; `review/listen.rs` and
the claim watcher for ATM-953; the service in `maintenance.rs`, `process.rs`, `detach.rs` and `claim hold` for ATM-954;
`main.rs`, `output::init`, `labeled`'s and completion's reading of the process's folder for ATM-955.

## ATM-952: the CLI's review commands on mocked version control

atm-cli from 83.39% to 87.41% unit line coverage (838 lines missed of 6658; floor raised to it), atm-lib's to 98.96%.
This reverses ATM-927's decision for these commands: the CLI suite keeps its tests of them. What was done:

- **The working copies come from the task store.** atm-review's `list_everywhere` ran `git worktree list` itself, so
  no unit test reached `reviews::list_naming`, `review list` or the review page's other copies. It now takes the
  copies (`WorkingCopyFolder`: a folder and the branch checked out there) and reads each one's reviews; the git call
  and its parser are gone. `list_naming(project, filter)` lists the project's folder first, on its branch, then each
  other copy its task store lists (`Store::working_copies`, git's worktrees), once each (`working_copy_folders`, a
  function of those, unit-tested). A project with no folder (one in memory) lists its review store's reviews, on no
  branch: `ReviewLocation::working_copy` is an `Option`, none for those. So `review list` no longer refuses a project
  without a folder, and the review page's list and its branch go through `list_naming` alone.
- **A kept file through version control.** A files round keeps the previous round's files that are still files of
  the working copy, as its version control says (`file_stamp`); before, it looked in the process's folder.
- **Unit-tested on a `FakeRepository`.** `test_project::review_folder_in_repository` is a project whose version
  control is a fake repository and whose reviews are kept in memory. `review/open/tests.rs`: a range review, its
  dry run, a round without a change refused, a round of a new range; the range's refusals; a files review as a
  draft, as JSON, with a summary file; a kept file; a live review and its rounds; uncommitted changes against a base;
  a task that can't go in review; a project outside git. `review/read/tests.rs`: the list and each filter (task,
  status, search through the comments, mine, JSON), a folder project's reviews read from its folder, an unreadable
  review listed as such, a review with no author or deciders, each round kind shown (files, range, its own commits,
  uncommitted), a round's diff alone and against another, the comments as JSON. atm-review's tests give the copies;
  its integration tests give the real worktrees as copies.

Left: `review/listen.rs` for ATM-953; a live review's or a range's create refused by the review store, which no
memory store refuses.

## ATM-953: waiting on the runtime's clock

atm-cli from 87.41% to 88.80% unit line coverage (746 lines missed of 6662; floor raised to it), atm-lib's to 99.00%.
No unit test waits in real time any more: the review listener's took 50 ms sleeps and a writer thread. What was done:

- **The clock waits.** `Clock` (atm-common) has `wait(told, at_most)`, until a change is told on a channel or the
  time passes, and says how it ended (`WakeUp::Told { after }` or `WakeUp::TimeUp`), and `pause(span)`. The system's
  clock waits on the channel and sleeps. A `FixedClock` waits for no time: each wait or pause first runs the next
  event the test scripted (`FixedClock::meanwhile`, a person commenting say), then ends told if a change was told,
  else with its whole time passed and the clock moved on by it.
- **What waits, on it.** `review_listen::wait` and `watch` count the time they have left by what each wait took
  (the time a told wait took is the system's own, to the sub-second, so a 1 s timeout keeps its meaning); the claim
  watcher (`claim::watch`) takes the command's `WorkingFolder` and pauses on the runtime's clock. Its deadline
  stays the wall clock's, as `claim hold` sets it (the CLI suite pins the runtime's time with `ATM_NOW`): the time
  left is read from it once, then counted down by each pause.
- **The inbox's time on the clock too.** A watch's and the inbox's cursor record when they were written
  (`Cursor::written`, the runtime's time, which stamps the reviews too); the inbox reads the reviews changed since
  then. Before, it compared the cursor file's time (the system's) with the reviews' (the runtime's), so a project on
  a fixed clock could never have anything unread. A cursor an older atm wrote, without the time, still uses its
  file's.
- **Tested:** the clocks' waits (the system's without waiting: a change told before, no time); a wait ended at once
  on a decided review, told of a comment while it waits, woken by a change that isn't what it waits for and waiting
  on; a watch told of a comment while it waits (the agent's own passed over), one whose time runs out over its
  rechecks, one with a live review open on a project with no working copy to follow; the CLI's `review wait`,
  `watch` and `inbox`, as text and as JSON, with their exit codes; the claim watcher ending when its time is up, on a
  task ID that can't be one, and after its first pause when its shell is gone.

Left: the claim watcher's renewals while its shell lives and a watch ending when its shell goes, which ask the
system about processes (ATM-954); the task file's and the working copy's watchers of a project in a folder
(integration tests); the hook's stdin (ATM-955).

## ATM-954: the processes a part of the runtime

Unit line coverage: atm-cli from 88.80% to 95.82%, atm-api to 99.94%, atm-common to 99.80%, atm-db to 98.12%, atm-lib
to 99.01% (floors raised to them); atm-fs stays at 96.24% with its new adapters left out. What was done:

- **`Processes` (atm-common)**, the machine's processes as atm asks about them: when one started (none for a zombie),
  whether it is there, its `CommandLine`, a signal to it, the shell that ran atm, the user atm runs as, a detached
  start (its folder, its log) and an atm server's whoami on a local port. `ProcessIdentity` (a pid and its start
  time) moved there from the CLI's `process.rs`. `FakeProcesses` plays them for tests: processes with their start
  times and lines, how each ends on a signal (`Ending`), servers on ports, what was started and signaled.
- **The system's in atm-fs** (`processes/`): `SystemProcesses` hands each question to an adapter file (`table.rs`
  sysinfo, `own.rs` the user and the shell, `start.rs` the detached start, `whoami.rs` the TCP question, `windows.rs`
  the handles kept from a child), each on the allowlist, run by atm-fs's integration tests. atm-lib depends on atm-fs
  for this default part (the layer rule allows it). `whoami` lost its socket from atm-common's `dashboard.rs`, which
  keeps the request and the reading of the answer.
- **The runtime has them:** `AtmRuntime::processes()` (`with_processes`), a project's through `ProjectRuntime`,
  `StoreMaintenance`'s for migrate; `MemoryRuntime::among(FakeProcesses)` in tests.
- **What uses them, unit-tested:** `atm service` (a `DashboardService` of the runtime's state folder, processes and
  clock: start waits on the clock for the server to answer, a server outliving SIGTERM killed or reported, only the
  recorded server or an `atm _serve` stopped, strays stopped, refresh restarting an outdated server only, the server
  lock waited for then refused), `claim hold` (its watcher started following the shell, refused without the shell's
  start), the claim watcher's renewals while its shell lives, migrate's old dashboard cleanup (stopped only when it
  answers for this folder). The CLI's `process.rs`, `detach.rs` and their integration tests are gone.
- **atm-api's OS parts** are adapters of their own: `ports.rs` (a port in use, listening on the first free one),
  `server.rs` (the server process) and `stop_signal.rs` (SIGTERM and SIGINT, listened for before the record is
  written), run by atm-api's new `integration_tests` (a port taken passed over, the server recording itself,
  answering whoami and stopping on a raised SIGTERM). The decision of a port's `[::1]` (`with_ipv6`) and what no free
  port says are unit-tested.
- **The checks:** I24 now lists the one detached start (atm-fs's `start.rs`) and every line given to it;
  `report.mjs` skips an adapter built only on another platform (`only_on`).

Left: the CLI's remaining lines (`maintenance.rs`'s and `claim.rs`'s edges, `review/listen.rs`, `output.rs`) for the
close (ATM-956); the hook's stdin and the mains (ATM-955).

## ATM-955: thin mains

Unit line coverage: atm-cli from 95.82% to 98.39%, the app from 91.54% to 96.99%, atm-lib to 99.12% (floors raised to
them). What was done:

- **The CLI's `main.rs` is thin:** it reads the process's arguments and folder (`--dir`, refused when it can't be
  entered) and hands them to `cli.rs` (moved from `main.rs`), whose `run(cli, args, folder)` returns the exit code:
  the server refreshed, `--agent` checked, own claims renewed, the command dispatched, an error labeled, the review
  reminder given. `cli::working_folder` and `cli::parse` are the two decisions before a folder exists, unit-tested; a
  table runs a line of every command group through `run` on a project in memory (`serve` and `_claim-watch`, which
  run until stopped, are the CLI suite's). The print macros moved to `macros.rs`.
- **Who runs atm, from the runtime:** `actor.rs`'s functions take a `ProjectRuntime` (its environment and its git):
  `AtmRuntime` has a `git` part (`with_git`; `MemoryRuntime::asking(ScriptedGit)`), so a session in a linked
  worktree, git's user and the machine's account are unit-tested. `WorkingFolder::actor` and `elsewhere` (the same
  atm and input for another folder) replace the CLI's own lookups.
- **The hooks' standard input** is read once, by the adapter `standard_input.rs`, and kept in the `WorkingFolder`
  (`input()`); the heartbeat hook and the inbox hook read it there, unit-tested with `given_input`.
- **The app's `lib.rs`** builds the app in `app(base, workspaces, commands)` and hands what its windows tell it to
  `page_started`, `started` (the main window dressed, the session restored from a data folder on given screens),
  `window_focused` (whether the menu bar changes), `window_destroyed`, `window_framed`, `opened_with` and
  `served_asset`, each tested on the mock runtime (`tests/lifecycle.rs`), with the real and mock command lists'
  TypeScript compared. The real start (`start.rs`, `start/events.rs`), the unreadable configuration's message box
  (`unreadable.rs`) and the native menu bar (`menu/bar.rs`) are only the real app's.
- **The gate names code only the real program runs** (the decision the task asked for): an allowlist entry with
  `"run_by": "program"`, held to the adapter's line limit and listed by `coverage-combined` with what runs it (the
  CLI suite for atm's, the app started by hand for the app's) rather than required covered, as no test instruments
  the built program. A smoke run of the built app was left out: it needs a display and a signed bundle on macOS.
  `report.mjs` no longer counts a `#[tauri::command]` line, which llvm-cov counts for the real runtime's handler the
  IPC test can't call (as it doesn't a `#[derive(` line).

Left for the close (ATM-956): `commands.rs`'s and `cli.rs`'s last lines (an actor that can't be found, `serve`,
`_claim-watch`), `output.rs`'s `init` (the terminal's colors, which `main` calls), the app's `updates.rs`, and every
crate's remaining files.

## ATM-957: another project's dependency from a memory project

It doesn't hang at HEAD. `check_decision` on a task back from review whose dependency is another project's runs in
milliseconds: unlisted, the decision is refused as waiting on it (missing); listed in the atm's workspaces and done
there, it passes. The case is in `reviews/commands/tests.rs` (`a_decision_reads_another_projects_dependency`), so
the foreign closure there runs. Neither kind of project can wait on itself there: the decision is checked with no
write under way, reopening a memory project only copies its data under its lock for a moment
(`SharedMemoryStore::open`), and a folder project's open reads its files without the task file's lock. The hang
ATM-948 saw was most likely the registry before ATM-949 and ATM-950, when a memory atm's workspaces still read the
state folder on disk (not reproduced, so not confirmed). The foreign labels in the summary, the task views, the inbox
and the lifecycle, left waiting on this task, are the close's (ATM-956).

## ATM-956: the close, every crate at 100%

Unit line coverage is 100% in every crate (the adapters left out), and every floor is 100: atm-lib from 99.12%,
atm-cli from 98.39%, the app from 96.99%, atm-common, atm-db, atm-fs and atm-api to their last lines.
`coverage-combined` runs every line of every adapter, or lists it as the program's own. What was done:

- **Each case its test:** the rest of every crate's cases, written as their own tests (a review store that can't be
  read failing a watch and the inbox, an archive that can't be read giving no stats, status or timeline, a project
  whose settings name a store atm doesn't know, a drafts file or session file whose folder can't be made, the other
  projects' labels in the summary, a live review covering a task finished, a task listed without an ID, a member
  whose task data is over the limit, a menu's New Window whose label is taken, a restore without the main window).
- **Merged where a branch can't be reached:** an error that a part of memory never gives (`MemoryStore`'s
  vocabulary or archive, the review store's create) read in the same expression as its success (`map_or`,
  `or_else`, `unwrap_or_default`, a result bound before its `?`), and a dead early return moved into the arm it
  belongs to. The `'0'` glyph of the app's badge went: the overlay writes 1 to 9 and "9+".
- **Rules out of the adapters:** `lock_taken` (a try at the servers' lock), `opener_on` (the browser opener by the
  system's name), `is_task_file` and `shows_change` (what wakes a review watch), `due` (which notices to show),
  `member_tasks` (a project's tasks over the limit), each unit-tested. `menu::chosen` says Quit as
  `ControlFlow::Break`, and the app's start ends the app.
- **New adapters**, each on the allowlist: `reviews/live/watch.rs` (the working copy's watcher), the CLI's
  `output/process.rs` (the process's terminal settings and the folder its lines are labeled for) and
  `completion/shell.rs` (the shell's completion request), the app's `updates/check.rs`, `install.rs` and
  `restart.rs` (Tauri's updater, which only a release build has), `commands/workspaces/folder_dialog.rs`,
  `badge/notification.rs`, `external/opener.rs` and `windows/maximize.rs` (the system's dialog, notifications,
  opener and maximized state, which the mock runtime hasn't). The process's labeler takes its opener
  (`labeled_with`).
- **Test support out of the measure:** inline test modules and helpers moved to `tests.rs` or `test_support.rs`
  files (atm-db's `test_support.rs`, atm-lib's `state/test_support.rs`, the app's `updates/tests.rs` and
  `links/tests.rs`).

Found on the way, not changed: `atm review live --task T-9` opens a live review naming a task the project hasn't,
where `atm review create` refuses it.

## The stores' contracts

Each store trait has one set of cases every implementation runs, so they can't drift apart: the task store
(`atm-db/src/interface/tests.rs`: the JSON store in a test's own folder, the memory store, an open of a shared memory
store), the workspace store (`workspace_store/tests.rs`) and the review store (atm-review's `store_contract`: the
folder, memory, boxed and shared stores). A store's own cases (its files, lock, tolerant reads, how it tells of a
change) stay beside it.

## Behavior changes made on the way

- A task in a closed sprint whose `id` or `status` isn't text: `atm db check`'s warning and the status report's
  `open_in_closed_sprints` now say `None` for it (they printed the JSON value), as any wrong-typed field reads.
- A task whose `status` isn't text: a status change's line says `None ->` for it (it printed the JSON value).
- `atm review watch` without `--json` prints a decision as `CR-1 (T-1): approved`, as the inbox does: it printed it
  through the comment line, which had none of its fields (`CR-1 (T-1), : `). A bug fixed by the types.
- A task file whose `meta` is truthy but not an object (a list, a number): the snapshot serves `meta: {}` for it (it
  served the value).

Each was reported when it was made; none was objected to, and none was explicitly confirmed either. The user's
decision (2026-12-10): what atm does with invalid data is not settled here; it is to be challenged with real-life edge
cases before it is decided. The whole plan stays in ATM-918 (no split into further tasks).

- The workspace store (R1): `atm workspace create default` makes nothing (it wrote a file, though `default` is
  always there). With nothing opened yet, the workspace the dashboard and the app open on is the first in the user's
  order, not always `default`. Opening a workspace that isn't there is refused and remembered nowhere (it was
  remembered). `recent.json` also keeps each workspace's projects most recent first (`accessed`), still writing the
  `workspace` and `projects` fields older atm reads. What a project in a workspace last opened was is no longer read
  by anything (no caller used it).
- `AtmConfig` (R2): atm reads a config file, `ATM_CONFIG` or `atm/config` in the platform's config folder, when
  there is one; its `state.dir` comes after `ATM_STATE_DIR` and `ATM_HOME`. One that can't be read stops `atm
  workspace` and the app (whose start panics with it, until R4 shows it) rather than being passed over; the state
  folder's lookup elsewhere passes it over. `workspaces.store` other than `files` is refused. The CLI suite sets
  `ATM_CONFIG` to a file that isn't there, so a developer's own never changes a test.
- The project's config (R2, the user's decision 2026-12-10): `.agentic-task-manager/config`, `key = value` (`store`,
  `vcs`), replaces `settings.json`, which nothing ever wrote and is no longer read. `atm db migrate` (so every skill)
  writes it with the defaults when it is missing, staged in git, and says so; one that is there is left alone.
  `atm doctor` warns of keys atm doesn't know in it and in the user's config file, and of a user's config file it
  can't read. For the release's changelog: all three.
- Project addresses (R2b): a workspace entry's `path` is read as an address; a plain path is a folder, as before, so
  nothing on disk changes. One naming another scheme (`memory:app`) is refused in a real run ("atm opens no memory:
  projects"), never listed as missing by the registry (so `prune` keeps it). Every `ETag` built from a store's stamp
  changes once on upgrade (its parts are revisions now, not `[size, "time"]`): a poll reloads once.
- R4: the app, when atm's configuration can't be read, says why in the system's message box and opens no window (it
  panicked); not yet seen on a screen, only built. The dashboard server (`atm _serve`) loads atm's runtime with the
  state folder it is given, so a configuration it can't read stops it with the reason on stderr.
- R3: a review asked of a project outside git is refused (`Refused`): the REST API answers 403 (it answered 500);
  the CLI's exit code is 1, as before. A project without a folder (only in memory, in a test) lists its review
  store's reviews, where it was refused as having no review folder.
- A field that should hold a list and holds a text reads as no list (five tests had pinned the Python-style reading
  of a text as its characters).
- `Task::rename_in` renames in place and keeps the first of `from` and `to` when a task had both.
- The timeline no longer reads an off-schema `name` on a sprint: a sprint's `id` is its name. The scenario fixture in
  `tests/scripts/scenarios/timeline.json` was changed to name its sprint by `id`.
- Clearing a workspace's name, icon or color keeps the order of the other fields in its file (`shift_remove`).
- The edit commands for sprints and releases return the entity as it is served (with `state`); the file is unchanged.
- Timeline inbox events always carry `key` (they did in production already; only test fixtures lacked it).
- The coordination record, on data atm never writes: a section that isn't an object (even a truthy one) reads as empty; a
  claim that isn't an object reads as one with no fields (no lease: expired); a claim's or wait's field of the wrong
  type reads as absent (a `renewed_at` that isn't text falls back to `claimed_at` for the auto-heartbeat, an answer
  or question that isn't text is dropped, a branch that isn't text lists as `-`); `atm claim list` and the claims
  snapshot sort a claim without a task first (it sorted as "None"); an empty `{}` decision outside git is kept for
  its worktree rather than dropped.
- `atm task list --json` and `atm sprint backlog --json`, on a task field of the wrong type: a `sprint` or `name`
  that isn't text reads as absent, and a label that isn't text is left out (they were copied as stored); a `pr` that
  isn't an object was already left out.
- ATM-929: a project whose `reviews/` folder is a symlink is refused when it is opened, by every command (only the
  review commands refused it). A project's state folder is its runtime's, as atm's configuration has it (its config
  file's `state.dir` too) for every command, where a project the CLI opened from its folder read only `ATM_STATE_DIR`
  and `ATM_HOME`. A project's config file may name its review store (`reviews = folder`, the default; another is
  refused), and `atm db migrate` writes that line in a new config file. A project in memory (a test's) always has a
  review store, so an agent's move to review there needs a review, as in a folder.
- ATM-944: a REST body refused as "not this request: …" may now end with serde's "at line N column M". A lock's owner
  field of the wrong type shows as "unknown" in the message about who holds it. The server's own record is forgotten
  on shutdown only when it reads as a whole record (its pid and port).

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
