## crates/atm-lib/src/project.rs:24 · round 1 · t1
> pub type GivenReviews = Arc<std::sync::Mutex<dyn atm_review::ReviewStore + Send>>;

- [x] **Hakan Serce** · 2026-12-10T16:10:43Z · c1
  GivenReviews: bad name
  - **claude:04883633** · 2026-12-10T16:28:32Z · c4
    Gone: no alias. The review store’s own type is spelled out where it is held or passed (`Arc<Mutex<dyn ReviewStore + Send>>`), in f0c5514.

## crates/atm-lib/src/project.rs:75 · round 1 · t2
>     pub(crate) fn given_runtime(&self) -> Option<&AtmRuntime> {

- [x] **Hakan Serce** · 2026-12-10T16:11:04Z · c2
  given_  bad name
  - **claude:04883633** · 2026-12-10T16:28:32Z · c5
    Renamed in f0c5514: `given_runtime` is `runtime()`, `given_reviews` is `review_store()`. No `given_` names are left in the code.

## crates/atm-lib/src/project.rs:38-42 · round 1 · t3
>     /// The version control it was given, over the one its settings name
>     vcs: Option<Vcs>,
>     /// The review store it was given, over the folder under its task folder
>     reviews: Option<GivenReviews>,
>     /// Where it was opened from, and its configuration: none for a store given directly.

- [x] **Hakan Serce** · 2026-12-10T16:12:55Z · c3
  comments are confusing, it makes it appear that we have a default and than "givens" override them.
  - **claude:04883633** · 2026-12-10T16:28:32Z · c6
    Agreed. The comments describe the code as it is: the version control and reviews do fall back to the folder’s unless a part is given. That design is what is wrong, so it is ATM-929, as decided in our conversation: every project is made of its parts (task store, version control, review store), built from a key=value `ProjectConfig` by its scheme, with a narrow `ProjectRuntime` trait for the clock, environment and state folder. There will be no folder, fallback or override in `Project`, so these comments go with it. Keeping opened projects in the runtime is ATM-930.

## crates/atm-common/src/task/editing.rs:261 · round 2 · t4
>     pub fn set_sprint(&mut self, sprint: Option<&str>, at: &str) -> bool {

- [x] **Hakan Serce** · 2026-12-10T16:53:02Z · c7
  str -> SprintId, second one -> ?
  - **claude:04883633** · 2026-12-10T17:01:13Z · c12
    Yes: the sprint is a `SprintId`, and `at` a stored time (the task file’s ISO 8601 UTC time, one type for every `at`/`*_at`). In ATM-932 with the rest of the task’s fields (see the reply on the lines below).

## crates/atm-common/src/task/editing.rs:262-297 · round 2 · t5
>         if self.get("sprint").and_then(Value::as_str) == sprint
>             && (sprint.is_some() || self.get("sprint").is_none_or(Value::is_null))
>         {
>             return false;
>         }
>         let history = self.entry("sprint_history").or_insert_with(|| json!([]));
>         if !history.is_array() {
>             *history = json!([]);
>         }
>         if let Value::Array(entries) = history {
>             for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
>                 if !entry.contains_key("to") {
>                     entry.insert("to".into(), json!(at));
>                 }
>             }
>         }
>         match sprint {
>             None => {
>                 self.shift_remove("sprint");
>             }
>             Some(sprint) => {
>                 self.insert("sprint".into(), json!(sprint));
>                 if let Some(Value::Array(entries)) = self.get_mut("sprint_history") {
>                     entries.push(json!({"sprint": sprint, "from": at}));
>                 }
>             }
>         }
>         if self
>             .get("sprint_history")
>             .and_then(Value::as_array)
>             .is_some_and(Vec::is_empty)
>         {
>             self.shift_remove("sprint_history");
>         }
>         true
>     }

- [x] **Hakan Serce** · 2026-12-10T16:53:02Z · c8
  why are we json processing here, instead of actually using fields? json should be just the to_json/from_json/serde methods, shouldn't appear anywhere else in the code
  - **claude:04883633** · 2026-12-10T17:01:14Z · c13
    Because `Task` is, on purpose so far, the JSON object the task file stores (`fields: Map<String, Value>`), read and written by key: a task read and written again comes back unchanged (field order, fields a newer atm or another tool wrote), and a wrongly typed field reads as absent for `atm doctor` to name. You’re right that this belongs in serde, not in every method. That’s a change to the whole task model, so it’s its own task: ATM-932. `Task` becomes typed fields with serde only; the unknown fields are kept in a flattened map in their place, and a wrongly typed field is still read as absent and written back unchanged, by a tolerant per-field deserializer. The task file must still round-trip byte for byte (the CLI suite’s scenarios, the merge driver). The record, sprints, releases and components hold JSON the same way; ATM-932 lists them, and I’ll ask you there whether they go with it or after it.

## crates/atm-common/src/task/notes.rs:51-59 · round 2 · t6
> pub fn check_note(text: &str) -> Result<&str> {
>     let n = text.chars().count();
>     if n > MAX_NOTE {
>         return Err(Error::Invalid(format!(
>             "a note is at most {MAX_NOTE} characters (this one has {n}); put longer text in a file in the repository and mention it in the note"
>         )));
>     }
>     Ok(text)
> }

- [x] **Hakan Serce** · 2026-12-10T16:53:02Z · c9
  can we introduce a Note type? This could be the TryFrom implementation from string to Note then?
  - **claude:04883633** · 2026-12-10T17:01:14Z · c14
    Yes: a `Note` whose `TryFrom<&str>`/`TryFrom<String>` refuses one over `MAX_NOTE` characters, with its kind, time and author; `check_note` goes. ATM-932.

## crates/atm-common/src/task/notes.rs:62 · round 2 · t7
> fn answer_note(questions: &[String], answers: &[String]) -> String {

- [x] **Hakan Serce** · 2026-12-10T16:53:02Z · c10
  Introduce Question and Answer types
  - **claude:04883633** · 2026-12-10T17:01:14Z · c15
    Yes: `Question` and `Answer`, the answer note made of their pairs. ATM-932.

## crates/atm-common/src/task/notes.rs:99-104 · round 2 · t8
>     pub fn add_answers(
>         &mut self,
>         questions: &[String],
>         answers: &[String],
>         by: Option<&Actor>,
>         at: &str,

- [x] **Hakan Serce** · 2026-12-10T16:53:02Z · c11
  strong typing Question, Answer, at -> Instant?
  - **claude:04883633** · 2026-12-10T17:01:15Z · c16
    `Question` and `Answer` as above. For `at`: a typed time, but not `std::time::Instant`. An `Instant` is only a monotonic reading inside one process: it can’t be written to the task file or compared with another process’s. It will be the stored time type, which ATM-932 adds for every time in a task. ATM-932.
