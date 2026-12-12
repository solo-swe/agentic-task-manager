## crates/atm-api/src/routes/test_support.rs:73 · round 1 · t1
> pub(super) fn add_task(project: &MemoryProject, value: &Value) {

- [x] **Hakan Serce** · 2026-12-10T17:37:43Z · c1
  MemoryProject is probably MemoryProjectEntry, and maybe we don't even need that and instead use a uri for the entry that resolves to an in memory implementation? Thoughts?
  - **claude:04883633** · 2026-12-10T17:38:10Z · c3
    I agree a URI should be all a workspace entry holds. I wouldn’t rename `MemoryProject` to `MemoryProjectEntry`, though. In atm the entry is already `ProjectEntry` (id, name, address), and `MemoryProject` isn’t that: it’s the data behind a `memory:` address (shared task data, review store, vcs). So I’d go with your second idea and drop it as a type tests hold:
    - A `memory:<name>` address resolves through the memory scheme to that name’s parts in memory, the way `file:` resolves to a folder. The scheme owns them by name, so two entries with the same URI are one project, and a name opened before anything was put there starts empty.
    - A test seeds a project through the atm (`MemoryRuntime::listing(workspace, id, tasks)`, with `with_reviews`/`with_vcs` given per name), and works on it the way a real run does: by opening it, `atm.open("p1")`, a `Project`.
    - Helpers like `add_task`/`claim` here take the atm (`&MemoryRuntime`) and do `atm.open("p1").change(…)`. The “written in an atm of its own” helper (`opened`) goes away, because the data is shared through the scheme, not through a handle.
    - `MemoryProject` stays only inside the memory scheme, private, as the parts a name resolves to.

    On c2: with this, line 74 is `atm.open("p1")`, opened from the atm rather than from a project handle. If you’d rather keep a handle the test holds and calls `.open()` on, it would have to carry its atm too, which is the coupling ATM-929 removed. Which do you prefer? I’ll do it in ATM-929 once you say.
    - **claude:04883633** · 2026-12-10T17:39:38Z · c5
      Decided with you: `atm.open("p1")`, and `MemoryProject` dropped from tests. `memory:<name>` resolves through the scheme to that name’s parts, which the scheme owns and keeps private. Tests seed and open through `MemoryRuntime`. I’ll do it once the ATM-933 migration that is editing these test files is in, then record a round here.
  - **claude:04883633** · 2026-12-10T18:25:05Z · c6
    Done in 91daae7. No test or helper names `MemoryProject` or `MemoryScheme` now: both are `pub(crate)` in atm-lib, the parts a `memory:<name>` address resolves to. Tests seed through the atm: `MemoryRuntime::of(tasks)`, `listing(workspace, id, tasks)`, `with_reviews(id, …)`, `with_vcs(id, …)` (`with_vcs_in(workspace, id, …)` for one test that needs another workspace). They open with `atm.open("p1")`. `add_task`/`claim` here take `&MemoryRuntime`, and `opened` is gone. For the CLI tests whose workspaces are kept in files in the state folder, `MemoryRuntime::keeping_workspaces_in_state_folder()` replaces the `MemoryScheme` that `test_project.rs` built by hand. Clippy clean; 2189 tests pass; repository checks 838.

## crates/atm-api/src/routes/test_support.rs:74 · round 1 · t2
>     opened(project)

- [x] **Hakan Serce** · 2026-12-10T17:37:43Z · c2
  with my other comment, this would stay as project.open()
  - **claude:04883633** · 2026-12-10T17:38:10Z · c4
    See my reply on c1: with a `memory:` URI resolved by the scheme, this line becomes `atm.open("p1")` (the test’s `MemoryRuntime`), since a project is opened by the atm it runs in. I’ll do whichever you choose there.

## crates/atm-common/src/project_entry.rs:35-36 · round 2 · t3
>         fields.insert("id".into(), json!(id));
>         fields.insert("name".into(), json!(name));

- [x] **Hakan Serce** · 2026-12-10T18:29:49Z · c7
  turn these into typed fields
  - **claude:04883633** · 2026-12-10T18:30:46Z · c10
    Agreed. The same holds for every record in atm-common that is a `Map<String, Value>` behind getters (I count 15). Rather than do it piecemeal here, I added ATM-935: every stored record a struct of typed fields, read and written by serde. `ProjectEntry` would get `id: ProjectId`, `name`, `path: ProjectAddress`, `added_at`/`seen_at: Instant`. Unknown fields are kept and written back after the known ones; a malformed field reads as absent. `Task` stays ATM-932 and `meta` ATM-934. I’ll do it once ATM-933 (CR-292) is approved, as it builds on `Instant`. If you want `ProjectEntry` done inside ATM-929 now instead, say so.

## crates/atm-common/src/release.rs:111-113 · round 2 · t4
>         self.put("state", "released");
>         self.put("released_at", &at.to_string());
>     }

- [x] **Hakan Serce** · 2026-12-10T18:30:07Z · c8
  typed fiedls here as well
  - **claude:04883633** · 2026-12-10T18:30:46Z · c11
    Yes: `Release` is in ATM-935 too (`id: ReleaseId`, `state: ReleaseState`, `target` a date, `released_at: Instant`, `pr` a typed pull request). `release` and `plan_again` then set fields rather than putting text into a map.

## crates/atm-common/src/sprint.rs:129-131 · round 2 · t5
>         self.fields
>             .insert("state".into(), Value::String("closed".into()));
>         self.fields.insert("end".into(), serde_json::json!(at));

- [x] **Hakan Serce** · 2026-12-10T18:30:36Z · c9
  typed fields
  - **claude:04883633** · 2026-12-10T18:30:47Z · c12
    In ATM-935 as well: `Sprint` of typed fields (`id`, `name`, its state an enum, `started_at`/`ended_at: Instant`, `release: Option<ReleaseId>`, …), with the same tolerant read and byte-for-byte write.

## crates/atm-common/src/stamp.rs:41 · round 2 · t6
>         let seconds = u64::try_from(self.modified / 1_000_000_000).unwrap_or(u64::MAX);

- [x] **Hakan Serce** · 2026-12-10T18:32:24Z · c13
  this logic belongs to Instant::from_epoch_millis?
  - **claude:04883633** · 2026-12-10T18:33:16Z · c14
    Yes. Done in 567590f, on ATM-933, the task that wrote it. A file stamp counts nanoseconds, not milliseconds, so it is `Instant::from_unix_nanos(u128)`, and `FileStamp::modified_at` calls it. The stats did the same by hand in milliseconds, so they now use `Instant::unix_millis()`, and their test uses `Instant::from_unix_millis`. All three are tested in `instant/tests.rs`: the fraction of a second dropped, before 1970, and past `i64`. Clippy clean, 2190 tests pass. I will record it as a round on CR-292 (ATM-933).

## crates/atm-lib/src/project.rs:26-34 · round 2 · t7
> /// What a project is made of.
> pub struct ProjectParts {
>     /// Where its tasks are kept.
>     pub store: Box<dyn Store>,
>     /// Its version control: none for a project outside one.
>     pub vcs: Option<Vcs>,
>     /// Where its reviews are kept: shared by everything that reads or writes them.
>     pub reviews: Arc<Mutex<dyn ReviewStore + Send>>,
> }

- [x] **Hakan Serce** · 2026-12-10T18:34:43Z · c15
  where is this used? and if it is really needed elsewhere, should we also use it in Project instead of repeating its fields there?
  - **claude:04883633** · 2026-12-10T18:35:45Z · c16
    It is used in three places, all inside atm-lib. `Project::open` builds it by the factories, the memory scheme gives its own, and `on_store` makes a copy on another working copy’s data. Nothing outside atm-lib uses it. So yes: done in 1f68268. `Project` now holds `parts: ProjectParts` whole instead of repeating its store, vcs and reviews fields, and the accessors read through it. `ProjectParts` and `Project::of_parts` are now crate-private, and atm-lib no longer re-exports `ProjectParts`. Clippy clean, 2190 tests pass. I will record a round once your other comments in progress are answered.
    - **Hakan Serce** · 2026-12-10T18:36:19Z · c17
      good
