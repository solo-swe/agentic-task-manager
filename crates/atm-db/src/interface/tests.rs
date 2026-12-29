use atm_common::task_page::{ListCount, PageSize};
use atm_common::{
    ChangeCursor, Claim, Error, Project, ProjectRecord, ProjectUid, Release, ReleaseId, Sprint,
    SprintId, TASK_DIR, Task, TaskId,
};
use serde_json::{Value, json};

use super::{Dao, Store};
use crate::jsongit::paths;
use crate::memory::MemoryStoreOpening;
use crate::record_query::{Change, Direction, Field, FieldValue, Page, Query};
use crate::task_store::TaskStore;
use crate::test_support::{
    ChangeSetStore, archived_of, archived_task_of, change, held_settings, held_tasks, outside_git,
    working_task,
};
use crate::{JsonGitStore, MemoryStore, SharedMemoryStore};
use atm_common::test_dir::TestDir;

fn held() -> Value {
    json!({
        "meta": {
            "id": "p1",
            "project": "Contract",
            "default_priority": "P1",
            "sprints": [{"id": "S1"}]
        },
        "tasks": [{"id": "T-1", "status": "done"}, {"id": "T-2"}]
    })
}

fn archived() -> Value {
    json!({"tasks": [{"id": "T-0"}]})
}

fn task(id: &str) -> Task {
    serde_json::from_value(json!({ "id": id })).expect("a task")
}

fn in_files(dir: &TestDir) -> JsonGitStore {
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), held().to_string()).unwrap();
    std::fs::write(folder.join("tasks-archive.json"), archived().to_string()).unwrap();
    without_files(dir)
}

fn without_files(dir: &TestDir) -> JsonGitStore {
    JsonGitStore::new(paths::paths_at(dir.path(), &outside_git()).unwrap())
}

fn in_memory() -> MemoryStore {
    let tasks = |data: Value| -> Vec<Task> {
        data["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| serde_json::from_value::<Task>(t.clone()).unwrap())
            .collect()
    };
    let meta = held()["meta"].as_object().unwrap().clone();
    MemoryStore::new(tasks(held()), tasks(archived()), &meta).unwrap()
}

fn ids(tasks: &[Task]) -> Vec<String> {
    tasks
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn listed<S: Store>(store: &S) -> Vec<String> {
    held_tasks(store)
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

fn opened(store: MemoryStore) -> MemoryStoreOpening {
    match SharedMemoryStore::new(store).open() {
        TaskStore::Memory(opening) => *opening,
        _ => panic!("the memory store opens as itself"),
    }
}

macro_rules! on_every_store {
    (held: [$($case:ident),* $(,)?], empty: [$($first:ident),* $(,)?] $(,)?) => {
        mod files {
            use atm_common::test_dir::TestDir;
            $(#[test] fn $case() {
                let dir = TestDir::new();
                super::$case(&mut super::in_files(&dir));
            })*
            $(#[test] fn $first() {
                let dir = TestDir::new();
                super::$first(&mut super::without_files(&dir));
            })*
        }
        mod memory {
            use crate::MemoryStore;
            $(#[test] fn $case() { super::$case(&mut super::opened(super::in_memory())); })*
            $(#[test] fn $first() {
                super::$first(&mut super::opened(MemoryStore::without_data()));
            })*
        }
    };
}

on_every_store!(
    held: [
        it_reads_the_tasks_the_archive_and_the_settings_it_holds,
        a_change_is_kept_and_read_back,
        a_failed_change_keeps_nothing,
        a_deferred_error_comes_after_the_write,
        a_change_that_changes_nothing_moves_no_part,
        each_parts_revision_moves_with_its_own_writes_only,
        a_task_moved_into_the_archive_is_read_there,
        a_store_with_data_is_not_created_again,
        the_project_is_read_and_listed_by_its_id,
        the_project_is_updated_whole_with_its_vocabulary,
        a_project_that_isnt_the_one_kept_is_refused,
        a_list_gives_the_working_tasks_unless_it_asks_for_the_archive,
        an_archived_task_is_read_and_changed_through_the_archive_dao_alone,
        sprints_are_kept_in_order_read_changed_and_deleted_by_their_ids,
        releases_are_listed_with_a_condition_an_order_and_in_pages,
        a_count_is_what_the_list_holds_whatever_its_limit,
        changes_since_a_cursor_tell_of_each_write_after_it,
    ],
    empty: [
        the_first_data_is_created_once,
        the_project_is_created_once_with_its_id,
    ],
);

fn pid(id: &str) -> ProjectUid {
    ProjectUid::parse(id).unwrap()
}

fn project(value: Value) -> Project {
    serde_json::from_value(value).expect("a project")
}

fn sprint_ids(dao: &impl Dao<Sprint, Id = SprintId>, query: &Query) -> Vec<String> {
    dao.list(query, None)
        .unwrap()
        .entries
        .iter()
        .map(|s| s.id().to_string())
        .collect()
}

pub(crate) fn sprints_are_kept_in_order_read_changed_and_deleted_by_their_ids(
    store: &mut impl Store,
) {
    let sprint = |value: Value| -> Sprint { serde_json::from_value(value).expect("a sprint") };
    let sid = |id: &str| SprintId::parse(id).unwrap();
    let mut dao = store.sprint_dao().unwrap();
    assert_eq!(
        dao.read(&sid("S1")).unwrap().map(|s| s.id().to_string()),
        Some("S1".into())
    );
    assert_eq!(dao.read(&sid("S9")).unwrap(), None);
    let second = sprint(json!({"id": "S2", "goal": "Ship"}));
    assert_eq!(dao.create(&second).unwrap(), second);
    assert!(matches!(
        dao.create(&sprint(json!({"id": "S1"}))),
        Err(Error::Conflict(_))
    ));
    assert_eq!(sprint_ids(&dao, &Query::new()), ["S1", "S2"], "added last");
    let goal = sprint(json!({"id": "S1", "goal": "Plan", "manual_order": 0.5}));
    assert_eq!(
        dao.update(&goal).unwrap(),
        goal,
        "its manual order kept too"
    );
    assert_eq!(dao.read(&sid("S1")).unwrap(), Some(goal));
    assert!(matches!(
        dao.update(&sprint(json!({"id": "S9"}))),
        Err(Error::NotFound(_))
    ));
    dao.delete(&sid("S2")).unwrap();
    assert!(matches!(dao.delete(&sid("S2")), Err(Error::NotFound(_))));
    assert_eq!(sprint_ids(&dao, &Query::new()), ["S1"]);
    let project = store
        .project_dao()
        .unwrap()
        .list(&Query::new(), None)
        .unwrap();
    assert_eq!(project.entries.len(), 1, "the project kept beside them");
}

pub(crate) fn releases_are_listed_with_a_condition_an_order_and_in_pages(store: &mut impl Store) {
    let release = |id: &str, state: &str| -> Release {
        serde_json::from_value(json!({"id": id, "state": state})).expect("a release")
    };
    let mut dao = store.release_dao().unwrap();
    assert_eq!(dao.list(&Query::new(), None).unwrap().entries, []);
    for (id, state) in [("1.0", "released"), ("1.1", "planned"), ("2.0", "planned")] {
        dao.create(&release(id, state)).unwrap();
    }
    let ids = |page: &Page<Release, _>| -> Vec<String> {
        page.entries.iter().map(|r| r.id().to_string()).collect()
    };
    let planned = Query::new().eq(Field::named("state"), FieldValue::Text("planned".into()));
    assert_eq!(ids(&dao.list(&planned, None).unwrap()), ["1.1", "2.0"]);
    let newest = Query::new().order_by(Field::named("id"), Direction::Descending);
    assert_eq!(
        ids(&dao.list(&newest, None).unwrap()),
        ["2.0", "1.1", "1.0"]
    );
    let two = Query::new().limit(PageSize::new(2).unwrap());
    let first = dao.list(&two, None).unwrap();
    assert_eq!(ids(&first), ["1.0", "1.1"]);
    let rest = dao.list(&two, first.next.as_ref()).unwrap();
    assert_eq!(ids(&rest), ["2.0"]);
    assert!(rest.next.is_none(), "the last page");
    assert!(matches!(
        dao.read(&ReleaseId::parse("1.0").unwrap()),
        Ok(Some(_))
    ));
}

fn listed_in(store: &impl Store, query: &Query) -> Vec<String> {
    store
        .task_dao()
        .unwrap()
        .list(query, None)
        .unwrap()
        .entries
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

fn a_list_gives_the_working_tasks_unless_it_asks_for_the_archive(store: &mut impl Store) {
    use crate::change_set::TaskPlace::{Archive, Working};
    assert_eq!(listed_in(store, &Query::new()), ["T-1", "T-2"]);
    assert_eq!(
        listed_in(store, &Query::new().in_places(&[Working])),
        ["T-1", "T-2"]
    );
    assert_eq!(
        listed_in(store, &Query::new().in_places(&[Archive])),
        ["T-0"]
    );
    assert_eq!(
        listed_in(store, &Query::new().in_places(&[Working, Archive])),
        ["T-1", "T-2", "T-0"]
    );
    assert_eq!(
        listed_in(store, &Query::new().in_places(&[])),
        Vec::<String>::new()
    );
    let done = Query::new()
        .in_places(&[Working, Archive])
        .eq(Field::named("status"), FieldValue::Text("done".into()));
    assert_eq!(
        listed_in(store, &done),
        ["T-1"],
        "the other conditions hold too"
    );
}

pub(crate) fn a_count_is_what_the_list_holds_whatever_its_limit(store: &mut impl Store) {
    use crate::change_set::TaskPlace::{Archive, Working};
    let tasks = store.task_dao().unwrap();
    let status = Field::named("status");
    for query in [
        Query::new(),
        Query::new().in_places(&[Archive]),
        Query::new().in_places(&[Working, Archive]),
        Query::new().in_places(&[]),
        Query::new().eq(status, FieldValue::Text("done".into())),
        Query::new().empty(status),
        Query::new().one_of(status, vec![FieldValue::Text("gone".into())]),
    ] {
        let listed = tasks.list(&query, None).unwrap().entries.len();
        let one = query.clone().limit(PageSize::new(1).unwrap());
        assert_eq!(
            tasks.count(&one, None).unwrap().total(),
            ListCount::of_len(listed),
            "{query:?}"
        );
        for by in [status, crate::record_query::KIND] {
            let counted = tasks.count(&one, Some(by)).unwrap();
            assert_eq!(counted.total(), ListCount::of_len(listed), "{query:?}");
            for (value, count) in counted.values() {
                assert_eq!(
                    tasks
                        .count(&query.clone().eq(by, value.clone()), None)
                        .unwrap()
                        .total(),
                    *count,
                    "{query:?} by {by:?}: {value:?}"
                );
            }
        }
    }
    let sprints = store.sprint_dao().unwrap();
    assert_eq!(
        sprints.count(&Query::new(), None).unwrap().total(),
        ListCount::of_len(1)
    );
    let project = store.project_dao().unwrap();
    assert_eq!(
        project.count(&Query::new(), None).unwrap().total(),
        ListCount::of_len(1)
    );
}

pub(crate) fn changes_since_a_cursor_tell_of_each_write_after_it(store: &mut impl Store) {
    let since = store.cursor().unwrap();
    let mut tasks = store.task_dao().unwrap();
    let quiet = tasks.changes(&since).unwrap();
    assert_eq!(quiet.changes, [], "nothing written since");
    tasks.create(&task("T-3")).unwrap();
    let written = tasks.changes(&since).unwrap();
    assert_ne!(written.changes, [], "the write told");
    assert!(
        written.changes.iter().all(|change| match change {
            Change::Kept(task) => task.id() == Some(&tid("T-3")),
            Change::Removed(_) => false,
            Change::Reset => true,
        }),
        "{:?}",
        written.changes
    );
    assert_eq!(
        tasks.changes(&written.cursor).unwrap().changes,
        [],
        "nothing after the cursor it gave"
    );
    let foreign = ChangeCursor::of_text("not a cursor of this store");
    assert!(
        tasks
            .changes(&foreign)
            .unwrap()
            .changes
            .contains(&Change::Reset),
        "a cursor it never gave: read again"
    );
}

fn an_archived_task_is_read_and_changed_through_the_archive_dao_alone(store: &mut impl Store) {
    let mut working = store.task_dao().unwrap();
    assert_eq!(working.read(&tid("T-0")).unwrap(), None);
    assert!(matches!(
        working.update(&task("T-0")),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        working.delete(&tid("T-0")),
        Err(Error::NotFound(_))
    ));
    let mut archive = store.archive_dao().unwrap();
    let archived = archive
        .read(&tid("T-0"))
        .unwrap()
        .expect("found in the archive");
    assert_eq!(archive.update(&archived).unwrap(), archived);
    assert!(matches!(
        archive.create(&task("T-0")),
        Err(Error::Conflict(_))
    ));
    archive.delete(&tid("T-0")).unwrap();
    assert_eq!(archive.read(&tid("T-0")).unwrap(), None);
}

fn the_project_is_read_and_listed_by_its_id(store: &mut impl Store) {
    let dao = store.project_dao().unwrap();
    let read = dao.read(&pid("p1")).unwrap().expect("the project kept");
    assert_eq!(serde_json::to_value(&read).unwrap()["project"], "Contract");
    assert_eq!(dao.read(&pid("other")).unwrap(), None);
    let page = dao.list(&Query::new(), None).unwrap();
    assert_eq!(page.entries, [read]);
    assert!(page.next.is_none(), "one page");
    let none = Query::new().eq(Field::named("project"), FieldValue::Text("Other".into()));
    assert_eq!(dao.list(&none, None).unwrap().entries, []);
}

fn the_project_is_updated_whole_with_its_vocabulary(store: &mut impl Store) {
    let renamed = project(json!({
        "id": "p1",
        "project": "Renamed",
        "types": [{"id": "chore"}],
        "statuses": [
            {"id": "open", "kind": "todo"}, {"id": "doing", "kind": "active"},
            {"id": "shipped", "kind": "done"}
        ]
    }));
    let written = store.project_dao().unwrap().update(&renamed).unwrap();
    assert_eq!(
        written, renamed,
        "as given: the default priority it had is gone"
    );
    assert_eq!(
        store.project_dao().unwrap().read(&pid("p1")).unwrap(),
        Some(renamed)
    );
    let settings = held_settings(&*store).unwrap();
    let sprints: Vec<&str> = settings.sprint_entries().map(|s| s.id().as_str()).collect();
    assert_eq!(sprints, ["S1"], "the sprints are no part of the project");
}

fn a_project_that_isnt_the_one_kept_is_refused(store: &mut impl Store) {
    let mut dao = store.project_dao().unwrap();
    assert!(matches!(
        dao.update(&project(json!({"project": "No ID"}))),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        dao.update(&project(json!({"id": "p2"}))),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        dao.create(&project(json!({"id": "p2"}))),
        Err(Error::Conflict(_))
    ));
    assert!(matches!(dao.delete(&pid("p1")), Err(Error::Invalid(_))));
    assert!(dao.read(&pid("p1")).unwrap().is_some(), "nothing written");
}

fn the_project_is_created_once_with_its_id(store: &mut impl Store) {
    let mut dao = store.project_dao().unwrap();
    assert!(matches!(
        dao.create(&project(json!({"project": "No ID"}))),
        Err(Error::Invalid(_))
    ));
    let made = project(json!({"id": "p1", "project": "Made", "key": "MD"}));
    assert_eq!(dao.create(&made).unwrap(), made);
    assert_eq!(dao.read(&pid("p1")).unwrap(), Some(made));
    assert!(matches!(
        dao.create(&project(json!({"id": "p2"}))),
        Err(Error::Conflict(_))
    ));
}

fn it_reads_the_tasks_the_archive_and_the_settings_it_holds(store: &mut impl Store) {
    assert!(store.exists());
    assert_eq!(listed(store), ["T-1", "T-2"], "in their order");
    assert!(working_task(&*store, &tid("T-2")).unwrap().is_some());
    assert!(
        working_task(&*store, &tid("T-0")).unwrap().is_none(),
        "an archived task isn't a working one"
    );
    assert!(working_task(&*store, &tid("T-9")).unwrap().is_none());
    assert_eq!(ids(&archived_of(&*store).unwrap()), ["T-0"]);
    assert!(archived_task_of(&*store, &tid("T-0")).unwrap().is_some());
    assert!(archived_task_of(&*store, &tid("T-1")).unwrap().is_none());
    assert_eq!(
        crate::test_support::held_vocabulary(&*store)
            .unwrap()
            .default_priority,
        "P1"
    );
    let projects = store
        .project_dao()
        .unwrap()
        .list(&Query::new(), None)
        .unwrap()
        .entries;
    let names: Vec<Option<&str>> = projects
        .iter()
        .map(atm_common::Project::project_name)
        .collect();
    assert_eq!(names, [Some("Contract")]);
}

fn a_change_is_kept_and_read_back(store: &mut impl ChangeSetStore) {
    change(store, &mut |work| {
        work.tasks().push(task("T-3"));
        Ok(())
    })
    .unwrap();
    assert_eq!(listed(store), ["T-1", "T-2", "T-3"]);
    assert!(working_task(&*store, &tid("T-3")).unwrap().is_some());
}

fn a_failed_change_keeps_nothing(store: &mut impl ChangeSetStore) {
    let before = store.cursor().unwrap();
    let error = change(store, &mut |work| {
        work.tasks().push(task("T-3"));
        Err(Error::failed("no"))
    })
    .unwrap_err();
    assert_eq!(error, Error::failed("no"));
    assert_eq!(listed(store), ["T-1", "T-2"]);
    assert_eq!(store.cursor().unwrap(), before, "nothing written");
}

fn a_deferred_error_comes_after_the_write(store: &mut impl ChangeSetStore) {
    let error = change(store, &mut |work| {
        work.tasks().push(task("T-3"));
        work.defer(Error::failed("later"));
        Ok(())
    })
    .unwrap_err();
    assert_eq!(error, Error::failed("later"));
    assert_eq!(listed(store), ["T-1", "T-2", "T-3"]);
}

fn a_change_that_changes_nothing_moves_no_part(store: &mut impl ChangeSetStore) {
    let before = store.cursor().unwrap();
    change(store, &mut |_| Ok(())).unwrap();
    assert_eq!(store.cursor().unwrap(), before);
    assert_eq!(listed(store), ["T-1", "T-2"]);
}

fn each_parts_revision_moves_with_its_own_writes_only(store: &mut impl ChangeSetStore) {
    let first = store.cursor().unwrap();
    change(store, &mut |work| {
        work.coordination.set_claim(&tid("T-2"), &Claim::default());
        Ok(())
    })
    .unwrap();
    assert_eq!(
        store.cursor().unwrap(),
        first,
        "a claim is no part of the store"
    );
    change(store, &mut |work| {
        work.tasks().push(task("T-3"));
        Ok(())
    })
    .unwrap();
    assert_ne!(store.cursor().unwrap(), first, "a task moves it");
}

fn a_task_moved_into_the_archive_is_read_there(store: &mut impl ChangeSetStore) {
    let before = store.cursor().unwrap();
    change(store, &mut |work| {
        let done = work.tasks().remove(0);
        work.moving_into_archive();
        work.archive()?.tasks_mut().push(done);
        Ok(())
    })
    .unwrap();
    assert_eq!(listed(store), ["T-2"]);
    assert!(working_task(&*store, &tid("T-1")).unwrap().is_none());
    assert_eq!(ids(&archived_of(&*store).unwrap()), ["T-0", "T-1"]);
    assert!(archived_task_of(&*store, &tid("T-1")).unwrap().is_some());
    assert_ne!(store.cursor().unwrap(), before);
}

fn a_store_with_data_is_not_created_again(store: &mut impl Store) {
    assert!(
        store
            .create(&record(json!({"tasks": [{"id": "X-1"}]})))
            .is_err()
    );
    assert_eq!(listed(store), ["T-1", "T-2"]);
}

fn record(value: Value) -> ProjectRecord {
    serde_json::from_value(value).expect("a record")
}

fn the_first_data_is_created_once(store: &mut impl Store) {
    assert!(!store.exists());
    store.create(&record(held())).unwrap();
    assert!(store.exists());
    assert_eq!(listed(store), ["T-1", "T-2"]);
    assert_eq!(
        crate::test_support::held_vocabulary(&*store)
            .unwrap()
            .default_priority,
        "P1"
    );
    assert!(store.create(&record(json!({"tasks": []}))).is_err(), "once");
    assert_eq!(listed(store), ["T-1", "T-2"]);
}
