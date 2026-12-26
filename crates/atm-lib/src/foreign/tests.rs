use std::sync::Arc;
use std::time::Duration;

use atm_common::test_dir::TestDir;
use atm_common::{ProjectReference, StatusId, TASK_DIR, TaskId, TaskKey, WorkspaceId};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::AtmRuntime;
use crate::query::{Filters, task_views};
use crate::runtime::MemoryRuntime;

const API: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
const POST: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01";
const NONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8c99";

fn as_task(value: Value) -> Task {
    serde_json::from_value(value).expect("a task")
}

fn store(meta: &Value, tasks: Vec<Value>) -> MemoryStore {
    MemoryStore::new(
        tasks.into_iter().map(as_task).collect(),
        Vec::new(),
        meta.as_object().expect("settings"),
    )
    .unwrap()
}

fn b_meta() -> Value {
    json!({"id": "b-id", "project": "atm", "format": 2, "key": "ATM", "next_number": 2})
}

fn the_api(status: &str) -> Value {
    json!({"id": API, "number": 1, "key_final": true, "name": "the API", "status": status})
}

fn b() -> MemoryStore {
    store(&b_meta(), vec![the_api("in_progress")])
}

fn a() -> MemoryStore {
    let task = json!({"id": POST, "number": 1, "key_final": true, "name": "a post", "status": "todo",
        "dependencies": [reference().to_string()]});
    store(
        &json!({"id": "a-id", "format": 2, "key": "LFB", "next_number": 2}),
        vec![task],
    )
}

fn scene() -> MemoryRuntime {
    MemoryRuntime::of(a()).listing("default", "atm", b())
}

fn uid(id: &str) -> ProjectUid {
    ProjectUid::parse(id).unwrap()
}

fn reference() -> ForeignReference {
    ForeignReference::of(&uid("b-id"), &tid(API)).unwrap()
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn project_named(name: &str) -> ProjectReference {
    ProjectReference::parse(name).unwrap()
}

fn address(name: &str) -> ProjectAddress {
    ProjectAddress::parse(&format!("memory:{name}")).unwrap()
}

fn open(runtime: &AtmRuntime, name: &str) -> Project {
    runtime.open_project(&address(name)).unwrap()
}

fn change_b(runtime: &AtmRuntime, edit: impl Fn(&mut Vec<Task>, &mut Vec<Task>)) {
    crate::changes::change_every_task(&mut open(runtime, "default.atm"), |work| {
        let mut working = work.tasks().clone();
        let mut archive = work.archive()?.tasks().to_vec();
        edit(&mut working, &mut archive);
        *work.tasks() = working;
        *work.archive()?.tasks_mut() = archive;
        Ok(())
    })
    .unwrap();
}

fn set_b(runtime: &AtmRuntime, status: &str) {
    change_b(runtime, |working, _| {
        working[0] = as_task(the_api(status));
    });
}

fn unregister_b(runtime: &AtmRuntime) {
    runtime
        .workspaces()
        .remove_listed_project(
            &WorkspaceId::parse("default").unwrap(),
            &atm_common::ProjectId::parse("atm").unwrap(),
        )
        .unwrap();
}

fn reads(cache: &ForeignProjectCache, at: &ProjectAddress) -> u64 {
    cache.lock().projects.get(at).map_or(0, |e| e.reads)
}

#[test]
fn another_projects_task_is_served_as_found_missing_or_unregistered_in_its_order() {
    let registration = ForeignRegistration {
        name: Some("atm".into()),
        places: vec![ProjectPlace {
            workspace: WorkspaceId::parse("default").unwrap(),
            project: Some(ProjectId::parse("atm").unwrap()),
        }],
    };
    let shown = |state| {
        serde_json::to_string(&ForeignTask {
            project: uid("p1"),
            state,
        })
        .unwrap()
    };
    assert_eq!(
        shown(ForeignTaskState::Unregistered),
        r#"{"project":"p1","found":false,"reason":"unregistered"}"#
    );
    assert_eq!(
        shown(ForeignTaskState::Missing(ForeignRegistration {
            name: None,
            places: Vec::new()
        })),
        r#"{"project":"p1","project_name":null,"places":[],"found":false,"reason":"missing"}"#
    );
    let facts = ForeignTaskFacts {
        name: "the API".into(),
        status: Some(StatusId::parse("done").unwrap()),
        archived: true,
        kind: Some(Kind::Done),
        key: Some((TaskKey::parse("ATM-1").unwrap(), false)),
    };
    assert_eq!(
        shown(ForeignTaskState::Found(registration.clone(), facts.clone())),
        concat!(
            r#"{"project":"p1","project_name":"atm","places":[{"workspace":"default","project":"atm"}],"found":true,"#,
            r#""name":"the API","status":"done","archived":true,"kind":"done","key":"ATM-1","ambiguous":false}"#
        )
    );
    let plain = ForeignTaskFacts {
        kind: None,
        key: None,
        status: None,
        ..facts
    };
    assert!(
        shown(ForeignTaskState::Found(registration, plain))
            .ends_with(r#""found":true,"name":"the API","status":null,"archived":true}"#)
    );
}

#[test]
fn the_tasks_a_task_names_keep_the_order_and_first_answer_of_each_reference() {
    let unregistered = |project: &str| ForeignTask {
        project: uid(project),
        state: ForeignTaskState::Unregistered,
    };
    let (b1, a1) = (
        ForeignReference::of(&uid("b"), &tid(API)).unwrap(),
        ForeignReference::of(&uid("a"), &tid(API)).unwrap(),
    );
    let mut named = ForeignTasks::default();
    assert!(named.is_empty());
    named.insert(b1.clone(), unregistered("b"));
    named.insert(a1, unregistered("a"));
    named.insert(b1.clone(), unregistered("other"));
    assert_eq!(named.get(&b1).map(|t| t.project.as_str()), Some("b"));
    assert_eq!(
        named.get(&ForeignReference::of(&uid("c"), &tid(API)).unwrap()),
        None
    );
    assert_eq!(
        json!(named).as_object().unwrap().keys().collect::<Vec<_>>(),
        [&format!("b:{API}"), &format!("a:{API}")]
    );
}

fn derived(a: &Project) -> Value {
    json!(task_views(a, &Filters::default()).unwrap()[0].derived)
}

#[test]
fn a_change_in_the_other_project_is_seen_by_the_rules_and_the_display_without_a_restart() {
    let runtime = scene().runtime();
    let a = open(&runtime, "default.p1");
    let (reference, shown) = (reference(), reference().to_string());
    assert_eq!(
        status(&runtime, &reference),
        Some(ForeignDependency {
            met: false,
            status: Some(StatusId::parse("in_progress").unwrap())
        })
    );
    let before = derived(&a);
    assert_eq!(before["ready"], json!(false));
    assert_eq!(before["waiting_for"], json!([shown]));
    assert_eq!(before["foreign"][&shown]["kind"], json!("active"));
    assert_eq!(label(&runtime, &reference).as_deref(), Some("ATM-1"));

    set_b(&runtime, "done");
    assert_eq!(
        status(&runtime, &reference),
        Some(ForeignDependency {
            met: true,
            status: Some(StatusId::parse("done").unwrap())
        })
    );
    let after = derived(&a);
    assert_eq!(after["ready"], json!(true), "{after}");
    assert_eq!(after["waiting_for"], json!([]));
    assert_eq!(after["foreign"][&shown]["status"], json!("done"));
    assert_eq!(after["foreign"][&shown]["kind"], json!("done"));
}

#[test]
fn another_projects_archived_or_skipped_task_meets_a_dependency_as_it_would_there() {
    let runtime = scene().runtime();
    let met = |runtime: &AtmRuntime| status(runtime, &reference()).map(|d| d.met);
    set_b(&runtime, "skipped");
    assert_eq!(met(&runtime), Some(false));
    change_b(&runtime, |working, archive| {
        working.remove(0);
        archive.push(as_task(the_api("in_progress")));
    });
    assert_eq!(met(&runtime), Some(true));
    let dup = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a02";
    change_b(&runtime, |working, _| {
        working.push(as_task(json!({"id": dup, "number": 2, "status": "skipped",
            "duplicate_of": API})));
    });
    assert_eq!(
        status(
            &runtime,
            &ForeignReference::of(&uid("b-id"), &tid(dup)).unwrap()
        )
        .map(|d| d.met),
        Some(true)
    );
    change_b(&runtime, |_, archive| {
        archive[0] = as_task(the_api("skipped"));
    });
    assert_eq!(met(&runtime), Some(false));
}

#[test]
fn an_unchanged_project_is_not_read_again_until_it_expires() {
    let runtime = scene().runtime();
    let b = address("default.atm");
    for _ in 0..3 {
        assert!(status(&runtime, &reference()).is_some());
        assert!(
            Lookup::of(&open(&runtime, "default.p1"))
                .view(&reference())
                .found()
                .is_some()
        );
    }
    assert_eq!(reads(runtime.foreign_cache(), &b), 1);
    let version = version(&runtime, &[uid("b-id")]);

    let fresh = ForeignProjectCache::new(FRESH_FOR);
    let first = fresh.snapshot(&runtime, &b).unwrap();
    assert!(Arc::ptr_eq(&first, &fresh.snapshot(&runtime, &b).unwrap()));
    assert_eq!(reads(&fresh, &b), 1);

    let expiring = ForeignProjectCache::new(Duration::ZERO);
    let first = expiring.snapshot(&runtime, &b).unwrap();
    assert!(Arc::ptr_eq(
        &first,
        &expiring.snapshot(&runtime, &b).unwrap()
    ));
    assert_eq!(reads(&expiring, &b), 2);

    set_b(&runtime, "done");
    let changed = fresh.snapshot(&runtime, &b).unwrap();
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_ne!(changed.generation, first.generation);
    assert_eq!(reads(&fresh, &b), 2);
    assert_ne!(super::version(&runtime, &[uid("b-id")]), version);
}

#[test]
fn a_project_removed_from_the_workspaces_is_unregistered_on_the_next_use() {
    let runtime = scene().runtime();
    assert!(status(&runtime, &reference()).is_some());
    unregister_b(&runtime);
    assert_eq!(status(&runtime, &reference()), None);
    assert_eq!(
        Lookup::of(&open(&runtime, "default.p1"))
            .view(&reference())
            .state,
        ForeignTaskState::Unregistered
    );
    assert_eq!(
        version(&runtime, &[uid("b-id")]),
        ProjectVersions(vec![None])
    );
}

#[test]
fn a_listed_project_whose_folder_is_gone_is_unregistered_on_the_next_use() {
    let dir = TestDir::new();
    let document = json!({"meta": b_meta(), "tasks": [the_api("in_progress")]});
    dir.with_file(&format!("b/{TASK_DIR}/tasks.json"), document.to_string());
    let runtime = MemoryRuntime::of(a())
        .listing_folder("default", "atm", &dir.path().join("b"))
        .runtime();
    assert!(status(&runtime, &reference()).is_some());
    std::fs::remove_dir_all(dir.path().join("b")).unwrap();
    assert_eq!(status(&runtime, &reference()), None);
}

#[test]
fn a_key_two_projects_share_is_shown_by_the_uuid() {
    let runtime = scene().runtime();
    let view = |runtime: &AtmRuntime| {
        Lookup::of(&open(runtime, "default.p1"))
            .view(&reference())
            .found()
            .map(|(_, facts)| facts.key.clone())
    };
    let atm_1 = TaskKey::parse("ATM-1").unwrap();
    assert_eq!(view(&runtime), Some(Some((atm_1.clone(), false))));
    let twin = store(
        &json!({"id": "c-id", "format": 2, "key": "atm", "next_number": 1}),
        Vec::new(),
    );
    let runtime = scene().listing("work", "twin", twin).runtime();
    assert_eq!(
        label(&runtime, &reference()),
        Some(API.chars().take(8).collect())
    );
    assert_eq!(view(&runtime), Some(Some((atm_1, true))));
}

#[test]
fn task_deps_shows_another_projects_task_by_its_key_and_status() {
    let runtime = scene().runtime();
    let a = open(&runtime, "default.p1");
    let shown = reference().to_string();
    let waits_for = |a: &Project| {
        json!(
            crate::query::task_dependencies(a, &tid(POST))
                .unwrap()
                .waits_for[0]
        )
    };
    assert_eq!(
        waits_for(&a),
        json!({"id": "ATM-1", "status": "in_progress", "name": "the API", "reference": shown})
    );
    set_b(&runtime, "done");
    assert_eq!(waits_for(&a)["status"], json!("done"));
    change_b(&runtime, |working, archive| {
        archive.push(working.remove(0));
    });
    assert_eq!(
        waits_for(&a),
        json!({"id": "ATM-1", "status": "done, archived", "name": "the API", "reference": shown})
    );
    let other = ForeignReference::of(&uid("b-id"), &tid(NONE)).unwrap();
    let mut lookup = Lookup::of(&a);
    assert_eq!(
        json!(crate::query::foreign_dependency(
            &other,
            &lookup.view(&other)
        )),
        json!({"id": other.to_string(), "status": "missing", "name": "", "reference": other.to_string()})
    );
    unregister_b(&runtime);
    assert_eq!(
        waits_for(&a),
        json!({"id": shown, "status": "missing", "name": "", "reference": shown})
    );
}

#[test]
fn another_projects_task_is_found_by_its_uuid_or_key_never_in_the_one_asking() {
    let runtime = scene().runtime();
    let a = open(&runtime, "default.p1");
    assert_eq!(find_uuid(&a, &tid(API)), Some(reference()));
    assert_eq!(find_uuid(&a, &tid(NONE)), None);
    assert_eq!(find_uuid(&a, &tid(POST)), None, "A's own task");
    assert_eq!(
        resolve_in_other_project(&a, "ATM-1").unwrap(),
        Some(reference())
    );
    assert_eq!(
        resolve_in_other_project(&a, "LFB-1").unwrap(),
        None,
        "A's own key"
    );
    assert_eq!(resolve_in_other_project(&a, "XYZ-1").unwrap(), None);
    assert_eq!(resolve_in_other_project(&a, "no-dash-key").unwrap(), None);
    assert!(resolve_in_other_project(&a, "ATM-9").is_err());
}

#[test]
fn a_key_of_a_project_that_cant_be_named_is_none_or_refused() {
    let old = store(
        &json!({"id": "o-id", "key": "OLD"}),
        vec![json!({"id": "T-1"})],
    );
    let unnamed = store(
        &json!({"format": 2, "key": "NID", "next_number": 2}),
        vec![json!({"id": NONE, "number": 1})],
    );
    let plain = store(
        &json!({"id": "bad-id", "format": 2, "key": "BAD", "next_number": 2}),
        vec![json!({"id": "T-1", "number": 1})],
    );
    let runtime = scene()
        .listing("work", "old", old)
        .listing("work", "unnamed", unnamed)
        .listing("work", "plain", plain)
        .runtime();
    let a = open(&runtime, "default.p1");
    assert_eq!(resolve_in_other_project(&a, "OLD-1").unwrap(), None);
    let refused = |key: &str| resolve_in_other_project(&a, key).unwrap_err().to_string();
    assert_eq!(
        refused("NID-1"),
        "the project with the key NID has no meta.id (atm db init gives it one)"
    );
    assert_eq!(
        refused("BAD-1"),
        "the task BAD-1 of the project bad-id has no UUID (atm db migrate gives it one)"
    );
}

#[test]
fn listings_of_no_project_are_left_out_and_one_listed_twice_is_one() {
    let dir = TestDir::new();
    let document = json!({"meta": b_meta(), "tasks": [the_api("in_progress")]});
    dir.with_file(&format!("b/{TASK_DIR}/tasks.json"), document.to_string());
    let fixture = MemoryRuntime::of(a())
        .listing_folder("default", "atm", &dir.path().join("b"))
        .listing_folder("work", "atm", &dir.path().join("b"))
        .listing_folder("default", "nowhere", Path::new(""))
        .listing_folder("default", "unknown", Path::new("memory:nobody"));
    let runtime = fixture.runtime();
    assert!(status(&runtime, &reference()).is_some());
    let a = open(&runtime, "default.p1");
    assert_eq!(others_of(&a), ["b-id"]);
    let mut lookup = Lookup::of(&a);
    let first = lookup.view(&reference());
    assert_eq!(lookup.view(&reference()), first);
    assert_eq!(
        fixture
            .open("atm")
            .store()
            .settings_record()
            .unwrap()
            .project_id(),
        Some(&uid("b-id"))
    );
}

#[test]
fn the_projects_a_projects_tasks_name_are_worked_out_again_when_it_changes() {
    let runtime = scene().runtime();
    let mut a = open(&runtime, "default.p1");
    assert_eq!(named_by(&a), ["b-id"]);
    assert_eq!(referenced(&a), ["b-id"]);
    let before = named_version(&a);
    assert_eq!(before.0.len(), 1);
    assert!(before.0[0].is_some());
    let c = ForeignReference::of(&uid("c-id"), &tid(NONE))
        .unwrap()
        .to_string();
    crate::changes::change_every_task(&mut a, |work| {
        let mut post = json!(work.tasks()[0]);
        post["related"] = json!([c]);
        work.tasks()[0] = as_task(post);
        Ok(())
    })
    .unwrap();
    assert_eq!(named_by(&a), ["b-id", "c-id"]);
    assert_eq!(referenced(&a), ["b-id"], "dependencies only");
    assert_eq!(named_version(&a).0[1], None);
}

fn keyed(id: &str, key: &str) -> MemoryStore {
    let mut meta = json!({"id": id, "format": 2, "next_number": 1});
    if !key.is_empty() {
        meta["key"] = json!(key);
    }
    store(&meta, Vec::new())
}

fn opened(fixture: &MemoryRuntime, workspace: &str, id: &str) -> Project {
    open(&fixture.runtime(), &format!("{workspace}.{id}"))
}

fn others_of(project: &Project) -> Vec<String> {
    other_projects(project)
        .iter()
        .map(|p| {
            p.store()
                .settings_record()
                .unwrap()
                .project_id()
                .map(ToString::to_string)
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn other_projects_are_those_its_atms_workspaces_list_but_itself() {
    let alone = MemoryRuntime::of(keyed("a-id", "LFB"));
    assert_eq!(
        others_of(&opened(&alone, "default", "p1")),
        Vec::<String>::new()
    );
    let dir = TestDir::new();
    dir.with_file(
        &format!("d/{TASK_DIR}/tasks.json"),
        r#"{"meta": {"id": "d-id", "format": 2}, "tasks": []}"#,
    );
    let d = dir.path().join("d");
    let fixture = MemoryRuntime::of(keyed("a-id", "LFB"))
        .listing("default", "p2", keyed("b-id", "ATM"))
        .listing_folder("arts", "d", &d)
        .listing("work", "p3", keyed("c-id", ""))
        .listing_folder("work", "d", &d)
        .listing_folder("work", "gone", &dir.path().join("gone"));
    let a = opened(&fixture, "default", "p1");
    assert_eq!(others_of(&a), ["b-id", "d-id", "c-id"]);
    assert!(
        other_projects(&a)
            .iter()
            .all(|p| p.now() == MemoryRuntime::NOW)
    );
    assert_eq!(
        others_of(&opened(&fixture, "default", "p2")),
        ["a-id", "d-id", "c-id"]
    );
    let from_work = fixture
        .runtime()
        .open_project(&ProjectAddress::of_folder(&d))
        .unwrap();
    assert_eq!(others_of(&from_work), ["a-id", "b-id", "c-id"]);
}

#[test]
fn a_registered_project_is_found_by_its_key_or_id_never_the_one_asking() {
    let id_of = |p: Project| {
        p.store()
            .settings_record()
            .unwrap()
            .project_id()
            .unwrap()
            .to_string()
    };
    let fixture =
        MemoryRuntime::of(keyed("a-id", "LFB")).listing("work", "p2", keyed("b-id", "ATM"));
    let a = opened(&fixture, "default", "p1");
    for name in ["ATM", "atm", " atm ", "b-id"] {
        assert_eq!(
            id_of(registered_project(&a, &project_named(name)).unwrap()),
            "b-id",
            "{name}"
        );
    }
    let own = registered_project(&a, &project_named("LFB")).err().unwrap();
    assert!(
        matches!(&own, Error::NotFound(m) if m.contains("registered: ATM")),
        "{own}"
    );
    let fixture = fixture.listing("work", "p3", keyed("c-id", ""));
    let a = opened(&fixture, "default", "p1");
    let missing = registered_project(&a, &project_named("XYZ")).err().unwrap();
    assert!(
        matches!(&missing, Error::NotFound(m) if m.contains("registered: ATM, c-id")),
        "{missing}"
    );
    let fixture = fixture.listing("work", "p4", keyed("d-id", "atm"));
    let a = opened(&fixture, "default", "p1");
    let both = registered_project(&a, &project_named("ATM")).err().unwrap();
    assert!(
        matches!(&both, Error::Invalid(m) if m.contains("b-id, d-id")),
        "{both}"
    );
    assert_eq!(
        id_of(registered_project(&a, &project_named("d-id")).unwrap()),
        "d-id"
    );
    let alone = MemoryRuntime::of(keyed("a-id", "LFB"));
    let none = registered_project(&opened(&alone, "default", "p1"), &project_named("ATM"))
        .err()
        .unwrap();
    assert!(
        none.to_string().contains("atm workspace add-project"),
        "{none}"
    );
}

#[test]
fn the_registry_is_read_again_only_when_the_workspaces_change() {
    let runtime = scene().runtime();
    let cache = ForeignProjectCache::default();
    let first = cache.registry(&runtime);
    assert_eq!(first.len(), 2);
    assert!(Arc::ptr_eq(&first, &cache.registry(&runtime)));
    unregister_b(&runtime);
    let second = cache.registry(&runtime);
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(
        second.iter().map(|p| &p.address).collect::<Vec<_>>(),
        [&address("default.p1")]
    );
}

#[test]
fn the_runtimes_of_one_state_folder_share_their_cache() {
    let in_folder = |folder: &std::path::Path| {
        crate::runtime::MemoryRuntime::default()
            .in_state_folder(folder)
            .keeping_workspaces_in_state_folder()
            .runtime()
    };
    let dir = TestDir::new();
    let one = in_folder(dir.path());
    let two = in_folder(dir.path());
    assert!(std::ptr::eq(one.foreign_cache(), two.foreign_cache()));
    let elsewhere = TestDir::new();
    let three = in_folder(elsewhere.path());
    assert!(!std::ptr::eq(one.foreign_cache(), three.foreign_cache()));
    let memory = scene().runtime();
    assert!(!std::ptr::eq(
        memory.foreign_cache(),
        scene().runtime().foreign_cache()
    ));
}
