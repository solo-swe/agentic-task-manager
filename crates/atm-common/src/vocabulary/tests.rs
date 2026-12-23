use serde_json::{Value, json};

use super::*;

/// The settings a task file's `meta` gives.
fn info(value: Value) -> ProjectInfo {
    assert!(value.is_object(), "not a meta object: {value}");
    serde_json::from_value(value).unwrap()
}

fn error(value: Value) -> String {
    Vocabulary::of_info(&info(value))
        .expect_err("refused")
        .to_string()
}

/// DM-3.3: to do (or no kind) before underway (active, review, blocked) before finished (done, skipped)
#[test]
fn a_kinds_progress_ranks_not_started_then_underway_then_finished() {
    let cases = [
        (None, Progress::NotStarted),
        (Some(Kind::Todo), Progress::NotStarted),
        (Some(Kind::Active), Progress::Underway),
        (Some(Kind::Review), Progress::Underway),
        (Some(Kind::Blocked), Progress::Underway),
        (Some(Kind::Done), Progress::Finished),
        (Some(Kind::Skipped), Progress::Finished),
    ];
    for (kind, progress) in cases {
        assert_eq!(Progress::of(kind), progress, "{kind:?}");
    }
    assert!(Progress::NotStarted < Progress::Underway && Progress::Underway < Progress::Finished);
}

#[test]
fn a_kind_is_named_parsed_and_served_by_its_name() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.as_str()), Some(kind));
        assert_eq!(json!(kind), json!(kind.as_str()));
        assert_eq!(serde_json::from_value::<Kind>(json!(kind)).unwrap(), kind);
    }
    assert_eq!(
        Kind::ALL.map(Kind::as_str),
        ["todo", "active", "review", "blocked", "done", "skipped"]
    );
    assert_eq!(Kind::parse("in_progress"), None, "a status, not a kind");
    assert!(serde_json::from_value::<Kind>(json!("in_progress")).is_err());
}

#[test]
fn an_empty_meta_has_the_defaults() {
    let vocab = Vocabulary::default();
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
    // ATM-1097: an agent's work is reviewed unless the project says otherwise
    assert_eq!(vocab.review, "async");
    assert_eq!(vocab.sprint_names, "people");
    assert_eq!(vocab.sprints.len(), 0);
    assert_eq!(Vocabulary::of_info(&info(json!({}))).unwrap(), vocab);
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
        let vocab = Vocabulary::of_info(&info(
            json!({"types": [{"id": "big_bang", "label": label}]}),
        ))
        .unwrap();
        assert_eq!(vocab.types[0].label, "Big bang", "{label}");
    }
    let vocab =
        Vocabulary::of_info(&info(json!({"types": [{"id": "x", "label": "Mine"}]}))).unwrap();
    assert_eq!(vocab.types[0].label, "Mine");
    // Every default has its label
    assert!(
        Vocabulary::default()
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
    let vocab = Vocabulary::of_info(&info(json!({"statuses": [
        {"id": "new_one", "kind": "todo"}, {"id": "doing", "label": "Doing", "kind": "active"}, {"id": "end", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(vocab.statuses[0].label, "New one");
    let status = |s: &str| StatusId::parse(s).unwrap();
    assert_eq!(vocab.kind_of_status(&status("doing")), Some(Kind::Active));
    // A default status the project doesn't list keeps its kind; anything else has none
    assert_eq!(
        vocab.kind_of_status(&status("blocked")),
        Some(Kind::Blocked)
    );
    assert_eq!(vocab.kind_of_status(&status("nope")), None);
}

#[test]
fn terms_are_checked_entry_by_entry() {
    for (meta, message) in [
        (json!({"types": []}), "meta.types must be a non-empty list"),
        // no entry atm can read: none left
        (
            json!({"types": ["feature"]}),
            "meta.types must be a non-empty list",
        ),
        (
            json!({"types": [{"label": "x"}]}),
            "meta.types: every entry needs an \"id\" (a non-empty string)",
        ),
        (
            json!({"types": [{"id": 3}]}),
            "meta.types: every entry needs an \"id\" (a non-empty string)",
        ),
        (
            json!({"types": [{"id": "a"}, {"id": "a"}, 5]}),
            "meta.types: \"a\" is listed twice",
        ),
        (
            json!({"types": [{"id": "a b"}]}),
            "meta.types: 'a b' is not an ID atm takes: letters, digits, `.`, `_` and `-`, starting with a letter or digit, at most 64",
        ),
        (
            json!({"statuses": [{"id": "a", "kind": "x"}, {"label": "no id"}]}),
            "meta.statuses: \"a\" has the kind none; use one of todo, active, review, blocked, done, skipped",
        ),
        (
            json!({"statuses": [{"id": "a"}]}),
            "meta.statuses: \"a\" has the kind none; use one of todo, active, review, blocked, done, skipped",
        ),
    ] {
        assert_eq!(error(meta.clone()), message, "{meta}");
    }
    // A list atm can't read is none, and an entry it can't read is left out
    for meta in [
        json!({"types": "x"}),
        json!({"types": null}),
        json!({"types": [{"id": "a"}, 5]}),
    ] {
        assert!(Vocabulary::of_info(&info(meta.clone())).is_ok(), "{meta}");
    }
}

#[test]
fn the_default_priority_is_p2_or_the_middle_one() {
    let vocab = Vocabulary::of_info(&info(
        json!({"priorities": [{"id": "a"}, {"id": "b"}, {"id": "c"}, {"id": "d"}]}),
    ));
    assert_eq!(vocab.unwrap().default_priority, "b");
    assert_eq!(
        error(json!({"default_priority": "P9"})),
        "meta.default_priority 'P9' is not one of meta.priorities"
    );
    // One atm can't read is none
    for odd in [json!(null), json!(2)] {
        let vocab = Vocabulary::of_info(&info(json!({"default_priority": odd}))).unwrap();
        assert_eq!(vocab.default_priority, "P2", "{odd}");
    }
}

#[test]
fn a_tasks_priority_is_its_own_or_the_default() {
    let vocab = Vocabulary::default();
    let task = |v: Value| serde_json::from_value::<crate::Task>(v).unwrap();
    assert_eq!(vocab.priority_of(&task(json!({"priority": "P0"}))), "P0");
    assert_eq!(vocab.priority_of(&task(json!({"priority": "P9"}))), "P2");
    assert_eq!(vocab.priority_of(&task(json!({"priority": 1}))), "P2");
    assert_eq!(vocab.priority_of(&task(json!({}))), "P2");
}

#[test]
fn the_workflow_is_checked_when_set() {
    assert!(Vocabulary::of_info(&info(json!({"workflow": null}))).is_ok());
    for (workflow, message) in [
        (
            json!({"type": "x"}),
            "meta.workflow.type must be one of direct, pull-request",
        ),
        (
            json!({"base": "main"}),
            "meta.workflow.type must be one of direct, pull-request",
        ),
        (
            json!({"type": "direct", "max_rounds": 0}),
            "meta.workflow.max_rounds must be a positive whole number",
        ),
        (
            json!({"type": "direct", "commit_template": ""}),
            "meta.workflow.commit_template must be a message template like \"feat({id}): {name}\"",
        ),
    ] {
        assert_eq!(error(json!({"workflow": workflow})), message, "{workflow}");
    }
    // A workflow, or a setting of it, atm can't read is none (ATM-1191)
    for workflow in [
        json!("direct"),
        json!({"type": "direct", "base": "a b"}),
        json!({"type": "direct", "base": 3}),
        json!({"type": "direct", "verify": "yes"}),
        json!({"type": "direct", "max_rounds": 2.5}),
        json!({"type": "direct", "trailers": {"require": [1]}}),
        json!({"type": "direct", "trailers": "allow"}),
        json!({"type": "direct", "shared": "yes"}),
        json!({"type": "direct", "branches": "feature"}),
        json!({"type": "direct", "branches": 1}),
    ] {
        assert!(
            Vocabulary::of_info(&info(json!({"workflow": workflow}))).is_ok(),
            "{workflow}"
        );
    }
    assert!(
        Vocabulary::of_info(&info(json!({"workflow": {
            "type": "pull-request", "base": "main", "verify": false, "max_rounds": 3,
            "commit_template": "x", "trailers": "forbid", "shared": true, "branches": "task"
        }})))
        .is_ok()
    );
    assert!(
        Vocabulary::of_info(&info(
            json!({"workflow": {"type": "direct", "trailers": {"require": []}, "own": 1}})
        ))
        .is_ok()
    );
}

#[test]
fn sprints_are_checked_and_planned_by_default() {
    let vocab = Vocabulary::of_info(&info(
        json!({"sprints": [{"id": "A"}, {"id": "B", "state": "active"}]}),
    ))
    .unwrap();
    assert_eq!(vocab.sprints[0].state(), crate::SprintState::Planned);
    assert_eq!(vocab.sprints[1].state(), crate::SprintState::Active);
    for (sprints, message) in [
        (
            json!([{"id": "A"}, {"id": "a"}]),
            "meta.sprints: 'a' is listed twice",
        ),
        (
            json!([{"id": "A"}, {"id": "a"}, {"id": "$"}]),
            "meta.sprints: 'a' is listed twice",
        ),
        (
            json!([{"id": "A", "state": "active"}, {"id": "B", "state": "active"}]),
            "meta.sprints: only one sprint can be active, but A and B are",
        ),
    ] {
        assert_eq!(error(json!({"sprints": sprints})), message, "{sprints}");
    }
    // A list, a sprint or a field atm can't read is none (ATM-1191): what is left is read
    for (sprints, left) in [
        (json!({}), 0),
        (json!([{"id": " "}]), 0),
        (json!([{"id": "A"}, "B"]), 1),
        (json!([{"id": "A "}]), 0),
        (json!([{"id": "s1;x"}]), 0),
        (json!([{"id": "A", "state": "x"}]), 1),
        (json!([{"id": "A", "due": "2026-1-1"}]), 1),
        (json!([{"id": "A", "goal": 1}]), 1),
    ] {
        let vocab = Vocabulary::of_info(&info(json!({"sprints": sprints}))).unwrap();
        assert_eq!(vocab.sprints.len(), left, "{sprints}");
    }
}

#[test]
fn releases_and_components_are_checked() {
    for (meta, message) in [
        (
            json!({"releases": [{"id": "1"}, {"id": "1"}]}),
            "meta.releases: '1' is listed twice",
        ),
        (
            json!({"components": [{"id": "api", "paths": [""]}]}),
            "meta.components: 'api''s paths must be a list of globs (strings)",
        ),
        (
            json!({"components": [{"id": "api"}, {"id": "api"}]}),
            "meta.components: 'api' is listed twice",
        ),
    ] {
        assert_eq!(error(meta.clone()), message, "{meta}");
    }
    // A list, an entry or a field atm can't read is none (ATM-1191)
    for (meta, releases, components) in [
        (json!({"releases": "1.0"}), 0, 0),
        (json!({"releases": [{"id": "1 0"}]}), 0, 0),
        (json!({"releases": [{"id": "1", "target": "soon"}]}), 1, 0),
        (json!({"releases": [{"id": "1", "name": 5}]}), 1, 0),
        (json!({"components": 3}), 0, 0),
        (json!({"components": [7]}), 0, 0),
        (
            json!({"components": [{"id": "api", "review": "later"}]}),
            0,
            1,
        ),
        (json!({"components": [{"id": "api", "review": 2}]}), 0, 1),
        (json!({"components": [{"id": "api", "label": 5}]}), 0, 1),
    ] {
        let vocab = Vocabulary::of_info(&info(meta.clone())).unwrap();
        assert_eq!(
            (vocab.releases.len(), vocab.components.len()),
            (releases, components),
            "{meta}"
        );
    }
    let vocab = Vocabulary::of_info(&info(json!({"components": [{"id": "api"}]}))).unwrap();
    assert_eq!(vocab.components[0].paths().count(), 0);
}

#[test]
fn settings_must_be_one_of_their_choices() {
    assert_eq!(
        error(json!({"review": "x"})),
        "meta.review must be one of blocker, async, batch, none"
    );
    assert_eq!(
        error(json!({"sprint_names": "x"})),
        "meta.sprint_names must be one of people, time"
    );
    let unread = Vocabulary::of_info(&info(json!({"sprint_names": null, "review": 5}))).unwrap();
    assert_eq!(
        (unread.review, unread.sprint_names),
        (crate::ReviewMode::Async, crate::SprintNaming::People),
        "one atm can't read is the default"
    );
    let chosen =
        Vocabulary::of_info(&info(json!({"review": "async", "sprint_names": "time"}))).unwrap();
    assert_eq!(
        (chosen.review, chosen.sprint_names),
        (crate::ReviewMode::Async, crate::SprintNaming::Time)
    );
}

#[test]
fn what_a_tolerant_read_refuses_is_left_out_of_the_settings_and_said() {
    let given = info(json!({
        "project": "P", "types": [], "priorities": [], "default_priority": "a", "review": "x"
    }));
    let (vocab, problems, usable) = Vocabulary::tolerant(&given);
    assert_eq!(
        problems,
        [
            "meta.priorities must be a non-empty list",
            "meta.types must be a non-empty list",
            "meta.review must be one of blocker, async, batch, none"
        ]
    );
    assert_eq!(vocab, Vocabulary::default());
    assert_eq!(
        serde_json::to_value(&usable).unwrap(),
        json!({"project": "P"})
    );
    // Nothing to narrow it to: the defaults, and no settings
    let (vocab, problems, usable) = Vocabulary::tolerant(&info(json!({"x": 1, "statuses": [
        {"id": "a", "kind": "todo"}
    ]})));
    assert_eq!(vocab, Vocabulary::default());
    assert_eq!(problems.len(), 1);
    assert_eq!(serde_json::to_value(&usable).unwrap(), json!({}));
}

/// What a problem names is left out; a message that names no setting there leaves the defaults
#[test]
fn a_problem_narrows_the_settings_to_the_rest() {
    let mut usable =
        info(json!({"project": "P", "review": "x", "priorities": [], "default_priority": "a"}));
    super::narrow(
        &mut usable,
        "meta.review must be one of blocker, async, batch, none",
    );
    super::narrow(&mut usable, "meta.priorities must be a non-empty list");
    assert_eq!(
        serde_json::to_value(&usable).unwrap(),
        json!({"project": "P"})
    );
    for nothing in [
        "something else is wrong",
        "meta.",
        "meta.types must be a non-empty list",
    ] {
        let mut usable = info(json!({"project": "P"}));
        super::narrow(&mut usable, nothing);
        assert_eq!(usable, ProjectInfo::default(), "{nothing}");
    }
}

#[test]
fn the_statuses_of_a_kind_are_in_the_projects_order() {
    let own = Vocabulary::of_info(&info(json!({"statuses": [
        {"id": "backlog", "kind": "todo"}, {"id": "doing", "kind": "active"},
        {"id": "ready", "kind": "todo"}, {"id": "shipped", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(own.statuses_of(Kind::Todo), ["backlog", "ready"]);
    assert_eq!(own.statuses_of(Kind::Review), [] as [&crate::StatusId; 0]);
}

#[test]
fn the_status_of_a_kind_is_the_first_or_the_one_chosen() {
    let vocab = Vocabulary::default();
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
    // A kind the project has no status of: refused
    let own = Vocabulary::of_info(&info(json!({"statuses": [
        {"id": "backlog", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "shipped", "kind": "done"}
    ]})))
    .unwrap();
    assert_eq!(
        own.status_for(Kind::Review, None).unwrap_err().to_string(),
        "the project has no review status"
    );
    assert_eq!(
        own.status_for(Kind::Review, Some("doing"))
            .unwrap_err()
            .to_string(),
        "--status doing is not one of the review statuses (its kind is active); use "
    );
}

/// A value atm can't read is absent (ATM-1191): a list's entry left out, a setting or a field the default
#[test]
fn what_atm_cant_read_is_absent() {
    let vocab = Vocabulary::of_info(&info(json!({
        "statuses": [
            {"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "done", "kind": "done"}, 5
        ],
        "types": [5, {"id": "feature"}],
        "sprints": [{"id": "S1", "goal": 5, "state": "active"}, {"id": "no $"}],
        "review": 5,
        "default_priority": 3
    })))
    .unwrap();
    assert_eq!(vocab.statuses.len(), 3);
    assert_eq!(
        vocab
            .types
            .iter()
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>(),
        ["feature"]
    );
    assert_eq!(vocab.review, "async");
    assert_eq!(vocab.default_priority, "P2");
    assert_eq!(vocab.sprints.len(), 1);
    assert_eq!(vocab.sprints[0].goal(), None);
}

/// A list whose every entry can't be read is empty: no release, no component, and statuses that can't work
#[test]
fn lists_with_no_entry_atm_can_read_are_empty() {
    let vocab = Vocabulary::of_info(&info(json!({"releases": [5], "components": [7]}))).unwrap();
    assert_eq!((vocab.releases.len(), vocab.components.len()), (0, 0));
    assert_eq!(
        error(json!({"statuses": [5]})),
        "meta.statuses must be a non-empty list"
    );
}
