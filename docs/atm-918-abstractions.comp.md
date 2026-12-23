# ATM-918: the abstractions and where they stand

The typed domain model ATM-918 puts in place of ad hoc JSON, by layer, as of 2026-12-10 (after the timeline, the
project summary, the status report, the workspace listing and the task snapshot). The plan and what each step means: [the handoff note](docs/atm-918-handoff.md).

**Key:** green is done, amber is in progress, red is not started, gray is raw JSON kept on purpose (migrations, merge
drivers, doctor).

```mermaid
flowchart TB
  classDef done fill:#2e7d32,stroke:#1b5e20,color:#fff
  classDef doing fill:#f9a825,stroke:#f57f17,color:#000
  classDef todo fill:#c62828,stroke:#8e0000,color:#fff
  classDef kept fill:#757575,stroke:#424242,color:#fff

  subgraph common["atm-common: entities own their stored JSON"]
    ProjectRecord:::done
    Task:::done
    SprintReleaseComponent["Sprint / Release / Component"]:::done
    Vocabulary:::done
    Inbox["Inbox / InboxItem / InboxReply"]:::done
    WorkspaceRecord["WorkspaceRecord / ProjectEntry"]:::done
    Review["Review / Document"]:::done
    Coordination["CoordinationRecord: Claim, Completion, WaitingEntry, Resolution"]:::done
    HistoryEntry:::done
    EditsAsMethods["a task's edits as methods: Task (notes, touch, back to to do, attempts, sprint), Vocabulary (statuses of a kind); NoteKind, Actor (ATM-923)"]:::done
    StoredMeta["stored_meta private to ProjectRecord; meta() whole only for the REST snapshot (ATM-924)"]:::done
  end

  subgraph db["atm-db: the stores"]
    Store["Store trait / MemoryStore / JsonGitStore"]:::done
    WorkingCopy:::done
    Registry["registry: a project folder's inspection over a WorkspaceStore (register, list, add, remove, prune)"]:::done
    Merge["merge drivers, migrations"]:::kept
  end

  subgraph lib["atm-lib: served views (step 6)"]
    Results["command results: Component, Release, Sprint, TaskMove, DeletionReport, MergeRecord, RepositoryMove"]:::done
    Listings["SprintOverview, ReleaseOverview, SprintViews, ReleaseNotes, ReleaseView"]:::done
    TaskView["TaskView + DerivedFacts, Work, Span, ReviewLink"]:::done
    TaskDetails:::done
    Worktrees["WorktreeCopy, CopyBoard, CopyTask"]:::done
    Foreign["ForeignTask, ForeignTasks, ProjectPlace"]:::done
    Deps["TaskDependencies, LinkedTask"]:::done
    Stats["ProjectStats, ProgressOverview, Forecast, TimeUse, Histogram, Actors"]:::done
    Timeline["Timeline, ProjectsTimeline"]:::done
    Summary["ProjectSummary, SprintNumbers, Board, BoardCard, CardFacts, GitLine"]:::done
    Status["ProjectStatus, Tally, BlockedTask, TaskInReview; ArchiveHint, StrandedTask"]:::done
    Listing["WorkspaceList, WorkspaceEdit, ProjectListEntry, SearchResults"]:::done
    Member["member: tasks, reviews, review; membership's ProjectAddition"]:::done
    Snapshot["TaskSnapshot, VocabularyView; change_status' previous"]:::done
    Stamps["FileStamp, FolderStamp; StoreStamp; ProjectStamp, SummaryStamp, ListingStamp, ShownStamp, LivePageStamp, ProjectVersions"]:::done
    ReviewPages["ReviewList, ListedReview; ReviewPage, ReviewView, ViewFile, ShownChain, ShownComment, ShownDraft"]:::done
    ReviewListen["ReviewEvent, HeardComment, HeardDecision, ReviewSubmission; HookAnswer"]:::done
    Actor["Actor: User or Agent (AgentId, Harness), in atm-common; is_agent, the identities, the listeners"]:::done
    Commit["TaskCommit, RecordedCommit (code/commit, commit_record)"]:::done
    Maintenance["TaskPaths, LegacyTaskFile, KeysMigration, RenumberedTask (maintenance)"]:::done
    Documents["DocumentSubmodule, ListedSubmodule (atm-common); a working copy file's FileStamp (atm-vcs, atm-docs)"]:::done
    Archive["ArchiveReport, KeptTask, ArchivedId; UnarchiveReport (archive)"]:::done
    Skills["Skill (atm-common); SkillFolder, AgentHarness, SkillScope (agents): where skills go, who reads them"]:::done
    Agents["FolderSkills, PlacedSkill, SkillState, HarnessPresence; WrittenSkill, SkillCopy, SkillAction, RefusedFolder (agents)"]:::done
    AgentsRecord["SkillRecord, RecordedSkill (agents/record): what install wrote, each entry kept whole for an atm newer or older than this one"]:::done
    Check["check: reads the task file's record typed, once (ProjectRecord); its checks are of what the values mean, a wrongly typed field the typed report's (CR-298); DoctorReport typed"]:::kept
    ListEdits["a task's list edits on Task (edit_list, add_to, remove_from): atm task edit and components' moving hold no JSON"]:::done
    NewTask["atm task add's given fields (NewTaskFields): raw input, read leniently; typing it changes what is accepted, to decide on real cases"]:::kept
    SprintPlanned["sprint views of an unmigrated project: the phases migration runs on the stored format, on purpose"]:::kept
    AsStored["read as text, a value of another type as missing (decided): a vocabulary label (the ID in words), a dependency's status, started_by; a task's problems typed (atm-db)"]:::done
    SprintReport["SprintReport (atm-common): what closing a sprint records; SprintClosure carries it"]:::done
    Doctor["reviews doctor"]:::kept
  end

  subgraph fronts["front ends (step 7)"]
    ApiSource["atm-api Source traits: typed returns, no JSON left (then removed in R3)"]:::done
    AppWorkspaces["the app takes Workspaces"]:::done
    Folder["WorkingFolder (atm-cli): the folder a command runs in, its project opened once when asked, who runs it; output read by the test"]:::done
    CliDone["on MemoryStore, tested: label, release, component, sprint, project, task, claim, loop, vcs, db, doctor, inbox, agents --project, review (its store in memory: ReviewMemoryStore)"]:::done
    CliProcess["kept on the process's folder: completion, the auto heartbeat and the watch reminder, the claim watcher, service, init, the merge driver"]:::kept
    Foreign["the registry looked up in the project's state folder (other_projects, registered_project, the key warning); the default base asked of its version control"]:::done
  end

  subgraph redesign["ADR-013: real seams, not artificial ones"]
    WorkspaceStore["WorkspaceStore trait: FileWorkspaceStore, MemoryWorkspaceStore; WorkspaceId, ProjectId, Order, AccessRecord, Revision (atm-common); Workspaces on it"]:::done
    AtmConfig["AtmConfig (parameters, ATM_ variables, the config file, defaults): values only; ConfigValues, ConfigFile (atm-common); ProjectConfig from the project's config file"]:::done
    Revisions["StoreStamp: a Revision per part (a file's, or a memory store's write count); SharedMemoryStore: one project's data every open shares"]:::done
    Runtime["AtmRuntime (its config, WorkspaceStore, clock, environment, ProjectSchemes): Workspaces and projects opened through it; ProjectAddress (atm-common); ProjectScheme: FileScheme, MemoryScheme of MemoryProjects"]:::done
    NoSource["atm-api on atm-lib's own types (Member, Workspace, Query of a QueryString, ObjectId), no Source traits or AtmLib adapter; routes unit-tested on fixtures: an AtmRuntime of memory projects, FakeRepository (atm-vcs) where git is read"]:::done
    AppCli["the server, the app and the CLI on AtmRuntime (a project's own: Project::runtime, since ATM-929); atm-lib's workspace API on WorkspaceId and ProjectId, parsed at each front end's edge"]:::done
    OtherProjects["other projects through the runtime: a Project keeps the AtmRuntime that opened it and its ProjectAddress; foreign::other_projects and registered_project list its workspaces (ATM-919)"]:::done
    OneClock["one clock per runtime: Workspace reads its runtime's (ATM-920)"]:::done
    OneFake["one FakeRepository (atm-vcs): a VersionControl over a repository's data, diffs and trees worked out from its files; atm-review's and atm-lib's copies gone (ATM-921)"]:::done
    OneTestDir["one TestDir (atm-common, test-dir feature): every crate's tests on it, the six copies gone (ATM-922)"]:::done
    FollowUps["other projects' task lookups through the runtime: its ForeignProjectCache (one per state folder's files), the rules given the lookup of a ForeignReference, no process-wide hook (ATM-928)"]:::done
    AppServer["the app's window commands on Tauri's mock runtime and MemoryRuntime, the skills' folders the state's; the server's facts, requests and record unit-tested, its port and loop integration-only (ATM-926)"]:::done
    Seams["the CLI's process-bound commands: main.rs's line, its command table, its reports and the claims and reminder around a command in a WorkingFolder; completion in a WorkingFolder, its shell a Shell; the service's decisions on a TestDir state folder; the hook's call a HookCall; processes, the service's start and stop, the claim watcher's loop integration-only (ATM-927)"]:::done
    ProjectParts["a project made of its parts (ProjectParts: store, version control, review store), opened from a key=value ProjectConfig (atm-common) by its scheme, each part by its crate's factory (StoreKind, VcsKind, ReviewStoreKind); run in a narrow ProjectRuntime trait, which AtmRuntime implements; the CLI's WorkingFolder on an AtmRuntime (ATM-929)"]:::done
    OpenProjects["kept open projects (ATM-930): skipped, opening a project is cheap since ATM-929"]:::kept
    TypedTime["time typed: atm-common's Instant (UTC, to the second, written as atm writes a time), Clock::now an Instant, spans Durations, in every crate (ATM-933)"]:::done
    ServerRecordNode["a dashboard server one ServerIdentity (atm-common): whoami's answer, the server's facts, and its ServerRecord (the identity plus plugin_root and started_at), read leniently with serde; atm service reads no field by key (ATM-931)"]:::done
    StoredRecords["atm-common's JSON records of typed fields (json_record), read and written with serde through one lenient reading and a Layout that writes a file back as it was, no serde_json::Value taken or given; ReleaseId, ComponentId, SprintId, Date; sprints, releases and components changed by typed setters from an edit of FieldChanges (ATM-935, CR-294)"]:::done
    TypedTask["a task of typed fields, read and written by serde only through its Layout: Instant times, SprintId, ReleaseId, PullRequestRef, its notes (Note, NoteText), questions and answers, history entries and code review links stored records, kept typed in the coordination records and what is served; a status change's input one StatusCommand of each command's typed arguments, a new task's one NewTask read by serde (ATM-932, CR-295)"]:::done
    TypedSettings["the project's settings a ProjectInfo (atm-common): its meta's typed fields read and written by serde only through its Layout, ProjectUid, ProjectKey, the vocabularies' TermEntry, Workflow (WorkflowType, TrailerRule), the sprints, releases and components (each written as its file has it, served through atm-lib's SprintDetails, ReleaseDetails and ComponentDetails, CR-297), its archive settings, logo and counters; the REST snapshot serves it as before, the merge driver still reads the raw JSON (ATM-934)"]:::done
    MalformedFields["a json_record tells its malformed fields (MalformedField) from those atm doesn't know by its own declaration's field names (serde's FIELDS, asked by a FieldNameProbe); atm db doctor names each with its record: the settings, sprints, releases, components, tasks, the archive, the inbox, the coordination record, this project's workspace entries (ATM-936); the one route for a wrongly typed field (CR-298): an error in every record, the settings the vocabulary can't use first (MalformedSetting, SettingsPlace, from Vocabulary::of_info_lenient, which reads on without it), the task list's strays (ProjectRecord::malformed_task_entries); an optional field's empty text none; a required field missing or empty an error too (check/required.rs: a task's id, name, type, status; an inbox item's text; a decision's command)"]:::done
    TypedAudit["typed strings: each follow-up types what it touches; the audit for what is left (ATM-925): StatusId, ProjectKey through every keyed lookup, ProjectUid for meta.id and other projects, ProjectId and WorkspaceId in the lists and the timeline, an Actor for who started, finished or made a task, a renamed release's and component's new ID, a new release's ID, the sprints' SprintId (lookups, new names, what a rename, close, delete or move gives) and SprintNumbers, an inbox item's ItemReference; CR-299: every Task field typed (TaskId, TaskReference, TaskKey, StatusId, TypeId, PriorityId, Label, ProjectPath, ComponentId, CommitSha, and enums for review, with, review_state, sprint_review, resolution, waiting_on), a SprintDestination (parsed with its option's words), a ProjectReference, a vocabulary entry's TermId, a task edit's sprint a FieldChange of SprintId, the viewer's DocumentPath (its checks atm-common's) and ObjectId revisions; round 3: the app's commands, state, badge, menus and session on WorkspaceId and ProjectId, a workspace's timeline atm-lib's, the list's TaskRow; only what a person writes stays text"]:::done
    NoPython["the port's py module retired (ATM-943): json_text (to_json, as_text) and quote (quoted, quoted_value, invisible_format) in atm-common, Python's helpers replaced by Rust's own and by the check each caller means, no comment naming the Python atm"]:::done
    TypedInbox["the inbox model typed (ATM-939): an item's ItemId, Actors, ProjectReference and TaskHandles (a task's key, or its ID without keys), a reply's ReplyIds, Actor and ProjectReference, a task state's StatusId, Kind and SprintId, ItemId::numbered and ReplyId::numbered for the merge driver"]:::done
    TypedReviews["code reviews typed (ATM-940): a task's code review links' ReviewId and ReviewRef, CodeReviewStatuses keyed by ReviewId with a CodeReviewStanding (a review's Status, or unreadable), a review's tasks TaskHandles (its header, NewReview, ReviewFilter, set_tasks, TaskNames, task_reference, the listener's work), what a watch tells (ReviewRef, ChainId, CommentId, TaskHandle), a draft's DraftId and a reply's CommentId; a person's text parsed once at the edge (reviews::task_handle)"]:::done
    TypedCoordination["the coordination record typed (ATM-941): each claim's, completion's, wait's and decision's TaskId, Actor, BranchName (git's rule for a branch; atm's narrower valid_branch stays the base's) and WorktreePath, read leniently; the record keyed by TaskId; branches typed where they come from (HEAD, the working copy, the remote's default, meta.workflow.base); the change code on the project's Actor"]:::done
    TypedVcs["version control typed (ATM-942): every object ID git answers an ObjectId, parsed where its answer is read (resolve, head, commits, blobs, gitlinks, trees, a commit made), Rev::of and CommitSha::of from one; a path in the repository a ProjectPath (what paths and changes_under give, what commit, diff_files and the file questions take, a listed file), through a task's commit, a files round, a live review and the document viewer; FakeRepository's IDs ObjectIds"]:::done
    TypedJson["JSON as typed answers (ATM-944): a REST body a RequestBody read as its request, every REST and --json answer a struct of its own (Stamped, the ETags of tuples), Claude Code's hook input a HookInput, the server record, a lock's owner and the review counter read leniently"]:::done
    TypedLeft["Value kept in the records, the merge drivers and the migrations, and the app's commands (the user's decision): reconsidered in the backlog (ATM-945)"]:::done
  end

  subgraph finish["closing ATM-918"]
    Rename["the task file's ProjectRecord is the record everywhere: Store::record, ChangeData::record, Vocabulary::of_record, its fields and names"]:::done
    Docs["layered-architecture.md, AGENTS.md"]:::done
    Coverage["unit coverage 92.8% (95.7% without the integration-only code of ATM-926 and ATM-927), every front end's commands unit-tested on memory parts, the report in the handoff"]:::done
    CodeReview["the code review of ATM-918"]:::doing
  end

  subgraph full["to 100% unit coverage (option A: the adapters on an allowlist)"]
    Gate["the gate (ATM-946): a floor per crate in tests/coverage/floors.json that only goes up, the files with lines missed, the adapters' allowlist, coverage-combined"]:::done
    Pure["atm-common, atm-vcs, atm-review, atm-api, atm-docs: their cases tested, dead branches gone, system git the first adapter (ATM-947)"]:::done
    LibFull["atm-lib's cases tested, 98.67%, folder projects in unit tests, migrate joining the project's state folder; the rest with ATM-952, 953, 955, 957 and the close (ATM-948)"]:::done
    DbFull["atm-db and atm-fs: one git runner (Git over GitCommands, SystemGit the adapter, ScriptedGit for unit tests) given to every store, the Store trait's dead defaults gone, the watcher's and the lock's rules out of their adapters (ATM-949)"]:::done
    AppFull["the app: every command called through the IPC on the mock (one app_commands list for both runtimes), the menu's front_menus out of setting the bar, the session restored on given screens, test-only reads gone; the real app's own lines left for ATM-955 (ATM-950)"]:::done
    CliFull["the CLI's ordinary commands: folder projects in a test folder, Claude Code's hook and a key's other users through the runtime, the labeler and color as functions of what they are given (ATM-951)"]:::done
    ReviewCli["the CLI's review commands on a fake repository, the reviews' working copies from the task store (ATM-952)"]:::done
    Waiting["waiting on the runtime's clock: Clock::wait and pause (WakeUp), FixedClock's scripted events; review watch, wait, the inbox's cursor time and the claim watcher on it (ATM-953)"]:::doing
    Processes["Processes (atm-common), a part of the runtime: started, exists, command_line, signal, shell, user, start_detached, whoami; ProcessIdentity and CommandLine; FakeProcesses for tests, SystemProcesses (atm-fs adapters) for a real run; atm service's DashboardService, claim hold and migrate's old dashboard cleanup on it; atm-api's ports, server and stop signal adapters of their own (ATM-954)"]:::done
    Mains["a thin main over a tested run: the CLI's cli::run on a WorkingFolder (its input, its address, who runs it from the runtime's environment and git), the app's app() and its windows' events on the mock runtime; the real program's start on the allowlist as run_by program (ATM-955)"]:::done
    Close["the adapters on the allowlist (the system's watcher, updater, dialog, notifications, opener), every crate's cases, every floor at 100% (ATM-956)"]:::doing
  end

  common --> db --> lib --> fronts --> redesign --> finish --> full
```

## Where the work is

- **Redesign (ADR-013), slice 1 done:** the workspaces are a `WorkspaceStore` (atm-db): `FileWorkspaceStore` keeps
  them in the state folder's files as before, `MemoryWorkspaceStore` in memory for a test, and both pass one set of
  contract tests. Their IDs are `WorkspaceId` and `ProjectId` (atm-common), checked once where they come in; what was
  opened is no record of its own but an order, `workspaces(Order::LastAccessed)`, kept by the store when atm-lib
  says a workspace was opened (`accessed`; a poll never counts). The registry is what is left: a project folder's
  inspection (register, list, add, remove, prune) over any `WorkspaceStore`. atm-lib's `Workspaces` holds a store,
  so its tests run in memory.
- **Slice 2 done:** `AtmConfig` (atm-lib) is one atm's configuration: its state folder, its workspace store, its clock
  and environment. A real run loads it (the program's parameters, then `ATM_` variables, then the config file, a
  plain `key = value` file at `ATM_CONFIG` or `atm/config` in the platform's config folder, then the defaults); a
  test builds it of its parts. `Workspaces` hold one, and every project a workspace opens is opened through it
  (`open_project`), with its clock, environment and state folder. The environment names the platform's config
  folder, so a `FakeEnvironment` never reads the user's file. A project's settings are its `ProjectConfig` (atm-db), read from
  `.agentic-task-manager/config` (`key = value`; `settings.json` is gone), which `atm db migrate` writes with the
  defaults; `atm doctor` names the keys atm doesn't know in it and in the user's config file.
- **Slice 3 done (the user's design, ADR-013 §5 and decision 10):** `AtmConfig` is values only; what a running atm has
  is its `AtmRuntime`: its config, its `WorkspaceStore`, clock, environment and `ProjectSchemes`. A workspace entry's
  `path` is a `ProjectAddress` (a plain path is a folder's, so the files written before keep working); the runtime
  opens it by its scheme, from a registry fixed in code: `FileScheme` (a folder, as its config file says) in a real
  run, and in a test `MemoryScheme`, its `MemoryProject`s each one project however many workspaces list it (task data
  in a `SharedMemoryStore`, its reviews and version control the same ones). A store's stamp is a `Revision` per part,
  so a memory project is found, and its `ETag`s move, as a folder's do.
- **Slice 4 done (R3):** atm-api has no `Source` traits or adapter: its routes take atm-lib's `Member` and
  `Workspace`, a `Query` parsed from the request's `QueryString`, a revision as an `ObjectId`. Their unit tests run
  on fixtures, an `AtmRuntime` whose workspaces list memory projects (tasks, a review store, and the shared
  `FakeRepository` of atm-vcs where git is read), one file per route, and check the route's own work: status, body,
  `ETag`s and headers, and that a refusal writes nothing.
- **Slice 5 done (R4):** the dashboard server, the app and the CLI run on an `AtmRuntime` (a project's own,
  `AtmRuntime::of_project`, where a command has one open); the app says in a message box when atm's configuration
  can't be read. atm-lib's workspace API takes and gives `WorkspaceId` and `ProjectId`; each front end parses the
  text it is given at its edge (a name to look up is not found when it can't be an ID; a new one is refused).
  The atm of memory parts the routes' tests built is atm-lib's `MemoryRuntime`, for every front end's tests.
- **ATM-919 done (in review):** a project opened by a runtime keeps it and its address; the other projects
  (`foreign::other_projects`, `registered_project`: the inbox's asked-of-you, a deletion's check of what other projects
  wait for, `atm inbox add --project`) are those its workspaces list, opened by their schemes, so they work, and are
  unit-tested, on `MemoryRuntime`. The rest of `foreign` still reads the registry: ATM-928.
- **ATM-920 done (in review):** `Workspace` reads the time from its runtime; its own clock is gone.
- **ATM-921 done (in review):** one `FakeRepository`, atm-vcs's, a hand-written `VersionControl` that works diffs,
  trees and commits out of the repository's files as git would; the rounds' and the code module's tests on it check
  what comes out, not which calls were made.
- **ATM-922 done (in review):** one `TestDir`, atm-common's behind its `test-dir` feature; the six copies and the
  unit tests' hand-made folders gone.
- **ATM-923 done (in review):** `edits.rs` gone: its functions are methods of `Task` and `Vocabulary`, a note's kind
  is `NoteKind`, who changes a task an `Actor`; time stamps, sprint and status IDs left for ATM-925.
- **ATM-924 done (in review):** `stored_meta` private to the record; the REST snapshot reads `meta()` whole on
  purpose, the phases view migrates the record's own document.
- **ATM-928 done (in review):** other projects' tasks are looked up through the runtime: its `ForeignProjectCache`
  (shared by the runtimes of one state folder's files), projects by address, opened by their schemes; the rules are
  given the lookup of a `ForeignReference`, and the process-wide hook and `TestStateFolder` are gone.
- **ATM-926 done (in review):** the app's window commands unit-tested on Tauri's mock runtime over `MemoryRuntime`,
  the agents' skills' folders the app state's; atm-api's server facts, requests and record unit-tested, its port and
  loop integration-only; the app's start integration-only.
- **From CR-282 (ATM-919's review):** the `given_` names gone; ATM-929 makes every project of its parts, opened by its
  scheme from its key=value `ProjectConfig` with a narrow `ProjectRuntime` trait, no folder in `Project`; ATM-930
  keeps the opened projects in the runtime's workspaces.
- **ATM-927 done (in review):** the CLI's process-bound parts unit-tested where they decide something: `main.rs`'s
  command line, its command table, its error reports and the claims renewed and reminder given around a command (in
  a `WorkingFolder`); completion's values in a `WorkingFolder`, its shell a `Shell`; the service's decisions on a
  `TestDir` state folder (a process's start time given, not looked up); the hook's call a `HookCall`, its renewal in a
  `WorkingFolder`. The processes themselves, the service's start and stop and the claim watcher's loop stay the CLI
  suite's; `atm db init` and the watcher open a project by its folder, ATM-929's to change.
- **ATM-929 done (in review):** a `Project` is its parts (`ProjectParts`: its store, its version control, its review
  store), its `ProjectConfig` (atm-common: key=value, the config file's keys and `root`, the place its opener found)
  and the atm it runs in, a `ProjectRuntime` trait (clock, environment, state folder, the listed workspaces, opening a
  project, the foreign cache) that `AtmRuntime` implements. `Project::open(config, runtime, address, tolerant)` builds
  the parts by the crates' factories (`atm_db::open_store`, `atm_vcs::open`, `atm_review::open::open`, each reading
  its key into a kind: `StoreKind`, `VcsKind`, `ReviewStoreKind`); the file scheme reads the folder's config file and
  calls it, the memory scheme gives its parts (`Project::of_parts`). No folder, clock or environment is given to a
  project any more, and every project has a review store. The CLI's `WorkingFolder` holds its `AtmRuntime` and opens
  folders through it; `AtmRuntime::of_project` is gone. Round 2 (CR-291): tests seed an atm of memory parts
  (`MemoryRuntime::of(tasks)`, `listing`, `with_reviews`, `with_vcs`) and open its projects as a front end does
  (`atm.open("p1")`); `MemoryProject` and `MemoryScheme` are private to atm-lib.
- **ATM-933 done (in review):** time typed: atm-common's `Instant`, the clock's, in every crate; spans `Duration`s;
  a time given on the command line parsed at the CLI's edge; files written unchanged.
- **ATM-930 skipped** with the user: opening a project is cheap since ATM-929; no kept projects.
- **ATM-931 done (in review):** the server's record a `ServerRecord`, whoami's answer a `ServerIdentity`.
- **ATM-935 done (in review):** atm-common's stored records (the workspaces' entries and records, the access record,
  releases, sprints, components, the inbox, the coordination record and its entries, the project record but its
  `meta`) are structs of typed fields read with serde, leniently (`json_record.rs`); each keeps what it didn't read
  and its file's order in a `Layout`, so a file atm wrote is written back byte for byte; release, component and sprint
  IDs typed, a sprint's due date and a release's target a `Date`. CR-294: no record takes or gives a `Value`; sprints,
  releases and components are changed by typed setters from a `SprintEdit`, `ReleaseEdit` or `ComponentEdit`, each
  field a `FieldChange`.
- **ATM-932 done (in review):** a task is a struct of typed fields read and written by serde only, through its
  `Layout`: its times `Instant`s, its sprint a `SprintId`, its release a `ReleaseId`, its PR a `PullRequestRef`,
  its notes `Note`s (their text a `NoteText`, at most `MAX_NOTE`), its questions and answers `Question`s and `Answer`s,
  its attempts, blocks, review rounds and sprint history `HistoryEntry`s, its code reviews `CodeReviewLink`s; a task
  file is written back byte for byte (`atm db doctor` reads it typed since CR-298).
- **ATM-934 done (in review):** the project's settings (`meta`) are a `ProjectInfo`, typed fields read and written by
  serde only through its `Layout`: `ProjectUid`, `ProjectKey`, the vocabularies' `TermEntry`s, `Workflow`, the sprints,
  releases and components, the archive settings, logo and counters; `ProjectRecord::from_value`/`to_value` gone; the
  REST snapshot serves the same JSON. Raw JSON kept for `--meta-file`, the memory store's seam and the merge driver
  (doctor reads it typed since CR-298).
- **ATM-936 done (in review):** every `json_record` gives its `malformed_fields()`: the fields its declaration names
  (serde's `FIELDS`, read by a `FieldNameProbe`) that its file has but it couldn't read, never one atm doesn't know.
  `atm db doctor` names each with its record (the settings, sprints, releases, tasks, the archive, the inbox and its
  replies, the coordination record's entries, this project's workspace entries); an inbox atm can't read is an error.
  CR-298: that report is the one place a wrongly typed field is named. Doctor reads the task file's record typed,
  once; its other checks are of what the values mean. A setting the vocabulary can't use (`Vocabulary::of_info_lenient`
  lists it as a `MalformedSetting` and reads on, where `of_info` refuses the project) is named first. Round 3, three
  rules: a required field missing or empty is an error (`check/required.rs`); an optional one missing or empty is
  fine; a field atm can't read is an error, in every record (atm itself still reads it as missing).
- **ATM-925 done (in review):** the typed-strings audit of atm-lib's public API and the front ends' calls into it. A
  status's ID is a `StatusId` (`Status.id`, `status_for`, `set_status`); `ProjectKey` runs through every keyed lookup
  (`keys::project_key` gone); `meta.id` is a `ProjectUid` in `ForeignReference` and the other projects' lookups;
  `ProjectId`/`WorkspaceId` in the project lists and the timeline; `Task::start`/`complete`/`mark_created` take an
  `Actor`; a renamed release's and component's new ID is parsed at the CLI's edge. A name to look up stays text (not
  found when it can't be one). Second round: the sprints take and give `SprintId` (parsed at the
  CLI's edge, a new name by `sprints::sprint_name`), `SprintNumbers` is typed, `add_release` takes a `ReleaseId`, and
  an inbox item's reference is an `ItemReference`. Left (the handoff's ATM-925 section): `RenamedTerm`'s IDs, and
  atm-lib's inbox commands still parse the reference inside.
- **ATM-943 done:** `atm_common::py` is gone: `json_text` and `quote` keep what atm writes and quotes,
  Rust's own `trim`/`lines` and each caller's own check replace Python's helpers, and no comment names the Python
  atm. Messages naming a value that isn't text show its JSON (`null`, `true`, `{"a":1}`); the handoff's ATM-943
  section lists each change. ATM-944 (no `serde_json::Value` in production code) follows it.
- **ATM-939 done (in review):** the inbox model holds no ID or reference as text: an item's `ItemId`, `Actor`s,
  `ProjectReference` and `TaskHandle`s (a task's key, or its ID in a project without keys), a reply's `ReplyId`s;
  REST and `--json` output unchanged. The handoff's ATM-939 section.
  **Next:** ATM-918's final steps: the unit coverage of the front ends, the report and the code review.
- **Done before the redesign:** step 7. atm-api was on its `Source` seam and the app on `Workspaces` already; the CLI's commands run
  in a `WorkingFolder`, which opens the folder's project the first time a command asks for it (a refusal or a dry
  run opens none, as before) and says who runs it (`--agent`, else whoever runs atm there); its unit tests give it a
  project on atm-lib's `MemoryStore` (the `memory` feature, a dev-dependency only, so the CLI's own code still can't
  reach a store) and read what the command printed (`output::out`, `output::err`). Done: `atm label`, `release`,
  `component`, `sprint`, `project`, `task`, `claim`, `loop`, `vcs`, `db`, `doctor`, `inbox`, `agents` (with
  `--project`, in a folder of the test's own; the user's folders are atm-lib's to test, on folders of their own) and
  `review` (its reviews in atm-review's store in memory, which the `memory` feature also re-exports, its drafts in a
  state folder of the test's own; what makes a round reads git, so the CLI suite has `create`, `live` and `round`).
  What runs around a command rather than in it stays on the process's folder: shell completion, the claims renewed and
  the watch reminder after each command (atm-lib's rules, tested there), the claim watcher, the service, `atm init`
  and git's merge driver. On the way: the other projects are looked up in the project's state folder, not the
  process's, and the remote's default branch is asked of the project's version control, so a unit test reads neither
  the user's workspaces nor git.
- **Done before:** the agents' record (`SkillRecord` of `RecordedSkill`s, read by its fields, each entry kept whole when
  written again). Step 6 is done. Before it, what atm shows of a stored text field reads it as a text, a value of another type as missing (the
  decision taken on real cases: a label falls back to the ID in words, a status to none, a person to nobody named;
  `atm doctor` names the file's problem); a task's problems are atm-db's texts. Before it, a task's lists are edited by `Task` (`edit_list` for `atm task edit`, `add_to` and `remove_from` for
  a component taking over a label), each keeping what a malformed list did before. Before it, what closing a sprint records (`SprintReport`, stored on the sprint as before; a report an older atm
  stored is kept as it is, and nothing reads one back). Before it, a skill (`Skill`, in atm-common) and where it goes: a `SkillFolder` (`.claude/skills`,
  `.agents/skills`, …) read by `AgentHarness`es (Claude Code, Codex, Cursor, …), which says where it is, how a
  skill goes in it and the skill's text there; the reports refer to them (`FolderSkills`, `WrittenSkill`) and serve
  what they always did. Before it, what `atm db archive` and `atm agents status` and `install` report
  (`ArchiveReport` and `KeptTask`, a task stored without an ID still reported as none); before them, the `Source`
  traits return no JSON: a document and the documents' list, the inbox's page, what is
  asked of the project, and an inbox change's item or reply are atm-common's and atm-lib's types; before that,
  where the task files are and what the keys migration did (`TaskPaths`, `KeysMigration`), the
  submodule a document is in and those a listing has (`DocumentSubmodule`, `ListedSubmodule`), a working copy
  file's `FileStamp`; before them, what changes when stored data does (`FileStamp`, `StoreStamp` and what is made
  of them, for the `ETag`s and the caches), what `atm vcs commit` makes and records (`TaskCommit`, `RecordedCommit`), `Actor` in
  atm-common (a user or an agent: who works on a project, who wrote a comment, whom the listeners tell), what the
  listeners tell (`ReviewEvent`) and the hook's answer (`HookAnswer`), the
  review pages (`ReviewList`, `ReviewPage`), a folder added to a workspace, the task snapshot, the workspaces and
  the registry.
- **Done since:** the task file's `ProjectRecord` is called the record everywhere (`Store::record`,
  `ChangeData::record`, `Vocabulary::of_record`, and the fields, parameters and names that hold one; a Markdown
  document, and a task file's raw JSON in the migrations and merge drivers, keep the word); the docs say how the front
  ends are unit-tested. On the way, `atm agents` takes the user's folders from its project's environment when it has
  one, so its unit tests keep atm's record of installed skills in their own state folder, never the user's (since
  CR-289, the runtime's `Harnesses`, which know their folders; the app's too).
- **Next:** unit coverage, every case checked, with the coverage and timing report; then the code review.
- **Then:** the rename, the docs, coverage and the review.
