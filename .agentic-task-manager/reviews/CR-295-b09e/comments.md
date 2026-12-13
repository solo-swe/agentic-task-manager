## crates/atm-lib/src/waiting.rs:122 · round 1 · old side · t1
>                 questions: task.questions().map(String::from).collect(),

- [x] **Hakan Serce** · 2026-12-10T19:51:40Z · c1
  why do we convert to strings?
  - **claude:04883633** · 2026-12-10T19:51:50Z · c2
    No good reason: it is left over from when the questions were JSON texts. `Question` serializes as its text, so `WaitState.questions` can be a `Vec<Question>` and the served JSON stays the same. The same function has a second case below it: `ReviewLink` copies `id` and `ref` out of the task's `CodeReviewLink` into strings. It should hold the `CodeReviewLink` itself (flattened, with the `status` beside it). I will do both in the next round, once the CR-294 round now in progress has landed, because it touches the same types.

## crates/atm-lib/src/state.rs:189-194 · round 1 · t2
> struct CommandTexts {
>     note: Option<NoteText>,
>     reason: Option<NoteText>,
>     questions: Vec<Question>,
>     answers: Vec<Answer>,
> }

- [x] **Hakan Serce** · 2026-12-10T19:53:21Z · c3
  not sure if it is a good api design with putting all of these together. show me the usecases and tell me whre it makese sense and where it doesn't
  - **claude:04883633** · 2026-12-10T19:53:47Z · c4
    You're right to question it. `CommandTexts` is the typed half of `Options`, and `Options` is one bag of every option of all 13 status commands, as text. Here is what each command takes:

    | command | what it takes |
    |---|---|
    | start | nothing (`--status` only) |
    | review | a note (a review note) |
    | done | a note (outcome, or review for batch), a commit |
    | fail | a reason (a failure note; default "verification failed") |
    | release, drop | a note (handoff) |
    | approve | a note ("Approved: …") |
    | request-changes, reject | a reason, **required** (rejection note) |
    | block | who it waits on, **required** (user or agent); questions; a reason; at least one question or a reason |
    | unblock | answers (paired with the task's questions); a note (handoff) |
    | reopen | a reason ("Reopened: …") |
    | skip | a resolution (wont_do, obsolete, duplicate), a duplicate-of only with duplicate, a reason ("Skipped: …") |

    `--status` applies to every command whose target kind has several statuses.

    **Where grouping them makes sense:** the note and the reason. Each is one note text, most commands take one of them, and the note kind depends on the command. A `NoteText` checked once where it comes in fits.

    **Where it doesn't:** everything else belongs to one command each. Questions and `--on` are block's, answers are unblock's, the resolution and duplicate-of are skip's, and the commit is done's. In one bag, each command's requirements become runtime checks:
    - a reason for reject and request-changes;
    - `--on` for block, and a question or a reason for block;
    - duplicate-of only with duplicate.

    Each of these has to be checked, tested, and kept in step with the code that reads it. A command given an option it doesn't use (`--question` on done) is silently ignored. `CommandTexts` makes this worse: it copies half the bag a second time.

    **Proposal:** the command carries its own typed arguments, an enum the front ends build from their options:

    ```rust
    pub enum StatusChange {
        Start,
        Review { note: Option<NoteText> },
        Done { note: Option<NoteText>, commit: Option<CommitId> },
        Fail { reason: Option<NoteText> },
        Release { handoff: Option<NoteText> },
        Approve { note: Option<NoteText> },
        RequestChanges { reason: NoteText },   // required by its type
        Reject { reason: NoteText },
        Drop { handoff: Option<NoteText> },
        Block { on: BlockedOn, wait: BlockReason },  // BlockedOn: User | Agent; BlockReason: questions and/or a reason, never neither
        Unblock { answers: Vec<Answer>, handoff: Option<NoteText> },
        Reopen { reason: Option<NoteText> },
        Skip { resolution: SkipResolution, reason: Option<NoteText> },  // SkipResolution::Duplicate(of: TaskKey) carries its task
    }
    ```

    - The `--status` choice stays a separate argument.
    - `Command` (sources, destination, name) becomes `StatusChange::command()`, so the guards and the transition table don't change.
    - `Options`, `CommandTexts`, `check_arguments` and `check_resolution` go away. Everything they check is either a type or a parse error in the front end that builds the change.

    **The trade-off: the order of errors.** Today atm checks the task's state and guards before the options, matching the Python atm. Take "can't approve T-1: it is todo" with a 600-character `--note`: the state error comes first today. Parsed in the front end, the note error would come first.

    I'd accept that: a malformed option is a usage error, which CLIs usually report before anything else. The CLI suite will show where a scenario depends on the old order, and I'll update those scenarios.

    Shall I go with this for ATM-932's next round, or as a task of its own?
    - **Hakan Serce** · 2026-12-10T19:56:53Z · c9
      good
      - **claude:04883633** · 2026-12-10T19:56:58Z · c10
        Thanks. I will make `StatusChange` part of ATM-932's next round, with c1 and c5, after the CR-294 round lands. The CLI suite scenarios that depend on the old order of errors will be updated in the same round.
      - **Hakan Serce** · 2026-12-10T19:57:04Z · c11
        next round

## crates/atm-lib/src/edit.rs:108-120 · round 1 · t3
> /// An entry that isn't a text: a task's lists hold texts.
> fn texts(values: Vec<Value>, key: &str) -> Result<Vec<String>> {
>     values
>         .into_iter()
>         .map(|value| match value {
>             Value::String(text) => Ok(text),
>             other => Err(Error::Invalid(format!(
>                 "{key} {}: expected a text",
>                 py_repr(&other)
>             ))),
>         })
>         .collect()
> }

- [x] **Hakan Serce** · 2026-12-10T19:53:55Z · c5
  can we get rid of Value please
  - **claude:04883633** · 2026-12-10T19:54:14Z · c6
    Yes. Here is why `Value` is there.

    `atm task add` takes tasks in two forms:
    - one task, from flags;
    - many tasks, from a JSON file (`--from-file`), which agents write.

    Both become `NewTaskFields = Map<String, Value>`, a type alias over raw JSON. `new_task` then checks each field by key: name and type present, type, priority and review from the vocabulary, labels against the label rule, lists of texts, sprint open, release known, components or "auto". The JSON reaches deep into atm-lib.

    Proposal:
    - `NewTask`, a struct of typed fields that `add_new_tasks` takes:
      - `name`, `task_type`, `priority` (optional), `description`, `labels`, `requirements`, `use_cases`, `files`;
      - `dependencies` and `related`: a `TaskReference` each, being a task of the file, another project's, or a placeholder of the batch;
      - `sprint: Option<SprintId>`, `release: Option<ReleaseId>`;
      - `components`: auto, or a list of component IDs;
      - `review`, `with`.
    - The CLI builds it from flags. The file's entries are read into it with serde: a `#[derive(Deserialize)]` struct, where the one place JSON is turned into the type is its deserializer.
    - The alias goes, and so do `texts`, `check_labels(&[Value])`, `open_sprint(&Value)`, `check_with` and `check_review(&Value)`. They become checks of the typed values against the project: type, priority, review, sprint open, release known.

    One cost: the refusals of a malformed file entry. Today they read, for example, `files 5: expected a text` or `unknown type 'x'; use one of …`, with the value shown as Python would. Vocabulary refusals don't change, since they are checks against the project. Shape refusals (a number where a text belongs) would come from serde. I'd give the deserializer its own messages for the ones the CLI suite checks, so the output stays the same.

    I'll do it in ATM-932's next round, after the CR-294 round in progress.

## crates/atm-common/src/stored.rs:1 · round 1 · t4
> //! How atm-common's records are read from and written to their files with serde (ATM-931, ATM-935): each field typed,

- [x] **Hakan Serce** · 2026-12-10T19:55:56Z · c7
  why is the file still called stored?
  - **claude:04883633** · 2026-12-10T19:56:01Z · c8
    Because this review is of d69c288, the ATM-932 commit. It was written before the CR-294 round agreed the rename (c9 there: `stored` → `json_record`, `StoredLayout` → `Layout`, `stored_record!` → `json_record!`). That round is being made now and renames it across the code, `Task` included. CR-295's next round will show the file under its new name.
