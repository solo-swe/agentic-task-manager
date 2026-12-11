use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        other => panic!("not an object: {other}"),
    }
}

fn list(v: Value) -> Vec<atm_common::Task> {
    match v {
        Value::Array(items) => items
            .into_iter()
            .map(|item| {
                serde_json::from_value::<atm_common::Task>(item).expect("a task is an object")
            })
            .collect(),
        other => panic!("not a list: {other}"),
    }
}

const META: &str = r#"{"key": "ATM", "next_number": 6, "format": 2}"#;

/// A project of tasks ATM-1 to ATM-5 (`u1`…`u5`), as `tasks` and `archived` give them, claims as given
fn project(tasks: Value, archived: Value, claims: Value) -> Project {
    let meta: Value = serde_json::from_str(META).unwrap();
    let mut store = Map::new();
    store.insert("claims".into(), claims);
    MemoryRuntime::of(
        MemoryStore::new(list(tasks), list(archived), &object(meta))
            .unwrap()
            .with_claims(&store),
    )
    .open("p1")
    .with_actor(Some("Hakan Serce".into()))
}

fn t(n: u64, status: &str, more: Value) -> Value {
    let mut task = json!({"id": format!("u{n}"), "number": n, "key_final": true, "name": format!("task {n}"),
        "status": status});
    for (k, v) in object(more) {
        task[k] = v;
    }
    task
}

fn ids(project: &Project) -> Vec<String> {
    project
        .store()
        .list_tasks()
        .unwrap()
        .iter()
        .map(|t| t.id().unwrap().to_string())
        .collect()
}

fn ask(project: &mut Project, ids: &[&str], force: bool) -> Result<DeletionReport> {
    let ids: Vec<atm_common::TaskId> = ids
        .iter()
        .map(|s| atm_common::TaskId::parse(s).unwrap())
        .collect();
    delete_tasks(project, &ids, force)
}

#[test]
fn a_task_is_deleted_and_leaves_a_tombstone_its_number_kept_used() {
    let mut p = project(
        json!([t(1, "todo", json!({})), t(5, "todo", json!({}))]),
        json!([]),
        json!({}),
    );
    let answer = ask(&mut p, &["u5"], false).unwrap();
    // Served as `{deleted: [{id, key, name, archived}]}`
    assert_eq!(
        json!(answer),
        json!({"deleted": [{"id": "u5", "key": "ATM-5", "name": "task 5", "archived": false}]})
    );
    assert_eq!(ids(&p), ["u1"]);
    let document = serde_json::to_value(p.store().record().unwrap()).unwrap();
    let tombstone = &document["meta"]["deleted"][0];
    assert_eq!(
        (&tombstone["id"], &tombstone["key"], &tombstone["by"]),
        (&json!("u5"), &json!("ATM-5"), &json!("Hakan Serce"))
    );
    assert!(tombstone["at"].is_string());
    assert_eq!(document["meta"]["next_number"], json!(6), "never goes down");
}

#[test]
fn an_archived_task_and_several_at_once() {
    let mut p = project(
        json!([t(1, "todo", json!({})), t(2, "skipped", json!({}))]),
        json!([t(3, "done", json!({}))]),
        json!({}),
    );
    // Named twice: once
    let answer = ask(&mut p, &["u2", "u3", "u2"], false).unwrap();
    let removed: Vec<(&str, bool)> = answer
        .deleted
        .iter()
        .map(|r| (r.key.as_str(), r.archived))
        .collect();
    assert_eq!(removed, [("ATM-2", false), ("ATM-3", true)]);
    assert_eq!(ids(&p), ["u1"]);
    assert_eq!(p.store().list_archived().unwrap().len(), 0);
    assert_eq!(
        serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"]["deleted"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn each_refusal_deletes_nothing_and_every_reason_is_given() {
    let claims = json!({"u2": {"agent": "claude:a", "lease_expires_at": "2999-01-01T00:00:00Z"},
        "u5": {"agent": "claude:old", "lease_expires_at": "2000-01-01T00:00:00Z"}});
    let tasks = json!([
        t(1, "in_progress", json!({})),
        t(2, "todo", json!({})),
        t(3, "todo", json!({"dependencies": ["u4"]})),
        t(4, "todo", json!({})),
        t(
            5,
            "todo",
            json!({"commit": "abc", "notes": [{"kind": "note", "text": "x"}]})
        ),
    ]);
    let cases: [(&[&str], &str); 4] = [
        (&["u1"], "ATM-1 is in progress"),
        (&["u2"], "ATM-2 is claimed by claude:a"),
        (&["u4"], "ATM-4 is waited for by ATM-3"),
        (
            &["u5"],
            "ATM-5 has a commit, notes (--force deletes it anyway)",
        ),
    ];
    for (asked, reason) in cases {
        let mut p = project(tasks.clone(), json!([]), claims.clone());
        let error = ask(&mut p, asked, false).unwrap_err();
        assert!(
            matches!(&error, Error::Refused(m) if m == &format!("nothing deleted: {reason}")),
            "{asked:?}: {error:?}"
        );
        assert_eq!(ids(&p).len(), 5, "{asked:?}: nothing deleted");
    }
    // Together: every reason; and the expired claim doesn't count
    let mut p = project(tasks.clone(), json!([]), claims.clone());
    let Err(Error::Refused(all)) = ask(&mut p, &["u1", "u2", "u4"], false) else {
        panic!("refused");
    };
    assert!(
        all.contains("ATM-1 is in progress")
            && all.contains("ATM-2 is claimed")
            && all.contains("ATM-4 is waited for"),
        "{all}"
    );
    // A task and the one that waits for it, deleted together: nothing waits any more
    let mut p = project(tasks.clone(), json!([]), claims.clone());
    ask(&mut p, &["u3", "u4"], false).unwrap();
    // History: --force deletes it anyway; the expired claim is no claim
    let mut p = project(tasks, json!([]), claims);
    ask(&mut p, &["u5"], true).unwrap();
    assert!(!ids(&p).contains(&"u5".to_string()));
}

/// ATM-919: a task another project's task waits for (working or archived there), among the projects its atm's
/// workspaces list, is refused, named by that task's key; a reference to another task of it doesn't count
#[test]
fn a_task_another_project_waits_for_is_refused_and_nothing_deleted() {
    let here = |tasks: Value| {
        let meta = json!({"id": "here", "key": "ATM", "next_number": 6, "format": 2});
        MemoryStore::new(list(tasks), Vec::new(), &object(meta)).unwrap()
    };
    let there = |tasks: Value, archived: Value| {
        let meta = json!({"id": "there", "key": "LFB", "next_number": 9, "format": 2});
        MemoryStore::new(list(tasks), list(archived), &object(meta)).unwrap()
    };
    // Another project's task names one of these by its UUID (ADR-007 §7)
    let uuid = |n: u64| format!("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f800{n}");
    let keyed = |n: u64| {
        let mut task = t(n, "todo", json!({}));
        task["id"] = json!(uuid(n));
        task
    };
    let fixture = crate::runtime::MemoryRuntime::of(here(json!([
        keyed(1),
        keyed(2),
        keyed(3),
        t(9, "todo", json!({}))
    ])))
    // A project with no task data: nothing of it waits
    .listing("work", "p3", MemoryStore::without_data())
    .listing(
        "work",
        "p2",
        there(
            json!([
                t(
                    7,
                    "todo",
                    json!({"dependencies": [format!("here:{}", uuid(1))]})
                ),
                t(8, "todo", json!({"related": [format!("here:{}", uuid(3))]}))
            ]),
            json!([t(
                6,
                "done",
                json!({"dependencies": [format!("here:{}", uuid(2))]})
            )]),
        ),
    );
    let mut p = fixture
        .member("p1")
        .project()
        .unwrap()
        .with_actor(Some("Hakan Serce".into()));
    let error = ask(&mut p, &[&uuid(1), &uuid(2)], false).unwrap_err();
    assert!(
        matches!(&error, Error::Refused(m)
            if m.contains("ATM-1 is waited for by LFB-7") && m.contains("ATM-2 is waited for by LFB-6")),
        "{error:?}"
    );
    assert_eq!(
        ids(&p),
        [uuid(1), uuid(2), uuid(3), "u9".into()],
        "nothing deleted"
    );
    // Only related there: deleted
    ask(&mut p, &[&uuid(3)], false).unwrap();
    assert_eq!(ids(&p), [uuid(1), uuid(2), "u9".into()]);
    // A task no other project can name (not by UUID), numbered past the next number: deleted, the number kept used
    ask(&mut p, &["u9"], false).unwrap();
    let document = serde_json::to_value(p.store().record().unwrap()).unwrap();
    assert_eq!(document["meta"]["next_number"], json!(10));
}

#[test]
fn an_unknown_task_or_none_is_refused() {
    let mut p = project(json!([t(1, "todo", json!({}))]), json!([]), json!({}));
    assert!(matches!(
        ask(&mut p, &["u1", "nope"], false),
        Err(Error::NotFound(m)) if m == "no task nope"
    ));
    assert!(matches!(ask(&mut p, &[], false), Err(Error::Invalid(_))));
    assert_eq!(ids(&p), ["u1"]);
}
