use std::path::Path;

use atm_common::TaskId;
use serde_json::{Value, json};
use sidedb::{GitRepository, RepositoryOptions, SyncOptions};

use super::{git, store_behind};
use crate::Replica as _;
use crate::interface::{Dao as _, Store as _};
use crate::sidedb::{DEFAULT_DATABASE, DatabaseName, SidedbStore, SyncUrgency};

const ID: &str = "01a00000-0000-7000-8000-000000000001";
const ON_A: &str = "1798617977000.0@aa";
const LATER_ON_B: &str = "1798617977000.1@bb";
const LATEST_ON_A: &str = "1798617977000.2@aa";

fn clone_of(work: &Path) -> SidedbStore<GitRepository> {
    let remote = work.join("remote.git");
    git(work, &["clone", "-q", remote.to_str().unwrap(), "other"]);
    let other = work.join("other");
    git(&other, &["config", "user.name", "Bea"]);
    git(&other, &["config", "user.email", "bea@example.invalid"]);
    let repo = GitRepository::open(&RepositoryOptions::new(&other)).unwrap();
    sidedb::Repository::sync_with(&repo, &SyncOptions::new().now())
        .unwrap()
        .for_each(drop);
    SidedbStore::of(repo, DatabaseName::or(None, DEFAULT_DATABASE), None)
}

fn task(fields: Value) -> atm_common::Task {
    let Value::Object(given) = fields else {
        panic!("a task's fields are an object: {fields}");
    };
    let mut task = json!({"id": ID, "number": 1, "name": "One", "status": "todo"});
    task.as_object_mut().unwrap().extend(given);
    serde_json::from_value(task).unwrap()
}

fn two_clones(
    work: &Path,
    first: Value,
) -> (SidedbStore<GitRepository>, SidedbStore<GitRepository>) {
    let a = store_behind(work, "refs/*");
    a.task_dao().unwrap().create(&task(first)).unwrap();
    a.sync(SyncUrgency::Now).unwrap();
    let b = clone_of(work);
    assert!(read(&b).is_some(), "the other clone has the task");
    (a, b)
}

fn read(store: &SidedbStore<GitRepository>) -> Option<Value> {
    let id = TaskId::parse(ID).unwrap();
    let task = store.task_dao().unwrap().read(&id).unwrap()?;
    Some(serde_json::to_value(task).unwrap())
}

fn write(store: &SidedbStore<GitRepository>, fields: Value) {
    store.task_dao().unwrap().update(&task(fields)).unwrap();
}

fn synced_both_ways(a: &SidedbStore<GitRepository>, b: &SidedbStore<GitRepository>) {
    a.sync(SyncUrgency::Now).unwrap();
    b.sync(SyncUrgency::Now).unwrap();
    a.sync(SyncUrgency::Now).unwrap();
}

fn agreed(a: &SidedbStore<GitRepository>, b: &SidedbStore<GitRepository>, field: &str) -> Value {
    let (on_a, on_b) = (read(a).unwrap(), read(b).unwrap());
    assert_eq!(
        on_a[field], on_b[field],
        "both clones read the same {field}"
    );
    assert_eq!(a.clashes().unwrap(), [], "no clash left on the first");
    assert_eq!(b.clashes().unwrap(), [], "no clash left on the other");
    on_a[field].clone()
}

#[test]
fn concurrent_writes_to_one_field_should_keep_the_later_clocks_value_on_both_clones() {
    for (a_clock, b_clock, kept) in [(ON_A, LATER_ON_B, "B's"), (LATEST_ON_A, LATER_ON_B, "A's")] {
        let dir = atm_common::test_dir::TestDir::new();
        let (a, b) = two_clones(
            dir.path(),
            json!({"clocks": {"name": "1798617976000.0@aa"}}),
        );
        write(&a, json!({"name": "A's", "clocks": {"name": a_clock}}));
        write(&b, json!({"name": "B's", "clocks": {"name": b_clock}}));
        synced_both_ways(&a, &b);
        assert_eq!(agreed(&a, &b, "name"), json!(kept));
        assert_eq!(
            read(&a).unwrap()["clocks"]["name"],
            json!(a_clock.max(b_clock))
        );
    }
}

#[test]
fn a_field_cleared_on_one_clone_and_written_earlier_on_the_other_should_be_cleared_on_both() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(
        dir.path(),
        json!({"priority": "P2", "clocks": {"priority": ON_A}}),
    );
    write(
        &a,
        json!({"priority": "P1", "clocks": {"priority": ON_A.replace(".0@", ".1@")}}),
    );
    write(
        &b,
        json!({"clocks": {"priority": LATEST_ON_A.replace("aa", "bb")}}),
    );
    synced_both_ways(&a, &b);
    assert_eq!(agreed(&a, &b, "priority"), Value::Null);
}

#[test]
fn a_task_deleted_on_one_clone_and_changed_earlier_on_the_other_should_be_deleted_on_both() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({"clocks": {"name": ON_A}}));
    write(
        &a,
        json!({"clocks": {"name": ON_A}, "deleted": LATEST_ON_A}),
    );
    write(&b, json!({"name": "B's", "clocks": {"name": LATER_ON_B}}));
    synced_both_ways(&a, &b);
    assert_eq!(read(&a), None);
    assert_eq!(read(&b), None);
}

#[test]
fn a_task_deleted_on_one_clone_and_changed_later_on_the_other_should_be_back_on_both() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({"clocks": {"name": ON_A}}));
    let deleted_on_a = LATER_ON_B.replace("bb", "aa");
    write(
        &a,
        json!({"clocks": {"name": ON_A}, "deleted": deleted_on_a}),
    );
    write(
        &b,
        json!({"name": "B's", "clocks": {"name": LATEST_ON_A.replace("aa", "bb")}}),
    );
    synced_both_ways(&a, &b);
    assert_eq!(agreed(&a, &b, "name"), json!("B's"));
    assert_eq!(
        agreed(&a, &b, "deleted"),
        Value::Null,
        "its deletion taken away"
    );
}

#[test]
fn a_task_deleted_on_both_clones_should_be_deleted_on_both_with_no_clash() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({"clocks": {"name": ON_A}}));
    write(
        &a,
        json!({"clocks": {"name": ON_A}, "deleted": LATEST_ON_A}),
    );
    write(&b, json!({"clocks": {"name": ON_A}, "deleted": LATER_ON_B}));
    synced_both_ways(&a, &b);
    assert_eq!((read(&a), read(&b)), (None, None));
    assert_eq!(a.clashes().unwrap(), [], "no clash left on the first");
    assert_eq!(b.clashes().unwrap(), [], "no clash left on the other");
}

#[test]
fn a_write_following_another_should_keep_its_value_whatever_the_wall_clocks_say() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({"clocks": {"name": ON_A}}));
    write(
        &a,
        json!({"name": "First", "clocks": {"name": LATER_ON_B.replace("bb", "aa")}}),
    );
    synced_both_ways(&a, &b);
    write(
        &b,
        json!({"name": "Second", "clocks": {"name": LATEST_ON_A.replace("aa", "bb")}}),
    );
    synced_both_ways(&a, &b);
    assert_eq!(agreed(&a, &b, "name"), json!("Second"));
}

#[test]
fn notes_added_on_both_clones_should_all_be_kept_in_the_order_written_and_commits_the_later_list() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({}));
    let note = |at: &str, text: &str| json!({"at": at, "text": text});
    write(
        &a,
        json!({
            "notes": [note("2026-12-31T10:00:00Z", "from A")],
            "commits": ["aaaa111", "cccc333"],
            "clocks": {"notes": ON_A, "commits": ON_A}
        }),
    );
    write(
        &b,
        json!({
            "notes": [note("2026-12-31T10:00:01Z", "from B")],
            "commits": ["bbbb222", "cccc333"],
            "clocks": {"notes": LATER_ON_B, "commits": LATER_ON_B}
        }),
    );
    synced_both_ways(&a, &b);
    let notes = agreed(&a, &b, "notes");
    let texts: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["from A", "from B"], "{notes}");
    assert_eq!(agreed(&a, &b, "commits"), json!(["bbbb222", "cccc333"]));
}

#[test]
fn a_task_reopened_should_keep_no_commit_from_before() {
    let dir = atm_common::test_dir::TestDir::new();
    let a = store_behind(dir.path(), "refs/*");
    a.task_dao()
        .unwrap()
        .create(&task(json!({
            "status": "done",
            "commit": "aaaa111",
            "commits": ["aaaa111"],
            "clocks": {"status": ON_A, "commit": ON_A, "commits": ON_A}
        })))
        .unwrap();
    write(
        &a,
        json!({"status": "todo", "clocks": {"status": LATEST_ON_A, "commit": LATEST_ON_A, "commits": LATEST_ON_A}}),
    );
    let read = read(&a).unwrap();
    assert_eq!(read.get("commit"), None);
    assert_eq!(read.get("commits"), None, "{read}");
}

#[test]
fn a_related_task_taken_out_should_stay_out() {
    let dir = atm_common::test_dir::TestDir::new();
    let a = store_behind(dir.path(), "refs/*");
    let related = "01a00000-0000-7000-8000-000000000002";
    a.task_dao()
        .unwrap()
        .create(&task(
            json!({"related": [related], "clocks": {"related": ON_A}}),
        ))
        .unwrap();
    write(
        &a,
        json!({"related": [], "clocks": {"related": LATEST_ON_A}}),
    );
    assert_eq!(
        read(&a)
            .unwrap()
            .get("related")
            .cloned()
            .unwrap_or_default(),
        json!([])
    );
}

#[test]
fn a_sync_whose_repair_never_ran_should_be_repaired_by_the_next_one() {
    let dir = atm_common::test_dir::TestDir::new();
    let (a, b) = two_clones(dir.path(), json!({"clocks": {"name": ON_A}}));
    write(&a, json!({"name": "A's", "clocks": {"name": LATEST_ON_A}}));
    write(&b, json!({"name": "B's", "clocks": {"name": LATER_ON_B}}));
    a.sync(SyncUrgency::Now).unwrap();
    let raw = b.data().unwrap();
    raw.sync_with(&SyncOptions::new().now()).unwrap();
    b.sync(SyncUrgency::Now).unwrap();
    assert_eq!(read(&b).unwrap()["name"], json!("A's"));
    assert_eq!(b.clashes().unwrap(), []);
}
