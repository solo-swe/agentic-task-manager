use super::*;
use crate::MemoryStore;
use serde_json::{Map, Value, json};

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn meta(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap()
}

fn views_of(store: MemoryStore) -> (StoreView, StoreView) {
    let shared = SharedStore::new(Box::new(store));
    (
        shared.filtered_view(Collection::Tasks),
        shared.filtered_view(Collection::Inbox),
    )
}

fn both() -> MemoryStore {
    MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "status": "todo"})),
            task(json!({"id": "IN-1", "status": "created", "collection": "inbox"})),
            task(json!({"id": "T-2", "status": "done"})),
        ],
        vec![
            task(json!({"id": "T-0", "status": "done"})),
            task(json!({"id": "IN-0", "status": "discarded", "collection": "inbox"})),
        ],
        &meta(&json!({"next_id": 3, "sprints": [{"id": "S1"}]})),
    )
    .unwrap()
}

fn ids(tasks: &[&Task]) -> Vec<String> {
    tasks.iter().map(|t| t.id().unwrap().to_string()).collect()
}

fn base_ids(view: &StoreView) -> Vec<String> {
    ids(&view.shared().store().list_tasks().unwrap())
}

#[test]
fn a_view_reads_its_collections_items_alone() {
    let (tasks, inbox) = views_of(both());
    assert_eq!(ids(&tasks.list_tasks().unwrap()), ["T-1", "T-2"]);
    assert_eq!(ids(&inbox.list_tasks().unwrap()), ["IN-1"]);
    assert_eq!(ids(&tasks.list_archived().unwrap()), ["T-0"]);
    assert_eq!(ids(&inbox.list_archived().unwrap()), ["IN-0"]);
    assert!(tasks.get_task(&tid("IN-1")).unwrap().is_none());
    assert!(inbox.get_task(&tid("IN-1")).unwrap().is_some());
    assert!(inbox.get_archived_task(&tid("T-0")).unwrap().is_none());
    assert!(inbox.get_archived_task(&tid("IN-0")).unwrap().is_some());
    assert_eq!(tasks.record().unwrap().collection(), Collection::Tasks);
    assert_eq!(inbox.record().unwrap().collection(), Collection::Inbox);
    assert_eq!(inbox.record().unwrap().next_number(), None);
    assert_eq!(tasks.vocabulary().unwrap().collection, Collection::Tasks);
    let vocabulary = inbox.vocabulary().unwrap();
    assert_eq!(vocabulary.collection, Collection::Inbox);
    assert_eq!(vocabulary.statuses[0].id, "created");
    assert_eq!(
        (tasks.collection(), inbox.collection()),
        (Collection::Tasks, Collection::Inbox)
    );
}

#[test]
fn a_views_lazy_reads_are_its_stores_of_its_own_items() {
    let store = MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "number": 1, "status": "todo"})),
            task(json!({"id": "IN-1", "number": 1, "status": "created", "collection": "inbox", "related": ["T-1"]})),
            task(json!({"id": "T-2", "number": 2, "status": "todo", "dependencies": ["T-1"]})),
        ],
        Vec::new(),
        &Map::new(),
    )
    .unwrap()
    .reading_lazily();
    let (tasks, inbox) = views_of(store);
    let found = |read: Option<Result<Vec<Task>>>| -> Vec<String> {
        let read = read.unwrap().unwrap();
        ids(&read.iter().collect::<Vec<_>>())
    };
    assert_eq!(found(tasks.tasks_numbered(1)), ["T-1"]);
    assert_eq!(found(inbox.tasks_numbered(1)), ["IN-1"]);
    assert_eq!(found(tasks.tasks_naming(&tid("T-1"))), ["T-2"]);
    assert_eq!(found(inbox.tasks_naming(&tid("T-1"))), ["IN-1"]);
    assert_eq!(found(tasks.read_tasks(&[tid("T-1"), tid("IN-1")])), ["T-1"]);
}

#[test]
fn a_views_search_is_its_stores_of_its_own_items() {
    let store = MemoryStore::new(
        vec![
            task(json!({"id": "T-1", "name": "Board filter"})),
            task(json!({"id": "IN-1", "name": "Board idea", "collection": "inbox"})),
            task(json!({"id": "T-2", "name": "Timeline", "description": "on the board"})),
        ],
        vec![task(json!({"id": "T-0", "name": "Old board"}))],
        &Map::new(),
    )
    .unwrap();
    let (tasks, inbox) = views_of(store);
    let board = atm_common::search::SearchText::parse("board").unwrap();
    assert_eq!(tasks.search(&board).unwrap(), [tid("T-1"), tid("T-2")]);
    assert_eq!(inbox.search(&board).unwrap(), [tid("IN-1")]);
    assert_eq!(
        tasks.shared().store().search(&board).unwrap(),
        [tid("T-1"), tid("IN-1"), tid("T-2")],
        "the store's, of both collections, in its order"
    );
}

#[test]
fn a_write_through_a_view_keeps_the_other_collections_items() {
    let (mut tasks, mut inbox) = views_of(both());
    let mut again = inbox.shared().filtered_view(Collection::Inbox);
    assert_eq!(again.list_tasks().unwrap().len(), 1);
    inbox
        .change(&mut |work| {
            assert_eq!(work.record.tasks().len(), 1, "only its own items");
            work.tasks()
                .push(task(json!({"id": "IN-2", "status": "created"})));
            Ok(())
        })
        .unwrap();
    assert_eq!(ids(&inbox.list_tasks().unwrap()), ["IN-1", "IN-2"]);
    let stored = inbox.shared().store();
    let added = stored.get_task(&tid("IN-2")).unwrap().unwrap();
    assert_eq!(
        added.collection(),
        Collection::Inbox,
        "the view's collection"
    );
    drop(stored);
    assert_eq!(base_ids(&inbox), ["T-1", "T-2", "IN-1", "IN-2"]);
    assert_eq!(again.list_tasks().unwrap().len(), 1, "read before");
    again.refresh();
    assert_eq!(
        again.list_tasks().unwrap().len(),
        2,
        "and again once refreshed"
    );
    tasks
        .change(&mut |work| {
            work.tasks().retain(|t| t.id() != Some(&tid("T-2")));
            work.tasks()
                .push(task(json!({"id": "T-3", "status": "todo"})));
            Ok(())
        })
        .unwrap();
    assert_eq!(ids(&tasks.list_tasks().unwrap()), ["T-1", "T-3"]);
    assert_eq!(base_ids(&tasks), ["T-1", "T-3", "IN-1", "IN-2"]);
    let stored = tasks.shared().store();
    let new = serde_json::to_value(stored.get_task(&tid("T-3")).unwrap().unwrap()).unwrap();
    assert_eq!(
        new,
        json!({"id": "T-3", "status": "todo"}),
        "a task says no collection"
    );
}

#[test]
fn a_change_set_through_a_view_is_its_stores_and_the_view_reads_it_after() {
    let (mut tasks, mut inbox) = views_of(both());
    let item = inbox.get_task(&tid("IN-1")).unwrap().unwrap().clone();
    let mut edited = serde_json::to_value(&item).unwrap();
    edited["name"] = json!("Edited");
    let edited: Task = serde_json::from_value(edited).unwrap();
    inbox
        .write_changes(&mut || {
            let mut changes = ChangeSet::default();
            changes.update(item.clone(), edited.clone());
            Ok(changes)
        })
        .unwrap();
    assert_eq!(
        inbox.get_task(&tid("IN-1")).unwrap().unwrap().name(),
        Some("Edited")
    );
    assert_eq!(base_ids(&inbox), ["T-1", "IN-1", "T-2"]);
    let stale = tasks
        .write_changes(&mut || {
            let mut changes = ChangeSet::default();
            changes.update(item.clone(), edited.clone());
            Ok(changes)
        })
        .unwrap_err();
    assert!(matches!(stale, atm_common::Error::Conflict(_)), "{stale}");
}

#[test]
fn a_view_refuses_what_its_collection_cant_do_and_writes_nothing() {
    let (mut tasks, mut inbox) = views_of(both());
    let before = tasks.stamp();
    let moved = tasks
        .change(&mut |work| {
            work.tasks()[0].set_collection(Collection::Inbox);
            Ok(())
        })
        .unwrap_err();
    assert!(
        moved.to_string().contains("stays in its collection"),
        "{moved}"
    );
    let settings = inbox
        .change(&mut |work| {
            work.record.set_archived_count(1);
            work.record
                .set_key(atm_common::ProjectKey::parse("NEW").unwrap(), &[]);
            Ok(())
        })
        .unwrap_err();
    assert_eq!(
        settings.to_string(),
        "the inbox collection has no settings of its own: change them on the tasks"
    );
    assert_eq!(tasks.stamp(), before, "nothing written");
    assert_eq!(tasks.record().unwrap().next_id(), Some(3));
    inbox
        .change(&mut |work| {
            work.record.set_next_id(9);
            work.record.set_archived_count(4);
            Ok(())
        })
        .unwrap();
    assert_eq!(tasks.shared().store().record().unwrap().next_id(), Some(9));
    assert_eq!(
        tasks.record().unwrap().next_id(),
        Some(3),
        "read before the inbox's write"
    );
    tasks.refresh();
    assert_eq!(tasks.record().unwrap().next_id(), Some(9));
}

#[test]
fn a_views_archive_holds_its_own_items_and_keeps_the_others() {
    let (tasks, mut inbox) = views_of(both());
    inbox
        .change(&mut |work| {
            work.moving_into_archive();
            let item = work.tasks().remove(0);
            work.archive()?.tasks_mut().push(item);
            Ok(())
        })
        .unwrap();
    assert_eq!(ids(&inbox.list_tasks().unwrap()), Vec::<String>::new());
    assert_eq!(ids(&inbox.list_archived().unwrap()), ["IN-0", "IN-1"]);
    let stored = tasks.shared().store();
    assert_eq!(
        ids(&stored.list_archived().unwrap()),
        ["T-0", "IN-0", "IN-1"]
    );
    drop(stored);
    assert_eq!(ids(&tasks.list_archived().unwrap()), ["T-0"]);
}

#[test]
fn what_the_store_derives_is_the_views_own() {
    let counts = BTreeMap::from([(SprintId::parse("S1").unwrap(), KindCounts::default())]);
    let store = both()
        .with_ready(vec![tid("T-1"), tid("IN-1")])
        .with_sprint_counts(counts.clone())
        .with_here("/main", "main")
        .with_copy("/other", Some("feature"), both());
    let (tasks, inbox) = views_of(store);
    assert_eq!(tasks.ready_tasks().unwrap().unwrap(), [tid("T-1")]);
    assert_eq!(inbox.ready_tasks().unwrap().unwrap(), [tid("IN-1")]);
    assert_eq!(tasks.sprint_counts().unwrap().unwrap(), counts);
    assert!(inbox.sprint_counts().is_none(), "the inbox has no sprints");
    let copied: Vec<String> = inbox
        .copy_tasks("/other")
        .iter()
        .map(|t| t.id().unwrap().to_string())
        .collect();
    assert_eq!(copied, ["IN-1"]);
    let copy = tasks.copy_store("/other").unwrap();
    assert_eq!(ids(&copy.list_tasks().unwrap()), ["T-1", "T-2"]);
    assert_eq!(tasks.working_copy(), Some(Path::new("/main")));
    assert_eq!(tasks.stamp(), inbox.stamp(), "the store's stamp");
}

#[test]
fn a_view_gives_its_own_tasks_history_from_the_store() {
    use atm_common::revision_history::{RevisionName, TaskRevision};
    let revision = |name: &str| TaskRevision {
        name: RevisionName::of(name),
        author: Some(atm_common::Actor::named("Ada")),
        at: None,
        changed: None,
    };
    let store = both().with_history([
        (tid("T-1"), vec![revision("2"), revision("1")]),
        (tid("IN-1"), vec![revision("3")]),
    ]);
    let (tasks, inbox) = views_of(store);
    let limit = std::num::NonZeroU32::MIN;
    let names = |view: &StoreView, task: &str| -> atm_common::Result<(Vec<String>, bool)> {
        let history = view.task_history(&tid(task), limit).unwrap()?;
        Ok((
            history
                .revisions
                .iter()
                .map(|r| r.name.as_str().to_owned())
                .collect(),
            history.more,
        ))
    };
    assert_eq!(names(&tasks, "T-1").unwrap(), (vec!["2".to_owned()], true));
    assert_eq!(
        names(&inbox, "IN-1").unwrap(),
        (vec!["3".to_owned()], false)
    );
    assert_eq!(names(&tasks, "T-2").unwrap(), (Vec::new(), false));
    assert!(matches!(
        names(&tasks, "IN-1"),
        Err(atm_common::Error::NotFound(_))
    ));
    let (plain, _) = views_of(both());
    assert!(plain.task_history(&tid("T-1"), limit).is_none());
}

#[test]
fn a_view_lists_its_own_items_clashes_and_settles_through_the_store() {
    use atm_common::clash::{ClashField, ClashId, ClashValue, FieldClash};
    let clash = |id: &str, task: &str| FieldClash {
        id: ClashId::of(id),
        task: tid(task),
        field: ClashField::of("name"),
        kept: Some(ClashValue::Text("kept".into())),
        sides: Vec::new(),
    };
    let store = both().with_clashes(vec![clash("c1", "T-1"), clash("c2", "IN-1")]);
    let (mut tasks, inbox) = views_of(store);
    let listed = |view: &StoreView| -> Vec<String> {
        view.clashes()
            .unwrap()
            .iter()
            .map(|c| c.id.as_str().to_owned())
            .collect()
    };
    assert_eq!(listed(&tasks), ["c1"]);
    assert_eq!(listed(&inbox), ["c2"]);
    tasks
        .settle(&ClashId::of("c1"), Some(&ClashValue::Text("mine".into())))
        .unwrap();
    assert_eq!(listed(&tasks), Vec::<String>::new());
    assert!(matches!(
        tasks.settle(&ClashId::of("c1"), None),
        Err(atm_common::Error::Conflict(_))
    ));
    let (mut plain, _) = views_of(both());
    assert_eq!(listed(&plain), Vec::<String>::new());
    assert!(matches!(
        plain.settle(&ClashId::of("c1"), None),
        Err(atm_common::Error::NotFound(_))
    ));
}
