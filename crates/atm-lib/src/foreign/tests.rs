//! The cache of other projects (T-553): fresh in one long-lived process, read again only when a project changed.
//! Each test has its own state folder and projects, set for its own thread only, so tests run side by side.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use atm_common::TASK_DIR;
use atm_common::inbox::Inbox;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::query::{Filters, task_views};
use crate::runtime::MemoryRuntime;
use crate::schemes::MemoryProject;
use crate::test_dir::TestDir;

const API: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
const POST: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8b01";

/// A scratch folder with a state folder and a project B (`meta.id` `id`, key ATM) whose one task, ATM-1, has `status`,
/// registered in the `default` workspace; the lookups on this thread use that state folder.
struct Scene {
    dir: PathBuf,
    b: PathBuf,
    id: String,
}

impl Scene {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("atm-lib-foreign-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let b = dir.join("b");
        std::fs::create_dir_all(b.join(TASK_DIR)).unwrap();
        std::fs::create_dir_all(dir.join("home/workspaces")).unwrap();
        let scene = Self {
            id: format!("{name}-b"),
            b,
            dir,
        };
        scene.write_b("in_progress");
        scene.register(true);
        TEST_HOME.with(|h| *h.borrow_mut() = Some(scene.dir.join("home")));
        TEST_FRESH_FOR.with(|f| f.set(None));
        install();
        scene
    }

    fn write_b(&self, status: &str) {
        let document = json!({
            "meta": {"id": self.id, "project": "atm", "format": 2, "key": "ATM", "next_number": 2},
            "tasks": [{"id": API, "number": 1, "key_final": true, "name": "the API", "status": status}],
        });
        std::fs::write(
            self.b.join(TASK_DIR).join("tasks.json"),
            serde_json::to_string_pretty(&document).unwrap(),
        )
        .unwrap();
    }

    fn register(&self, listed: bool) {
        let projects = if listed {
            json!([{"id": "b", "name": "atm", "path": self.b.to_string_lossy()}])
        } else {
            json!([])
        };
        std::fs::write(
            self.dir.join("home/workspaces/default.json"),
            json!({"version": 1, "projects": projects}).to_string(),
        )
        .unwrap();
    }

    fn reference(&self) -> String {
        format!("{}:{API}", self.id)
    }

    fn reads(&self) -> u64 {
        cache().projects.get(&self.b).map_or(0, |e| e.reads)
    }

    /// Project A, in memory: LFB-1 depends on ATM-1.
    fn a(&self) -> Project {
        let task = json!({"id": POST, "number": 1, "key_final": true, "name": "a post", "status": "todo",
            "dependencies": [self.reference()]});
        let meta = json!({"id": "a", "format": 2, "key": "LFB", "next_number": 2});
        let as_task = |v: Value| atm_common::Task::from_value(v).expect("a task");
        Project::new(Box::new(
            MemoryStore::new(
                vec![as_task(task)],
                Vec::new(),
                meta.as_object().expect("settings"),
            )
            .unwrap(),
        ))
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        TEST_HOME.with(|h| *h.borrow_mut() = None);
        TEST_FRESH_FOR.with(|f| f.set(None));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn another_projects_task_is_served_as_found_missing_or_unregistered_in_its_order() {
    let registration = ForeignRegistration {
        name: Some("atm".into()),
        places: vec![ProjectPlace {
            workspace: "default".into(),
            project: Some("atm".into()),
        }],
    };
    let shown = |state| {
        serde_json::to_string(&ForeignTask {
            project: "p1".into(),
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
        status: Some("done".into()),
        archived: true,
        kind: Some(Kind::Done),
        key: Some(("ATM-1".into(), false)),
    };
    assert_eq!(
        shown(ForeignTaskState::Found(registration.clone(), facts.clone())),
        concat!(
            r#"{"project":"p1","project_name":"atm","places":[{"workspace":"default","project":"atm"}],"found":true,"#,
            r#""name":"the API","status":"done","archived":true,"kind":"done","key":"ATM-1","ambiguous":false}"#
        )
    );
    // Without a kind or a key, neither is served, nor whether the key is ambiguous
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
        project: project.into(),
        state: ForeignTaskState::Unregistered,
    };
    let mut named = ForeignTasks::default();
    assert!(named.is_empty());
    named.insert("b:1", unregistered("b"));
    named.insert("a:1", unregistered("a"));
    named.insert("b:1", unregistered("other"));
    assert_eq!(named.get("b:1").map(|t| t.project.as_str()), Some("b"));
    assert_eq!(named.get("c:1"), None);
    assert_eq!(
        json!(named).as_object().unwrap().keys().collect::<Vec<_>>(),
        ["b:1", "a:1"]
    );
}

fn derived(a: &Project) -> Value {
    json!(task_views(a, &Filters::default()).unwrap()[0].derived)
}

#[test]
fn a_change_in_the_other_project_is_seen_by_the_rules_and_the_display_without_a_restart() {
    let scene = Scene::new("done");
    let reference = scene.reference();
    let a = scene.a();
    assert_eq!(
        status(&reference),
        Some((false, Some("in_progress".to_string())))
    );
    let before = derived(&a);
    assert_eq!(before["ready"], json!(false));
    assert_eq!(before["waiting_for"], json!([reference]));
    assert_eq!(before["foreign"][&reference]["kind"], json!("active"));
    assert_eq!(label(&reference).as_deref(), Some("ATM-1"));

    scene.write_b("done");
    assert_eq!(status(&reference), Some((true, Some("done".to_string()))));
    let after = derived(&a);
    assert_eq!(after["ready"], json!(true), "{after}");
    assert_eq!(after["waiting_for"], json!([]));
    assert_eq!(after["foreign"][&reference]["status"], json!("done"));
    assert_eq!(after["foreign"][&reference]["kind"], json!("done"));
}

#[test]
fn an_unchanged_project_is_not_read_again_until_it_expires() {
    let scene = Scene::new("unchanged");
    let reference = scene.reference();
    // Through the registry first, as every use is (a project no registry lists is forgotten)
    assert!(status(&reference).is_some());
    let first = snapshot(&scene.b).unwrap();
    for _ in 0..3 {
        assert!(status(&reference).is_some());
        assert!(Lookup::default().view(&reference).found().is_some());
    }
    assert_eq!(scene.reads(), 1, "read once while its stamp is unchanged");
    assert!(Arc::ptr_eq(&first, &snapshot(&scene.b).unwrap()));
    let version = version(std::slice::from_ref(&scene.id));

    // Expired: read again, though its data is the same, so what was worked out from it stands
    TEST_FRESH_FOR.with(|f| f.set(Some(Duration::ZERO)));
    assert!(status(&reference).is_some());
    assert!(scene.reads() > 1, "read again once expired");
    assert!(Arc::ptr_eq(&first, &snapshot(&scene.b).unwrap()));
    assert_eq!(super::version(std::slice::from_ref(&scene.id)), version);

    // Changed: a new version
    scene.write_b("done");
    assert_ne!(super::version(std::slice::from_ref(&scene.id)), version);
}

#[test]
fn a_project_removed_from_the_workspaces_or_gone_is_unregistered_on_the_next_use() {
    let scene = Scene::new("removed");
    let reference = scene.reference();
    assert!(status(&reference).is_some());
    scene.register(false);
    assert_eq!(status(&reference), None);
    assert_eq!(
        Lookup::default().view(&reference).state,
        ForeignTaskState::Unregistered
    );

    scene.register(true);
    assert!(status(&reference).is_some());
    std::fs::remove_dir_all(&scene.b).unwrap();
    assert_eq!(status(&reference), None);
    assert_eq!(
        Lookup::default().view(&reference).state,
        ForeignTaskState::Unregistered
    );
}

/// ATM-861: `atm task deps` names another project's task by its key, with its status there; `missing` only when its
/// project isn't registered, is gone, or hasn't the task. Each case on the one scene, in turn
#[test]
fn task_deps_shows_another_projects_task_by_its_key_and_status() {
    let scene = Scene::new("deps");
    let reference = scene.reference();
    let waits_for =
        |a: &Project| json!(crate::query::task_dependencies(a, POST).unwrap().waits_for[0]);
    // Registered, in progress there: its key, status and name, and the reference written
    let a = scene.a();
    assert_eq!(
        waits_for(&a),
        json!({"id": "ATM-1", "status": "in_progress", "name": "the API", "reference": reference})
    );
    // Done there
    scene.write_b("done");
    assert_eq!(waits_for(&a)["status"], json!("done"));
    // Archived there: its status, archived
    let document = json!({
        "meta": {"id": scene.id, "project": "atm", "format": 2, "key": "ATM", "next_number": 2},
        "tasks": [],
    });
    let archive = json!({"tasks": [{"id": API, "number": 1, "key_final": true, "name": "the API", "status": "done"}]});
    let folder = scene.b.join(TASK_DIR);
    std::fs::write(folder.join("tasks.json"), document.to_string()).unwrap();
    std::fs::write(folder.join("tasks-archive.json"), archive.to_string()).unwrap();
    assert_eq!(
        waits_for(&a),
        json!({"id": "ATM-1", "status": "done, archived", "name": "the API", "reference": reference})
    );
    // The project hasn't the task
    scene.write_b("todo");
    std::fs::remove_file(folder.join("tasks-archive.json")).unwrap();
    let other = format!("{}:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8c99", scene.id);
    let mut lookup = Lookup::default();
    assert_eq!(
        json!(crate::query::foreign_dependency(
            &other,
            &lookup.view(&other)
        )),
        json!({"id": other, "status": "missing", "name": "", "reference": other})
    );
    // Not registered, then registered but its folder gone
    scene.register(false);
    let missing = json!({"id": reference, "status": "missing", "name": "", "reference": reference});
    assert_eq!(waits_for(&a), missing);
    scene.register(true);
    std::fs::remove_dir_all(&scene.b).unwrap();
    assert_eq!(waits_for(&a), missing);
}

/// ATM-773: an inbox item's task in another registered project, read back as that project has it now, with its name
#[test]
fn an_inbox_item_s_task_in_another_project_is_read_as_that_project_has_it() {
    let scene = Scene::new("inbox");
    let item = json!({"id": "IN-1", "text": "x", "state": "injected", "tasks": ["ATM-1", "ATM-7"],
        "created_at": "2026-11-24T09:00:00Z", "created_by": "Hakan", "updated_at": "2026-11-24T09:00:00Z"});
    let meta = json!({"id": "a", "format": 2, "key": "LFB", "next_number": 1});
    let Value::Object(meta) = meta else {
        unreachable!()
    };
    let store = MemoryStore::new(Vec::new(), Vec::new(), &meta)
        .unwrap()
        .with_inbox(
            Inbox::from_value(json!({"version": 1, "next": 2, "items": [item]})).unwrap(),
            Inbox::empty(),
        );
    let a = Project::new(Box::new(store));
    let states =
        |a: &Project| crate::inbox::show(a, "IN-1").unwrap().to_value()["task_states"].clone();
    assert_eq!(
        states(&a),
        json!([
            {"key": "ATM-1", "found": true, "project": "atm", "name": "the API", "status": "in_progress",
             "kind": "active", "archived": false},
            {"key": "ATM-7", "found": false},
        ])
    );
    // As it is there now
    scene.write_b("done");
    assert_eq!(states(&a)[0]["kind"], json!("done"));
}

/// A project in memory, its `meta.id` `id` and its key `key` (none for "")
fn keyed(id: &str, key: &str) -> MemoryProject {
    let mut meta = json!({"id": id, "format": 2, "next_number": 1});
    if !key.is_empty() {
        meta["key"] = json!(key);
    }
    MemoryProject::new(MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap()).unwrap())
}

/// The project `workspace` lists as `id`, opened by the runtime, as a front end opens it
fn opened(fixture: &MemoryRuntime, workspace: &str, id: &str) -> Project {
    fixture
        .runtime()
        .open_project(
            &ProjectAddress::parse(&format!("memory:{workspace}.{id}")).unwrap(),
            false,
        )
        .unwrap()
}

/// The `meta.id`s of the projects [`other_projects`] lists beside `project`, in order
fn others_of(project: &Project) -> Vec<String> {
    other_projects(project)
        .iter()
        .map(|p| {
            p.store()
                .record()
                .unwrap()
                .project_id()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// ATM-919: the other projects are those the workspaces of the atm the project runs in list, each once, never itself;
/// one that can't be opened left out
#[test]
fn other_projects_are_those_its_atms_workspaces_list_but_itself() {
    // None: it is the only one
    let alone = MemoryRuntime::of(keyed("a-id", "LFB"));
    assert_eq!(
        others_of(&opened(&alone, "default", "p1")),
        Vec::<String>::new()
    );
    // Many, in the workspaces' order (default first, then by ID); a folder two workspaces list, once; one that can't be
    // opened left out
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
    // Opened by its runtime, on its clock
    assert!(
        other_projects(&a)
            .iter()
            .all(|p| p.now() == MemoryRuntime::NOW)
    );
    // Itself is never listed, whichever workspace it was opened from
    assert_eq!(
        others_of(&opened(&fixture, "default", "p2")),
        ["a-id", "d-id", "c-id"]
    );
    let from_work = fixture
        .runtime()
        .open_project(&ProjectAddress::of_folder(&d), false)
        .unwrap();
    assert_eq!(others_of(&from_work), ["a-id", "b-id", "c-id"]);
}

/// ATM-772: another registered project, by its key (any case) or its ID, opened; never the one asking; none or two of
/// a key refused, saying which there are
#[test]
fn a_registered_project_is_found_by_its_key_or_id_never_the_one_asking() {
    let id_of = |p: Project| {
        p.store()
            .record()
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
            id_of(registered_project(&a, name).unwrap()),
            "b-id",
            "{name}"
        );
    }
    // The one asking isn't another project
    let own = registered_project(&a, "LFB").err().unwrap();
    assert!(
        matches!(&own, Error::NotFound(m) if m.contains("registered: ATM")),
        "{own}"
    );
    // None of that name: the others named, by key, else ID
    let fixture = fixture.listing("work", "p3", keyed("c-id", ""));
    let a = opened(&fixture, "default", "p1");
    let missing = registered_project(&a, "XYZ").err().unwrap();
    assert!(
        matches!(&missing, Error::NotFound(m) if m.contains("registered: ATM, c-id")),
        "{missing}"
    );
    // A second project of the same key: refused, by their IDs; each found by its ID
    let fixture = fixture.listing("work", "p4", keyed("d-id", "atm"));
    let a = opened(&fixture, "default", "p1");
    let both = registered_project(&a, "ATM").err().unwrap();
    assert!(
        matches!(&both, Error::Invalid(m) if m.contains("b-id, d-id")),
        "{both}"
    );
    assert_eq!(id_of(registered_project(&a, "d-id").unwrap()), "d-id");
    // Nothing else registered: says how to register one
    let alone = MemoryRuntime::of(keyed("a-id", "LFB"));
    let none = registered_project(&opened(&alone, "default", "p1"), "ATM")
        .err()
        .unwrap();
    assert!(
        none.to_string().contains("atm workspace add-project"),
        "{none}"
    );
}

#[test]
fn the_registry_is_read_again_only_when_the_workspaces_change() {
    let scene = Scene::new("registry");
    let first = registry(&home());
    assert!(Arc::ptr_eq(&first, &registry(&home())));
    scene.register(false);
    let second = registry(&home());
    assert!(!Arc::ptr_eq(&first, &second) && second.is_empty());
}
