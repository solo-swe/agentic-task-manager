use atm_common::{
    Collaborator, ComponentId, FieldChange, Label, PriorityId, ProjectPath, ReleaseId, ReviewMode,
    SprintId, TaskId, TaskReference, TypeId,
};
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

mod by_name;

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

fn fields(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(fields) => fields,
        other => panic!("not an object: {other}"),
    }
}

fn entry(v: Value) -> NewTask {
    serde_json::from_value(v).expect("an entry")
}

fn unreadable(v: Value) -> String {
    serde_json::from_value::<NewTask>(v)
        .expect_err("unreadable")
        .to_string()
}

fn list(tasks: Value) -> Vec<Task> {
    match tasks {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    }
}

fn project(tasks: Value, meta: Value) -> Project {
    project_with_archive(tasks, json!([]), meta)
}

fn project_with_archive(tasks: Value, archive: Value, meta: Value) -> Project {
    MemoryRuntime::of(MemoryStore::new(list(tasks), list(archive), &fields(meta)).unwrap())
        .open("p1")
        .with_actor(Some("claude:a".into()))
}

fn document(p: &Project) -> Value {
    serde_json::to_value(crate::test_reads::whole_record(p)).unwrap()
}

fn feature(extra: Value) -> NewTask {
    let mut given = fields(json!({"name": "a", "type": "feature"}));
    given.extend(fields(extra));
    entry(Value::Object(given))
}

fn refused<T: std::fmt::Debug>(
    p: &mut Project,
    change: impl FnOnce(&mut Project) -> Result<T>,
) -> String {
    let before = document(p);
    let error = change(p).unwrap_err();
    assert_eq!(document(p), before, "a refusal changes nothing");
    error.to_string()
}

fn edit_of(f: impl FnOnce(&mut TaskEdit)) -> TaskEdit {
    let mut e = TaskEdit::default();
    f(&mut e);
    e
}

fn inbox(actor: &str) -> Project {
    project(
        json!([{"id": "T-1", "name": "An item", "status": "created", "collection": "inbox"}]),
        json!({}),
    )
    .on_collection(atm_common::Collection::Inbox)
    .unwrap()
    .with_actor(Some(actor.into()))
}

#[test]
fn the_inbox_is_added_to_and_edited_by_a_person_only_and_without_what_it_lacks() {
    assert_eq!(
        refused(&mut inbox("claude:a"), |p| add_new_tasks(
            p,
            &[entry(json!({"name": "b"}))]
        )),
        "only a person may add a task in the inbox"
    );
    assert_eq!(
        refused(&mut inbox("claude:a"), |p| edit_existing_task(
            p,
            &tid("T-1"),
            &edit_of(|e| e.name = Some("c".into()))
        )),
        "only a person may edit a task in the inbox"
    );
    let mut person = inbox("Hakan Serce");
    for (given, refusal) in [
        (
            json!({"name": "b", "type": "feature"}),
            "the inbox has no types or priorities",
        ),
        (
            json!({"name": "b", "priority": "P1"}),
            "the inbox has no types or priorities",
        ),
        (
            json!({"name": "b", "sprint": "A"}),
            "the inbox has no sprints or releases",
        ),
        (
            json!({"name": "b", "review": "none"}),
            "the inbox has no code reviews",
        ),
    ] {
        assert_eq!(
            refused(&mut person, |p| add_new_tasks(p, &[entry(given.clone())])),
            refusal,
            "{given}"
        );
    }
    let added = add_new_tasks(&mut person, &[entry(json!({"name": "b"}))]).unwrap();
    let item = &added.tasks[0];
    assert_eq!(item.task_type(), None);
    assert_eq!(
        item.status().map(atm_common::StatusId::as_str),
        Some("created")
    );
    assert_eq!(
        refused(&mut person, |p| edit_existing_task(
            p,
            &tid("T-1"),
            &edit_of(|e| e.type_ = Some(TypeId::parse("feature").unwrap()))
        )),
        "the inbox has no types or priorities"
    );
    let edited = edit_existing_task(
        &mut person,
        &tid("T-1"),
        &edit_of(|e| e.name = Some("c".into())),
    )
    .unwrap();
    assert_eq!(edited.changed, ["name"]);
}

#[test]
fn a_cycle_is_found_whatever_its_length_and_only_when_there_is_one() {
    let t = |id: &str, deps: Value| task(json!({"id": id, "dependencies": deps}));
    let cases: [(Vec<Task>, Option<Vec<&str>>); 5] = [
        (Vec::new(), None),
        (vec![t("A", json!(["A"]))], Some(vec!["A", "A"])),
        (
            vec![
                t("A", json!(["B"])),
                t("B", json!(["C"])),
                t("C", json!([])),
            ],
            None,
        ),
        (vec![t("A", json!(["Z"]))], None),
        (
            vec![
                t("A", json!(["B"])),
                t("B", json!(["C"])),
                t("C", json!(["B"])),
            ],
            Some(vec!["B", "C", "B"]),
        ),
    ];
    for (tasks, expected) in cases {
        let refs: Vec<&Task> = tasks.iter().collect();
        assert_eq!(
            find_cycle(&refs).map(|c| c.iter().map(|id| id.as_str()).collect::<Vec<_>>()),
            expected
        );
    }
    let n = 20_000;
    let mut chain: Vec<Task> = (0..n)
        .map(|i| t(&format!("T-{i}"), json!([format!("T-{}", i + 1)])))
        .collect();
    let refs: Vec<&Task> = chain.iter().collect();
    assert_eq!(find_cycle(&refs), None);
    chain.push(t(&format!("T-{n}"), json!(["T-0"])));
    let refs: Vec<&Task> = chain.iter().collect();
    assert_eq!(find_cycle(&refs).map(|c| c.len()), Some(n + 2));
}

#[test]
fn a_new_task_needs_a_name_and_a_type_that_arent_empty() {
    for entry in [
        json!({"type": "feature"}),
        json!({"name": "", "type": "feature"}),
        json!({"name": null, "type": "feature"}),
    ] {
        let mut p = project(json!([]), json!({}));
        assert_eq!(
            refused(&mut p, |p| add_new_tasks(p, &[self::entry(entry.clone())])),
            "a new task needs a name",
            "{entry}"
        );
    }
    let mut p = project(json!([]), json!({}));
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[entry(json!({"name": "a", "type": ""}))]
        )),
        "a new task needs a type"
    );
}

#[test]
fn a_new_tasks_optional_fields_are_kept_only_when_given() {
    let mut p = project(json!([]), json!({"releases": [{"id": "R"}]}));
    let added = add_new_tasks(
        &mut p,
        &[
            feature(json!({"priority": null, "description": null, "labels": []})),
            feature(json!({
                "priority": "P0", "release": "R", "review": "batch", "with": "user", "labels": ["ui"]
            })),
        ],
    )
    .unwrap();
    let plain = &json!(added.tasks[0]);
    assert_eq!(plain["description"], json!(""));
    for absent in [
        "priority",
        "labels",
        "release",
        "review",
        "with",
        "components",
        "sprint",
    ] {
        assert!(plain.get(absent).is_none(), "{absent}");
    }
    let full = &json!(added.tasks[1]);
    assert_eq!(
        (
            full["priority"].clone(),
            full["release"].clone(),
            full["review"].clone(),
            full["with"].clone(),
            full["labels"].clone()
        ),
        (
            json!("P0"),
            json!("R"),
            json!("batch"),
            json!("user"),
            json!(["ui"])
        )
    );
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"release": "Q"}))]
        )),
        "no release 'Q'; the releases: R"
    );
}

#[test]
fn an_entrys_field_of_the_wrong_type_is_refused_as_it_is_read() {
    for (field, given, message) in [
        ("files", json!(["a.rs", 5]), "files 5: expected a text"),
        (
            "requirements",
            json!([null]),
            "requirements null: expected a text",
        ),
        (
            "use_cases",
            json!([["UC-1"]]),
            r#"use_cases ["UC-1"]: expected a text"#,
        ),
        ("labels", json!([true]), "labels true: expected a text"),
        ("files", json!(5), "files 5: expected a list"),
        ("files", json!("a.rs"), "files 'a.rs': expected a list"),
        (
            "related",
            json!({"a": 1}),
            r#"related {"a":1}: expected a list"#,
        ),
        ("dependencies", json!(5), "dependencies 5: expected a list"),
        ("name", json!(5), "name 5: expected a text"),
        (
            "type",
            json!(["feature"]),
            r#"type ["feature"]: expected a text"#,
        ),
        ("priority", json!(0), "priority 0: expected a text"),
        (
            "description",
            json!(false),
            "description false: expected a text",
        ),
        ("review", json!(1), "review 1: expected a text"),
        ("with", json!(1), "with 1: expected a text"),
        ("sprint", json!(1), "sprint 1: expected a text"),
        ("release", json!([]), "release []: expected a text"),
        ("components", json!(5), "components 5: expected a list"),
        ("components", json!([5]), "components 5: expected a text"),
    ] {
        assert_eq!(
            unreadable(json!({"name": "a", "type": "feature", field: given})),
            message,
            "{field}"
        );
    }
    for (field, given) in [
        ("sprint", " a b"),
        ("release", "a b"),
        ("components", "a b"),
    ] {
        let given = if field == "components" {
            json!([given])
        } else {
            json!(given)
        };
        let message = unreadable(json!({"name": "a", "type": "feature", field: given}));
        assert!(message.contains("a b'"), "{field}: {message}");
    }
}

#[test]
fn an_entry_reads_what_it_gives_and_nothing_else() {
    assert_eq!(entry(json!({})), NewTask::default());
    assert_eq!(
        entry(json!({
            "labels": null, "files": [], "dependencies": false, "requirements": "", "sprint": "", "release": null,
            "components": null, "phase": 3
        })),
        NewTask::default()
    );
    let given = entry(json!({
        "id": 1, "name": "a", "type": "feature", "priority": "P1", "description": "d", "labels": ["ui"],
        "requirements": ["R"], "use_cases": ["UC"], "files": ["f"], "dependencies": ["T-1", 2], "related": [null],
        "sprint": "S1", "release": "R1", "components": ["ui"], "review": "batch", "with": "user"
    }));
    assert_eq!(
        given,
        NewTask {
            placeholder: Some(BatchReference::Other("1".into())),
            name: Some("a".into()),
            task_type: Some(TypeId::parse("feature").unwrap()),
            priority: Some(PriorityId::parse("P1").unwrap()),
            description: Some("d".into()),
            labels: vec![label("ui")],
            requirements: vec!["R".into()],
            use_cases: vec!["UC".into()],
            files: vec![ProjectPath::parse("f").unwrap()],
            dependencies: vec![
                BatchReference::Text("T-1".into()),
                BatchReference::Other("2".into())
            ],
            related: vec![BatchReference::Other("null".into())],
            sprint: Some(SprintId::parse("S1").unwrap()),
            release: Some(ReleaseId::parse("R1").unwrap()),
            components: ComponentChoice::Listed(vec![ComponentId::parse("ui").unwrap()]),
            review: Some(ReviewMode::Batch),
            with: Some(Collaborator::User),
        }
    );
    assert_eq!(
        entry(json!({"components": "auto"})).components,
        ComponentChoice::Auto
    );
    assert_eq!(BatchReference::Text("x".into()).as_text(), Some("x"));
    assert_eq!(BatchReference::Other("1".into()).as_text(), None);
    assert_eq!(BatchReference::Other("true".into()).to_string(), "true");
}

#[test]
fn an_entrys_value_that_cant_be_its_fields_is_refused_as_it_is_read() {
    for (field, given, message) in [
        (
            "review",
            json!("sometimes"),
            "review 'sometimes': use one of blocker, async, batch, none",
        ),
        (
            "with",
            json!("bob"),
            "with 'bob': use user (work done together with the user)",
        ),
        (
            "labels",
            json!(["Bad"]),
            "label 'Bad': use lowercase letters, digits, - and _ (at most 32 characters)",
        ),
    ] {
        assert_eq!(
            unreadable(json!({"name": "a", "type": "feature", field: given})),
            message,
            "{field}"
        );
    }
    for (field, given) in [
        ("labels", json!(["UI"])),
        ("files", json!(["/etc/passwd"])),
        ("files", json!(["../out"])),
        ("type", json!("a b")),
        ("priority", json!("a b")),
    ] {
        let message = unreadable(json!({"name": "a", "type": "feature", field: given}));
        assert!(!message.is_empty(), "{field}");
    }
    let none = entry(json!({"review": "", "with": ""}));
    assert_eq!((none.review, none.with), (None, None));
}

fn label(text: &str) -> Label {
    Label::parse(text).unwrap()
}

fn tid(text: &str) -> TaskId {
    TaskId::parse(text).unwrap()
}

fn named(text: &str) -> TaskReference {
    TaskReference::parse(text).unwrap()
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

#[test]
fn a_placeholder_that_isnt_text_names_its_entry() {
    let mut p = project(json!([]), json!({}));
    let added = add_new_tasks(
        &mut p,
        &[
            feature(json!({"id": 1})),
            feature(json!({"dependencies": [1]})),
        ],
    )
    .unwrap();
    assert_eq!(json!(added.tasks[1])["dependencies"], json!(["T-001"]));
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"id": true})), feature(json!({"id": true}))]
        )),
        "placeholder ID true is used twice"
    );
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"dependencies": [2]}))]
        )),
        "T-003 (a) depends on 2, which doesn't exist"
    );
}

#[test]
fn a_new_tasks_fields_are_in_the_tasks_order() {
    let mut p = project(json!([{"id": "T-001"}]), json!({}));
    let added = add_new_tasks(
        &mut p,
        &[feature(
            json!({"files": ["a.rs"], "dependencies": ["T-001"], "related": ["T-001"]}),
        )],
    )
    .unwrap();
    let names: Vec<String> = match json!(added.tasks[0]) {
        Value::Object(fields) => fields.keys().cloned().collect(),
        other => panic!("not a task: {other}"),
    };
    assert_eq!(
        names,
        [
            "id",
            "name",
            "type",
            "status",
            "description",
            "dependencies",
            "requirements",
            "use_cases",
            "files",
            "created_at",
            "updated_at",
            "created_by",
            "updated_by",
            "related"
        ]
    );
    assert_eq!(
        (
            added.tasks[0].dependencies().collect::<Vec<_>>(),
            added.tasks[0].related().collect::<Vec<_>>()
        ),
        (vec![&named("T-001")], vec![&named("T-001")])
    );
}

#[test]
fn a_placeholder_is_used_once() {
    let mut p = project(json!([]), json!({}));
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"id": "x"})), feature(json!({"id": "x"}))]
        )),
        "placeholder ID 'x' is used twice"
    );
}

#[test]
fn a_new_task_may_depend_on_or_relate_to_an_archived_one_but_not_an_unknown_one() {
    let mut p = project_with_archive(
        json!([{"id": "T-002", "status": "todo"}]),
        json!([{"id": "T-001", "status": "done"}]),
        json!({}),
    );
    let added = add_new_tasks(
        &mut p,
        &[feature(
            json!({"dependencies": ["T-001"], "related": ["T-001", "T-002"]}),
        )],
    )
    .unwrap();
    assert_eq!(json!(added.tasks[0])["id"], json!("T-003"));
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"related": ["T-9"]}))]
        )),
        "T-004 can't be related to T-9, which doesn't exist"
    );
    assert_eq!(
        refused(&mut p, |p| add_new_tasks(
            p,
            &[feature(json!({"id": "n", "related": ["n"]}))]
        )),
        "T-004 can't be related to itself"
    );
}

#[test]
fn the_next_number_ignores_a_next_id_that_isnt_a_whole_number() {
    for next_id in [json!("12"), json!(1.5), json!(null)] {
        let mut p = project(
            json!([{"id": "T-004", "status": "todo"}]),
            json!({"next_id": next_id}),
        );
        let added = add_new_tasks(&mut p, &[feature(json!({}))]).unwrap();
        assert_eq!(json!(added.tasks[0])["id"], json!("T-005"));
    }
    let mut p = project(
        json!([{"id": "X-900", "status": "todo"}, {"id": "T-01", "status": "todo"}, {"id": "misc"}]),
        json!({}),
    );
    let added = add_new_tasks(&mut p, &[feature(json!({})), feature(json!({}))]).unwrap();
    assert_eq!(ids(&added), ["T-02", "T-03"]);
}

#[test]
fn an_edit_of_an_unknown_task_says_when_it_is_archived() {
    let mut p = project_with_archive(json!([]), json!([{"id": "T-0"}]), json!({}));
    assert_eq!(
        refused(&mut p, |p| edit_existing_task(
            p,
            &tid("T-9"),
            &TaskEdit::default()
        )),
        "no task T-9"
    );
    assert_eq!(
        refused(&mut p, |p| edit_existing_task(
            p,
            &tid("T-0"),
            &TaskEdit::default()
        )),
        "no task T-0 (it is archived: atm db unarchive brings it back)"
    );
}

#[test]
fn an_edit_moves_a_task_between_open_sprints_and_the_backlog() {
    let mut p = project(
        json!([{"id": "T-1", "status": "todo"}]),
        json!({"sprints": [{"id": "A"}, {"id": "Old", "state": "closed"}]}),
    );
    let t1 = tid("T-1");
    let to = |name: &str| FieldChange::Set(SprintId::parse(name).unwrap());
    let edited = edit_existing_task(&mut p, &t1, &edit_of(|e| e.sprint = to("a"))).unwrap();
    assert_eq!(
        (edited.changed.clone(), json!(edited.task)["sprint"].clone()),
        (vec!["sprint"], json!("A"))
    );
    assert_eq!(
        refused(&mut p, |p| edit_existing_task(
            p,
            &t1,
            &edit_of(|e| e.sprint = to("Old"))
        )),
        "the sprint 'Old' is closed; a task can only go into a planned or active sprint"
    );
    assert_eq!(
        refused(&mut p, |p| edit_existing_task(
            p,
            &t1,
            &edit_of(|e| e.sprint = to("Z"))
        )),
        "no sprint 'Z'; the open sprints: A"
    );
    let edited =
        edit_existing_task(&mut p, &t1, &edit_of(|e| e.sprint = FieldChange::Remove)).unwrap();
    assert!(json!(edited.task).get("sprint").is_none());
    let again =
        edit_existing_task(&mut p, &t1, &edit_of(|e| e.sprint = FieldChange::Remove)).unwrap();
    assert!(again.changed.is_empty(), "already in the backlog");
}

#[test]
fn a_sprint_named_as_no_sprint_can_be_is_no_sprint_with_the_open_ones_named() {
    let p = project(
        json!([]),
        json!({"sprints": [{"id": "A"}, {"id": "Old", "state": "closed"}]}),
    );
    assert_eq!(
        sprint_named(&p, "A").unwrap(),
        SprintId::parse("A").unwrap()
    );
    assert_eq!(
        sprint_named(&p, "a;b").unwrap_err().to_string(),
        "no sprint 'a;b'; the open sprints: A"
    );
}

#[test]
fn an_edit_checks_each_value_against_the_vocabularies() {
    let mut p = project(json!([{"id": "T-1", "status": "todo"}]), json!({}));
    for (edit, start) in [
        (
            edit_of(|e| e.type_ = Some(TypeId::parse("nope").unwrap())),
            "unknown type 'nope'; use one of",
        ),
        (
            edit_of(|e| e.priority = Some(PriorityId::parse("P9").unwrap())),
            "unknown priority 'P9'; use one of",
        ),
        (
            edit_of(|e| e.release = FieldChange::Set(ReleaseId::parse("R").unwrap())),
            "no release 'R'",
        ),
        (
            edit_of(|e| e.add_use_cases = vec![String::new()]),
            "an empty use case can't be added",
        ),
        (
            edit_of(|e| e.add_related = vec![named("T-9")]),
            "T-1 can't be related to T-9, which doesn't exist",
        ),
        (
            edit_of(|e| e.add_dependencies = vec![named("T-8"), named("T-9")]),
            "T-1 can't depend on T-8, T-9, which doesn't exist",
        ),
    ] {
        let message = refused(&mut p, |p| edit_existing_task(p, &tid("T-1"), &edit));
        assert!(message.starts_with(start), "{message} / {start}");
    }
}

#[test]
fn a_review_mode_or_collaborator_given_is_parsed_or_refused() {
    assert_eq!(review_mode("batch").unwrap(), ReviewMode::Batch);
    assert_eq!(
        review_mode("x").unwrap_err().to_string(),
        "review 'x': use one of blocker, async, batch, none"
    );
    assert_eq!(collaborator("user").unwrap(), Collaborator::User);
    assert_eq!(
        collaborator("bob").unwrap_err().to_string(),
        "with 'bob': use user (work done together with the user)"
    );
}

#[test]
fn an_edit_sets_and_removes_the_review_and_who_it_is_done_with() {
    let mut p = project(json!([{"id": "T-1", "status": "todo"}]), json!({}));
    let set = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.review = FieldChange::Set(ReviewMode::Blocker);
            e.with_ = FieldChange::Set(Collaborator::User);
        }),
    )
    .unwrap();
    assert_eq!(set.changed, ["review", "with"]);
    let removed = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.review = FieldChange::Remove;
            e.with_ = FieldChange::Remove;
            e.release = FieldChange::Remove;
        }),
    )
    .unwrap();
    assert_eq!(removed.changed, ["review", "with"], "no release to remove");
    assert!(
        json!(removed.task).get("review").is_none() && json!(removed.task).get("with").is_none()
    );
}

#[test]
fn an_edit_sets_a_known_type_and_release() {
    let mut p = project(
        json!([{"id": "T-1", "status": "todo"}]),
        json!({"releases": [{"id": "R"}]}),
    );
    let set = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.type_ = Some(TypeId::parse("bugfix").unwrap());
            e.release = FieldChange::Set(ReleaseId::parse("R").unwrap());
        }),
    )
    .unwrap();
    assert_eq!(set.changed, ["type", "release"]);
    assert_eq!(
        (&json!(set.task)["type"], &json!(set.task)["release"]),
        (&json!("bugfix"), &json!("R"))
    );
}

#[test]
fn an_edit_of_lists_adds_whats_new_removes_whats_named_and_drops_empty_lists() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo", "files": ["a"], "related": ["T-2"], "updated_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "status": "todo"}
        ]),
        json!([{"id": "T-0"}]),
        json!({"components": [{"id": "ui", "paths": ["dashboard/**"]}]}),
    );
    let same = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.add_files = vec![path("a")];
            e.remove_files = vec![path("zzz")];
        }),
    )
    .unwrap();
    assert_eq!(same.changed.len(), 0);
    assert_eq!(
        document(&p)["tasks"][0]["updated_at"],
        json!("2020-01-01T00:00:00Z"),
        "nothing written"
    );
    let edited = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.add_files = vec![path("dashboard/x.ts")];
            e.components_auto = true;
            e.remove_related = vec![named("T-2")];
            e.add_dependencies = vec![named("T-0")];
            e.add_requirements = vec!["[R-1](docs/r.md)".into()];
        }),
    )
    .unwrap();
    assert_eq!(
        edited.changed,
        [
            "files",
            "requirements",
            "components",
            "related",
            "dependencies"
        ]
    );
    assert_eq!(json!(edited.task)["components"], json!(["ui"]));
    assert!(
        json!(edited.task).get("related").is_none(),
        "an empty list goes"
    );
    assert_eq!(
        json!(edited.task)["dependencies"],
        json!(["T-0"]),
        "an archived task is a dependency"
    );
}

#[test]
fn an_edit_may_name_another_projects_task() {
    let foreign = "other:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8091";
    let mut p = project(json!([{"id": "T-1", "status": "todo"}]), json!({}));
    let edited = edit_existing_task(
        &mut p,
        &tid("T-1"),
        &edit_of(|e| {
            e.add_dependencies = vec![named(foreign)];
            e.add_related = vec![named(foreign)];
        }),
    )
    .unwrap();
    assert_eq!(json!(edited.task)["dependencies"], json!([foreign]));
    assert_eq!(json!(edited.task)["related"], json!([foreign]));
}

#[test]
fn a_label_is_renamed_on_every_task_and_in_the_vocabulary() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "labels": ["old", "x"], "updated_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "labels": ["old", "new"]},
            {"id": "T-3", "labels": ["x"]},
            {"id": "T-4"}
        ]),
        json!([{"id": "T-0", "labels": ["old"]}]),
        json!({"labels": ["old", {"id": "old", "label": "Old"}, "x"]}),
    );
    assert_eq!(
        relabel(&mut p, &label("old"), &label("new")).unwrap(),
        RelabeledTasks {
            tasks: 2,
            archived: 1
        }
    );
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["labels"], json!(["new", "x"]));
    assert_eq!(doc["tasks"][0]["updated_at"], json!("2020-01-01T00:00:00Z"));
    assert_eq!(doc["tasks"][1]["labels"], json!(["new"]), "one, not two");
    assert_eq!(
        doc["meta"]["labels"],
        json!(["new", {"id": "new", "label": "Old"}, "x"])
    );
    assert_eq!(
        json!(p.data().archived_tasks().unwrap()[0])["labels"],
        json!(["new"])
    );
}

#[test]
fn a_label_is_renamed_only_to_another_label_that_a_task_has() {
    let mut p = project(json!([{"id": "T-1", "labels": ["a"]}]), json!({}));
    assert_eq!(
        refused(&mut p, |p| relabel(p, &label("a"), &label("a"))),
        "the label is already 'a'"
    );
    let before = document(&p);
    let error = relabel(&mut p, &label("zzz"), &label("b")).unwrap_err();
    assert_eq!(
        (error.to_string(), error.code()),
        ("no task has the label 'zzz'".to_string(), 2)
    );
    assert_eq!(document(&p), before);
}

fn ids(added: &NewTasks) -> Vec<&str> {
    added
        .tasks
        .iter()
        .map(|t| t.id().unwrap().as_str())
        .collect()
}

#[test]
fn ids_follow_the_pattern_and_never_go_behind_the_highest() {
    assert_eq!(split_id("T-001"), Some(("T-", "001")));
    assert_eq!(split_id("T-x"), None);
    let mut p = project(
        json!([{"id": "AB-07", "status": "todo"}]),
        json!({"next_id": 3}),
    );
    let added = add_new_tasks(&mut p, &[entry(json!({"name": "a", "type": "feature"}))]).unwrap();
    assert_eq!(ids(&added), ["AB-08"]);
    let mut p = project(json!([]), json!({"next_id": 12}));
    let added = add_new_tasks(&mut p, &[entry(json!({"name": "a", "type": "feature"}))]).unwrap();
    assert_eq!(ids(&added), ["T-012"]);
    assert_eq!(
        serde_json::to_value(crate::test_reads::whole_record(&p)).unwrap()["meta"]["next_id"],
        json!(13)
    );
}

#[test]
fn placeholders_become_the_new_ids_in_dependencies() {
    let mut p = project(json!([{"id": "T-001", "status": "done"}]), json!({}));
    let entries = [
        entry(json!({"id": "new-1", "name": "a", "type": "feature", "dependencies": ["T-001"]})),
        entry(
            json!({"id": "new-2", "name": "b", "type": "test", "dependencies": ["new-1"], "related": ["new-1"]}),
        ),
    ];
    let added = add_new_tasks(&mut p, &entries).unwrap();
    assert_eq!(ids(&added), ["T-002", "T-003"]);
    assert_eq!(json!(added.tasks[1])["dependencies"], json!(["T-002"]));
    assert_eq!(json!(added.tasks[1])["related"], json!(["T-002"]));
    assert_eq!(json!(added.tasks[0])["created_by"], json!("claude:a"));
    assert_eq!(json!(added.tasks[0])["status"], json!("todo"));
    let first = json!(added.tasks[0]);
    let keys: Vec<&str> = first
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "id",
            "name",
            "type",
            "status",
            "description",
            "dependencies",
            "requirements",
            "use_cases",
            "files",
            "created_at",
            "updated_at",
            "created_by",
            "updated_by"
        ]
    );
}

#[test]
fn in_a_keys_file_new_tasks_get_a_uuid_the_next_number_and_references_by_key() {
    let existing = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8091";
    let meta = json!({"format": 2, "key": "ATM", "key_history": ["T"], "next_number": 5});
    let mut p = project(
        json!([{"id": existing, "number": 4, "status": "done"}]),
        meta.clone(),
    );
    let entries = [
        entry(json!({"id": "new-1", "name": "a", "type": "feature", "dependencies": ["ATM-4"]})),
        entry(
            json!({"id": "new-2", "name": "b", "type": "test", "dependencies": ["new-1", "T-4"], "related": ["atm-4"]}),
        ),
    ];
    let added = add_new_tasks(&mut p, &entries).unwrap();
    let uuids = ids(&added);
    assert!(uuids.iter().all(|u| atm_common::ids::valid_task_uuid(u)));
    assert_eq!(json!(added.tasks[0])["number"], json!(5));
    assert_eq!(json!(added.tasks[1])["number"], json!(6));
    assert_eq!(
        json!(added.tasks[0]).get("key_final"),
        None,
        "a key plain from creation (ADR-009)"
    );
    assert_eq!(json!(added.tasks[0])["dependencies"], json!([existing]));
    assert_eq!(
        json!(added.tasks[1])["dependencies"],
        json!([uuids[0], existing])
    );
    assert_eq!(json!(added.tasks[1])["related"], json!([existing]));
    assert_eq!(
        serde_json::to_value(crate::test_reads::whole_record(&p)).unwrap()["meta"]["next_number"],
        json!(7)
    );

    let mut p = project(json!([]), meta.clone());
    let unknown = add_new_tasks(
        &mut p,
        &[entry(
            json!({"name": "a", "type": "feature", "dependencies": ["ATM-99"]}),
        )],
    )
    .unwrap_err();
    assert_eq!(
        unknown.to_string(),
        "ATM-5 (a) depends on ATM-99, which doesn't exist"
    );
    let mut p = project(json!([]), meta.clone());
    let itself = add_new_tasks(
        &mut p,
        &[entry(
            json!({"id": "new-1", "name": "a", "type": "feature", "related": ["new-1"]}),
        )],
    )
    .unwrap_err();
    assert_eq!(itself.to_string(), "ATM-5 can't be related to itself");
    let mut p = project(json!([]), meta.clone());
    let unrelated = add_new_tasks(
        &mut p,
        &[entry(
            json!({"name": "a", "type": "feature", "related": ["ATM-99"]}),
        )],
    )
    .unwrap_err();
    assert_eq!(
        unrelated.to_string(),
        "ATM-5 can't be related to ATM-99, which doesn't exist"
    );
    let mut p = project(json!([]), meta);
    let cycle = add_new_tasks(
        &mut p,
        &[
            entry(json!({"id": "a", "name": "a", "type": "feature", "dependencies": ["b"]})),
            entry(json!({"id": "b", "name": "b", "type": "feature", "dependencies": ["a"]})),
        ],
    )
    .unwrap_err();
    assert!(
        cycle
            .to_string()
            .starts_with("these dependencies would make a cycle: ATM-"),
        "{cycle}"
    );
}

#[test]
fn a_bad_entry_refuses_the_whole_file() {
    let cases = [
        (json!({"name": "a"}), "a new task needs a type"),
        (json!({"name": "a", "type": "nope"}), "unknown type 'nope'"),
        (
            json!({"name": "a", "type": "feature", "priority": "P9"}),
            "unknown priority 'P9'",
        ),
        (
            json!({"name": "a", "type": "feature", "dependencies": ["T-9"]}),
            "depends on T-9, which doesn't exist",
        ),
        (
            json!({"name": "a", "type": "feature", "sprint": "S"}),
            "no sprint 'S'",
        ),
    ];
    for (entry, message) in cases {
        let mut p = project(json!([]), json!({}));
        let err = add_new_tasks(
            &mut p,
            &[
                self::entry(json!({"name": "ok", "type": "feature"})),
                self::entry(entry),
            ],
        )
        .unwrap_err();
        assert!(err.to_string().contains(message), "{err} / {message}");
        assert_eq!(err.code(), 2);
        assert_eq!(
            serde_json::to_value(crate::test_reads::whole_record(&p)).unwrap()["tasks"],
            json!([])
        );
    }
}

#[test]
fn a_cycle_is_refused() {
    let mut p = project(
        json!([{"id": "T-001", "status": "todo", "dependencies": ["T-002"]}]),
        json!({}),
    );
    let err = add_new_tasks(
        &mut p,
        &[entry(
            json!({"name": "a", "type": "feature", "dependencies": ["T-001"]}),
        )],
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "these dependencies would make a cycle: T-001 -> T-002 -> T-001"
    );
}

#[test]
fn a_sprint_starts_its_history_and_auto_components_come_from_the_files() {
    let meta = json!({
        "sprints": [{"id": "S1", "state": "planned"}],
        "components": [{"id": "ui", "paths": ["dashboard/**"]}]
    });
    let mut p = project(json!([]), meta);
    let added = add_new_tasks(
        &mut p,
        &[entry(json!({
            "name": "a", "type": "feature", "sprint": "s1", "files": ["dashboard/x.ts"], "components": "auto"
        }))],
    )
    .unwrap();
    let t = &json!(added.tasks[0]);
    assert_eq!(t["sprint"], json!("S1"));
    assert_eq!(t["sprint_history"][0]["sprint"], json!("S1"));
    assert_eq!(t["components"], json!(["ui"]));
}

#[test]
fn auto_components_come_from_the_files_its_text_mentions_too_which_arent_written_as_its_files() {
    let meta = json!({"components": [{"id": "ui", "paths": ["dashboard/**"]}, {"id": "cli", "paths": ["crates/**"]}]});
    let mut p = project(json!([]), meta);
    let added = add_new_tasks(
        &mut p,
        &[entry(json!({
            "name": "a", "type": "feature", "files": ["crates/a.rs"], "components": "auto",
            "description": "As [the page](dashboard/x.ts) does."
        }))],
    )
    .unwrap();
    let t = &json!(added.tasks[0]);
    assert_eq!(t["components"], json!(["ui", "cli"]));
    assert_eq!(t["files"], json!(["crates/a.rs"]));
    let mut q = project(
        json!([{"id": "T-1", "name": "a", "status": "todo", "description": "See `dashboard/y.ts`."}]),
        json!({"components": [{"id": "ui", "paths": ["dashboard/**"]}]}),
    );
    let edited =
        edit_existing_task(&mut q, &tid("T-1"), &edit_of(|e| e.components_auto = true)).unwrap();
    assert_eq!(json!(edited.task)["components"], json!(["ui"]));
    assert!(json!(edited.task).get("files").is_none());
}

#[test]
fn a_dependency_added_is_followed_down_its_chain_for_a_cycle_and_another_edit_leaves_the_chain_alone()
 {
    let mut p = project(
        json!([
            {"id": "T-1", "name": "a", "status": "todo"},
            {"id": "T-2", "name": "b", "status": "todo", "dependencies": ["T-3"]},
            {"id": "T-3", "name": "c", "status": "todo", "dependencies": ["T-4"]},
            {"id": "T-4", "name": "d", "status": "todo", "dependencies": ["T-1"]}
        ]),
        json!({}),
    );
    let t1 = tid("T-1");
    let err = edit_existing_task(
        &mut p,
        &t1,
        &edit_of(|e| e.add_dependencies = vec![named("T-2")]),
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "these dependencies would make a cycle: T-1 -> T-2 -> T-3 -> T-4 -> T-1"
    );
    let edited =
        edit_existing_task(&mut p, &tid("T-2"), &edit_of(|e| e.name = Some("B".into()))).unwrap();
    assert_eq!(edited.changed, ["name"]);
}

#[test]
fn an_edit_says_what_changed_and_writes_nothing_when_it_fails() {
    let mut p = project(
        json!([
            {"id": "T-1", "name": "a", "status": "todo", "labels": ["x"], "release": "R"},
            {"id": "T-2", "name": "b", "status": "todo", "dependencies": ["T-1"]}
        ]),
        json!({"releases": [{"id": "R"}]}),
    );
    let t1 = tid("T-1");
    let edit = TaskEdit {
        name: Some("A".into()),
        add_labels: vec![label("y")],
        remove_labels: vec![label("x")],
        release: FieldChange::Remove,
        ..TaskEdit::default()
    };
    let edited = edit_existing_task(&mut p, &t1, &edit).unwrap();
    assert_eq!(edited.changed, ["name", "labels", "release"]);
    assert_eq!(json!(edited.task)["labels"], json!(["y"]));
    assert!(json!(edited.task).get("release").is_none());
    assert_eq!(json!(edited.task)["updated_by"], json!("claude:a"));

    let nothing = edit_existing_task(&mut p, &t1, &TaskEdit::default()).unwrap();
    assert_eq!(nothing.changed.len(), 0);

    let cycle = TaskEdit {
        name: Some("changed".into()),
        add_dependencies: vec![named("T-2")],
        ..TaskEdit::default()
    };
    let err = edit_existing_task(&mut p, &t1, &cycle).unwrap_err();
    assert_eq!(
        err.to_string(),
        "these dependencies would make a cycle: T-1 -> T-2 -> T-1"
    );
    assert_eq!(
        serde_json::to_value(crate::test_reads::whole_record(&p)).unwrap()["tasks"][0]["name"],
        json!("A")
    );
    for (edit, message) in [
        (
            TaskEdit {
                add_dependencies: vec![named("T-1")],
                ..TaskEdit::default()
            },
            "T-1 can't depend on itself",
        ),
        (
            TaskEdit {
                add_dependencies: vec![named("T-9")],
                ..TaskEdit::default()
            },
            "T-1 can't depend on T-9, which doesn't exist",
        ),
        (
            TaskEdit {
                add_requirements: vec![" ".into()],
                ..TaskEdit::default()
            },
            "an empty requirement can't be added",
        ),
        (
            TaskEdit {
                add_related: vec![named("T-1")],
                ..TaskEdit::default()
            },
            "T-1 can't be related to itself",
        ),
    ] {
        assert_eq!(
            edit_existing_task(&mut p, &t1, &edit)
                .unwrap_err()
                .to_string(),
            message
        );
    }
}

fn edit_input(held: Value, existing: &[&str], reachable: Value) -> EditInput {
    EditInput {
        task: task(held),
        vocabulary: Vocabulary::of_record(&atm_common::ProjectRecord::new()).unwrap(),
        existing: existing
            .iter()
            .map(|id| TaskId::parse(id).unwrap())
            .collect(),
        reachable: list(reachable),
    }
}

#[test]
fn an_edit_decides_one_update_of_the_fields_it_changed_with_who_and_when() {
    let at = Instant::parse("2026-12-28T10:00:00Z").unwrap();
    let actor = atm_common::Actor::from("claude:a");
    let rename = TaskEdit {
        name: Some("Renamed".into()),
        ..TaskEdit::default()
    };
    let decided = decide_edit(
        edit_input(json!({"id": "T-1", "name": "One"}), &[], json!([])),
        &rename,
        Some(&actor),
        at,
    )
    .unwrap();
    assert_eq!(decided.outcome.changed, ["name"]);
    assert_eq!(decided.claims, []);
    let [crate::changes::RecordWrite::UpdateTask(atm_db::TaskPlace::Working, id, changes)] =
        decided.writes.as_slice()
    else {
        panic!("one update: {:?}", decided.writes);
    };
    assert_eq!(id.as_str(), "T-1");
    let named: Vec<&str> = changes
        .fields()
        .iter()
        .map(|f| <Task as atm_common::RecordFields>::field_name(*f))
        .collect();
    assert_eq!(named, ["name", "updated_at", "updated_by"]);

    let unchanged = decide_edit(
        edit_input(json!({"id": "T-1", "name": "One"}), &[], json!([])),
        &TaskEdit::default(),
        Some(&actor),
        at,
    )
    .unwrap();
    assert_eq!(unchanged.writes, []);
}

#[test]
fn an_edit_decides_on_the_tasks_it_was_given_for_links_and_cycles() {
    let at = Instant::parse("2026-12-28T10:00:00Z").unwrap();
    let depend = TaskEdit {
        add_dependencies: vec![named("T-2")],
        ..TaskEdit::default()
    };
    let missing = decide_edit(
        edit_input(json!({"id": "T-1"}), &[], json!([])),
        &depend,
        None,
        at,
    )
    .unwrap_err();
    assert_eq!(
        missing.to_string(),
        "T-1 can't depend on T-2, which doesn't exist"
    );
    let cycle = decide_edit(
        edit_input(
            json!({"id": "T-1"}),
            &["T-2"],
            json!([{"id": "T-2", "dependencies": ["T-1"]}]),
        ),
        &depend,
        None,
        at,
    )
    .unwrap_err();
    assert_eq!(
        cycle.to_string(),
        "these dependencies would make a cycle: T-1 -> T-2 -> T-1"
    );
    let linked = decide_edit(
        edit_input(json!({"id": "T-1"}), &["T-2"], json!([{"id": "T-2"}])),
        &depend,
        None,
        at,
    )
    .unwrap();
    assert_eq!(linked.outcome.changed, ["dependencies"]);
}
