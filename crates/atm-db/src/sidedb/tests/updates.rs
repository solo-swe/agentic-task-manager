use super::*;

fn with(task: &Task, field: &str, value: Value) -> Task {
    let mut json = serde_json::to_value(task).unwrap();
    json[field] = value;
    serde_json::from_value(json).unwrap()
}

fn task(store: &SidedbStore<InMemoryRepository>, n: u8) -> Task {
    store.get_task(&id(n)).unwrap().unwrap().clone()
}

fn written_by(store: &SidedbStore<InMemoryRepository>, who: &str) -> usize {
    let who = Some(who.to_owned());
    authors(store)
        .into_iter()
        .filter(|(_, last)| *last == who)
        .count()
}

#[test]
fn a_change_set_writes_what_the_same_change_writes_on_the_record_touching_only_its_tasks() {
    let mut whole = store_of(&document());
    let mut lean = store_of(&document());
    lean.write_as(&Actor::named("claude:a"));
    let before = task(&whole, 2);
    let after = with(
        &with(&before, "status", json!("done")),
        "dependencies",
        json!([]),
    );
    whole
        .change(&mut |work| {
            let at = work
                .tasks()
                .iter()
                .position(|t| t.id() == Some(&id(2)))
                .unwrap();
            work.tasks()[at] = after.clone();
            Ok(())
        })
        .unwrap();
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.update(before.clone(), after.clone());
        Ok(changes)
    })
    .unwrap();
    assert_eq!(read_again(&lean), read_again(&whole));
    assert_eq!(written_by(&lean, "claude:a"), 1, "only the one task's item");
    assert_eq!(task(&lean, 2).status().unwrap().as_str(), "done");
}

#[test]
fn a_dependency_added_by_a_change_set_is_linked_as_the_record_would_link_it() {
    let mut whole = store_of(&document());
    let mut lean = store_of(&document());
    let before = task(&whole, 1);
    let after = with(
        &before,
        "dependencies",
        json!(["01a00000-0000-7000-8000-000000000003"]),
    );
    whole
        .change(&mut |work| {
            work.tasks()[0] = after.clone();
            Ok(())
        })
        .unwrap();
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.update(before.clone(), after.clone());
        Ok(changes)
    })
    .unwrap();
    assert_eq!(read_again(&lean), read_again(&whole));
}

fn rels_of(store: &SidedbStore<InMemoryRepository>, number: i64) -> Vec<String> {
    let db = store.db().unwrap();
    let found = db
        .items()
        .ids(&Query::kind(schema::TASK).eq("number", number))
        .unwrap();
    db.items()
        .show(&found.entries)
        .unwrap()
        .flat_map(|i| {
            i.unwrap()
                .links()
                .map(|(_, l)| l.rel.clone())
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn tasks_a_change_set_makes_are_linked_to_each_other() {
    let mut lean = store_of(&document());
    let mut first = new_task(1);
    let second: Task = serde_json::from_value(json!({
        "id": "01a00000-0000-7000-8000-000000000008",
        "name": "Made beside it",
        "status": "todo",
        "number": 8,
        "dependencies": ["01a00000-0000-7000-8000-000000000007"],
    }))
    .unwrap();
    first = with(&first, "dependencies", json!([]));
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.create(first.clone());
        changes.create(second.clone());
        Ok(changes)
    })
    .unwrap();
    assert_eq!(rels_of(&lean, 8), [schema::DEPENDS_ON]);
}

fn new_task(depends_on: u8) -> Task {
    serde_json::from_value(json!({
        "id": "01a00000-0000-7000-8000-000000000007",
        "name": "Made by a change set",
        "status": "todo",
        "number": 7,
        "dependencies": [id(depends_on).as_str()],
    }))
    .unwrap()
}

fn next_after(settings: &ProjectRecord, next: u64) -> ProjectRecord {
    let mut after = settings.clone();
    after.set_next_number(next);
    after
}

#[test]
fn a_task_a_change_set_makes_and_the_settings_it_moves_are_written_as_the_record_would_write_them()
{
    let mut whole = store_of(&document());
    let mut lean = store_of(&document());
    let settings = lean.settings_record().unwrap().unwrap();
    whole
        .change(&mut |work| {
            work.tasks().push(new_task(1));
            work.record.set_next_number(8);
            Ok(())
        })
        .unwrap();
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.create(new_task(1));
        changes.change_settings(settings.clone(), next_after(&settings, 8));
        Ok(changes)
    })
    .unwrap();
    assert_eq!(read_again(&lean), read_again(&whole));
    assert_eq!(lean.record().unwrap().next_number(), Some(8));
    let highest = lean.highest_numbered().unwrap().unwrap();
    assert_eq!(
        highest.iter().map(Task::number).collect::<Vec<_>>(),
        [Some(7)]
    );
}

#[test]
fn a_change_set_whose_settings_changed_since_or_whose_new_task_is_there_writes_nothing() {
    let mut store = store_of(&document());
    let settings = store.settings_record().unwrap().unwrap();
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.change_settings(settings.clone(), next_after(&settings, 20));
            Ok(changes)
        })
        .unwrap();
    let held = read_again(&store);
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.create(new_task(1));
            changes.change_settings(settings.clone(), next_after(&settings, 8));
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(read_again(&store), held);
    let existing = task(&store, 2);
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.create(existing.clone());
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(read_again(&store), held);
}

#[test]
fn a_change_set_whose_task_changed_since_writes_nothing() {
    let mut store = store_of(&document());
    let read = task(&store, 2);
    rename(&mut store, 1, "Renamed meanwhile");
    let held = read_again(&store);
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.update(read.clone(), with(&read, "status", json!("done")));
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(read_again(&store), held);
    let gone = with(&read, "id", json!("01a00000-0000-7000-8000-000000000009"));
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.update(gone.clone(), with(&gone, "status", json!("done")));
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(read_again(&store), held);
}

#[test]
fn an_empty_change_set_or_a_refused_rule_writes_nothing() {
    let mut store = store_of(&document());
    let held = read_again(&store);
    store
        .write_changes(&mut || Ok(crate::ChangeSet::default()))
        .unwrap();
    assert_eq!(
        store
            .write_changes(&mut || Err(Error::Refused("no".into())))
            .unwrap_err(),
        Error::Refused("no".into())
    );
    assert_eq!(read_again(&store), held);
}

#[test]
fn a_change_set_updating_an_archived_task_is_refused_and_writes_nothing() {
    let mut store = store_of(&document());
    let held = read_again(&store);
    let task = store.record().unwrap().tasks()[0].clone();
    let mut after = task.clone();
    after.set_name("renamed");
    let refused = store.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.update(task.clone(), after.clone());
        changes.update_archived(task.clone(), after.clone());
        Ok(changes)
    });
    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("needs no archive")
    );
    assert_eq!(read_again(&store), held);
}

#[test]
fn a_removal_deletes_its_task_one_stale_or_into_an_archive_is_refused_and_writes_nothing() {
    use crate::TaskPlace::Working;
    let mut store = store_of(&document());
    let held = read_again(&store);
    let task = store.record().unwrap().tasks()[0].clone();
    let id = task.id().unwrap().clone();
    let mut stale = task.clone();
    stale.set_name("as it was once");
    for (before, into) in [(task.clone(), Some(task.clone())), (stale, None)] {
        let refused = store.write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.remove(Working, before.clone(), into.clone());
            Ok(changes)
        });
        assert!(refused.is_err());
        assert_eq!(read_again(&store), held);
    }
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.remove(Working, task.clone(), None);
            Ok(changes)
        })
        .unwrap();
    assert!(store.get_task(&id).unwrap().is_none());
    assert_eq!(store.record().unwrap().tasks().len(), held_tasks(&held) - 1);
}

fn held_tasks(document: &serde_json::Value) -> usize {
    document["tasks"].as_array().map_or(0, Vec::len)
}

#[test]
fn an_inbox_items_change_set_writes_it_as_the_inboxs() {
    let mut whole = store_of(&document());
    let mut lean = store_of(&document());
    add_item(&mut whole);
    add_item(&mut lean);
    let before = whole.get_task(&item_id()).unwrap().unwrap().clone();
    assert_eq!(before.collection(), Collection::Inbox);
    let after = with(&before, "name", json!("noted, edited"));
    whole
        .change(&mut |work| {
            let at = work
                .tasks()
                .iter()
                .position(|t| t.id() == Some(&item_id()))
                .unwrap();
            work.tasks()[at] = after.clone();
            Ok(())
        })
        .unwrap();
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.update(before.clone(), after.clone());
        Ok(changes)
    })
    .unwrap();
    assert_eq!(read_again(&lean), read_again(&whole));
    let edited = lean.get_task(&item_id()).unwrap().unwrap().clone();
    assert_eq!(
        (edited.name(), edited.collection()),
        (Some("noted, edited"), Collection::Inbox)
    );
}
