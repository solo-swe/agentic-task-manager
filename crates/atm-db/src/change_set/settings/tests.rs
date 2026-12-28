use atm_common::{Error, ProjectRecord};
use serde_json::{Value, json};

use super::{EntryChange, SettingsChanges};

#[allow(
    clippy::needless_pass_by_value,
    reason = "the tests write each settings inline"
)]
fn settings(meta: Value) -> ProjectRecord {
    serde_json::from_value(json!({"meta": meta, "tasks": [{"id": "T-1"}]})).unwrap()
}

fn sprint_ids(record: &ProjectRecord) -> Vec<String> {
    record
        .sprint_entries()
        .map(|s| s.id().to_string())
        .collect()
}

fn kinds<T>(changes: &[EntryChange<T>]) -> Vec<&'static str> {
    changes
        .iter()
        .map(|c| match c {
            EntryChange::Created(_) => "created",
            EntryChange::Updated { .. } => "updated",
            EntryChange::Deleted(_) => "deleted",
        })
        .collect()
}

#[test]
fn the_same_settings_change_nothing() {
    let held =
        settings(json!({"project": "P", "sprints": [{"id": "A"}], "releases": [{"id": "1.0"}]}));
    assert!(SettingsChanges::of(&held, &held).is_empty());
}

#[test]
fn each_record_changed_is_its_own_change() {
    let before = settings(json!({
        "project": "P", "sprints": [{"id": "A"}, {"id": "B"}, {"id": "C"}], "releases": [{"id": "1.0"}]
    }));
    let after = settings(json!({
        "project": "Q", "sprints": [{"id": "A", "goal": "Ship"}, {"id": "C"}, {"id": "D"}],
        "releases": [{"id": "1.0"}, {"id": "2.0"}]
    }));
    let changes = SettingsChanges::of(&before, &after);
    let project = changes.project.as_ref().unwrap();
    assert_eq!(
        (&project.before, &project.after),
        (before.info(), after.info())
    );
    assert_eq!(kinds(&changes.sprints), ["updated", "created", "deleted"]);
    assert_eq!(kinds(&changes.releases), ["created"]);
}

#[test]
fn a_sprint_renamed_is_an_update_in_its_place() {
    let before = settings(json!({"sprints": [{"id": "A"}, {"id": "B"}, {"id": "C"}]}));
    let after = settings(json!({"sprints": [{"id": "A"}, {"id": "Bee"}, {"id": "C"}]}));
    let changes = SettingsChanges::of(&before, &after);
    assert_eq!(kinds(&changes.sprints), ["updated"]);
    let mut held = before.clone();
    changes.apply_to(&mut held).unwrap();
    assert_eq!(sprint_ids(&held), ["A", "Bee", "C"]);
}

#[test]
fn applied_they_change_the_settings_and_leave_the_tasks() {
    let before = settings(
        json!({"project": "P", "sprints": [{"id": "A"}, {"id": "B"}], "releases": [{"id": "1.0"}]}),
    );
    let after = settings(json!({
        "project": "Q", "sprints": [{"id": "A"}, {"id": "A2", "manual_order": 0.5}, {"id": "B"}], "releases": []
    }));
    let mut held = before.clone();
    SettingsChanges::of(&before, &after)
        .apply_to(&mut held)
        .unwrap();
    assert_eq!(held, after);
}

#[test]
fn a_new_sprint_goes_where_its_order_says_among_those_held_now() {
    let before = settings(json!({"sprints": [{"id": "A"}, {"id": "B"}]}));
    let after =
        settings(json!({"sprints": [{"id": "A"}, {"id": "A2", "manual_order": 0.5}, {"id": "B"}]}));
    let changes = SettingsChanges::of(&before, &after);
    let mut meanwhile = settings(json!({"sprints": [{"id": "A"}, {"id": "B"}, {"id": "Z"}]}));
    changes.apply_to(&mut meanwhile).unwrap();
    assert_eq!(
        sprint_ids(&meanwhile),
        ["A", "A2", "B", "Z"],
        "another sprint added meanwhile kept"
    );
}

#[test]
fn a_record_changed_since_or_a_new_ones_id_taken_refuses_them_all() {
    let before = settings(json!({"project": "P", "sprints": [{"id": "A"}]}));
    let after =
        settings(json!({"project": "P", "sprints": [{"id": "A", "goal": "Ship"}, {"id": "B"}]}));
    let changes = SettingsChanges::of(&before, &after);
    for held in [
        settings(json!({"project": "P", "sprints": [{"id": "A", "goal": "Other"}]})),
        settings(json!({"project": "P", "sprints": [{"id": "A"}, {"id": "B"}]})),
        settings(json!({"project": "P", "sprints": []})),
    ] {
        let mut after = held.clone();
        let refused = changes.apply_to(&mut after).unwrap_err();
        assert!(matches!(refused, Error::Conflict(_)), "{refused}");
        assert_eq!(after, held, "nothing applied");
    }
    let renamed = SettingsChanges::of(
        &settings(json!({"project": "P"})),
        &settings(json!({"project": "Q"})),
    );
    let held = settings(json!({"project": "R"}));
    let mut after = held.clone();
    assert!(matches!(
        renamed.apply_to(&mut after),
        Err(Error::Conflict(_))
    ));
    assert_eq!(after, held);
}

#[test]
fn a_later_change_keeps_each_records_first_before_and_its_last_after() {
    let step = |from: Value, to: Value| SettingsChanges::of(&settings(from), &settings(to));
    let mut changes = step(
        json!({"sprints": [{"id": "A"}]}),
        json!({"sprints": [{"id": "A"}, {"id": "B"}]}),
    );
    changes.then(step(
        json!({"sprints": [{"id": "A"}, {"id": "B"}]}),
        json!({"sprints": [{"id": "A", "goal": "x"}, {"id": "B", "goal": "y"}]}),
    ));
    assert_eq!(kinds(&changes.sprints), ["created", "updated"]);
    assert_eq!(
        changes.sprints[0],
        EntryChange::Created(serde_json::from_value(json!({"id": "B", "goal": "y"})).unwrap()),
        "made, then changed: made as it ends"
    );
    changes.then(step(
        json!({"sprints": [{"id": "A", "goal": "x"}, {"id": "B", "goal": "y"}]}),
        json!({"sprints": [{"id": "A"}]}),
    ));
    assert!(
        changes.sprints.is_empty(),
        "made then taken away, and changed back: nothing"
    );
    let mut gone = step(json!({"sprints": [{"id": "A"}]}), json!({"sprints": []}));
    gone.then(step(
        json!({"sprints": []}),
        json!({"sprints": [{"id": "A", "goal": "z"}]}),
    ));
    assert_eq!(
        kinds(&gone.sprints),
        ["updated"],
        "taken away, then made again"
    );
    let mut project = step(json!({"project": "P"}), json!({"project": "Q"}));
    project.then(step(json!({"project": "Q"}), json!({"project": "P"})));
    assert!(project.is_empty(), "back to its before");
}
