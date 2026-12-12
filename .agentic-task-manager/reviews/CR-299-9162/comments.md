## (the review) · round 1 · t1
- [x] **Hakan Serce** · 2026-12-10T22:47:43Z · c1
  what do you mean, a tasks ID and fields are kept as text?
  - **claude:04883633** · 2026-12-10T22:48:03Z · c2
    It means `Task`, the record itself, still holds these fields as `String` and gives them back as `&str`:
    - its `id` and `key`;
    - `status`, `type`, `priority`, `resolution`;
    - `review`, `with`, `review_state`, `sprint_review`;
    - the list fields: `dependencies`, `related`, `duplicate_of`, `labels`, `files`, `components`.

    ATM-932 typed the times, sprints, releases, pull requests, notes, questions and history, and left these with the reason "a type would check nothing". I repeated that in this audit. That reason doesn't hold against your rule. Each is a typed value that the code compares, looks up and checks against the project, and several of the types already exist:

    | Field | Type |
    |---|---|
    | `id`, and the task references in `dependencies`, `related`, `duplicate_of` | `TaskId`. It exists, but `Task` doesn't use it. A reference to another project's task is the `ForeignReference` that exists. |
    | `key` | a `TaskKey` (the project key and a number) |
    | `status` | `StatusId` (new in this review) |
    | `type`, `priority` | `TypeId`, `PriorityId`: the vocabulary's IDs, made like `StatusId` |
    | `resolution` | `ResolutionId`. Its values are a fixed set, but read leniently, so a value atm doesn't know is kept as written |
    | `review`, `with`, `review_state`, `sprint_review` | enums of their fixed values: `ReviewMode`, `Collaboration`, `ReviewState`, `SprintReviewState`. A value atm doesn't know reads as absent, and doctor names it |
    | `labels` | `Label` |
    | `files` | a path in the project |
    | `components` | `ComponentId` |

    None of this changes the files or the JSON: each type serializes as its text. Doctor's rules and the merge driver stay as they are.

    I'll do this as round 2 of this review, unless you'd rather have it as a task of its own.
    - **Hakan Serce** · 2026-12-10T22:48:54Z · c5
      This is completely wrong! I thought we were fixing all of these.
      - **claude:04883633** · 2026-12-10T22:49:05Z · c6
        You're right. These should have been typed in ATM-932. That task left them as text with the reason "a type would check nothing". I accepted that reason when I reviewed its work, and repeated it in this audit, instead of holding it to your rule. That was my mistake.

        Round 2, already in progress, types every one of them:
        - the task's ID and key;
        - `status`, `type` and `priority`;
        - the resolution, and the review fields;
        - every list: dependencies, related, `duplicate_of`, labels, files, components;
        - the sprint destinations and the inbox project prefix (c3).

        In `Task`, what stays text is only what a person writes: the name, the description, notes and answers.

        The round's summary will list every `&str` left in `Task`'s and atm-lib's API, each with its reason. If any of them is an ID or a fixed value, the round isn't done.
      - **claude:04883633** · 2026-12-11T00:00:37Z · c11
        Done in this round: every field of `Task` is typed. Only what a person writes stays text.

        **Task's fields:**
        - `id` is a `TaskId`.
        - `dependencies` and `related` are `TaskReference`s: this project's `TaskId`, or another project's `ForeignReference`. `duplicate_of` is one too.
        - `key` is a `TaskKey`.
        - `status`, `type` and `priority` are `StatusId`, `TypeId` and `PriorityId`.
        - `labels`, `files` and `components` are `Label`s, `ProjectPath`s and `ComponentId`s.
        - `commit` is a `CommitSha`, and `from` holds `ItemId`s.
        - `review`, `with`, `review_state`, `sprint_review`, `resolution` and `waiting_on` are enums, and so is a history entry's outcome.

        **Also typed:**
        - `--carry-to`, `--move-to` and `sprint move --to` take a `SprintDestination`, parsed with that option's own words. `task edit`'s sprint is a `FieldChange<SprintId>`. `open_sprint` takes the `SprintId`, never its text again.
        - The project before `KEY:IN-3`'s colon is a `ProjectReference`.
        - A vocabulary entry's ID is a `TermId`, `--answer` is a `ReplyId`, and the inbox commands take an `ItemReference`.
        - The vocabulary lookups, the label calls and atm-db's `get_task` take their types.
        - The document viewer's paths are a `DocumentPath`, whose checks moved from atm-docs to atm-common, and its revisions are `ObjectId`s all the way down. `Document`'s path, commit and revision are typed too.

        **Kept as text, each with its reason in the handoff:** a task's name, description, requirements and use cases; display labels; option text the library reads itself (query filters, search text); messages and notes.

        **Left, each a task of its own:**
        - ATM-939: the inbox model's `by`, `created_by` and `from_project`.
        - ATM-940: a code review's ID, reference and status, the review store's task keys, and a draft's ID.
        - ATM-941: the coordination record and branch names.
        - ATM-942: version control's revisions and paths.

        Each is the same kind of change and about as big as `Task`'s was. If you'd rather have them in this review, say so and I'll fold them in.

        **What changes for users:**
        - doctor's wording for a stored value that isn't its type: `'labels' holds 'Bad Label', which atm can't read and leaves as it is`. It replaces doctor's own messages about an ID's characters, a label and a resolution.
        - A new value that can't be its type is refused: a non-hex `--commit`, an absolute `--add-file`, a label like `UI`.
        - A lookup that can't parse is reported as not found.

        The REST JSON and `--json` output are unchanged, and the task files atm wrote are read back byte for byte.

        **Checks:** clippy is clean, 2347 tests pass, the repository checks pass (838), and the CLI suite has no failures.

        Next is round 3, as agreed in c9: the app commands and REST routes take `WorkspaceId` and `ProjectId`, and the timeline is built from the workspace.

## (the review) · round 1 · t2
- [x] **Hakan Serce** · 2026-12-10T22:48:09Z · c3
  sprint destinations could be enums then, why text?
  - **claude:04883633** · 2026-12-10T22:48:35Z · c4
    You're right, there's no reason for them to be text. A sprint destination (`--carry-to`, `--move-to`, `sprint move --to`) is one of a fixed set of words or a sprint, so it becomes an enum: `SprintDestination { Backlog, New, Active, Next, Sprint(SprintId) }`. Which words each option accepts stays as it is today.

    It can't be ambiguous: `sprint_name` already refuses those words as sprint names (they are reserved), so a word always means its variant.

    The enum is parsed at the CLI's edge: a word, or a sprint name that can't be one, is refused there. The `KEY:IN-3` project prefix stays text, because it can be a key or an ID; it could be an enum of the two (`ProjectKey` or `ProjectUid`). I'll do that too.

    Both go into round 2, with the `Task` fields from c2.
    - **Hakan Serce** · 2026-12-10T22:49:07Z · c7
      ok

## app/src-tauri/src/commands/timeline.rs:60-73 · round 1 · t3
>     let projects = listed_projects(&state.workspaces, &workspace)?
>         .iter()
>         .filter(|p| !p.missing)
>         .filter_map(|p| {
>             let id = p.id.as_ref()?;
>             let name = p.shown_name();
>             let project = member(&state.workspaces, &workspace, id.as_str())
>                 .ok()?
>                 .project()
>                 .ok()?;
>             let shown = timeline::timeline(&project, window, None, now).ok()?;
>             Some((id.clone(), name.to_owned(), shown))
>         })
>         .collect();

- [x] **Hakan Serce** · 2026-12-10T22:54:57Z · c8
  This code is all weird. Now that we have strongly typed abstractions, it should read much simpler like, 
  we shouldn't have listed_projects or member functions.
  - **claude:04883633** · 2026-12-10T22:55:18Z · c9
    Agreed. It reads like this because the app's commands, and their helpers in `reads.rs`, still take the workspace and the project as `String`. `workspace`, `member` and `listed_projects` exist only to parse those strings and look them up, in every command: the badge, windows, inbox, reviews and timeline. The timeline then rebuilds by hand what a workspace's projects already are.

    What I'll do:
    - **Typed arguments.** The commands take `workspace: WorkspaceId` and `project: ProjectId`, deserialized at the IPC edge as the REST routes' paths are, so a value that can't be one is refused there. The string helpers in `reads.rs` go.
    - **Workspace lookup.** `state.workspaces` gives the `Workspace` for an ID, or `NotFound`. The member and its project come from it.
    - **The All projects timeline** goes into atm-lib, built from a workspace's open projects. The command becomes:

      ```rust
      let workspace = state.workspaces.workspace(&workspace)?;
      Ok(Json(json!(timeline::of_workspace(&workspace, window, now))))
      ```

      The REST route does the same.

    The same goes for the app's other commands and the REST routes that take these IDs as text. Neither the JSON nor the bindings' shape changes: the IDs are strings over IPC as before.

    This touches the files round 2 is changing now, so it comes as round 3, right after round 2.
    - **Hakan Serce** · 2026-12-10T22:59:16Z · c10
      ok
      - **claude:04883633** · 2026-12-11T00:18:16Z · c15
        Done in round 3 (b83a76f).

        **The timeline** (`commands/timeline.rs`) is now:

        ```rust
        let workspace = state.workspaces.workspace(&workspace)?;
        Ok(Json(json!(timeline::of_workspace(&workspace, window, now))))
        ```

        `timeline::of_workspace` is in atm-lib, built from the workspace's open projects, and the REST route calls it too (`across` is private now). `Workspaces::workspace(&WorkspaceId)` is public and answers "unknown workspace" when there is none.

        **Typed arguments.** Every app command takes `workspace: WorkspaceId` and `project: ProjectId`. `reads.rs`'s `workspace`, `member` and `listed_projects` are gone: each read is `workspaces.workspace(&w)?.member(&p)?`. The bindings call the IDs `WorkspaceId` and `ProjectId`, both `string`, through atm-common's `specta` feature, which only the app turns on. svelte-check passes.

        **The app's own state** is typed too: the change notices, the badge's tracker, the menus (`MenuAction`, `MenuState`, `Places`) and the session's workspace and pins. A stored or reported workspace that can't be an ID reads as none, rather than dropping the window or refusing the call.

        **Three arguments stay text, parsed inside the command:** a document's path, a revision, and an inbox item's reference. Tauri reports an argument that fails to parse as a bare message without atm's error kind, so the page's 403 (a path atm never serves) and 400 (a revision like `HEAD`) would become 500s. A malformed workspace or project ID now gets that bare refusal rather than 404. No page sends one, and the test says so.

        **The REST routes and the CLI** still receive the IDs as text, because they come from a URL or an option. They parse them at that edge with atm-lib's `workspace_id`/`project_id`: a malformed one is not found (404).

        **One thing I left, against what the handoff said:** `MemoryRuntime`'s test builders (`listing("default", "p2", …)`, `open("p1")`) still take a test's literal and parse it, as the app's tests' `workspace_named` does. Typing them would put a parse at about 50 test files' call sites without checking anything more. Say if you want it anyway.

        **Checks:** clippy is clean, 2349 tests pass, the repository checks pass (838), the CLI suite has no failures, and svelte-check passes.

## crates/atm-cli/src/commands/task.rs:4 · round 2 · t4
> use atm_common::py::{py_str, splitlines, strip, truthy};

- [x] **Hakan Serce** · 2026-12-11T00:05:39Z · c12
  what do we use these for?
  - **claude:04883633** · 2026-12-11T00:06:17Z · c13
    They are left over from the port. `atm_common::py` copies how the Python atm printed things, so the Rust atm's output stayed byte for byte the same while both existed. The Python atm is gone now: the repository has no Python left, so there is nothing to stay identical to.

    In this file:
    - **`py_str` and `truthy`.** `atm task list` builds each task as a JSON row (`task_row`, which is also what `--json` prints). The text table is then printed from that JSON, reading each field back as Python's `str()` would show it. This is an untyped detour: the row's status, priority, label and labels are all typed values on the task.
    - **`strip` and `splitlines`.** These trim a description and split it and a note into lines, as Python's `strip()` and `splitlines()` do. Rust's `str::trim` and `str::lines` differ only for unusual characters: `\v`, `\f`, U+001C to U+001F, U+0085, U+2028 and U+2029.

    What I'll do in round 3, beside the typed IDs:
    - `atm task list`, and `sprint show`, which shares it, build a typed row from the task. `--json` serializes that row, and the text table reads its fields. The JSON stays the same. `py_str` and `truthy` go from both files.
    - The description and the notes use `str::trim` and `str::lines`.
    - The module comment at the top of `task.rs`, which still talks about the Python atm, is corrected.

    The rest of `atm_common::py` is used across the crates: `repr_str` quotes a value in a message, `to_json` is atm's JSON format, `py_repr` and `py_number` show values in messages. Each needs a name that says what it does rather than which Python function it copies, and the Python-only behavior should go where it no longer matters. I'll file that as a task of its own in this sprint, unless you'd rather have it in this review.
    - **Hakan Serce** · 2026-12-11T00:12:52Z · c14
      they all need to go, we do not have any python in this repo any more
      - **claude:04883633** · 2026-12-11T00:18:16Z · c16
        Agreed, every one of them goes.

        **In this round (b83a76f):**
        - `atm task list` and `atm sprint backlog` build a typed `TaskRow` from the task. `--json` serializes it with the same JSON as before, and the text table reads its fields.
        - `py_str`, `truthy`, `strip` and `splitlines` are gone from `task.rs` and `sprint.rs`. They use `str::trim` and `str::lines` now.
        - The comments in these two files that pointed at the Python atm are gone too, including the module comment.

        **The rest** is `atm_common::py` in about 110 files: `to_json`/`dumps` (atm's JSON format, which writes the task files), `repr_str`/`py_repr` (how messages quote values), `py_list`, `capitalize` and others. That is ATM-943, now rewritten to say all of it goes:
        - no `py` module;
        - each helper replaced by what Rust has, or by a function named for what it does;
        - comments that explain a choice by the Python atm say the reason in atm's own terms, or go.

        I'll do it right after this review.

## app/src-tauri/src/commands/timeline.rs:40-42 · round 3 · t5
>         .workspace(&workspace)?
>         .member(&project)?
>         .project()?;

- [x] **Hakan Serce** · 2026-12-11T00:21:35Z · c17
  what does workspace(workspace) or member(project).project() mean, I guess some of these are ids and not the objects?
  - **claude:04883633** · 2026-12-11T00:21:55Z · c18
    Yes. The arguments are IDs, and each call looks up the object that the next call works on. Because the arguments are named `workspace` and `project`, the lookups read as if they took the objects themselves. Step by step:

    | Call | Takes | Gives |
    |---|---|---|
    | `state.workspaces` | | `Workspaces`: every workspace in atm's state folder |
    | `.workspace(&workspace)` | the `WorkspaceId` | the `Workspace` with that ID, or not found ("unknown workspace") |
    | `.member(&project)` | the `ProjectId` | the `Member`: the project as that workspace lists it (its entry, its data's stamp for the `ETag`, and the runtime it opens in). Nothing is opened yet. Not found if the workspace doesn't list it. |
    | `.project()` | | the `Project`, opened: its task store, version control and reviews |

    The arguments keep the names `workspace` and `project` because Tauri uses an argument's name as its key over IPC (`{workspace, project}`). Renaming them to `workspace_id` and `project_id` would change the bindings and every page call, to `workspaceId` and `projectId`.

    Two ways to make it read clearly, without changing that:
    1. **Name the lookups for what they do:** `Workspaces::find(&WorkspaceId)`, `Workspace::find_member(&ProjectId)` and `Member::open()`, so the line reads `state.workspaces.find(&workspace)?.find_member(&project)?.open()?`. This touches every caller (the REST routes, the CLI and the app).
    2. **Rename the arguments to `workspace_id` and `project_id`,** with `#[tauri::command(rename_all = "snake_case")]`. The page then sends `workspace_id` and `project_id`, so `ipc.ts` and its tests change too.

    I'd do 1. Which do you want? (Or both.)
    - **Hakan Serce** · 2026-12-11T00:22:36Z · c19
      no need
      - **claude:04883633** · 2026-12-11T00:22:40Z · c20
        Understood: the code stays as it is.
