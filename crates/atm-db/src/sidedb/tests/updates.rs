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
