//! The window commands' unit tests (ATM-926), on Tauri's mock runtime: each called as the page calls it, from a
//! window of a mock app whose state is an atm of memory parts (its workspaces' projects tell of a change as they are
//! written), its home and state folder the test's own. A working copy's watcher, a real folder's, is the integration tests'.

use atm_common::Task;
use atm_common::environment::FakeEnvironment;
use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::{FakeRepository, MemoryStore};
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::super::tests::{json_of, recorded};
use super::*;

/// `id` as a workspace's ID, which a test gives as a valid one
fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// Task data in memory with one task, T-1
fn project() -> MemoryStore {
    let task =
        serde_json::from_value::<Task>(json!({"id": "T-1", "name": "one", "status": "todo"}))
            .unwrap();
    MemoryStore::new(vec![task], Vec::new(), &serde_json::Map::new()).unwrap()
}

/// `atm`'s project `id` given a second task, T-2, as another process would write it (opened apart from the app's):
/// its store tells its subscribers
fn add_task(atm: &MemoryRuntime, id: &str) {
    atm.open(id)
        .change(|work| {
            work.tasks().push(
                serde_json::from_value::<Task>(
                    json!({"id": "T-2", "name": "two", "status": "todo"}),
                )
                .unwrap(),
            );
            Ok(())
        })
        .unwrap();
}

/// A mock app on `atm`'s workspaces, its home (`HOME`) and state folder in `dir`, where the agents' skills are read and
/// installed, with the windows `main` and `window-1`
fn app(atm: &MemoryRuntime, dir: &TestDir) -> (App<MockRuntime>, [WebviewWindow<MockRuntime>; 2]) {
    let home = dir.path().join("home");
    let atm = atm
        .clone()
        .in_environment(FakeEnvironment::of(&[(
            "HOME",
            home.to_str().expect("a test folder's path is text"),
        )]))
        .with_state_dir(dir.path());
    let app = tauri::test::mock_builder()
        .manage(AppState::new(atm.workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    let window = |label: &str| {
        WebviewWindowBuilder::new(&app, label, WebviewUrl::default())
            .build()
            .expect("a window")
    };
    let windows = [window("main"), window("window-1")];
    (app, windows)
}

/// What a channel was sent, in order, so far
fn sent(received: &std::sync::mpsc::Receiver<tauri::ipc::InvokeResponseBody>) -> Vec<Value> {
    received.try_iter().map(json_of).collect()
}

/// A workspace's subscription tells of a change in any project it lists, as `{workspace, project: null}`, until its
/// window ends it; another window can't
#[test]
fn a_workspace_subscription_tells_of_its_projects_changes_until_its_window_ends_it() {
    let dir = TestDir::new();
    let atm = MemoryRuntime::of(project());
    let (app, [main, other]) = app(&atm, &dir);
    let (channel, received) = recorded();
    let id = block_on(subscribe_workspace(
        main.clone(),
        app.state(),
        WorkspaceId::default_workspace(),
        channel,
    ))
    .expect("subscribed");
    add_task(&atm, "p1");
    assert_eq!(
        sent(&received),
        [json!({"workspace": "default", "project": null})]
    );
    // Another window's unsubscribe ends nothing; its own does, once
    assert_eq!(block_on(unsubscribe(other, app.state(), id)), Ok(false));
    assert_eq!(
        block_on(unsubscribe(main.clone(), app.state(), id)),
        Ok(true)
    );
    assert_eq!(block_on(unsubscribe(main, app.state(), id)), Ok(false));
    add_task(&atm, "p1");
    assert_eq!(sent(&received), Vec::<Value>::new());
}

/// A project's subscription tells of its own changes as `{workspace, project}`, not another project's
#[test]
fn a_project_subscription_tells_of_its_own_changes_only() {
    let dir = TestDir::new();
    let atm = MemoryRuntime::of(project()).listing("default", "p2", project());
    let (app, [main, _]) = app(&atm, &dir);
    let (channel, received) = recorded();
    block_on(subscribe_project(
        main,
        app.state(),
        WorkspaceId::default_workspace(),
        project_named("p1"),
        channel,
    ))
    .expect("subscribed");
    add_task(&atm, "p2");
    assert_eq!(sent(&received), Vec::<Value>::new());
    add_task(&atm, "p1");
    assert_eq!(
        sent(&received),
        [json!({"workspace": "default", "project": "p1"})]
    );
}

/// Each subscription refused is atm's error, and nothing is kept for the window: no such workspace or project, a
/// working copy of a project not in git or with no folder to watch (an ID that can't be one never reaches a command:
/// its argument is refused)
#[test]
fn a_subscription_refused_is_atms_error_and_keeps_nothing() {
    let dir = TestDir::new();
    let atm = MemoryRuntime::of(project())
        .listing("default", "p2", project())
        .with_vcs(
            "p2",
            FakeRepository::with_files(&[("a.md", "# A\n")]).handle(),
        );
    let (app, [main, _]) = app(&atm, &dir);
    let state = || app.state::<AppState>();
    let unknown = AppError::NotFound("unknown workspace".into());
    assert_eq!(
        block_on(subscribe_workspace(
            main.clone(),
            state(),
            workspace_named("nope"),
            recorded().0
        )),
        Err(unknown.clone())
    );
    let project_of = |w: &str, p: &str| {
        block_on(subscribe_project(
            main.clone(),
            state(),
            workspace_named(w),
            project_named(p),
            recorded().0,
        ))
    };
    assert_eq!(project_of("nope", "p1"), Err(unknown));
    assert_eq!(
        project_of("default", "p9"),
        Err(AppError::NotFound("unknown project".into()))
    );
    let working_copy = |p: &str| {
        block_on(subscribe_working_copy(
            main.clone(),
            state(),
            WorkspaceId::default_workspace(),
            project_named(p),
            recorded().0,
        ))
    };
    assert!(matches!(working_copy("p1"), Err(AppError::Refused(m)) if m.contains("git")));
    assert!(matches!(working_copy("p2"), Err(AppError::Failed(m)) if m.contains("no folder")));
    assert!(matches!(working_copy("p9"), Err(AppError::NotFound(_))));
    assert_eq!(state().unwatch_window("main"), 0);
}

/// T-459, T-511: a window's links: the one waiting for it is the answer, then each is sent on its channel; another
/// window's never reaches it
#[test]
fn a_windows_links_wait_for_its_page_then_are_sent_to_it() {
    let dir = TestDir::new();
    let (app, [main, other]) = app(&MemoryRuntime::of(project()), &dir);
    let state = || app.state::<AppState>();
    state().links().send("main", "/board".into());
    let (sent_to, received) = std::sync::mpsc::channel();
    let channel = tauri::ipc::Channel::new(move |body| {
        let _ = sent_to.send(json_of(body));
        Ok(())
    });
    assert_eq!(
        block_on(subscribe_links(main, state(), channel)),
        Ok(Some("/board".into()))
    );
    state().links().send("main", "/projects/p1/tasks".into());
    state().links().send("window-1", "/inbox".into());
    assert_eq!(
        received.try_iter().collect::<Vec<_>>(),
        [json!("/projects/p1/tasks")]
    );
    assert_eq!(
        block_on(subscribe_links(
            other,
            state(),
            tauri::ipc::Channel::new(|_| Ok(()))
        )),
        Ok(Some("/inbox".into()))
    );
}

/// T-458: the agents' skills are read and installed in the state's folders: none there at first; connecting a
/// harness writes its skills there and nowhere else, and the status then says so; a harness atm doesn't know is
/// refused before anything is written
#[test]
fn the_agents_skills_are_read_and_installed_in_the_states_folders() {
    let dir = TestDir::new();
    let (app, _) = app(&MemoryRuntime::of(project()), &dir);
    let state = || app.state::<AppState>();
    let claude = |status: &Value| {
        status
            .as_array()
            .expect("the folders")
            .iter()
            .find(|f| f["harness"] == json!("claude"))
            .cloned()
            .expect("claude's folder")
    };
    let states = |folder: &Value| -> Vec<String> {
        folder["skills"]
            .as_array()
            .expect("its skills")
            .iter()
            .map(|s| s["state"].as_str().unwrap().to_owned())
            .collect()
    };
    let folders = || {
        serde_json::to_value(block_on(agents_status(state())).expect("the status")).expect("json")
    };
    let before = claude(&folders());
    assert!(states(&before).iter().all(|s| s == "missing"), "{before}");

    let unknown = block_on(connect_agents(state(), "nope".into()));
    assert!(matches!(unknown, Err(AppError::Invalid(_))), "{unknown:?}");
    assert!(!dir.path().join("home").exists(), "nothing written");

    let connected = serde_json::to_value(
        block_on(connect_agents(state(), "claude".into())).expect("connected"),
    )
    .expect("json");
    assert_eq!(connected["refused"], json!([]));
    let written = connected["written"].as_array().expect("what was written");
    assert_ne!(written.len(), 0, "{connected}");
    let home = dir.path().join("home");
    for entry in written {
        let path = std::path::PathBuf::from(entry["path"].as_str().expect("a path"));
        assert!(path.starts_with(&home), "{entry}");
    }
    let after = claude(&folders());
    assert!(
        states(&after)
            .iter()
            .all(|s| s == "linked" || s == "copied"),
        "{after}"
    );
}
