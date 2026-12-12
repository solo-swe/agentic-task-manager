## crates/atm-lib/src/check/malformed.rs:14-46 · round 1 · t1
> /// A task's fields the raw checks name when they aren't what they should be (`task`, `resolution`).
> const TASK_FIELDS_CHECKED: [&str; 16] = [
>     "id",
>     "name",
>     "type",
>     "status",
>     "priority",
>     "dependencies",
>     "files",
>     "labels",
>     "requirements",
>     "use_cases",
>     "sprint",
>     "release",
>     "sprint_history",
>     "resolution",
>     "duplicate_of",
>     "related",
> ];
>
> /// The settings the vocabulary's check names when they aren't what they should be.
> const SETTINGS_CHECKED: [&str; 10] = [
>     "statuses",
>     "types",
>     "priorities",
>     "default_priority",
>     "workflow",
>     "sprints",
>     "releases",
>     "components",
>     "sprint_names",
>     "review",
> ];

- [x] **Hakan Serce** · 2026-12-10T21:37:35Z · c1
  Do we really need this any more, now that we have typed classes. Can we just use them and rely on serde parse errors?
  - **claude:04883633** · 2026-12-10T21:37:55Z · c2
    The two lists exist only because doctor now has two routes to the same problem. The old raw checks read the task file as JSON and already name some wrongly typed fields (a task's `status` that is a number, a `meta.statuses` that isn't a list). The new typed report names every field a record couldn't read. Without the lists, those fields would be named twice. So the lists cost us something, and they are hand-kept, which is what ATM-936 set out to avoid.

    **Why not plain serde parse errors.** The records are read leniently on purpose. You decided this earlier: a wrongly typed value reads as missing, atm keeps working, and doctor names it. A strict parse stops at the first bad field of a record and gives one error for it. Lenient reading keeps every bad field in the layout, so doctor can name all of them. Switching to strict parse errors would mean either:
    - atm refusing a whole task or settings file over one bad field, or
    - doctor doing a second, strict read just to get serde's message, which still stops at the first field.

    **What I'd do: one route.** The typed report is the only place a wrongly typed field is named. The raw checks keep only what types can't say:
    - a status or type that isn't one of the project's;
    - a dependency that names no task;
    - a sprint or release that doesn't exist;
    - a duplicate that isn't one.

    Then `TASK_FIELDS_CHECKED` and `SETTINGS_CHECKED` go. Doctor also gets simpler: it reads each record typed, once, and checks meaning on the typed values instead of on JSON.

    The cost: the wording of the "wrong type" messages becomes the typed report's (`T-1: 'status' holds 5, which atm can't read …`), not the old raw ones. A few CLI scenarios would be updated for that.

    Shall I go that way?
    - **Hakan Serce** · 2026-12-10T21:38:35Z · c3
      go
      - **claude:04883633** · 2026-12-10T21:38:43Z · c4
        Going ahead with one route:
        - the typed report names every wrongly typed field;
        - the raw checks keep only meaning: a value that isn't one of the project's, a reference to nothing;
        - both lists go.

        It starts once the CR-297 round in progress lands, since both change the vocabulary checks.
      - **claude:04883633** · 2026-12-10T22:01:21Z · c5
        Round 2 makes doctor take one route.

        **Wrongly typed fields: named only by the typed report.**
        - `TASK_FIELDS_CHECKED` and `SETTINGS_CHECKED` are gone.
        - The raw type checks are removed:
          - a list of the wrong type
          - a non-list `related`
          - a non-text sprint, release, priority, resolution or `duplicate_of`
          - a non-object entry in the task list
          - a sprint's release that isn't a release ID

        **Meaning checks: kept, now on the typed records, messages unchanged.**
        - unknown status, type and priority
        - missing ID, name, type or status
        - duplicate IDs
        - unknown sprint or release
        - a dependency on nothing
        - the resolution rules
        - a closed sprint
        - cycles
        - every vocabulary rule

        **Severity.** A field atm can't read is a warning: atm works on without it. It stays an error in two cases:
        - a task's required field (`id`, `name`, `type`, `status`);
        - a setting the vocabulary can't use, where atm refuses the project.

        That makes some old errors warnings now: a task's list, sprint or release of the wrong type, a non-list `related`, and a non-object entry in the task list. Say if any of these should stay an error.

        **The vocabulary.**
        - atm's own read is unchanged: same refusals, same order.
        - Doctor uses `Vocabulary::of_info_lenient`, which shares the strict read's code path. It reads what it can't read as absent and lists it (`MalformedSetting`), so each problem is said once.

        **Output.**
        - Two scenarios in `sprints.json` take the new wording: `'state' holds 'finished'`, `'due' holds 'next week'`. Both still exit 1.
        - An empty resolution or `duplicate_of` now counts as none.

        **Out of scope.** The reviews' own doctor still reads the raw document.

        Commit c52bfb3. If atm keeps the range whole, the round also shows f7639af (CR-297); only c52bfb3 belongs here.
        - **claude:04883633** · 2026-12-10T22:06:13Z · c6
          The rule doctor follows from round 3 on, as you set it:
          1. A required field can't be missing or empty: error.
          2. An optional field may be missing or empty: fine.
          3. No field may hold a value of an unexpected type: error, required or optional.

          Every line the typed report gives becomes an error. That covers the task list's entries, the settings, sprints, releases, components, archived tasks, the inbox, the coordination record and the workspace entries. Required fields are checked for empty as well as missing, so a `name` of `""` is an error.

          atm itself still reads a wrongly typed value as missing and keeps working. Only doctor's judgment of the file changes. Coming in round 3.
          - **claude:04883633** · 2026-12-10T22:15:19Z · c7
            Round 3 makes doctor follow your three rules.

            **Rule 3: wrongly typed values.** Every field atm can't read is an error, in every record doctor reads. Doctor exits 1 on one.

            **Rule 1: required fields.** A missing, `null` or `""` required field is an error. The new checks are in `check/required.rs`.
            - **Task**, working and archived: `id`, `name`, `type` and `status`. The message is now `needs a 'name' (a non-empty string)`, like the ID's. A task with no ID now gets its name, type and status checked too.
            - **Inbox item:** `text`. Its ID and state were already refused by the inbox read.
            - **Coordination record:** a decision's `command`. Without one, the decision decides nothing and stays forever. A claim, completion or wait needs only its task, which keys it. A claim without an agent is allowed by design, and one without a lease counts as expired.
            - **Sprints, releases, components and vocabulary entries:** their IDs are already enforced by the vocabulary's read.
            - **Workspace entry:** `path` is already required by its read.

            **Rule 2: optional fields.** An optional field that is empty is no longer named. Two cases change:
            - an empty status or type no longer also gets the "not one of the project's" message, since an empty required field is rule 1's error;
            - an empty priority, for which atm uses the default, no longer gets a warning.

            **Left as is:**
            - A label `""` inside `labels` still gets the label-character warning. It is an empty element, not an empty field.
            - The reviews' own doctor warns about a code-review link with no `id`. That is out of this round's scope.

            **Scenarios updated:**
            - `edit.json`: `T-2: 'phase' holds 'zero'` is now an error.
            - `archive.json`: its archived tasks gained the name and type they lacked.

            **Checks:** clippy is clean, 2332 tests pass, the repository checks pass (838), and the CLI suite has 0 failures.

            **Range:** c52bfb3..HEAD, this round's commit only.
