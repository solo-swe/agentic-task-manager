use std::time::Duration;

use atm_common::{Actor, Instant};
use atm_fs::sidedb::scalar;
use serde_json::{Value, json};
use sidedb::{
    ChangesQuery, Event, EventQuery, InMemoryRepository, Query, Scalar, SyncOptions, Update,
};

use super::*;
use crate::Replica as _;
use crate::test_support::ChangeSetStore;
use crate::test_support::{
    change, held_record, held_settings, held_tasks, held_vocabulary, ready_of, sprint_kinds,
    tasks_of, told, working_task,
};

mod pages;
mod updates;

fn json_field(value: &sidedb::Value) -> Value {
    scalar::from_scalar(&scalar::field_scalar(value)).unwrap()
}

fn document() -> Value {
    json!({
        "meta": {
            "id": "abcd1234",
            "key": "ATM",
            "format": 2,
            "next_number": 4,
            "statuses": [
                {"id": "todo", "label": "To do", "kind": "todo"},
                {"id": "in_progress", "label": "In progress", "kind": "active"},
                {"id": "done", "label": "Done", "kind": "done"}
            ],
            "sprints": [{"id": "S1", "state": "active"}],
            "future": {"kept": true}
        },
        "tasks": [
            {"id": "01a00000-0000-7000-8000-000000000001", "number": 1, "name": "first", "type": "feature",
             "status": "done", "sprint": "S1", "description": "Done *first*", "odd": [1, 2]},
            {"id": "01a00000-0000-7000-8000-000000000002", "number": 2, "name": "second", "type": "feature",
             "status": "todo", "sprint": "S1", "dependencies": ["01a00000-0000-7000-8000-000000000001"]},
            {"id": "01a00000-0000-7000-8000-000000000003", "number": 3, "name": "third", "type": "bug",
             "status": "todo", "dependencies": ["01a00000-0000-7000-8000-000000000002"]}
        ]
    })
}

fn store_of(document: &Value) -> SidedbStore<InMemoryRepository> {
    let mut store = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    store.create(&record(document)).unwrap();
    store
}

fn record(document: &Value) -> ProjectRecord {
    serde_json::from_value(document.clone()).expect("a record")
}

fn project_of(value: Value) -> atm_common::Project {
    serde_json::from_value(value).expect("a project")
}

#[test]
fn a_deleted_task_should_be_kept_out_of_reads_and_made_again_over_its_deletion() {
    let mut two = document();
    two["tasks"].as_array_mut().unwrap().truncate(2);
    let store = store_of(&two);
    crate::test_support::a_deleted_task_should_be_kept_out_of_reads_and_made_again_over_its_deletion(
        store.task_dao().unwrap(),
        &atm_common::TaskId::parse("01a00000-0000-7000-8000-000000000001").unwrap(),
    );
}

#[test]
fn the_project_is_its_item_with_its_statuses_and_no_sprint() {
    use crate::interface::Dao;
    let store = store_of(&json!({
        "meta": {
            "id": "p1", "project": "P", "key": "PRJ",
            "statuses": [{"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "done", "kind": "done"}],
            "sprints": [{"id": "S1"}]
        },
        "tasks": []
    }));
    let p1 = atm_common::ProjectUid::parse("p1").unwrap();
    let statuses =
        |store: &SidedbStore<InMemoryRepository>| count(store, &Query::kind(schema::STATUS));
    {
        let dao = store.project_dao().unwrap();
        let read = dao.read(&p1).unwrap().expect("the project");
        let ids: Vec<Option<&str>> = read.status_entries().map(|s| s.id()).collect();
        assert_eq!(ids, [Some("todo"), Some("doing"), Some("done")]);
        assert_eq!(
            dao.list(&crate::record_query::Query::new(), None)
                .unwrap()
                .entries,
            [read]
        );
    }
    let fewer = project_of(json!({
        "id": "p1", "project": "Renamed", "key": "PRJ",
        "statuses": [{"id": "open", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "closed", "kind": "done"}]
    }));
    let written = store.project_dao().unwrap().update(&fewer).unwrap();
    assert_eq!(written, fewer);
    assert_eq!(statuses(&store), 3, "a status item each");
    let sprints: Vec<String> = held_settings(&store)
        .unwrap()
        .sprint_entries()
        .map(|s| s.id().to_string())
        .collect();
    assert_eq!(sprints, ["S1"], "the sprint kept");
    let mut dao = store.project_dao().unwrap();
    assert!(matches!(
        dao.create(&project_of(json!({"id": "p2"}))),
        Err(Error::Conflict(_))
    ));
    assert!(matches!(
        dao.update(&project_of(json!({"id": "p2"}))),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(dao.delete(&p1), Err(Error::Invalid(_))));
}

#[test]
fn sprints_are_its_items_kept_in_order_read_changed_and_deleted_by_their_ids() {
    crate::interface::tests::sprints_are_kept_in_order_read_changed_and_deleted_by_their_ids(
        &mut store_of(&document()),
    );
}

#[test]
fn releases_are_its_items_listed_with_a_condition_an_order_and_in_pages() {
    crate::interface::tests::releases_are_listed_with_a_condition_an_order_and_in_pages(
        &mut store_of(&document()),
    );
}

#[test]
fn a_count_is_its_index_count_of_what_the_list_holds() {
    crate::interface::tests::a_count_is_what_the_list_holds_whatever_its_limit(&mut store_of(
        &json!({
            "meta": {"id": "p1", "project": "Contract", "sprints": [{"id": "S1"}]},
            "tasks": [{"id": "T-1", "status": "done"}, {"id": "T-2"}]
        }),
    ));
}

#[test]
fn changes_since_a_cursor_tell_of_each_write_after_it() {
    crate::interface::tests::changes_since_a_cursor_tell_of_each_write_after_it(&mut store_of(
        &document(),
    ));
}

#[test]
fn each_dao_tells_each_record_written_since_as_it_is_now() {
    use crate::interface::Dao;
    use crate::record_query::Change;
    let store = store_of(&document());
    let since = store.cursor().unwrap();
    let mut tasks = store.task_dao().unwrap();
    let made = tasks
        .create(&serde_json::from_value(json!({"id": "T-9", "name": "new"})).unwrap())
        .unwrap();
    let mut renamed = made.clone();
    renamed.set_name("renamed");
    let renamed = tasks.update(&renamed).unwrap();
    assert_eq!(
        tasks.changes(&since).unwrap().changes,
        [Change::Kept(renamed)],
        "the task once, as it is now"
    );
    let at_rename = tasks.changes(&since).unwrap().cursor;
    let id = atm_common::TaskId::parse("T-9").unwrap();
    tasks.delete(&id).unwrap();
    assert_eq!(
        tasks.changes(&at_rename).unwrap().changes,
        [Change::Removed(id)]
    );
    let sprints = store.sprint_dao().unwrap();
    assert_eq!(
        sprints.changes(&since).unwrap().changes,
        [],
        "no sprint written"
    );
    let since = store.cursor().unwrap();
    let goal: atm_common::Sprint =
        serde_json::from_value(json!({"id": "S1", "state": "active", "goal": "Ship"})).unwrap();
    let mut sprints = store.sprint_dao().unwrap();
    let goal = sprints.update(&goal).unwrap();
    assert_eq!(
        sprints.changes(&since).unwrap().changes,
        [Change::Kept(goal)]
    );
    let projects = store.project_dao().unwrap();
    assert_eq!(
        projects.changes(&since).unwrap().changes,
        [],
        "the project untouched"
    );
}

#[test]
fn every_task_is_working_so_a_list_of_the_archive_is_empty() {
    use crate::change_set::TaskPlace::{Archive, Working};
    use crate::interface::Dao;
    use crate::record_query::Query as Asked;
    let store = store_of(&document());
    let dao = store.task_dao().unwrap();
    let numbers = |query: &Asked| -> Vec<u64> {
        dao.list(query, None)
            .unwrap()
            .entries
            .iter()
            .filter_map(Task::number)
            .collect()
    };
    assert_eq!(numbers(&Asked::new()), [1, 2, 3]);
    assert_eq!(
        numbers(&Asked::new().in_places(&[Working, Archive])),
        [1, 2, 3]
    );
    assert_eq!(
        numbers(&Asked::new().in_places(&[Archive])),
        Vec::<u64>::new()
    );
}

fn count(store: &SidedbStore<InMemoryRepository>, query: &Query) -> usize {
    store.data().unwrap().items().count(query).unwrap()
}

fn id(n: u8) -> atm_common::TaskId {
    atm_common::TaskId::parse(&format!("01a00000-0000-7000-8000-00000000000{n}")).unwrap()
}

fn read_again(store: &SidedbStore<InMemoryRepository>) -> Value {
    serde_json::to_value(held_record(store)).unwrap()
}

fn authors(store: &SidedbStore<InMemoryRepository>) -> Vec<(Option<String>, Option<String>)> {
    let name = |author: Option<&Author>| author.map(|a| a.name.clone());
    let mut found = Vec::new();
    for update in store.data().unwrap().changes(&ChangesQuery::new()).unwrap() {
        if let Update::Item { item, .. } = update.unwrap() {
            found.push((name(item.created_by()), name(item.last_updated_by())));
        }
    }
    found
}

#[test]
fn each_write_is_recorded_as_atms_actor() {
    let mut store = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    store = store.written_by(Some(&atm_common::Actor::named("Ada")));
    store.create(&record(&document())).unwrap();
    let ada = Some("Ada".to_owned());
    assert!(
        authors(&store)
            .iter()
            .all(|(created, last)| (created, last) == (&ada, &ada)),
        "{:?}",
        authors(&store)
    );
    store = store.written_by(Some(&atm_common::Actor::named("claude:1234abcd")));
    change(&mut store, &mut |work| {
        let task = &mut work.tasks()[0];
        let mut value = serde_json::to_value(&*task).unwrap();
        value["name"] = json!("Renamed");
        *task = serde_json::from_value(value).unwrap();
        Ok(())
    })
    .unwrap();
    let agent = Some("claude:1234abcd".to_owned());
    let changed: Vec<_> = authors(&store)
        .into_iter()
        .filter(|(_, last)| *last == agent)
        .collect();
    assert_eq!(changed, [(ada, agent)], "the one task renamed");
    assert_eq!(tasks_of(&store).unwrap()[0].name(), Some("Renamed"));
}

#[test]
fn a_tasks_history_lists_its_revisions_newest_first_by_who_wrote_them() {
    let mut store = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    store = store.written_by(Some(&Actor::named("Ada")));
    store.create(&record(&document())).unwrap();
    store = store.written_by(Some(&Actor::named("claude:1234abcd")));
    rename(&mut store, 0, "Renamed");
    let limit = |n| std::num::NonZeroU32::new(n).unwrap();
    let latest = store.task_history(&id(1), limit(1)).unwrap().unwrap();
    assert_eq!(latest.revisions.len(), 1);
    let newest = &latest.revisions[0];
    assert_eq!(newest.author, Some(Actor::named("claude:1234abcd")));
    let changed: Vec<&str> = newest
        .changed
        .iter()
        .flatten()
        .map(atm_common::revision_history::RevisionField::as_str)
        .collect();
    assert!(changed.contains(&"name"), "{changed:?}");
    assert!(newest.at.is_some());
    assert!(!latest.trimmed);
    let untouched = store.task_history(&id(3), limit(9)).unwrap().unwrap();
    assert_ne!(untouched.revisions.len(), 0);
    assert!(!untouched.more);
    assert!(
        untouched
            .revisions
            .iter()
            .all(|r| r.author == Some(Actor::named("Ada"))),
        "{untouched:?}"
    );
    let one = store.task_history(&id(3), limit(1)).unwrap().unwrap();
    assert_eq!(
        (one.revisions.len(), one.more),
        (1, untouched.revisions.len() > 1)
    );
    let missing = atm_common::TaskId::parse("01a00000-0000-7000-8000-000000000009").unwrap();
    assert!(matches!(
        store.task_history(&missing, limit(1)),
        Some(Err(Error::NotFound(_)))
    ));
}

#[test]
fn a_record_is_kept_whole_as_items_and_read_back() {
    let store = store_of(&document());
    assert!(store.exists());
    let record = serde_json::to_value(held_record(&store)).unwrap();
    assert_eq!(
        record["meta"].get("future"),
        None,
        "a record holds only what atm knows"
    );
    assert_eq!(
        record["meta"]["statuses"],
        document()["meta"]["statuses"],
        "in their order"
    );
    assert_eq!(record["tasks"].as_array().unwrap().len(), 3);
    let first = &record["tasks"][0];
    assert_eq!(first["description"], "Done *first*");
    assert_eq!(
        (first.get("key"), &first["status"]),
        (None, &json!("done")),
        "the store's own fields aren't the task's, and its status reads back as its ID"
    );
    assert_eq!(read_again(&store), record);
    assert_eq!(held_vocabulary(&store).unwrap().statuses.len(), 3);
    assert_eq!(
        working_task(&store, &id(2)).unwrap().unwrap().id(),
        Some(&id(2))
    );
    assert_eq!(
        crate::test_support::archived_of(&store).unwrap(),
        Vec::<Task>::new()
    );
    assert!(
        crate::test_support::archived_task_of(&store, &id(1))
            .unwrap()
            .is_none()
    );
    assert_eq!(store.archive_record().unwrap(), ProjectRecord::new());
}

#[test]
fn ready_tasks_and_a_sprints_counts_come_from_sidedb() {
    let store = store_of(&document());
    let db = store.data().unwrap();
    let ready = db
        .items()
        .ids(&Query::kind("task").eq("ready", true))
        .unwrap();
    let keys: Vec<Value> = db
        .items()
        .show(&ready.entries)
        .unwrap()
        .map(|i| json_field(i.unwrap().field("key").unwrap()))
        .collect();
    assert_eq!(
        keys,
        [json!("ATM-2")],
        "its dependency done; ATM-3 waits on it"
    );
    let sprint = db
        .items()
        .ids(&Query::kind("sprint").eq("id", "S1"))
        .unwrap();
    let sprint = db
        .items()
        .show(&sprint.entries)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(sprint.derived_field("tasks"), Some(&Scalar::Int(2)));
    assert_eq!(sprint.derived_field("done"), Some(&Scalar::Int(1)));
    assert_eq!(sprint.derived_field("open"), Some(&Scalar::Int(1)));
    assert_eq!(ready_of(&store).unwrap(), [id(2)]);
    let counts = sprint_kinds(&store).unwrap();
    assert_eq!(
        counts.into_iter().collect::<Vec<_>>(),
        [
            (("S1".to_owned(), "done"), 1),
            (("S1".to_owned(), "todo"), 1)
        ]
    );
}

fn keys_of(store: &SidedbStore<InMemoryRepository>, query: &Query) -> Vec<String> {
    let db = store.data().unwrap();
    let ids = db.items().ids(query).unwrap();
    let mut keys: Vec<String> = db
        .items()
        .show(&ids.entries)
        .unwrap()
        .map(|i| {
            json_field(i.unwrap().field("key").unwrap())
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    keys.sort();
    keys
}

#[test]
fn blocked_tasks_and_open_issues_are_kept_to_query_by() {
    let mut document = document();
    document["meta"]["statuses"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "blocked", "label": "Blocked", "kind": "blocked"}));
    let tasks = document["tasks"].as_array_mut().unwrap();
    tasks.push(
        json!({"id": "01a00000-0000-7000-8000-000000000004", "number": 4, "name": "fourth",
        "type": "bug", "status": "blocked"}),
    );
    tasks[1]["comments"] = json!([
        {"id": "c1", "at": "2026-12-22T10:00:00Z", "text": "a?", "issue": true},
        {"id": "c2", "at": "2026-12-22T10:01:00Z", "text": "b?", "issue": true},
        {"id": "c3", "at": "2026-12-22T10:02:00Z", "reply_to": "c2", "resolved": true},
        {"id": "c4", "at": "2026-12-22T10:03:00Z", "text": "fyi"}
    ]);
    let store = store_of(&document);
    assert_eq!(
        keys_of(&store, &Query::kind("task").eq("blocked", true)),
        ["ATM-3", "ATM-4"],
        "ATM-3 waits on ATM-2; ATM-4 is blocked; ATM-2 is ready"
    );
    assert_eq!(
        keys_of(&store, &Query::kind("task").eq("open_issues", 1)),
        ["ATM-2"]
    );
    assert_eq!(
        keys_of(&store, &Query::kind("task").eq("open_issues", 0)),
        ["ATM-1", "ATM-3", "ATM-4"]
    );
    assert_eq!(
        working_task(&store, &id(2))
            .unwrap()
            .unwrap()
            .comments()
            .count(),
        4,
        "the store's own field isn't the task's"
    );
}

#[test]
fn a_tasks_events_are_derived_from_the_times_it_records() {
    let mut document = document();
    let tasks = document["tasks"].as_array_mut().unwrap();
    tasks[0]["created_at"] = json!("2026-12-20T09:00:00Z");
    tasks[0]["created_by"] = json!("Ada");
    tasks[0]["started_at"] = json!("2026-12-21T09:00:00Z");
    tasks[0]["started_by"] = json!("claude:1234abcd");
    tasks[0]["completed_at"] = json!("2026-12-22T09:00:00Z");
    tasks[2]["started_at"] = json!(5);
    let store = store_of(&document);
    let db = store.data().unwrap();
    let events: Vec<Event> = db
        .events()
        .list(&EventQuery::new())
        .unwrap()
        .into_iter()
        .map(|e| e.1)
        .collect();
    let at = |text: &str| atm_common::Instant::parse(text).unwrap().unix_millis();
    assert_eq!(
        events,
        [
            Event::new(at("2026-12-20T09:00:00Z"), "created")
                .actor("Ada")
                .subject("first")
                .group("S1"),
            Event::new(at("2026-12-21T09:00:00Z"), "started")
                .actor("claude:1234abcd")
                .subject("first")
                .group("S1"),
            Event::new(at("2026-12-22T09:00:00Z"), "done")
                .subject("first")
                .group("S1"),
        ]
    );
}

#[test]
fn ready_tasks_counts_and_a_search_are_refused_without_a_database() {
    let store = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    assert!(ready_of(&store).is_err());
    assert!(sprint_kinds(&store).is_err());
    assert!(store.task_dao().is_err(), "nothing to search");
}

fn search(text: &str) -> atm_common::search::SearchText {
    atm_common::search::SearchText::parse(text).unwrap()
}

fn searched(
    store: &SidedbStore<InMemoryRepository>,
    query: &crate::Query,
) -> Vec<atm_common::TaskId> {
    use crate::interface::Dao as _;
    store
        .task_dao()
        .unwrap()
        .list(query, None)
        .unwrap()
        .entries
        .iter()
        .filter_map(|task| task.id().cloned())
        .collect()
}

#[test]
fn a_search_comes_from_sidedbs_index_of_both_collections() {
    let mut store = store_of(&document());
    add_item(&mut store);
    let found = |text: &str| {
        let mut ids = searched(&store, &crate::Query::new().matching(search(text)));
        ids.sort();
        ids
    };
    assert_eq!(found("first"), [id(1)], "its name and its description");
    assert_eq!(found("board"), [item_id()], "the inbox item's description");
    assert_eq!(found("idea OR sec*"), [id(2), item_id()]);
    assert_eq!(found("idea board"), [] as [atm_common::TaskId; 0]);
    assert_eq!(found("\"by project\" NOT idea"), [item_id()]);
    assert_eq!(found("board NOT project"), [] as [atm_common::TaskId; 0]);
    assert_eq!(found("seen"), [item_id()], "a note's text");
    assert_eq!(found("lexer"), [item_id()], "a label");
    assert_eq!(found("parser lexer"), [item_id()], "two labels' words");
    assert_eq!(found("\"work lexer\""), [] as [atm_common::TaskId; 0]);
    for unsearched in ["S1", "which", "feature", "claudette", "note"] {
        assert_eq!(
            found(unsearched),
            [] as [atm_common::TaskId; 0],
            "{unsearched}"
        );
    }
}

#[test]
fn a_search_keeps_to_the_querys_other_conditions_its_limit_and_one_page() {
    use atm_common::task_page::{ListCount, PageSize};

    use crate::Query;
    use crate::interface::Dao as _;
    use crate::record_query::{Direction, FieldValue, NUMBER};
    let mut store = store_of(&document());
    add_item(&mut store);
    let both = Query::new().matching(search("idea OR sec*"));
    let of_tasks = crate::page_query::of_collection(both.clone(), Collection::Tasks);
    assert_eq!(
        searched(&store, &of_tasks),
        [id(2)],
        "the inbox item left out"
    );
    let one = both.clone().limit(PageSize::new(1).unwrap());
    assert_eq!(searched(&store, &one).len(), 1);
    let dao = store.task_dao().unwrap();
    assert_eq!(
        dao.count(&both, None).unwrap().total(),
        ListCount::of_len(2)
    );
    assert!(dao.count(&both, Some(NUMBER)).is_err(), "counted whole");
    let ordered = both.clone().order_by(NUMBER, Direction::Ascending);
    assert!(dao.list(&ordered, None).is_err(), "best match first");
    let next = dao
        .list(&Query::new().limit(PageSize::new(1).unwrap()), None)
        .unwrap()
        .next;
    assert!(next.is_some());
    assert!(dao.list(&both, next.as_ref()).is_err(), "one page");
    let none = Query::new()
        .matching(search("idea"))
        .eq(NUMBER, FieldValue::Number(99));
    assert_eq!(searched(&store, &none), [] as [atm_common::TaskId; 0]);
}

#[test]
fn the_schema_is_upgraded_once_from_the_first_version() {
    use sidedb::Repository as _;
    let repo = InMemoryRepository::new();
    let db = repo
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let versions = || -> Vec<(Option<sidedb::VersionId>, bool)> {
        db.schema()
            .list()
            .unwrap()
            .map(|v| v.unwrap())
            .map(|v| (v.parent, v.head))
            .collect()
    };
    assert_eq!(versions().len(), 1);
    schema::upgrade(&db).unwrap();
    schema::upgrade(&db).unwrap();
    let after = versions();
    assert_eq!(after.len(), 11, "{after:?}");
    assert_eq!(after.iter().filter(|(_, head)| *head).count(), 1);
    let parents: std::collections::HashSet<_> = after
        .iter()
        .filter_map(|(parent, _)| parent.clone())
        .collect();
    assert_eq!(parents.len(), 10, "one chain: {after:?}");
}

#[test]
fn a_database_takes_a_tasks_clocks_and_deletion_from_the_ninth_version_its_first_unchanged() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    use sidedb::Repository as _;
    let db = InMemoryRepository::new()
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let line = ImportLine {
        target: LineTarget::Create(schema::TASK),
        ops: vec![
            ItemOp::Set {
                field: schema::CLOCKS.into(),
                value: Scalar::Map(
                    [("name".to_owned(), Scalar::String("1000.0@aa".into()))]
                        .into_iter()
                        .collect(),
                ),
            },
            ItemOp::Set {
                field: schema::DELETED.into(),
                value: Scalar::String("2000.0@aa".into()),
            },
        ],
    };
    assert!(
        write_lines(&db, std::slice::from_ref(&line)).is_err(),
        "the first version has no clocks"
    );
    schema::upgrade(&db).unwrap();
    assert!(write_lines(&db, &[line]).is_ok());
}

#[test]
fn a_database_takes_a_releases_manual_order_from_the_eighth_version_its_first_unchanged() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    use sidedb::Repository as _;
    let db = InMemoryRepository::new()
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let line = ImportLine {
        target: LineTarget::Create(schema::RELEASE),
        ops: vec![
            ItemOp::Set {
                field: "id".into(),
                value: Scalar::String("1.0".into()),
            },
            ItemOp::Set {
                field: schema::MANUAL_ORDER.into(),
                value: Scalar::Float(0.5),
            },
        ],
    };
    assert!(
        write_lines(&db, std::slice::from_ref(&line)).is_err(),
        "the first version has no manual order for a release"
    );
    schema::upgrade(&db).unwrap();
    assert!(write_lines(&db, &[line]).is_ok());
}

#[test]
fn a_database_takes_a_sprints_manual_order_from_the_seventh_version_its_first_unchanged() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    use sidedb::Repository as _;
    let db = InMemoryRepository::new()
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let line = ImportLine {
        target: LineTarget::Create(schema::SPRINT),
        ops: vec![
            ItemOp::Set {
                field: "id".into(),
                value: Scalar::String("A".into()),
            },
            ItemOp::Set {
                field: schema::MANUAL_ORDER.into(),
                value: Scalar::Float(0.5),
            },
        ],
    };
    assert!(
        write_lines(&db, std::slice::from_ref(&line)).is_err(),
        "the first version has no manual order"
    );
    schema::upgrade(&db).unwrap();
    assert!(write_lines(&db, &[line]).is_ok());
}

#[test]
fn a_database_takes_a_tasks_commits_from_the_sixth_version_its_first_unchanged() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    use sidedb::Repository as _;
    let db = InMemoryRepository::new()
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let line = ImportLine {
        target: LineTarget::Create(schema::TASK),
        ops: vec![ItemOp::Set {
            field: schema::COMMITS.into(),
            value: Scalar::List(vec![Scalar::String("aaa".into())]),
        }],
    };
    assert!(
        write_lines(&db, std::slice::from_ref(&line)).is_err(),
        "the first version has no commits field"
    );
    schema::upgrade(&db).unwrap();
    assert!(write_lines(&db, &[line]).is_ok());
}

#[test]
fn every_commit_recorded_on_a_task_is_kept() {
    let mut document = document();
    document["tasks"][0]["commit"] = json!("bbb");
    document["tasks"][0]["commits"] = json!(["aaa", "bbb"]);
    let store = store_of(&document);
    let task = task_commits(&store, 1);
    assert_eq!(task, ["aaa", "bbb"]);
}

fn task_commits(store: &SidedbStore<InMemoryRepository>, n: u8) -> Vec<String> {
    working_task(store, &id(n))
        .unwrap()
        .unwrap()
        .commits()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_database_at_the_page_version_gets_the_later_versions_on_its_chain() {
    use sidedb::Repository as _;
    let repo = InMemoryRepository::new();
    let db = repo
        .create_with(DEFAULT_DATABASE)
        .schema(&schema::schema())
        .build()
        .unwrap();
    let first = db.schema().list().unwrap().next().unwrap().unwrap().id;
    let search = db
        .schema()
        .update(&sidedb::SchemaChange::new(schema::search_lens()).parent(first))
        .unwrap();
    let page = db
        .schema()
        .update(&sidedb::SchemaChange::new(schema::page_lens()).parent(search))
        .unwrap();
    schema::upgrade(&db).unwrap();
    let after: Vec<(Option<sidedb::VersionId>, bool)> = db
        .schema()
        .list()
        .unwrap()
        .map(|v| v.unwrap())
        .map(|v| (v.parent, v.head))
        .collect();
    assert_eq!(after.len(), 11, "{after:?}");
    assert!(
        after
            .iter()
            .any(|(parent, _)| parent.as_ref() == Some(&page)),
        "the next version follows the page version: {after:?}"
    );
    let parents: std::collections::HashSet<_> = after
        .iter()
        .filter_map(|(parent, _)| parent.clone())
        .collect();
    assert_eq!(parents.len(), 10, "one chain: {after:?}");
    assert_eq!(after.iter().filter(|(_, head)| *head).count(), 1);
}

#[test]
fn a_change_writes_only_what_it_changed() {
    let mut store = store_of(&document());
    let before = store.latest_cursor().unwrap();
    change(&mut store, &mut |work| {
        let task = work
            .tasks()
            .iter_mut()
            .find(|t| t.id() == Some(&id(2)))
            .unwrap();
        let mut value = serde_json::to_value(&*task).unwrap();
        value["status"] = json!("done");
        *task = serde_json::from_value(value).unwrap();
        Ok(())
    })
    .unwrap();
    let db = store.data().unwrap();
    let changed: Vec<String> = db
        .changes(&ChangesQuery::new().since(before))
        .unwrap()
        .filter_map(|u| match u.unwrap() {
            Update::Item { item, .. } => item.field("key").map(json_field).map(|k| k.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(changed, ["\"ATM-2\""], "one task's item");
    assert_eq!(
        working_task(&store, &id(2))
            .unwrap()
            .unwrap()
            .status()
            .unwrap()
            .as_str(),
        "done"
    );
    let ready = db
        .items()
        .count(&Query::kind("task").eq("ready", true))
        .unwrap();
    assert_eq!(ready, 1, "ATM-3, now its dependency is done");
    assert_ne!(store.latest_cursor().unwrap(), before, "the revision moved");
}

#[test]
fn a_renamed_status_label_touches_no_task() {
    let mut store = store_of(&document());
    let before = store.latest_cursor().unwrap();
    change(&mut store, &mut |work| {
        let mut info = serde_json::to_value(work.record.info()).unwrap();
        info["statuses"][0]["label"] = json!("Backlog");
        work.record.set_info(serde_json::from_value(info).unwrap());
        Ok(())
    })
    .unwrap();
    let db = store.data().unwrap();
    let kinds: Vec<String> = db
        .changes(&ChangesQuery::new().since(before))
        .unwrap()
        .filter_map(|u| match u.unwrap() {
            Update::Item { item, .. } => Some(item.kind().as_str().to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["status"]);
    assert_eq!(
        serde_json::to_value(held_record(&store)).unwrap()["meta"]["statuses"][0]["label"],
        "Backlog"
    );
}

#[test]
fn a_write_larger_than_one_import_keeps_every_task_and_every_link_across_its_imports() {
    let mut store = store_of(&document());
    let waiting = |store: &SidedbStore<sidedb::InMemoryRepository>| {
        let db = store.data().unwrap();
        db.items()
            .ids(&Query::kind("task").eq("waiting", true))
            .unwrap()
            .entries
            .len()
    };
    let waiting_before = waiting(&store);
    let tasks_before = tasks_of(&store).unwrap().len();
    let count = LINES_PER_IMPORT * 2 + 7;
    let task_id = |n: usize| format!("01a00000-0000-7000-8000-{n:012}");
    change(&mut store, &mut |work| {
        for n in 100..100 + count {
            let deps = if n > 100 {
                json!([task_id(n - 1)])
            } else {
                json!([])
            };
            work.tasks().push(
                serde_json::from_value(json!({"id": task_id(n), "number": n, "name": "many",
                    "type": "feature", "status": "todo", "dependencies": deps}))
                .unwrap(),
            );
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(
        waiting(&store),
        waiting_before + count - 1,
        "each linked to the one before"
    );
    assert_eq!(tasks_of(&store).unwrap().len(), tasks_before + count);
}

#[test]
fn tasks_added_with_dependencies_on_each_other_and_removed() {
    let mut store = store_of(&document());
    change(&mut store, &mut |work| {
            let new = |n: u8, deps: Value| {
                serde_json::from_value(json!({"id": format!("01a00000-0000-7000-8000-00000000000{n}"),
                    "number": n, "name": "new", "type": "feature", "status": "todo", "dependencies": deps}))
                .unwrap()
            };
            work.tasks().push(new(5, json!([])));
            work.tasks().push(new(4, json!(["01a00000-0000-7000-8000-000000000005"])));
            work.tasks().retain(|t| t.id() != Some(&id(3)));
            Ok(())
        })
        .unwrap();
    let ids: Vec<String> = held_tasks(&store)
        .iter()
        .map(|t| t.id().unwrap().to_string())
        .collect();
    assert_eq!(ids.len(), 4);
    assert!(working_task(&store, &id(3)).unwrap().is_none());
    let db = store.data().unwrap();
    let waiting = db
        .items()
        .ids(&Query::kind("task").eq("waiting", true))
        .unwrap();
    let keys: Vec<Value> = db
        .items()
        .show(&waiting.entries)
        .unwrap()
        .map(|i| json_field(i.unwrap().field("key").unwrap()))
        .collect();
    assert_eq!(keys, [json!("ATM-4")]);
}

#[test]
fn the_cursor_moves_with_a_change() {
    let mut store = store_of(&document());
    let before = store.cursor().unwrap();
    assert_eq!(store.cursor().unwrap(), before, "read again, the same");
    rename(&mut store, 1, "renamed");
    assert_ne!(store.cursor().unwrap(), before, "a change moves it");
}

#[test]
fn a_change_that_fails_writes_nothing_and_one_moving_tasks_to_an_archive_is_refused() {
    let mut store = store_of(&document());
    let before = store.latest_cursor().unwrap();
    let failed = change(&mut store, &mut |work| {
        work.tasks().clear();
        Err(Error::failed("no"))
    });
    assert!(failed.is_err());
    assert_eq!(store.latest_cursor().unwrap(), before);
    let archived = change(&mut store, &mut |work| {
        let task = work.tasks().remove(0);
        work.archive()?.tasks_mut().push(task);
        Ok(())
    })
    .unwrap_err();
    assert!(
        archived.to_string().contains("needs no archive"),
        "{archived}"
    );
    assert_eq!(store.latest_cursor().unwrap(), before);
    assert_eq!(tasks_of(&store).unwrap().len(), 3);
    assert_eq!(
        store.capabilities().archive,
        crate::ArchiveSupport::NotNeeded(NO_ARCHIVE)
    );
}

#[test]
fn a_task_without_an_id_or_twice_is_refused_and_nothing_written() {
    for tasks in [
        json!([{"name": "no id"}]),
        json!([{"id": "T-1"}, {"id": "T-1"}]),
    ] {
        let mut store = SidedbStore::of(
            InMemoryRepository::new(),
            DatabaseName::or(Some("x"), DEFAULT_DATABASE),
            None,
        );
        let refused = store
            .create(&record(&json!({"meta": {}, "tasks": tasks})))
            .unwrap_err();
        assert!(refused.to_string().contains("sidedb store"), "{refused}");
    }
}

#[test]
fn a_store_without_its_database_has_no_data_until_created() {
    let mut store = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(Some(" "), DEFAULT_DATABASE),
        None,
    );
    assert!(!store.exists());
    assert_eq!(store.database.as_str(), "atm");
    let none = held_settings(&store).unwrap_err().to_string();
    assert!(none.contains("atm db init"), "{none}");
    assert!(store.subscribe(std::sync::Arc::new(|| {})).is_err());
    assert!(store.cursor().is_err(), "no data, no cursor");
    store.create(&ProjectRecord::new()).unwrap();
    assert!(store.create(&ProjectRecord::new()).is_err(), "created once");
    assert!(store.cursor().is_ok());
}

#[test]
fn a_database_refusing_atms_schema_fails_every_use_saying_why_and_nothing_is_written() {
    use sidedb::Repository as _;
    let repo = InMemoryRepository::new();
    let foreign = repo
        .create_with(DEFAULT_DATABASE)
        .schema(&sidedb::SchemaChange::first().kind("other", sidedb::KindSchema::new()))
        .build()
        .unwrap();
    let before = foreign.cursor().unwrap();
    let mut store = SidedbStore::of(repo, DatabaseName::or(None, DEFAULT_DATABASE), None);
    let said = held_settings(&store).unwrap_err().to_string();
    assert!(said.contains("can't take this atm's schema"), "{said}");
    assert!(said.contains("sidedb database atm"), "{said}");
    assert!(store.exists(), "there, though unusable");
    assert!(store.create(&ProjectRecord::new()).is_err());
    assert!(store.task_dao().is_err());
    assert!(store.cursor().is_err());
    assert!(store.subscribe(std::sync::Arc::new(|| {})).is_err());
    assert!(store.sync(SyncUrgency::Now).is_err());
    assert!(store.sync(SyncUrgency::WhenDue).is_err());
    assert!(store.sync_status().is_err());
    assert_eq!(foreign.cursor().unwrap(), before, "nothing written");
}

#[test]
fn its_doctor_report_carries_what_is_wrong_with_its_configuration_with_data_or_without() {
    let problem = vec!["store.sync_interval: not a duration".to_owned()];
    let mut store = store_of(&document());
    store.config_problems.clone_from(&problem);
    assert_eq!(store.doctor().config, problem);
    let mut empty = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    empty.config_problems.clone_from(&problem);
    let report = empty.doctor();
    assert_eq!(report.config, problem);
    assert_eq!(report.errors.len(), 1, "no data: {report:?}");
}

#[test]
fn branches_are_supported_and_a_status_id_is_fixed() {
    let store = store_of(&document());
    let can = store.capabilities();
    assert_eq!(can.task_branches, crate::TaskBranchSupport::Supported);
    assert!(
        matches!(can.status_ids, crate::StatusIdSupport::Fixed(why) if why.contains("fixed once made")),
        "{can:?}"
    );
    assert_eq!(store.stored_size(), StoredSize::default());
}

#[test]
fn a_subscription_is_told_of_a_change_made_on_another_handle() {
    let mut store = store_of(&document());
    let (on_change, received) = told();
    let subscription = store.subscribe(on_change).unwrap();
    assert!(
        received.recv_timeout(Duration::from_millis(300)).is_err(),
        "nothing yet"
    );
    change(&mut store, &mut |work| {
        work.tasks().pop();
        Ok(())
    })
    .unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the change");
    drop(subscription);
}

#[test]
fn the_settings_are_kept_until_anything_is_written_by_any_writer() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    let mut store = store_of(&document());
    let next =
        |store: &SidedbStore<InMemoryRepository>| held_settings(store).unwrap().next_number();
    assert_eq!(next(&store), Some(4));
    assert_eq!(next(&store), Some(4), "kept");
    change(&mut store, &mut |work| {
        work.record.set_next_number(5);
        Ok(())
    })
    .unwrap();
    assert_eq!(next(&store), Some(5), "after its own write");
    let db = store.data().unwrap();
    let project = db
        .items()
        .ids(&Query::kind(schema::PROJECT))
        .unwrap()
        .entries[0];
    let read = db
        .items()
        .show(&[project])
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    write_lines(
        db,
        &[ImportLine {
            target: LineTarget::Update(project, read.version().clone()),
            ops: vec![ItemOp::Set {
                field: "next_number".into(),
                value: Scalar::Int(9),
            }],
        }],
    )
    .unwrap();
    assert_eq!(next(&store), Some(9), "after a write it didn't make");
}

fn rename(store: &mut SidedbStore<InMemoryRepository>, n: usize, name: &str) {
    change(store, &mut |work| {
        let task = &mut work.tasks()[n];
        let mut value = serde_json::to_value(&*task).unwrap();
        value["name"] = json!(name);
        *task = serde_json::from_value(value).unwrap();
        Ok(())
    })
    .unwrap();
}

#[test]
fn the_store_opens_from_its_configuration_in_a_clone() {
    let of =
        |pairs: &[(&str, &str)]| ProjectConfig::of(atm_common::ConfigValues::of(pairs).unwrap());
    let sidedb = [("store", "sidedb")];
    assert_eq!(
        SidedbStore::open(&of(&sidedb)).unwrap_err().to_string(),
        "the configuration of a store `sidedb` says no root"
    );
    let dir = atm_common::test_dir::TestDir::new();
    let outside = SidedbStore::open(&of(&sidedb).at(dir.path()))
        .unwrap_err()
        .to_string();
    assert!(outside.contains("the sidedb store"), "{outside}");
}

fn sync(store: &mut SidedbStore<InMemoryRepository>) {
    for (name, report) in store.repo.sync_with(&SyncOptions::new().now()).unwrap() {
        report.unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    store.db = OnceCell::new();
}

fn clashes(store: &SidedbStore<InMemoryRepository>, since: Cursor) -> Vec<String> {
    let mut found = Vec::new();
    for update in store
        .data()
        .unwrap()
        .changes(&ChangesQuery::new().since(since))
        .unwrap()
    {
        if let Update::Clashes { clashes, .. } = update.unwrap() {
            found.extend(clashes.into_iter().map(|clash| clash.field));
        }
    }
    found
}

fn all_kinds() -> Value {
    json!({
        "meta": {"statuses": [
            {"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"},
            {"id": "awaiting_user", "kind": "review"}, {"id": "awaiting_agent", "kind": "review"},
            {"id": "blocked", "kind": "blocked"}, {"id": "done", "kind": "done"}, {"id": "skipped", "kind": "skipped"}
        ]},
        "tasks": [{"id": "01a00000-0000-7000-8000-000000000001", "name": "one", "type": "feature", "status": "todo"}]
    })
}

fn set_status(store: &mut SidedbStore<InMemoryRepository>, status: &str) {
    change(store, &mut |work| {
        let mut value = serde_json::to_value(&work.tasks()[0]).unwrap();
        value["status"] = json!(status);
        work.tasks()[0] = serde_json::from_value(value).unwrap();
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_clash_is_listed_by_task_and_settled_with_a_persons_value() {
    use atm_common::clash::ClashValue;
    let rename = |store: &mut SidedbStore<InMemoryRepository>, name: &str| {
        change(store, &mut |work| {
            let mut value = serde_json::to_value(&work.tasks()[0]).unwrap();
            value["name"] = json!(name);
            work.tasks()[0] = serde_json::from_value(value).unwrap();
            Ok(())
        })
        .unwrap();
    };
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&all_kinds())).unwrap();
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    here = here.written_by(Some(&atm_common::Actor::from("claude:a")));
    there = there.written_by(Some(&atm_common::Actor::from("claude:b")));
    rename(&mut here, "here's");
    sync(&mut here);
    rename(&mut there, "there's");
    sync(&mut there);
    sync(&mut here);

    let listed = there.clashes().unwrap();
    assert_eq!(listed.len(), 1, "{listed:?}");
    let clash = &listed[0];
    assert_eq!(
        clash.task.to_string(),
        "01a00000-0000-7000-8000-000000000001"
    );
    assert_eq!(clash.field.as_str(), "name");
    let mut sides: Vec<_> = clash
        .sides
        .iter()
        .map(|s| (s.value.clone(), s.author.as_ref().map(ToString::to_string)))
        .collect();
    sides.sort_by_key(|(_, author)| author.clone());
    assert_eq!(
        sides,
        [
            (
                Some(ClashValue::Text("here's".into())),
                Some("claude:a".into())
            ),
            (
                Some(ClashValue::Text("there's".into())),
                Some("claude:b".into())
            ),
        ]
    );
    assert!(clash.sides.iter().all(|s| s.at.is_some()));
    assert_eq!(here.clashes().unwrap()[0].id, clash.id);

    there
        .settle(&clash.id, Some(&ClashValue::Text("agreed".into())))
        .unwrap();
    assert_eq!(tasks_of(&there).unwrap()[0].name(), Some("agreed"));
    assert_eq!(there.clashes().unwrap(), []);
    let again = there.settle(&clash.id, Some(&ClashValue::Text("late".into())));
    assert!(
        matches!(again, Err(atm_common::Error::Conflict(_))),
        "{again:?}"
    );
    assert_eq!(tasks_of(&there).unwrap()[0].name(), Some("agreed"));
    let unknown = there.settle(&atm_common::clash::ClashId::of("nonsense"), None);
    assert!(
        matches!(unknown, Err(atm_common::Error::Invalid(_))),
        "{unknown:?}"
    );
}

fn status_of(store: &SidedbStore<InMemoryRepository>) -> String {
    tasks_of(store).unwrap()[0].status().unwrap().to_string()
}

#[test]
fn a_status_set_apart_on_two_clones_is_settled_by_kind() {
    let cases = [
        ("doing", "todo", Some("doing")),
        ("doing", "awaiting_user", Some("awaiting_user")),
        ("done", "awaiting_agent", Some("done")),
        ("doing", "skipped", Some("skipped")),
        ("done", "skipped", None),
        ("awaiting_user", "awaiting_agent", None),
        ("blocked", "doing", None),
        ("done", "blocked", None),
    ];
    for (mine, theirs, kept) in cases {
        let first = InMemoryRepository::new();
        let second = first.replica();
        let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
        here.create(&record(&all_kinds())).unwrap();
        sync(&mut here);
        let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
        sync(&mut there);
        let before = there.latest_cursor().unwrap();
        set_status(&mut here, mine);
        sync(&mut here);
        set_status(&mut there, theirs);
        sync(&mut there);
        sync(&mut here);
        let case = format!("{mine} against {theirs}");
        assert_eq!(
            status_of(&here),
            status_of(&there),
            "{case}: the same on both"
        );
        match kept {
            Some(kept) => {
                assert_eq!(status_of(&here), kept, "{case}");
                assert_eq!(clashes(&there, before), Vec::<String>::new(), "{case}");
            }
            None => assert_eq!(clashes(&there, before), ["status"], "{case}"),
        }
    }
}

fn take(store: &mut SidedbStore<InMemoryRepository>, take: Option<(&str, i64)>) {
    change(store, &mut |work| {
        let task = &mut work.tasks()[0];
        match take {
            Some((who, at)) => {
                let at = Instant::from_unix_seconds(1_777_622_400 + at);
                task.start(at, Some(&Actor::from(who)));
            }
            None => task.complete(Instant::from_unix_seconds(1_777_622_400), None, None),
        }
        Ok(())
    })
    .unwrap();
}

fn worker_of(store: &SidedbStore<InMemoryRepository>) -> Option<String> {
    tasks_of(store).unwrap()[0]
        .worker()
        .map(|w| w.who().to_string())
}

#[test]
fn a_take_gets_its_first_heartbeat_on_both_clones() {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&all_kinds())).unwrap();
    take(&mut here, Some(("claude:a", 30)));
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    for store in [&here, &there] {
        let beat = tasks_of(store).unwrap()[0].heartbeat().copied().unwrap();
        assert_eq!(
            (beat.at(), beat.from()),
            (
                Instant::from_unix_seconds(1_777_622_430),
                atm_common::task::HeartbeatSource::Command
            )
        );
    }
    let watch = atm_common::task::Heartbeat::new(
        Instant::from_unix_seconds(1_777_622_500),
        atm_common::task::HeartbeatSource::Watch,
    );
    change(&mut here, &mut |work| {
        work.tasks()[0].beat(watch);
        Ok(())
    })
    .unwrap();
    assert_eq!(tasks_of(&here).unwrap()[0].heartbeat(), Some(&watch));
}

#[test]
fn a_task_taken_apart_on_two_clones_keeps_the_earliest_take() {
    let cases = [
        (
            Some(("claude:a", 10)),
            Some(("claude:b", 20)),
            Some("claude:a"),
        ),
        (
            Some(("claude:a", 20)),
            Some(("claude:b", 10)),
            Some("claude:b"),
        ),
        (
            Some(("claude:b", 10)),
            Some(("claude:a", 10)),
            Some("claude:a"),
        ),
        (None, Some(("claude:b", 10)), Some("claude:b")),
    ];
    for (mine, theirs, kept) in cases {
        let first = InMemoryRepository::new();
        let second = first.replica();
        let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
        here.create(&record(&all_kinds())).unwrap();
        take(&mut here, Some(("claude:z", 0)));
        sync(&mut here);
        let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
        sync(&mut there);
        let before = there.latest_cursor().unwrap();
        take(&mut here, mine);
        sync(&mut here);
        take(&mut there, theirs);
        sync(&mut there);
        sync(&mut here);
        let case = format!("{mine:?} against {theirs:?}");
        assert_eq!(
            worker_of(&here),
            worker_of(&there),
            "{case}: the same on both"
        );
        assert_eq!(worker_of(&here).as_deref(), kept, "{case}");
        assert!(
            !clashes(&there, before).contains(&"worker".to_owned()),
            "{case}"
        );
    }
}

fn add_fourth(
    store: &mut SidedbStore<InMemoryRepository>,
    uuid_tail: &str,
    name: &str,
    made: &str,
) {
    change(store, &mut |work| {
            let task = serde_json::from_value(json!({
                "id": format!("01a00000-0000-7000-8000-0000000000{uuid_tail}"), "number": 4, "name": name,
                "type": "feature", "status": "todo", "created_at": made
            }))
            .unwrap();
            work.tasks().push(task);
            work.record.set_next_number(5);
            Ok(())
        })
        .unwrap();
}

fn keyed(store: &SidedbStore<InMemoryRepository>) -> Vec<(String, u64, Value)> {
    let mut found: Vec<_> = held_tasks(store)
        .iter()
        .map(|t| {
            let value = serde_json::to_value(t).unwrap();
            (
                value["name"].as_str().unwrap().to_string(),
                value["number"].as_u64().unwrap(),
                value.get("aliases").cloned().unwrap_or(Value::Null),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[test]
fn keys_given_alike_on_two_clones_are_settled_alike_at_the_sync_that_brings_them_not_at_a_change() {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&document())).unwrap();
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    add_fourth(&mut here, "0a", "here's fourth", "2026-12-02T00:00:00Z");
    sync(&mut here);
    add_fourth(&mut there, "0b", "there's fourth", "2026-12-01T00:00:00Z");
    sync(&mut there);
    sync(&mut here);
    rename(&mut here, 0, "Changed here");
    let fourth_numbers = |store: &SidedbStore<InMemoryRepository>| -> Vec<u64> {
        keyed(store)
            .iter()
            .filter(|(name, ..)| name.ends_with("fourth"))
            .map(|(_, n, _)| *n)
            .collect()
    };
    assert_eq!(fourth_numbers(&here), [4, 4], "a change renumbers nothing");
    crate::Replica::sync(&here, SyncUrgency::Now).unwrap();
    sync(&mut here);
    sync(&mut there);
    sync(&mut here);
    let settled = keyed(&there);
    assert_eq!(settled, keyed(&here), "the same on both");
    let fourths: Vec<_> = settled
        .iter()
        .filter(|(name, ..)| name.ends_with("fourth"))
        .collect();
    assert_eq!(fourths.len(), 2);
    let numbers: Vec<u64> = fourths.iter().map(|(_, n, _)| *n).collect();
    assert!(numbers.contains(&4) && numbers.contains(&5), "{settled:?}");
    let moved = fourths.iter().find(|(_, n, _)| *n == 5).unwrap();
    assert_eq!(moved.0, "here's fourth", "the one made later moves");
    assert_eq!(moved.2, json!(["ATM-4"]), "its old key kept");
}

#[test]
fn of_tasks_given_one_number_and_made_at_once_the_lower_id_keeps_it() {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&document())).unwrap();
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    let made = "2026-12-01T00:00:00Z";
    add_fourth(&mut there, "0b", "there's fourth", made);
    add_fourth(&mut here, "0a", "here's fourth", made);
    sync(&mut there);
    sync(&mut here);
    crate::Replica::sync(&here, SyncUrgency::Now).unwrap();
    let moved: Vec<String> = keyed(&here)
        .into_iter()
        .filter(|(_, n, _)| *n == 5)
        .map(|(name, ..)| name)
        .collect();
    assert_eq!(moved, ["there's fourth"]);
}

#[test]
fn a_write_renumbers_nothing() {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&document())).unwrap();
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    let made = "2026-12-01T00:00:00Z";
    add_fourth(&mut here, "0a", "here's fourth", made);
    add_fourth(&mut there, "0b", "there's fourth", made);
    sync(&mut there);
    sync(&mut here);
    let mut here = here.syncing_every(Some(SyncInterval::parse("5").unwrap()));
    let task = held_tasks(&here)[0].clone();
    let mut renamed = task.clone();
    renamed.set_name("Renamed in a batch whose sync isn't due");
    here.write_changes(&mut || {
        let mut changes = crate::ChangeSet::default();
        changes.update(task.clone(), renamed.clone());
        Ok(changes)
    })
    .unwrap();
    let mut numbers: Vec<u64> = keyed(&here)
        .iter()
        .filter(|(name, ..)| name.ends_with("fourth"))
        .map(|(_, n, _)| *n)
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, [4, 4]);
}

fn item_id() -> atm_common::TaskId {
    atm_common::TaskId::parse("01a00000-0000-7000-8000-0000000000f1").unwrap()
}

fn add_item(store: &mut SidedbStore<InMemoryRepository>) {
    change(store, &mut |work| {
            let item = serde_json::from_value(json!({
                "id": item_id().as_str(), "number": 1, "name": "An idea", "status": "created",
                "description": "Filter the board *by project*",
                "comments": [{"id": "c1", "at": "2026-12-22T10:00:00Z", "text": "Which board?", "issue": true}],
                "notes": [{"at": "2026-12-22T10:01:00Z", "kind": "note", "text": "seen", "by": "claudette"}],
                "labels": ["parser-work", "lexer"],
                "collection": "inbox"
            }))
            .unwrap();
            work.tasks().push(item);
            Ok(())
        })
        .unwrap();
}

fn two_replicas() -> (
    SidedbStore<InMemoryRepository>,
    SidedbStore<InMemoryRepository>,
) {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = SidedbStore::of(first, DatabaseName::or(None, DEFAULT_DATABASE), None);
    here.create(&record(&document())).unwrap();
    sync(&mut here);
    let mut there = SidedbStore::of(second, DatabaseName::or(None, DEFAULT_DATABASE), None);
    sync(&mut there);
    (here, there)
}

#[test]
fn the_store_holds_both_collections_of_its_database() {
    let (mut here, mut there) = two_replicas();
    add_item(&mut here);
    assert_eq!(
        keys_of(&here, &Query::kind("task").eq("collection", "inbox")),
        ["ATM-IN-1"]
    );
    let item = working_task(&here, &item_id()).unwrap().unwrap();
    assert_eq!(item.collection(), Collection::Inbox);
    assert_eq!(
        (item.comments().count(), item.notes().len()),
        (1, 1),
        "its conversation and notes kept"
    );
    let (items, tasks_settings) =
        lazy::settings_items(here.data().unwrap(), Collection::Inbox).unwrap();
    let inbox = lazy::settings_of(&items, &tasks_settings, Collection::Inbox, items.record());
    assert_eq!(
        serde_json::to_value(inbox.info()).unwrap(),
        json!({"collection": "inbox", "format": 2, "key": "ATM"}),
        "the inbox's settings, the tasks' key and format"
    );
    assert_eq!(
        held_settings(&here).unwrap().collection(),
        Collection::Tasks
    );
    sync(&mut here);
    sync(&mut there);
    assert_eq!(tasks_of(&there).unwrap().len(), 4, "every item");
    rename(&mut there, 0, "First, renamed");
    sync(&mut there);
    sync(&mut here);
    let item = working_task(&here, &item_id()).unwrap().unwrap();
    assert_eq!(
        (item.name(), item.collection()),
        (Some("An idea"), Collection::Inbox),
        "the tasks' write left the item"
    );
    rename(&mut here, 3, "A better idea");
    sync(&mut here);
    sync(&mut there);
    let held = held_tasks(&there);
    let names: Vec<Option<&str>> = held.iter().map(|t| t.name()).collect();
    assert_eq!(
        names[0],
        Some("First, renamed"),
        "the item's write left the tasks"
    );
    assert!(names.contains(&Some("A better idea")), "{names:?}");
}

#[test]
fn a_tasks_from_links_to_its_inbox_item_and_a_sprint_counts_only_tasks() {
    let (mut tasks, _) = two_replicas();
    add_item(&mut tasks);
    change(&mut tasks, &mut |work| {
        let mut value = serde_json::to_value(&work.tasks()[2]).unwrap();
        value["from"] = json!([item_id().as_str(), "IN-7"]);
        work.tasks()[2] = serde_json::from_value(value).unwrap();
        Ok(())
    })
    .unwrap();
    let db = tasks.data().unwrap();
    let item = lazy::stored_id_of(db, &item_id())
        .unwrap()
        .expect("the item, seen by the tasks' store");
    let third = db
        .items()
        .ids(&Query::kind(schema::TASK).eq("number", 3))
        .unwrap();
    let links: Vec<(String, sidedb::ItemId)> = db
        .items()
        .show(&third.entries)
        .unwrap()
        .flat_map(|i| {
            i.unwrap()
                .links()
                .map(|(_, l)| (l.rel.clone(), l.target))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        links.contains(&(schema::FROM.to_string(), item)),
        "{links:?}"
    );
    assert_eq!(
        links.iter().filter(|(rel, _)| rel == schema::FROM).count(),
        1,
        "an item of before (IN-7) names no item"
    );
    assert_eq!(
        working_task(&tasks, &id(3))
            .unwrap()
            .unwrap()
            .sources()
            .count(),
        2,
        "the task reads its from as it wrote it"
    );
    let mut ready = ready_of(&tasks).unwrap();
    ready.sort();
    assert_eq!(ready, [id(2), item_id()]);
    assert_eq!(
        sprint_kinds(&tasks)
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        [
            (("S1".to_owned(), "done"), 1),
            (("S1".to_owned(), "todo"), 1)
        ]
    );
}

#[test]
fn the_sync_status_is_the_replicas_record_of_its_syncing() {
    use atm_common::sync_status::{SyncState, WriteQueue};
    let none = SidedbStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    assert_eq!(
        none.sync_status().unwrap().state,
        SyncState::NeverSynced,
        "no data yet"
    );
    let (mut here, _there) = two_replicas();
    let synced = here.sync_status().unwrap();
    assert_eq!(synced.state, SyncState::Synced);
    assert!(synced.last_success.is_some());
    assert_eq!(synced.last_failure, None);
    assert_eq!(synced.writes, WriteQueue::Empty);
    rename(&mut here, 0, "Written, not sent");
    assert_eq!(here.sync_status().unwrap().writes, WriteQueue::Waiting);
    sync(&mut here);
    assert_eq!(here.sync_status().unwrap().writes, WriteQueue::Empty);
}

#[test]
fn a_store_with_a_sync_interval_reads_and_writes_as_without() {
    let repo = InMemoryRepository::new();
    let mut store = SidedbStore::of(repo, DatabaseName::or(None, DEFAULT_DATABASE), None)
        .syncing_every(Some(SyncInterval::parse("300").unwrap()));
    store.create(&record(&document())).unwrap();
    rename(&mut store, 2, "Third, renamed");
    assert_eq!(tasks_of(&store).unwrap()[2].name(), Some("Third, renamed"));
}
