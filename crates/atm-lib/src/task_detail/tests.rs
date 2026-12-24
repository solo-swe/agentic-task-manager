use atm_common::{Error, Task};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::task_detail;
use crate::project::Project;
use crate::runtime::MemoryRuntime;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
const THREE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
const FOUR: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8004";
const FIVE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8005";
/// A task of no project here
const GONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099";

fn tasks(list: &Value) -> Vec<Task> {
    serde_json::from_value(list.clone()).expect("tasks")
}

/// ATM-1 depends on ATM-2 (archived), on a task that is gone and on another project's task, and relates to ATM-3;
/// ATM-4 depends on ATM-1 and duplicates it; ATM-5 links to nothing
fn project() -> Project {
    let meta = json!({"id": "a-id", "format": 2, "key": "ATM", "next_number": 6});
    let working = json!([
        {"id": ONE, "number": 1, "aliases": ["ATM-9"], "name": "one", "status": "todo",
         "dependencies": [TWO, GONE, "3f2a9c1e:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01"], "related": [THREE]},
        {"id": THREE, "number": 3, "name": "three", "status": "in_progress"},
        {"id": FOUR, "number": 4, "name": "four", "status": "nonsense", "dependencies": [ONE],
         "duplicate_of": ONE},
        {"id": FIVE, "number": 5, "name": "five", "status": "todo"}
    ]);
    let archived = json!([{"id": TWO, "number": 2, "name": "two", "status": "done"}]);
    let store = MemoryStore::new(
        tasks(&working),
        tasks(&archived),
        meta.as_object().expect("meta"),
    )
    .expect("a store");
    MemoryRuntime::of(store).open("p1")
}

fn detail(reference: &str) -> Value {
    json!(task_detail(&project(), reference).expect("its detail"))
}

/// Its view, by its key, an alias or its UUID, with each task of this project it links, once, as the details show
/// them: its dependencies (the archive's too), those depending on it, related, duplicating it; one that is gone and
/// another project's are left out
#[test]
fn a_task_is_read_by_any_reference_with_the_tasks_it_links() {
    let one = detail("ATM-1");
    assert_eq!(one["task"]["id"], ONE);
    assert_eq!(one["derived"]["archived"], false);
    assert_eq!(
        one["derived"]["linked"],
        json!([
            {"id": TWO, "key": "ATM-2", "name": "two", "status": "done", "kind": "done", "archived": true},
            {"id": FOUR, "key": "ATM-4", "name": "four", "status": "nonsense", "archived": false},
            {"id": THREE, "key": "ATM-3", "name": "three", "status": "in_progress", "kind": "active",
             "archived": false}
        ])
    );
    assert_eq!(detail("ATM-9")["task"]["id"], ONE);
    assert_eq!(detail(ONE)["task"]["id"], ONE);
}

/// Read from its end: what links to it, and nothing for a task that links to nothing
#[test]
fn the_links_are_read_from_either_end() {
    let three = detail("ATM-3");
    assert_eq!(three["derived"]["linked"][0]["id"], ONE);
    assert_eq!(three["derived"]["linked"].as_array().map(Vec::len), Some(1));
    let four = detail("ATM-4");
    assert_eq!(four["derived"]["linked"][0]["id"], ONE);
    assert_eq!(four["derived"]["linked"].as_array().map(Vec::len), Some(1));
    assert_eq!(detail("ATM-5")["derived"].get("linked"), None);
}

/// An archived task is the archive's view of it
#[test]
fn an_archived_task_is_read_from_the_archive() {
    let two = detail("ATM-2");
    assert_eq!(two["task"]["id"], TWO);
    assert_eq!(two["derived"]["archived"], true);
    assert_eq!(two["derived"]["linked"][0]["id"], ONE);
}

/// The tasks named for a list (`only`, ATM-1239) are named by any reference: a key, an alias, a UUID; one that names
/// no task keeps none, and none named keeps all
#[test]
fn a_list_of_the_tasks_named_takes_any_reference() {
    let named = |refs: &[&str]| -> Vec<String> {
        let filters = crate::query::Filters {
            only: refs
                .iter()
                .map(|r| atm_common::TaskId::parse(r).expect(r))
                .collect(),
            ..crate::query::Filters::default()
        };
        crate::query::task_views(&project(), &filters)
            .expect("its views")
            .iter()
            .map(|v| v.id().expect("an ID").as_str().to_owned())
            .collect()
    };
    assert_eq!(named(&["ATM-3", "atm-9", FIVE]), [ONE, THREE, FIVE]);
    assert_eq!(named(&["ATM-77"]), Vec::<String>::new());
    assert_eq!(named(&[]).len(), 4);
}

/// A reference that names no task is not found
#[test]
fn a_reference_to_no_task_is_not_found() {
    for reference in ["ATM-77", GONE, "nonsense"] {
        let refused = task_detail(&project(), reference).expect_err(reference);
        assert!(
            matches!(refused, Error::NotFound(_)),
            "{reference}: {refused}"
        );
    }
}
