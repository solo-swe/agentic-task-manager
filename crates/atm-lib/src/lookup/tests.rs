use atm_common::StatusId;
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn task(v: &Value) -> atm_common::Task {
    serde_json::from_value(v.clone()).unwrap()
}

fn project(working: &[Value], archived: &[Value]) -> Project {
    let store = MemoryStore::new(
        working.iter().map(task).collect(),
        archived.iter().map(task).collect(),
        &Map::new(),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

#[test]
fn a_change_in_both_runs_on_the_working_tasks_then_the_archived_ones() {
    let mut p = project(
        &[json!({"id": "T-1", "status": "old"}), json!({"id": "T-2"})],
        &[json!({"id": "T-0", "status": "old"})],
    );
    let mut seen = Vec::new();
    let (old, new) = (
        StatusId::parse("old").unwrap(),
        StatusId::parse("new").unwrap(),
    );
    let counts = crate::changes::change_every_task(&mut p, |work| {
        in_both(work, |list| {
            seen.push(list.len());
            list.iter_mut()
                .filter_map(|t| t.rename_status(&old, &new).then_some(()))
                .count()
        })
    })
    .unwrap();
    assert_eq!(counts, (1, 1));
    assert_eq!(seen, [2, 1], "the working tasks first");
    assert_eq!(
        p.data().task(&id("T-1")).unwrap().unwrap().status(),
        Some(&new)
    );
    assert_eq!(
        p.data()
            .archived_task(&id("T-0"))
            .unwrap()
            .unwrap()
            .status(),
        Some(&new)
    );
}

fn id(text: &str) -> TaskId {
    TaskId::parse(text).unwrap()
}

#[test]
fn a_task_is_found_by_its_place_and_a_missing_one_says_whether_it_is_archived() {
    let mut p = project(
        &[json!({"id": "T-1"}), json!({"id": "T-2"})],
        &[json!({"id": "T-0"})],
    );
    let found = |p: &mut Project, text: &str| {
        let named = [id(text)];
        let archived = archived_among(p, &named)?;
        let record = p.settings_with_every_task()?;
        position_in(&record, &named[0], &archived)
    };
    assert_eq!(found(&mut p, "T-2").unwrap(), 1);
    assert_eq!(found(&mut p, "T-1").unwrap(), 0);
    for (id, message) in [
        (
            "T-0",
            "no task T-0 (it is archived: atm db unarchive brings it back)",
        ),
        ("T-9", "no task T-9"),
    ] {
        let err = found(&mut p, id).unwrap_err();
        assert!(matches!(err, Error::NotFound(_)), "{id}");
        assert_eq!(err.to_string(), message, "{id}");
    }
    let mut empty = project(&[], &[]);
    assert_eq!(
        found(&mut empty, "T-1").unwrap_err().to_string(),
        "no task T-1"
    );
}
