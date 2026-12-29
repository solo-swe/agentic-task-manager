use atm_common::{Error, ProjectRecord, Task};
use serde_json::json;

use super::ChangeSet;

fn task(id: &str, status: &str) -> Task {
    serde_json::from_value(json!({"id": id, "status": status})).unwrap()
}

fn record(tasks: &[Task]) -> ProjectRecord {
    ProjectRecord::of(atm_common::Project::default(), tasks.to_vec())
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
    changes.change_settings(&numbered(3, &[]), &numbered(4, &[]));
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
    changes.change_settings(&numbered(3, &[]), &numbered(3, &[]));
    assert!(changes.is_empty());
    changes.change_settings(&numbered(3, &[]), &numbered(4, &[]));
    changes.change_settings(&numbered(4, &[]), &numbered(5, &[]));
    let update = changes.settings().unwrap().project.as_ref().unwrap();
    assert_eq!(
        (&update.before, &update.after),
        (numbered(3, &[]).info(), numbered(5, &[]).info())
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
    moved.change_settings(&numbered(3, &[]), &numbered(4, &[]));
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
fn a_task_made_in_the_archive_is_stamped_counted_and_keeps_its_number_from_being_given_again() {
    let mut changes = ChangeSet::default();
    changes.create_archived(task("T-7", "done"));
    assert!(changes.touches_archive());
    assert!(!changes.is_empty());
    let mut held = data(&[task("T-1", "todo")], &[task("T-0", "done")]);
    changes.apply_to_data(&mut held).unwrap();
    let archive = held.changed_archive().expect("the archive changed");
    assert_eq!(
        archive.tasks(),
        [task("T-0", "done"), task("T-7", "done")].as_slice()
    );
    assert!(serde_json::json!(archive)["meta"]["archived_at"].is_string());
    assert_eq!(serde_json::json!(held.record)["meta"]["archived"], 2);
    assert_eq!(held.record.next_id(), Some(8), "past the archived T-7");
    assert!(held.archive_first());
    let mut again = data(&[], &[task("T-7", "done")]);
    let refused = changes.apply_to_data(&mut again).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert!(again.changed_archive().is_none(), "nothing applied");
}

#[test]
fn an_archived_copy_is_changed_or_removed_whichever_copy_of_the_task_it_is() {
    use super::TaskPlace::Archive;
    let copies = [task("T-1", "done"), task("T-1", "todo")];
    let mut changed = ChangeSet::default();
    changed.update_archived(task("T-1", "todo"), task("T-1", "skipped"));
    let mut held = data(&[], &copies);
    changed.apply_to_data(&mut held).unwrap();
    assert_eq!(
        held.changed_archive(),
        Some(&record(&[task("T-1", "done"), task("T-1", "skipped")]))
    );
    let mut removed = ChangeSet::default();
    removed.remove(Archive, task("T-1", "todo"), None);
    let mut held = data(&[], &copies);
    removed.apply_to_data(&mut held).unwrap();
    assert_eq!(held.changed_archive(), Some(&record(&[])), "every copy");
    let mut stale = ChangeSet::default();
    stale.remove(Archive, task("T-1", "blocked"), None);
    let refused = stale.apply_to_data(&mut data(&[], &copies)).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
}

#[test]
fn a_keyed_task_made_in_the_archive_raises_the_next_number_past_it() {
    let mut made = task("01a00000-0000-7000-8000-000000000009", "done");
    made.set_number(9);
    let mut changes = ChangeSet::default();
    changes.create_archived(made);
    let mut held = data(&[], &[]);
    held.record = serde_json::from_value(
        serde_json::json!({"meta": {"format": 2, "key": "REF"}, "tasks": []}),
    )
    .unwrap();
    changes.apply_to_data(&mut held).unwrap();
    assert_eq!(held.record.next_number(), Some(10));
}

#[test]
fn a_removal_deletes_a_task_or_moves_it_into_the_other_place_archive_first() {
    use super::TaskPlace::{Archive, Working};
    let mut changes = ChangeSet::default();
    changes.remove(Working, task("T-1", "todo"), None);
    changes.remove(Working, task("T-2", "done"), Some(task("T-2", "done")));
    changes.remove(Archive, task("T-8", "done"), Some(task("T-8", "todo")));
    changes.remove(Archive, task("T-9", "done"), None);
    assert!(changes.touches_archive());
    let mut held = data(
        &[
            task("T-1", "todo"),
            task("T-2", "done"),
            task("T-3", "todo"),
        ],
        &[task("T-8", "done"), task("T-9", "done")],
    );
    changes.apply_to_data(&mut held).unwrap();
    let mut counted = record(&[task("T-3", "todo"), task("T-8", "todo")]);
    counted.set_archived_count(1);
    assert_eq!(held.record, counted, "the archive's count kept in step");
    assert_eq!(
        held.changed_archive(),
        Some(&record(&[task("T-2", "done")]))
    );
    assert!(held.archive_first());
    let mut stamped = ChangeSet::default();
    stamped.change_archive_settings(numbered(1, &[]), numbered(2, &[]));
    assert!(stamped.touches_archive());
    let mut archive_held = data(&[], &[task("T-9", "done")]);
    stamped.apply_to_data(&mut archive_held).unwrap_err();
    let mut archive_held = crate::working::ChangeData::new(
        record(&[]),
        crate::working::WorkLocation {
            worktree: None,
            branch: None,
        },
        atm_common::ByteCount::default(),
        Box::new(|| Ok(numbered(1, &[task("T-9", "done")]))),
    );
    stamped.apply_to_data(&mut archive_held).unwrap();
    assert_eq!(
        archive_held.changed_archive(),
        Some(&numbered(2, &[task("T-9", "done")]))
    );
    let mut delete_only = ChangeSet::default();
    delete_only.remove(Working, task("T-1", "todo"), None);
    assert!(!delete_only.touches_archive());
}

#[test]
fn a_removal_of_a_task_changed_or_moved_since_or_into_a_place_holding_it_refuses_the_whole_set() {
    use super::TaskPlace::Working;
    let cases = [
        (task("T-1", "blocked"), None, Vec::new()),
        (
            task("T-1", "todo"),
            Some(task("T-1", "todo")),
            vec![task("T-1", "done")],
        ),
    ];
    for (held_as, into, archived) in cases {
        let mut changes = ChangeSet::default();
        changes.update(task("T-2", "todo"), task("T-2", "done"));
        changes.remove(Working, task("T-1", "todo"), into);
        let mut held = data(&[held_as.clone(), task("T-2", "todo")], &archived);
        let refused = changes.apply_to_data(&mut held).unwrap_err();
        assert!(matches!(refused, Error::Conflict(_)), "{refused}");
        assert_eq!(
            held.record,
            record(&[held_as, task("T-2", "todo")]),
            "nothing applied"
        );
        assert!(held.changed_archive().is_none());
    }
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
