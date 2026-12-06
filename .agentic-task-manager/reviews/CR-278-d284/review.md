+++
id = "01a24576-9c10-75df-baa2-e4f4d565d284"
number = 278
title = "Types named for what their data is: the naming rules applied across the Rust crates, the app and the dashboard"
status = "approved"
tasks = ["ATM-899"]
author = "claude:c8e6a7cf"
reviewers = []
created = 2026-12-05T09:08:50Z
updated = 2026-12-05T09:19:15Z
+++

Brings the source in line with AGENTS.md's naming and type modeling rules: every type named after what happened to its data (a past participle, a verb), or after an adjective, adverb or preposition, is renamed to a noun for what it is. Renames and doc-comment fixes only: no behavior changes, and nothing that goes over the wire or on disk changes (field names, serialized enum values, CLI flags and output stay).

## How the scan was done
Every `struct`, `enum`, `trait` and `type` in `crates/` and `app/src-tauri/`, and every `interface`, `type`, `class` and `enum` in `dashboard/` (src, build, compmd, tests), was listed and read by name. Kept as they are: nouns, gerund nouns (`Listing`, `Opening`, `Setup`), and adjective + noun names, which the rules' own examples allow (`VerifiedPayload`: `LoadedTasks`, `SavedView`, `PlacedChain`, `KeptProject`). Enum variants (`Status::Waiting`, `RoundKind::Working`) are values, not types, and stay.

## Renames: Rust
| Where | Old | New |
|---|---|---|
| atm-common keys | `Via`, `Found` | `MatchKind`, `TaskMatch` |
| atm-common pathtext | trait `Shown` | trait `PathText` |
| atm-fs watch | `Keep` | `PathFilter` |
| atm-vcs diff | `Removed` (drop guard) | `TempIndexFile` |
| atm-db | `Raw`, `Opened`, `Loaded`, `Legacy`, `Listening` | `StoredData`, `ProjectStore`, `TaskFile`, `LegacyTaskFile`, `MemorySubscription` |
| atm-db working | `Here`, `Working`, `Lazy` | `WorkLocation`, `ChangeData`, `LazyDocument` |
| atm-review | `Held`, `Unreadable`, `Found` (folder); `Since`, `Between`, `Mapped` (rounds); `Unlisten`; `Unread`; `Next` (rules) | `StoredReview`, `UnreadableFolder`, `ReviewLocation`; `RoundStart`, `RoundView`, `LineMapping`; `ListenerGuard`; `UnreadableLine`; `Transition` |
| atm-docs | `Found`, `Checked`, `Rendered` | `DocumentRecord`, `ViewableFile`, `FileRendering` |
| atm-lib edit | `Archived` (lazy ID set), `Added`, `Edited` | `ArchiveIndex`, `NewTasks`, `TaskEditReport` |
| atm-lib | `Renewed`, `SetUp`, `ProjectSetUp`, `Installed`, `Checked`, `Moved` | `ClaimRenewal`, `StoreSetup`, `ProjectSetup`, `SkillInstallReport`, `DoctorReport`, `ComponentMove` |
| atm-lib sprints | `Renamed`, `Closed`, `Deleted` | `SprintRename`, `SprintClosure`, `SprintDeletion` |
| atm-lib archive | `Archived`, `Unarchived` | `ArchiveReport`, `UnarchiveReport` |
| atm-lib inbox | `Listed`, `Decided` | `InboxPage`, `ItemDecisionKind` |
| atm-lib waiting | `On`, `Waiting`, `NeedsYou` | `WaitParty`, `WaitState`, `UserNeed` |
| atm-lib other | `Found` (delete), `Selected` (loop rules), `Summarized` (workspaces), `Kept` (review drafts), `Registered`, `Other`, `Named` (foreign), `Shown` (summary), `Mine`, `Reminded` (review listen), `WithNow` (review pages) | `ProjectTasks`, `SelectionCoverage`, `SummaryRecord`, `DraftFile`, `ProjectRegistration`, `ForeignProject`, `NameCache`, `KeyContext`, `Ownership`, `Reminder`, `RoundSequence` |
| atm-lib tests | `Seen` (work), `Happens`, `Expect` (review table) | `TableWork`, `TableEvent`, `Expectation` |
| atm-api | `Served`, `Bound` (test support), trait `Unreadable` (logo test) | `ServerFacts`, `RecordingFake`, `UnreadableLogo` |
| atm-cli | `ColorWhen`, `Running`, `Said` | `ColorMode`, `ProcessIdentity`, `ServiceReport` |
| app | `PinsChanged`, `Saved`, `Kept`, `Inner` (session); `Inner` (links); `Waiting`, `NeedsYou`, `Shown` (badge); `Live`, `Fresh`, `Changed` (state); `Shown` (menu test); `Ends` (command tests) | `PinsChange`, `SessionFile`, `SessionContents`, `SessionStorage`; `LinkChannels`; `ProjectNeed`, `BadgeTracker`, `WindowTotals`; `LiveSubscription`, `ReloadAnswer`, `ChangeNotice`; `MenuLine`; `DropSignal` |

## Renames: TypeScript and Svelte
| Where | Old | New |
|---|---|---|
| reviews | `Picked`, `Seen`, `Unseen`, `Unsent`, `Open` (ReviewPage) | `LineSelection`, `ReadState`, `UnseenSummary`, `UnsentDraft`, `ParkedForms` |
| api | `Changed`, `Fresh` (mirrors of the app's types), `Connected`, `FolderAdded` | `ChangeNotice`, `ReloadAnswer`, `ConnectReport`, `FolderAddResult` |
| lib | `Merged`, `Served` (load; and the unit tests' helper), `Served` (projectstats), `Keyed`, `Kept` (prefs), `Latest`, `Elsewhere`, `Resolved` (compmd) | `WorktreeTasks`, `TaskFileExtras`, `StatsRecord`, `TaskKeyFields`, `StorageScope`, `LatestGuard`, `ElsewhereHandler`, `PackResolution` |
| local | `Read` (TimelineFrame), `Can` (ReviewPage test) | `ReadResult`, `Permissions` |

## Wrappers around a flag
None in the source as a state wrapper. One test helper, `DropSignal(Arc<AtomicBool>)` (was `Ends`), wraps a shared flag, but it is a drop guard: its `Drop` sets the flag so the test can see a subscription end. It's named for what it does and kept as is.

## Doc comments
No `/// Represents …` or name-restating type comments were found. Seven field comments that only restated the field (`/// The report.`, `/// The store.`, `/// The file.`, `/// The list.`, `/// The header.`, `/// The side.`, `/// The workspace.`) now say what the field holds or how it is used. The CLI's clap help strings (`/// The workspace`, `/// A note`, …) are the CLI's printed help, an outside contract, and stay.

## Worth a look
- `ChangeData` for atm-db's `Working` (the data one change reads and writes) touches many atm-lib signatures: `work: &mut ChangeData`.
- `PathText` for the `Shown` trait (a path's `/`-separated text): its method stays `shown()`.
- The app's command result types renamed (`ReloadAnswer`, `ChangeNotice`, `PinsChange`) change the generated TypeScript names in `.generated/app/bindings.ts` too; the dashboard's hand-written mirrors are renamed to match.

## Checks
- Pass: `cargo clippy --all-targets -D warnings`, `cargo fmt`, `cargo test --workspace`, `pnpm run check`, and the unit tests (2,790).
- Functional e2e: 779 passed and 1 failed. The failure is the timed test "a click on a tab, and Next Tab round them all", which measured 211 ms against its 200 ms budget.
  - Run alone three times, the same build measured 91, 116 and 211 ms on its slowest step. The machine's load average was 13 to 15 at the time.
  - This change can't move it. The dashboard side only renames TypeScript types and interfaces, and those are erased at build, so the page's JavaScript is unchanged.
  - The same test passed in CI on the push just before (run 47500837930).
  - The budget isn't raised.
