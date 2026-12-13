## crates/atm-common/src/coordination/entry.rs:12-14 · round 1 · t1
> macro_rules! stored_entry {
>     ($entry:ident) => {
>         stored_record!($entry, Serialize);

- [x] **Hakan Serce** · 2026-12-10T19:19:20Z · c1
  what does this create? why don't we just have a clean CoordinationEntry struct here?
  - **claude:04883633** · 2026-12-10T19:19:45Z · c2
    It gives each entry a second layer on top of `stored_record!`: a `from_value(&Value)` (an entry that is not an object reads as empty) and a `to_value()`. The `new` constructors also build a `json!` object and read it back, so the entries handle JSON outside serde. Neither is needed: the coordination record already reads its entries with serde, and an entry that is not an object is handled there. I will remove the macro: each of `Claim`, `Completion`, `WaitingEntry` and `Resolution` becomes a plain struct with `stored_record!` only, and `new` builds the struct from its fields. The nulls `new` writes for missing fields stay, by serializing `None` as null; a file that lacked the field still round-trips through the layout. Callers and tests read with serde or build with `new`. I will do this once the ATM-932 agent has finished: it is editing `task/writing/tests.rs`, which also uses these entries.

## crates/atm-common/src/inbox/item.rs:47 · round 1 · t2
>     pub fn to_value(&self) -> Value {

- [x] **Hakan Serce** · 2026-12-10T19:20:17Z · c3
  do we still need Value with typed structs in place now? Can we get rid of Value completely, what does it give us?
  - **claude:04883633** · 2026-12-10T19:20:33Z · c4
    Not outside serde. Today `Value` still does three jobs in these records:
    (1) Unknown and malformed fields, kept so they are written back. That is `StoredLayout`'s `Map`. It has to stay a `Value`, because by definition it has no type, but it stays private to `stored.rs`.
    (2) The `to_value`/`from_value` pairs (`InboxReply::to_value`, `InboxItem`, the coordination entries, `Release::stored`, …), used by callers to print or to build. They give us nothing over `Serialize`/`Deserialize`. `print_json` takes a `&Value` today; it can take any `impl Serialize`.
    (3) Checks on the raw value before the typed read (`Inbox`, the vocabulary's `checked(...)` naming the list it refuses). Those can read into the typed records and report what the read refused.
    For this round I will remove (2) from every record ATM-935 typed, make `print_json` generic over `Serialize`, and move (3) onto the typed reads. `Value` would then appear only in `stored.rs`, plus `meta`, which ATM-934 types. Same timing as c1: once the ATM-932 agent is out of atm-common.

## crates/atm-common/src/stored.rs:85 · round 1 · t3
> pub(crate) struct StoredLayout {

- [x] **Hakan Serce** · 2026-12-10T19:22:02Z · c5
  why StoredLayout and not just layout?
  - **claude:04883633** · 2026-12-10T19:22:08Z · c6
    No good reason: the module already says "stored", so `stored::Layout` says the same thing without the repetition. No other `Layout` is in scope in atm-common. I will rename it in the same round as c1 and c3.
    - **Hakan Serce** · 2026-12-10T19:25:01Z · c9
      can we follow the guide and not use names like stored, Stored. Just say what it actually is
      - **claude:04883633** · 2026-12-10T19:25:18Z · c10
        Agreed: "stored" is a participle naming what happened to the data, not what it is. What the module actually is: how a record is read from, and written back to, its JSON object in a file. Renames:
        - module `stored` → `json_record`;
        - `StoredLayout` → `Layout` (`json_record::Layout`: the object's key order and the fields the typed ones don't hold);
        - `stored_record!` → `json_record!`;
        - `stored_entry!` goes (c1);
        - `to_stored`/`of_stored` go with the `Value` pairs (c3): records are read and written through serde only.
        Prose and test names that say "stored" describe the file and stay. `stored_meta` (ATM-924's) goes with ATM-934, when `meta` becomes `ProjectInfo`.
      - **claude:04883633** · 2026-12-10T20:17:31Z · c11
        Done in 79cd278 (round 2), with c1, c3, c5 and c7:
        - `json_record` / `Layout` / `json_record!`; no `to_stored`/`of_stored`/`to_value`/`from_value` on the records, and `print_json` takes any `Serialize`;
        - the coordination entries are plain structs;
        - `Date`, `FieldChange` and the typed `SprintEdit`/`ReleaseEdit`/`ComponentEdit` replace `apply_fields` and the field enums.
        `Value` is left only in the json_record module, the project settings (ATM-934), the doctor's raw task check, the merge driver and the server's whoami parsing; the handoff lists each with its reason.
        Output changes: a malformed date is reported before other errors; a sprint `--release` that is not a valid ID gets the ID message.
        atm kept round 2's range whole, so it also shows f917946 (CR-293) and d69c288 (CR-295); only 79cd278 belongs to this round.

## crates/atm-lib/src/sprints.rs:114-122 · round 1 · t4
> /// `goal`, `release` and `due` on a sprint (`None` leaves one as it is); an empty value removes the field; a release
> /// must be one of `meta.releases` (SR-2.2). Returns the names changed.
> fn apply_fields(
>     sprint: &mut Sprint,
>     vocab: &Vocabulary,
>     goal: Option<&str>,
>     release: Option<&str>,
>     due: Option<&str>,
> ) -> Result<Vec<String>> {

- [x] **Hakan Serce** · 2026-12-10T19:23:25Z · c7
  what is this? now that we have typed abstractions, can we please get rid of this?
  - **claude:04883633** · 2026-12-10T19:23:46Z · c8
    It applies `atm sprint add/edit`'s `--goal`, `--release` and `--due` options, each still the option's text. It loops over a `SprintField` enum so that one stringly `set(field, &str)` handles all three. It checks the due date through `is_date(&json!(due))` and reports the changed fields by name. The typed records stopped at the edge. The plan:
    - a `Date` type in atm-common (`YYYY-MM-DD`, parsed once, serde as text), for a sprint's `due` and a release's `target`; `is_date` goes;
    - `Sprint` gets typed setters: `set_goal(Option<String>)`, `set_release(Option<ReleaseId>)`, `set_due(Option<Date>)`, each saying whether it changed; `SprintField` and the `set`/`unset` pair go;
    - a `SprintEdit` (each field `Keep`, `Set(T)` or `Remove`), built by the CLI and app from their options, where `--release`/`--due` are parsed and an empty value means remove. `add_sprint`/`edit_sprint` take it and `apply_fields` goes: they check the release is one of the project's and call the setters.
    The same for `Release` (`target: Date`) and `Component` where they take field-and-text pairs. In this round, with c1, c3 and c5.
