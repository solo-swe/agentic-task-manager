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

fn numbered(next: u64, tasks: &[Task]) -> ProjectRecord {
    let mut held = record(tasks);
    held.set_next_number(next);
    held
}

#[test]
fn applied_to_the_record_it_adds_the_new_tasks_after_the_others_and_replaces_the_settings() {
    let mut changes = ChangeSet::default();
    changes.create(task("T-3", "todo"));
    changes.change_settings(numbered(3, &[]), numbered(4, &[]));
    assert!(!changes.is_empty());
    let mut held = numbered(3, &[task("T-1", "todo")]);
    changes.apply_to(&mut held).unwrap();
    assert_eq!(
        held,
        numbered(4, &[task("T-1", "todo"), task("T-3", "todo")])
    );
}

#[test]
fn settings_that_dont_change_are_no_update_and_a_later_change_keeps_the_first_before() {
    let mut changes = ChangeSet::default();
    changes.change_settings(numbered(3, &[]), numbered(3, &[]));
    assert!(changes.is_empty());
    changes.change_settings(numbered(3, &[]), numbered(4, &[]));
    changes.change_settings(numbered(4, &[]), numbered(5, &[]));
    let settings = changes.settings().unwrap();
    assert_eq!(
        (settings.before.next_number(), settings.after.next_number()),
        (Some(3), Some(5))
    );
}

#[test]
fn a_new_tasks_id_taken_or_settings_changed_since_refuse_the_whole_set() {
    let mut taken = ChangeSet::default();
    taken.update(task("T-1", "todo"), task("T-1", "done"));
    taken.create(task("T-2", "todo"));
    let held = numbered(3, &[task("T-1", "todo"), task("T-2", "todo")]);
    let mut after = held.clone();
    let refused = taken.apply_to(&mut after).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(after, held, "nothing applied");

    let mut moved = ChangeSet::default();
    moved.create(task("T-3", "todo"));
    moved.change_settings(numbered(3, &[]), numbered(4, &[]));
    let held = numbered(4, &[task("T-1", "todo")]);
    let mut after = held.clone();
    let refused = moved.apply_to(&mut after).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(after, held, "nothing applied");
}

#[test]
fn applied_to_the_record_it_replaces_each_task_it_updates() {
    let mut changes = ChangeSet::default();
    changes.update(task("T-2", "todo"), task("T-2", "done"));
    let mut held = record(&[task("T-1", "todo"), task("T-2", "todo")]);
    changes.apply_to(&mut held).unwrap();
    assert_eq!(held, record(&[task("T-1", "todo"), task("T-2", "done")]));
}

fn data(working: &[Task], archived: &[Task]) -> crate::working::ChangeData {
    let archive = record(archived);
    crate::working::ChangeData::new(
        record(working),
        crate::working::WorkLocation {
            worktree: None,
            branch: None,
        },
        atm_common::ByteCount::default(),
        Box::new(move || Ok(archive.clone())),
    )
}

#[test]
fn an_archived_tasks_update_is_written_to_the_archive_and_one_changed_since_refuses_the_whole_set()
{
    let mut changes = ChangeSet::default();
    changes.update(task("T-1", "todo"), task("T-1", "done"));
    changes.update_archived(task("T-9", "done"), task("T-9", "skipped"));
    assert!(!changes.is_empty());
    let mut held = data(&[task("T-1", "todo")], &[task("T-9", "done")]);
    changes.apply_to_data(&mut held).unwrap();
    assert_eq!(held.record, record(&[task("T-1", "done")]));
    assert_eq!(
        held.changed_archive(),
        Some(&record(&[task("T-9", "skipped")]))
    );
    let mut moved_on = data(&[task("T-1", "todo")], &[task("T-9", "skipped")]);
    let refused = changes.apply_to_data(&mut moved_on).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(
        moved_on.record,
        record(&[task("T-1", "todo")]),
        "nothing applied"
    );
    assert!(moved_on.changed_archive().is_none());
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
