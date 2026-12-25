use atm_common::{Error, ProjectRecord, Task};
use serde_json::json;

use super::ChangeSet;

fn task(id: &str, status: &str) -> Task {
    serde_json::from_value(json!({"id": id, "status": status})).unwrap()
}

fn record(tasks: &[Task]) -> ProjectRecord {
    ProjectRecord::of(atm_common::ProjectInfo::default(), tasks.to_vec())
}

#[test]
fn an_update_is_kept_once_with_its_first_before_and_its_last_after_and_none_that_changes_nothing() {
    let mut changes = ChangeSet::default();
    changes.update(task("T-1", "todo"), task("T-1", "todo"));
    assert!(changes.is_empty());
    changes.update(task("T-1", "todo"), task("T-1", "in_progress"));
    changes.update(task("T-1", "in_progress"), task("T-1", "done"));
    changes.update(task("T-2", "todo"), task("T-2", "blocked"));
    let kept: Vec<(&str, &str, &str)> = changes
        .updates()
        .iter()
        .map(|u| {
            (
                u.id().unwrap().as_str(),
                u.before.status().unwrap().as_str(),
                u.after.status().unwrap().as_str(),
            )
        })
        .collect();
    assert_eq!(kept, [("T-1", "todo", "done"), ("T-2", "todo", "blocked")]);
    changes.update(task("T-2", "blocked"), task("T-2", "todo"));
    assert_eq!(
        changes.updates().len(),
        1,
        "back to its before, it changes nothing"
    );
}

#[test]
fn applied_to_the_record_it_replaces_each_task_it_updates() {
    let mut changes = ChangeSet::default();
    changes.update(task("T-2", "todo"), task("T-2", "done"));
    let mut held = record(&[task("T-1", "todo"), task("T-2", "todo")]);
    changes.apply_to(&mut held).unwrap();
    assert_eq!(held, record(&[task("T-1", "todo"), task("T-2", "done")]));
}

#[test]
fn a_task_changed_or_gone_since_it_was_read_refuses_the_whole_set() {
    let mut changes = ChangeSet::default();
    changes.update(task("T-1", "todo"), task("T-1", "in_progress"));
    changes.update(task("T-2", "todo"), task("T-2", "done"));
    for held in [
        record(&[task("T-1", "todo"), task("T-2", "blocked")]),
        record(&[task("T-1", "todo")]),
    ] {
        let mut after = held.clone();
        let refused = changes.apply_to(&mut after).unwrap_err();
        assert!(matches!(refused, Error::Conflict(_)), "{refused}");
        assert_eq!(after, held, "nothing applied");
    }
    let mut moved_on = record(&[task("T-1", "todo"), task("T-2", "blocked")]);
    assert_eq!(
        changes.apply_to(&mut moved_on).unwrap_err().to_string(),
        "T-2 changed while this command ran: run it again to work on it as it is now"
    );
}
