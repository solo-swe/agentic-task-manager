use super::*;

fn with(task: &Task, field: &str, value: Value) -> Task {
    let mut json = serde_json::to_value(task).unwrap();
    json[field] = value;
    serde_json::from_value(json).unwrap()
}

fn task(store: &SidedbStore<InMemoryRepository>, n: u8) -> Task {
    working_task(store, &id(n)).unwrap().unwrap()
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
    let mut lean = store_of(&document()).written_by(Some(&Actor::named("claude:a")));
    let before = task(&lean, 2);
    let after = with(
        &with(&before, "status", json!("done")),
        "dependencies",
        json!([]),
    );
    change(&mut whole, &mut |work| {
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
    let before = task(&lean, 1);
    let after = with(
        &before,
        "dependencies",
        json!(["01a00000-0000-7000-8000-000000000003"]),
    );
    change(&mut whole, &mut |work| {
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

#[test]
fn a_batchs_writes_are_each_kept_as_they_come_and_read_back_at_once() {
    use crate::interface::Dao;
    let store = store_of(&document());
    let renamed = store
        .batch(|| {
            let mut dao = store.task_dao()?;
            let held = dao.read(&id(1))?.unwrap();
            dao.update(&with(&held, "name", json!("Renamed")))?;
            dao.delete(&id(2))?;
            Ok(dao.read(&id(1))?.and_then(|t| t.name().map(String::from)))
        })
        .unwrap();
    assert_eq!(renamed.as_deref(), Some("Renamed"));
    assert_eq!(task(&store, 1).name(), Some("Renamed"));
    assert!(working_task(&store, &id(2)).unwrap().is_none());
    let refused = store
        .batch(|| -> Result<()> { Err(Error::failed("the work failed")) })
        .unwrap_err();
    assert_eq!(refused.to_string(), "the work failed");
}

fn rels_of(store: &SidedbStore<InMemoryRepository>, number: i64) -> Vec<String> {
    let db = store.data().unwrap();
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
    let settings = held_settings(&lean).unwrap();
    change(&mut whole, &mut |work| {
        work.tasks().push(new_task(1));
        work.record.set_next_number(8);
        Ok(())
    })
    .unwrap();
    lean.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.create(new_task(1));
        changes.change_settings(&settings, &next_after(&settings, 8));
        Ok(changes)
    })
    .unwrap();
    assert_eq!(read_again(&lean), read_again(&whole));
    assert_eq!(held_settings(&lean).unwrap().next_number(), Some(8));
    let highest =
        crate::task_reads::highest_numbered(&lean.task_dao().unwrap(), Collection::Tasks).unwrap();
    assert_eq!(highest.and_then(|t| t.number()), Some(7));
}

#[test]
fn a_change_set_whose_settings_changed_since_or_whose_new_task_is_there_writes_nothing() {
    let mut store = store_of(&document());
    let settings = held_settings(&store).unwrap();
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.change_settings(&settings, &next_after(&settings, 20));
            Ok(changes)
        })
        .unwrap();
    let held = read_again(&store);
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.create(new_task(1));
            changes.change_settings(&settings, &next_after(&settings, 8));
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
fn a_change_set_from_a_stale_read_merges_another_field_and_refuses_one_changed_since() {
    let mut store = store_of(&document());
    let read = task(&store, 2);
    assert!(read.version().is_some(), "read at the store's version");
    rename(&mut store, 1, "Renamed meanwhile");
    assert_eq!(task(&store, 2).name(), Some("Renamed meanwhile"));
    let mut described = read.clone();
    described.set_description("Described from the old read");
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.update(read.clone(), described.clone());
            Ok(changes)
        })
        .unwrap();
    let merged = task(&store, 2);
    assert_eq!(
        (merged.name(), merged.description()),
        (
            Some("Renamed meanwhile"),
            Some("Described from the old read")
        ),
        "the other writer's name kept, this one's description written"
    );
    let held = read_again(&store);
    let mut renamed = read.clone();
    renamed.set_name("Renamed from the old read");
    let refused = store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.update(read.clone(), renamed.clone());
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert!(refused.to_string().contains("name"), "{refused}");
    assert_eq!(read_again(&store), held, "nothing written");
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

fn refused_and_nothing_written(
    store: &SidedbStore<InMemoryRepository>,
    write: impl FnOnce() -> Result<()>,
) {
    let held = read_again(store);
    let refused = write().unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(read_again(store), held, "nothing written");
}

#[test]
fn a_dao_write_of_a_record_changed_since_it_was_read_is_refused_and_writes_nothing() {
    use crate::interface::Dao;
    let store = store_of(&document());

    let read = store.task_dao().unwrap().read(&id(2)).unwrap().unwrap();
    let mut meanwhile = read.clone();
    meanwhile.set_name("by another");
    store.task_dao().unwrap().update(&meanwhile).unwrap();
    let mut mine = read;
    mine.set_name("by me");
    refused_and_nothing_written(&store, || store.task_dao()?.update(&mine).map(drop));

    let p1 = atm_common::ProjectUid::parse("abcd1234").unwrap();
    let read = store.project_dao().unwrap().read(&p1).unwrap().unwrap();
    let with_logo = |path: &str| {
        let mut record = ProjectRecord::of(read.clone(), Vec::new());
        record.set_logo(path);
        record.info().clone()
    };
    store
        .project_dao()
        .unwrap()
        .update(&with_logo("by-another.svg"))
        .unwrap();
    let mine = with_logo("by-me.svg");
    refused_and_nothing_written(&store, || store.project_dao()?.update(&mine).map(drop));

    let s1 = atm_common::SprintId::parse("S1").unwrap();
    let read = store.sprint_dao().unwrap().read(&s1).unwrap().unwrap();
    let mut meanwhile = read.clone();
    meanwhile.set_goal(Some("by another".into()));
    store.sprint_dao().unwrap().update(&meanwhile).unwrap();
    let mut mine = read;
    mine.set_goal(Some("by me".into()));
    refused_and_nothing_written(&store, || store.sprint_dao()?.update(&mine).map(drop));

    let r1 = atm_common::ReleaseId::parse("1.0").unwrap();
    store
        .release_dao()
        .unwrap()
        .create(&atm_common::Release::planned(r1.clone()))
        .unwrap();
    let read = store.release_dao().unwrap().read(&r1).unwrap().unwrap();
    let mut meanwhile = read.clone();
    meanwhile.set_name(Some("by another".into()));
    store.release_dao().unwrap().update(&meanwhile).unwrap();
    let mut mine = read;
    mine.set_name(Some("by me".into()));
    refused_and_nothing_written(&store, || store.release_dao()?.update(&mine).map(drop));
}

#[test]
fn a_dao_write_of_a_record_read_again_after_another_write_goes_through() {
    use crate::interface::Dao;
    let store = store_of(&document());
    let mut meanwhile = store.task_dao().unwrap().read(&id(2)).unwrap().unwrap();
    meanwhile.set_name("by another");
    store.task_dao().unwrap().update(&meanwhile).unwrap();
    let mut mine = store.task_dao().unwrap().read(&id(2)).unwrap().unwrap();
    mine.set_name("by me");
    let written = store.task_dao().unwrap().update(&mine).unwrap();
    assert_eq!(written.name(), Some("by me"));
    let read = store.task_dao().unwrap().read(&id(2)).unwrap().unwrap();
    let built = with(&read, "name", json!("from a record built, not read"));
    assert!(
        built.version().is_none(),
        "a record built arrives with no version"
    );
    assert_eq!(
        store.task_dao().unwrap().update(&built).unwrap().name(),
        Some("from a record built, not read"),
        "a record with no version is checked against what the store holds now"
    );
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
    let task = crate::test_support::held_tasks(&store)[0].clone();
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
    let task = crate::test_support::held_tasks(&store)[0].clone();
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
    assert!(working_task(&store, &id).unwrap().is_none());
    assert_eq!(
        crate::test_support::held_tasks(&store).len(),
        held_tasks(&held) - 1
    );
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
    let before = working_task(&lean, &item_id()).unwrap().unwrap();
    assert_eq!(before.collection(), Collection::Inbox);
    let after = with(&before, "name", json!("noted, edited"));
    change(&mut whole, &mut |work| {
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
    let edited = working_task(&lean, &item_id()).unwrap().unwrap();
    assert_eq!(
        (edited.name(), edited.collection()),
        (Some("noted, edited"), Collection::Inbox)
    );
}
