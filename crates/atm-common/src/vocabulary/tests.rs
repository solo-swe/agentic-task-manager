use serde_json::{Value, json};

use super::*;

fn meta(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not a meta object: {other}"),
    }
}

fn error(value: Value) -> String {
    Vocabulary::of_meta(&meta(value))
        .expect_err("refused")
        .to_string()
}

#[test]
fn a_kind_is_named_parsed_and_served_by_its_name() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.as_str()), Some(kind));
        assert_eq!(json!(kind), json!(kind.as_str()));
    }
    assert_eq!(
        Kind::ALL.map(Kind::as_str),
        ["todo", "active", "review", "blocked", "done", "skipped"]
    );
    assert_eq!(Kind::parse("in_progress"), None, "a status, not a kind");
}

#[test]
fn an_empty_meta_has_the_defaults() {
    let vocab = Vocabulary::of_meta(&Map::new()).unwrap();
    assert_eq!(
        vocab
            .statuses
            .iter()
            .map(|s| s.id.as_str())
            .collect::<Vec<_>>(),
        [
            "todo",
            "in_progress",
            "in_review",
            "blocked",
            "done",
            "skipped"
        ]
    );
    assert_eq!(vocab.default_priority, "P2");
    assert_eq!(vocab.types.len(), 7);
    assert_eq!(vocab.review, "none");
    assert_eq!(vocab.sprint_names, "people");
    assert_eq!(vocab.sprints.len(), 0);
}

#[test]
fn a_document_without_a_meta_object_has_the_defaults() {
    assert_eq!(
        Vocabulary::of_stored(&json!({"meta": 3})).unwrap(),
        Vocabulary::of_meta(&Map::new()).unwrap()
    );
}

#[test]
fn a_label_that_isnt_text_or_is_empty_is_the_id_in_words_as_a_missing_one_is() {
    for label in [
        json!(3),
        json!(null),
        json!(""),
        json!(["x"]),
        json!({"a": 1}),
        json!(true),
    ] {
        let vocab = Vocabulary::of_meta(&meta(
            json!({"types": [{"id": "big_bang", "label": label}]}),
        ))
        .unwrap();
        assert_eq!(vocab.types[0].label, "Big bang", "{label}");
    }
    let vocab =
        Vocabulary::of_meta(&meta(json!({"types": [{"id": "x", "label": "Mine"}]}))).unwrap();
    assert_eq!(vocab.types[0].label, "Mine");
    // Every default has its label
    assert!(
        Vocabulary::of_meta(&Map::new())
            .unwrap()
            .statuses
            .iter()
            .all(|s| !s.label.is_empty())
    );
}

#[test]
fn own_statuses_need_the_kinds_todo_active_and_done() {
    assert_eq!(
        error(json!({"statuses": [{"id": "a", "kind": "todo"}, {"id": "b", "kind": "done"}]})),
        "meta.statuses needs at least one status of the kind 'active'"
    );
    let vocab = Vocabulary::of_meta(&meta(json!({"statuses": [
        {"id": "new_one", "kind": "todo"}, {"id": "doing", "label": "Doing", "kind": "active"}, {"id": "end", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(vocab.statuses[0].label, "New one");
    assert_eq!(vocab.kind_of(Some(&json!("doing"))), Some(Kind::Active));
    // A default status the project doesn't list keeps its kind; anything else has none
    assert_eq!(vocab.kind_of(Some(&json!("blocked"))), Some(Kind::Blocked));
    assert_eq!(vocab.kind_of(Some(&json!("nope"))), None);
    assert_eq!(vocab.kind_of(None), None);
    assert_eq!(
        vocab.kind_of(Some(&json!(3))),
        None,
        "a status that isn't text"
    );
    assert_eq!(vocab.kind_of_name("doing"), Some(Kind::Active));
    assert_eq!(vocab.kind_of_name("blocked"), Some(Kind::Blocked));
    assert_eq!(vocab.kind_of_name("nope"), None);
}

#[test]
fn terms_are_checked_entry_by_entry() {
    assert_eq!(
        error(json!({"types": []})),
        "meta.types must be a non-empty list"
    );
    assert_eq!(
        error(json!({"types": [{"label": "x"}]})),
        "meta.types: every entry needs an \"id\" (a non-empty string)"
    );
    assert_eq!(
        error(json!({"types": [{"id": "a"}, {"id": "a"}]})),
        "meta.types: \"a\" is listed twice"
    );
    assert_eq!(
        error(json!({"statuses": [{"id": "a", "kind": "x"}, {"label": "no id"}]})),
        "meta.statuses: \"a\" has the kind 'x'; use one of todo, active, review, blocked, done, skipped"
    );
    assert_eq!(
        error(json!({"statuses": [{"id": "a"}]})),
        "meta.statuses: \"a\" has the kind None; use one of todo, active, review, blocked, done, skipped"
    );
}

#[test]
fn the_default_priority_is_p2_or_the_middle_one() {
    let vocab = Vocabulary::of_meta(&meta(
        json!({"priorities": [{"id": "a"}, {"id": "b"}, {"id": "c"}, {"id": "d"}]}),
    ));
    assert_eq!(vocab.unwrap().default_priority, "b");
    assert_eq!(
        error(json!({"default_priority": "P9"})),
        "meta.default_priority 'P9' is not one of meta.priorities"
    );
    assert_eq!(
        error(json!({"default_priority": null})),
        "meta.default_priority None is not one of meta.priorities"
    );
}

#[test]
fn a_tasks_priority_is_its_own_or_the_default() {
    let vocab = Vocabulary::of_meta(&Map::new()).unwrap();
    let task = |v: Value| serde_json::from_value::<crate::Task>(v).unwrap();
    assert_eq!(vocab.priority_of(&task(json!({"priority": "P0"}))), "P0");
    assert_eq!(vocab.priority_of(&task(json!({"priority": "P9"}))), "P2");
    assert_eq!(vocab.priority_of(&task(json!({"priority": 1}))), "P2");
    assert_eq!(vocab.priority_of(&task(json!({}))), "P2");
}

#[test]
fn the_workflow_is_checked_when_set() {
    assert!(Vocabulary::of_meta(&meta(json!({"workflow": null}))).is_ok());
    assert_eq!(
        error(json!({"workflow": {"type": "x"}})),
        "meta.workflow.type must be one of direct, pull-request"
    );
    assert_eq!(
        error(json!({"workflow": {"type": "direct", "base": "a b"}})),
        "meta.workflow.base must be a branch name (letters, digits, `.`, `_`, `/`, `-`; not starting with `-`)"
    );
    assert_eq!(
        error(json!({"workflow": {"type": "direct", "max_rounds": 0}})),
        "meta.workflow.max_rounds must be a positive whole number"
    );
    assert_eq!(
        error(json!({"workflow": {"type": "direct", "max_rounds": 2.0}})),
        "meta.workflow.max_rounds must be a positive whole number"
    );
    assert_eq!(
        error(json!({"workflow": {"type": "direct", "trailers": {"require": [1]}}})),
        "meta.workflow.trailers must be \"forbid\" or {\"require\": [\"Co-Authored-By: ...\"]}"
    );
    assert!(
        Vocabulary::of_meta(&meta(json!({"workflow": {
            "type": "pull-request", "base": "main", "verify": false, "max_rounds": 3,
            "commit_template": "x", "trailers": "forbid"
        }})))
        .is_ok()
    );
}

#[test]
fn sprints_are_checked_and_planned_by_default() {
    let vocab = Vocabulary::of_meta(&meta(
        json!({"sprints": [{"id": "A"}, {"id": "B", "state": "active"}]}),
    ))
    .unwrap();
    assert_eq!(vocab.sprints[0].state(), crate::SprintState::Planned);
    assert_eq!(vocab.sprints[1].state(), crate::SprintState::Active);
    assert_eq!(
        error(json!({"sprints": {}})),
        "meta.sprints must be a list of sprints"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": " "}]})),
        "meta.sprints: every sprint needs an \"id\", its name (a non-empty string)"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A "}]})),
        "meta.sprints: 'A ' is not a sprint name (at most 48 characters, no space at either end)"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A"}, {"id": "a"}]})),
        "meta.sprints: 'a' is listed twice"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A", "state": "x"}]})),
        "meta.sprints: 'A' has the state 'x'; use one of planned, active, closed"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A", "due": "2026-1-1"}]})),
        "meta.sprints: 'A' has the due date '2026-1-1'; use YYYY-MM-DD"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A", "goal": 1}]})),
        "meta.sprints: 'A''s goal must be a string"
    );
    assert_eq!(
        error(json!({"sprints": [{"id": "A", "state": "active"}, {"id": "B", "state": "active"}]})),
        "meta.sprints: only one sprint can be active, but A and B are"
    );
}

#[test]
fn releases_and_components_are_checked() {
    assert_eq!(
        error(json!({"releases": [{"id": "1 0"}]})),
        "meta.releases: every release needs an \"id\" of letters, digits, \".\", \"-\" and \"_\" (at most 64)"
    );
    assert_eq!(
        error(json!({"releases": [{"id": "1"}, {"id": "1"}]})),
        "meta.releases: '1' is listed twice"
    );
    assert_eq!(
        error(json!({"releases": [{"id": "1", "target": "soon"}]})),
        "meta.releases: '1' has the target 'soon'; use YYYY-MM-DD"
    );
    assert_eq!(
        error(json!({"components": [{"id": "api", "paths": [""]}]})),
        "meta.components: 'api''s paths must be a list of globs (strings)"
    );
    assert_eq!(
        error(json!({"components": [{"id": "api", "review": "later"}]})),
        "meta.components: 'api' has the review 'later'; use one of blocker, async, batch, none"
    );
    let vocab = Vocabulary::of_meta(&meta(json!({"components": [{"id": "api"}]}))).unwrap();
    assert_eq!(vocab.components[0].paths().count(), 0);
}

#[test]
fn settings_must_be_one_of_their_choices() {
    assert_eq!(
        error(json!({"review": "x"})),
        "meta.review must be one of blocker, async, batch, none"
    );
    assert_eq!(
        error(json!({"sprint_names": null})),
        "meta.sprint_names must be one of people, time"
    );
}

#[test]
fn the_statuses_of_a_kind_are_in_the_projects_order() {
    let own = Vocabulary::of_meta(&meta(json!({"statuses": [
        {"id": "backlog", "kind": "todo"}, {"id": "doing", "kind": "active"},
        {"id": "ready", "kind": "todo"}, {"id": "shipped", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(own.statuses_of(Kind::Todo), ["backlog", "ready"]);
    assert_eq!(own.statuses_of(Kind::Review), Vec::<&str>::new());
}

#[test]
fn the_status_of_a_kind_is_the_first_or_the_one_chosen() {
    let vocab = Vocabulary::of_meta(&Map::new()).unwrap();
    assert_eq!(vocab.status_for(Kind::Active, None).unwrap(), "in_progress");
    assert_eq!(vocab.status_for(Kind::Done, Some("done")).unwrap(), "done");
    assert_eq!(
        vocab
            .status_for(Kind::Done, Some("todo"))
            .unwrap_err()
            .to_string(),
        "--status todo is not one of the done statuses (its kind is todo); use done"
    );
    assert_eq!(
        vocab
            .status_for(Kind::Done, Some("x"))
            .unwrap_err()
            .to_string(),
        "--status x is not one of the done statuses (the project has no such status); use done"
    );
    // A kind the project has no status of: none
    let own = Vocabulary::of_meta(&meta(json!({"statuses": [
        {"id": "backlog", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "shipped", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(own.status_for(Kind::Review, None).unwrap(), "");
}
