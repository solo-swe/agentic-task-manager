//! Integration: the commands on a real state folder (a project in a git repository, on disk), through atm-lib, and
//! through Tauri's mock runtime with the app's own context, so its capability decides what a window may call. (Here,
//! not in `tests/`: the commands' handler macros and the app's context are this crate's.)

use super::commands::{
    AppError, ReloadAnswer, ReviewFilters, TaskFilters, annotations_of, clashes_of, document_of,
    documents_of, file_of, fresh_claims, fresh_projects, fresh_tasks, fresh_worktrees, graph_of,
    history_of, logo_of, members_of, releases_of, review_of, reviews_of, search_in, sprints_of,
    stats_of, sync_of, tally_of, task_of, work_of, workspaces_of,
};
use super::*;
use crate::navigation::{PLATFORM_FRAMES, PLATFORM_PAGE};
use atm_common::{DocumentPath, ObjectId, ProjectId, WorkspaceId};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A reload's answer with no tag known: always its body, as the JSON the page gets
fn body_of<T: serde::Serialize>(
    answer: Result<ReloadAnswer<T>, AppError>,
) -> Result<Value, AppError> {
    answer.map(|a| json!(a.body.expect("a body with no tag known")))
}

/// A reload's answer, its body as the JSON the page gets
fn as_page_gets<T: serde::Serialize>(answer: ReloadAnswer<T>) -> ReloadAnswer<Value> {
    ReloadAnswer {
        tag: answer.tag,
        body: answer.body.map(|body| json!(body)),
    }
}

/// The projects route's answer
fn projects_of(workspaces: &atm_lib::Workspaces, w: &WorkspaceId) -> Result<Value, AppError> {
    body_of(fresh_projects(workspaces, w, None))
}

/// The tasks route's answer
fn tasks_of(
    workspaces: &atm_lib::Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
    filters: TaskFilters,
) -> Result<Value, AppError> {
    body_of(fresh_tasks(workspaces, w, p, filters, None))
}

/// The claims route's answer
fn claims_of(
    workspaces: &atm_lib::Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<Value, AppError> {
    body_of(fresh_claims(workspaces, w, p, None))
}

/// The worktrees route's answer
fn worktrees_of(
    workspaces: &atm_lib::Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<Value, AppError> {
    body_of(fresh_worktrees(workspaces, w, p, None))
}

/// `id` as a workspace's ID, which a test gives as a valid one
fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// `path` as a document's path, which a test gives as a valid one
fn document_at(path: &str) -> DocumentPath {
    DocumentPath::parse(path).expect("a document's path")
}

/// The `work` workspace of [`a_state_with_a_project`], and its project
fn work_and_app() -> (WorkspaceId, ProjectId) {
    (workspace_named("work"), project_named("abcd1234"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atm-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

#[test]
fn an_empty_state_folder_has_only_default_with_no_projects() {
    let home = scratch("empty");
    let workspaces = workspaces_in(&home);
    assert_eq!(
        json!(workspaces_of(&workspaces)),
        json!({"workspaces": [{"id": "default", "projects": 0}], "recent": "default"})
    );
    assert_eq!(
        projects_of(&workspaces, &WorkspaceId::default_workspace()),
        Ok(json!({"projects": [], "remote": []}))
    );
    assert_eq!(
        projects_of(&workspaces, &workspace_named("nope")),
        Err(AppError::NotFound("unknown workspace".into()))
    );
}

/// A 1×1 PNG.
const PIXEL: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

/// The app's state on the state folder `home`, the agents' skills read and installed in a home folder inside it, so a
/// test never touches the user's.
fn state_in(home: &Path) -> AppState {
    AppState::new(workspaces_in(home))
}

/// The workspaces of the state folder `home` on the environment the app's state runs on (`state_in`), so what a
/// test expects is read as the app reads it: the same home folder, and no `USER` (who "you" are, where git has no
/// name for the user, as on CI)
fn workspaces_in(home: &Path) -> atm_lib::Workspaces {
    let user_home = home.join("user-home");
    let environment = atm_common::environment::FakeEnvironment::of(&[(
        "HOME",
        user_home.to_str().expect("a test folder's path is text"),
    )]);
    atm_lib::Workspaces::of(with_known_stores(
        atm_lib::AtmRuntime::of(atm_lib::AtmConfig::new(home.to_path_buf()))
            .with_environment(std::sync::Arc::new(environment)),
    ))
}

/// `runtime` opening the task stores the app's start registers, on its git
fn with_known_stores(runtime: atm_lib::AtmRuntime) -> atm_lib::AtmRuntime {
    let git = atm_lib::ProjectRuntime::git(&runtime);
    let stores = atm_lib::register_known_stores(atm_lib::StoreRegistry::default(), git);
    runtime.with_stores(stores)
}

/// The workspaces of the state folder `home`, kept in its files, in the real runtime, as the CLI keeps them
pub(crate) fn in_real_runtime(home: &Path) -> atm_lib::Workspaces {
    with_known_stores(atm_lib::AtmRuntime::of(atm_lib::AtmConfig::new(
        home.to_path_buf(),
    )))
    .workspaces()
}

/// A state folder whose `default` and `work` workspaces list one project (a git repository with a task, a
/// document, an image and a logo).
fn a_state_with_a_project(name: &str) -> PathBuf {
    let home = scratch(name);
    let root = home.join("project");
    let task_dir = root.join(".agentic-task-manager");
    std::fs::create_dir_all(&task_dir).expect("the task folder");
    let tasks = json!({
        "meta": {"id": "abcd1234", "project": "App", "logo": "logo.png"},
        "tasks": [{"id": "T-1", "name": "Find the needle", "status": "todo",
                   "created_at": "2026-11-08T10:00:00Z", "updated_at": "2026-11-08T10:00:00Z"}],
    });
    std::fs::write(task_dir.join("tasks.json"), tasks.to_string()).expect("tasks.json");
    std::fs::write(root.join("README.md"), "# App\n\nA needle.\n").expect("README.md");
    std::fs::write(root.join("pixel.png"), PIXEL).expect("pixel.png");
    std::fs::write(root.join("logo.png"), PIXEL).expect("logo.png");
    let git = |args: &[&str]| {
        let done = std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .expect("git");
        assert!(done.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    // A commit, for a review's round to be made from
    git(&[
        "-c",
        "user.name=Tester",
        "-c",
        "user.email=tester@example.com",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "The project",
    ]);
    let list = format!(
        "workspace.projects.0 = abcd1234\nworkspace.projects.0.name = App\nworkspace.projects.0.path = {}\n",
        root.to_string_lossy()
    );
    let folder = home.join("workspaces");
    std::fs::create_dir_all(&folder).expect("the workspaces folder");
    for w in ["default", "work"] {
        std::fs::write(folder.join(format!("{w}.conf")), &list).expect("a workspace");
    }
    home
}

/// The project's commit in a state from [`a_state_with_a_project`], by its full object ID: a page names a revision
/// so (ATM-671)
fn head_of(home: &Path) -> String {
    let done = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(home.join("project"))
        .output()
        .expect("git");
    assert!(done.status.success(), "git rev-parse HEAD");
    String::from_utf8_lossy(&done.stdout).trim().to_string()
}

/// What the REST API answers for `path?query`: its status, and its body (as JSON, without `generated_at`, when
/// it is JSON). On the app's environment (`workspaces_in`), so who "you" are is the same on both sides, whatever the
/// machine's `USER`.
fn rest(home: &Path, path: &str, query: &str) -> (u16, Value, Vec<u8>) {
    let projects = atm_api::routes::Projects::of(workspaces_in(home));
    let response = atm_api::routes::serve(
        &projects,
        path,
        atm_api::routes::QueryString(query),
        &axum::http::HeaderMap::new(),
    );
    let status = response.status().as_u16();
    let bytes =
        tauri::async_runtime::block_on(axum::body::to_bytes(response.into_body(), usize::MAX))
            .expect("the body")
            .to_vec();
    let mut body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if let Some(map) = body.as_object_mut() {
        map.remove("generated_at");
    }
    (status, body, bytes)
}

/// ATM-768: a reload's answer is the read's, with a tag; given that tag back with nothing new, it carries no body; a
/// stale tag, or a change to what it depends on, gets the body again
#[test]
fn a_reload_with_nothing_new_carries_no_body() {
    let home = a_state_with_a_project("fresh");
    let workspaces = workspaces_in(&home);
    let (work, app) = work_and_app();
    let todo = || TaskFilters {
        status: vec!["todo".into()],
        ..TaskFilters::default()
    };
    let reads = |known: Option<&str>| -> Vec<ReloadAnswer<Value>> {
        vec![
            as_page_gets(fresh_projects(&workspaces, &work, known).expect("the projects")),
            as_page_gets(fresh_tasks(&workspaces, &work, &app, todo(), known).expect("the tasks")),
            as_page_gets(fresh_claims(&workspaces, &work, &app, known).expect("the claims")),
            as_page_gets(fresh_worktrees(&workspaces, &work, &app, known).expect("the worktrees")),
        ]
    };
    // None given: each answers what its plain read does
    let first = reads(None);
    let plain = [
        projects_of(&workspaces, &work).expect("the projects"),
        tasks_of(&workspaces, &work, &app, todo()).expect("the tasks"),
        claims_of(&workspaces, &work, &app).expect("the claims"),
        worktrees_of(&workspaces, &work, &app).expect("the worktrees"),
    ];
    for (answer, plain) in first.iter().zip(&plain) {
        assert_eq!(answer.body.as_ref(), Some(plain));
        assert!(
            answer.tag.starts_with('"') && answer.tag.len() == 18,
            "{}",
            answer.tag
        );
    }
    // Each its own tag, given back: no body, the same tag
    for (i, answer) in first.iter().enumerate() {
        let again = &reads(Some(&answer.tag))[i];
        assert_eq!(again.body, None, "read {i}");
        assert_eq!(again.tag, answer.tag, "read {i}");
    }
    // A stale tag: the body
    assert!(
        reads(Some("\"0000000000000000\""))
            .iter()
            .all(|a| a.body.is_some())
    );
    // Other filters are another answer: another tag
    let all =
        fresh_tasks(&workspaces, &work, &app, TaskFilters::default(), None).expect("all the tasks");
    assert_ne!(all.tag, first[1].tag);
    // A task added: the tasks and the project list (its summary) change, with their tags
    let file = home.join("project/.agentic-task-manager/tasks.json");
    let mut data: Value =
        serde_json::from_str(&std::fs::read_to_string(&file).expect("tasks.json")).expect("json");
    data["tasks"].as_array_mut().expect("tasks").push(json!({
        "id": "T-2", "name": "Another", "status": "todo",
        "created_at": "2026-11-08T11:00:00Z", "updated_at": "2026-11-08T11:00:00Z"}));
    std::fs::write(&file, data.to_string()).expect("tasks.json");
    let tasks =
        fresh_tasks(&workspaces, &work, &app, todo(), Some(&first[1].tag)).expect("the tasks");
    assert_ne!(tasks.tag, first[1].tag);
    assert_eq!(
        json!(tasks.body.expect("the new tasks"))["tasks"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    let projects = fresh_projects(&workspaces, &work, Some(&first[0].tag)).expect("the projects");
    assert!(
        projects.body.is_some(),
        "the list changed with the task data"
    );
    // An error is the read's, whatever was known
    assert!(matches!(
        fresh_tasks(
            &workspaces,
            &work,
            &project_named("ffff0000"),
            todo(),
            Some(&first[1].tag)
        ),
        Err(AppError::NotFound(_))
    ));
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-765: the documents' listing the app answers is its REST route's: every one, those a query names, a query too
/// long refused by both
#[test]
fn the_documents_listing_answers_what_its_rest_route_does() {
    let home = a_state_with_a_project("listing");
    let workspaces = workspaces_in(&home);
    let (work, app) = work_and_app();
    let p = "/api/v2/workspaces/work/projects/abcd1234/documents";
    for query in ["", "q=read", "q=nothing"] {
        let q = query.strip_prefix("q=").unwrap_or_default();
        let listed =
            serde_json::to_value(documents_of(&workspaces, &work, &app, q).expect("the documents"))
                .expect("json");
        let (status, body, _) = rest(&home, p, query);
        assert_eq!((status, body), (200, listed), "{query}");
    }
    let all = documents_of(&workspaces, &work, &app, "").expect("the documents");
    assert_eq!(all.documents[0].path, "README.md", "{all:?}");
    let long = "x".repeat(201);
    assert!(matches!(
        documents_of(&workspaces, &work, &app, &long),
        Err(AppError::Invalid(_))
    ));
    assert_eq!(rest(&home, p, &format!("q={long}")).0, 400);
    assert!(matches!(
        documents_of(&workspaces, &work, &project_named("ffff0000"), ""),
        Err(AppError::NotFound(_))
    ));
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ADR-003 §5: each read the app's commands make answers what its REST route does
#[test]
fn each_command_answers_what_its_rest_route_does() {
    let home = a_state_with_a_project("agree");
    let workspaces = workspaces_in(&home);
    let (work, app) = work_and_app();
    let v2 = "/api/v2/workspaces/work";
    let p = "/api/v2/workspaces/work/projects/abcd1234";
    let ok = |(status, body, _): (u16, Value, Vec<u8>)| {
        assert_eq!(status, 200, "{body}");
        body
    };

    assert_eq!(
        ok(rest(&home, "/api/v2/workspaces", "")),
        json!(workspaces_of(&workspaces))
    );
    let listed = projects_of(&workspaces, &work).expect("the projects");
    assert_eq!(listed["projects"][0]["missing"], json!(false), "{listed}");
    assert_eq!(ok(rest(&home, &format!("{v2}/projects"), "")), listed);
    // A workspace's members (ATM-844): the same answer, and neither opens it
    let recent = workspaces.recent();
    let members = json!(members_of(&workspaces, &work).expect("the members"));
    assert_eq!(members["members"][0]["id"], json!("abcd1234"), "{members}");
    assert_eq!(ok(rest(&home, &format!("{v2}/members"), "")), members);
    workspaces
        .opened(&WorkspaceId::default_workspace())
        .expect("recent.json");
    let _ = members_of(&workspaces, &work);
    let _ = rest(&home, &format!("{v2}/members"), "");
    assert_eq!(workspaces.recent(), "default", "was {recent}");
    let found = json!(search_in(&workspaces, &work, "needle").expect("the search"));
    assert_eq!(found, json!({"abcd1234": ["T-1"]}));
    assert_eq!(ok(rest(&home, &format!("{v2}/search"), "q=needle")), found);
    let filters = TaskFilters {
        status: vec!["todo".into()],
        ..TaskFilters::default()
    };
    let tasks = tasks_of(&workspaces, &work, &app, filters).expect("the tasks");
    assert_eq!(ok(rest(&home, &format!("{p}/tasks"), "status=todo")), tasks);
    assert_eq!(
        ok(rest(&home, &format!("{p}/claims"), "")),
        claims_of(&workspaces, &work, &app).expect("the claims")
    );
    assert_eq!(
        ok(rest(&home, &format!("{p}/worktrees"), "")),
        worktrees_of(&workspaces, &work, &app).expect("the worktrees")
    );
    assert_eq!(
        ok(rest(&home, &format!("{p}/documents"), "path=README.md")),
        serde_json::to_value(
            document_of(&workspaces, &work, &app, &document_at("README.md"), None)
                .expect("the document")
        )
        .expect("json")
    );
    let listed = serde_json::to_value(
        reviews_of(&workspaces, &work, &app, ReviewFilters::default()).expect("the reviews"),
    )
    .expect("json");
    assert_eq!(listed["reviews"], json!([]), "{listed}");
    assert_eq!(ok(rest(&home, &format!("{p}/reviews"), "")), listed);
    let pixel = document_at("pixel.png");
    let (status, _, bytes) = rest(&home, &format!("{p}/files"), "path=pixel.png");
    let image = file_of(&workspaces, &work, &app, &pixel, None).expect("the image");
    assert_eq!((status, bytes), (200, image.data));
    // At a revision too (a review's image file's side, ATM-689), named by its full object ID (ATM-671)
    let head = head_of(&home);
    let (status, _, bytes) = rest(
        &home,
        &format!("{p}/files"),
        &format!("path=pixel.png&at={head}"),
    );
    let revision = ObjectId::parse(&head).expect("the commit's ID");
    let then = file_of(&workspaces, &work, &app, &pixel, Some(&revision)).expect("at HEAD");
    assert_eq!((status, bytes), (200, then.data));
    // A name that moves is refused by the route as the command refuses it (its own test, below)
    let (status, _, _) = rest(&home, &format!("{p}/files"), "path=pixel.png&at=HEAD");
    assert_eq!(status, 400);
    let (status, _, bytes) = rest(&home, &format!("{p}/logo"), "");
    let logo = logo_of(&workspaces, &work, &app)
        .expect("the logo")
        .expect("a logo");
    assert_eq!((status, bytes), (200, logo.data));
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ADR-003 §5: each read the app's commands make refuses what its REST route refuses
#[test]
fn each_command_refuses_what_its_rest_route_refuses() {
    let home = a_state_with_a_project("refuse");
    let workspaces = workspaces_in(&home);
    let (work, app) = work_and_app();
    let v2 = "/api/v2/workspaces/work";
    let p = "/api/v2/workspaces/work/projects/abcd1234";
    assert_eq!(rest(&home, "/api/v2/workspaces/nope/projects", "").0, 404);
    assert_eq!(
        tasks_of(
            &workspaces,
            &work,
            &project_named("ffff0000"),
            TaskFilters::default()
        ),
        Err(AppError::NotFound("unknown project".into()))
    );
    assert_eq!(
        rest(&home, &format!("{v2}/projects/ffff0000/tasks"), "").0,
        404
    );
    assert!(matches!(
        review_of(&workspaces, &work, &app, "CR-9", None, None),
        Err(AppError::NotFound(_))
    ));
    assert_eq!(rest(&home, &format!("{p}/reviews/CR-9"), "").0, 404);
    // ATM-1133: a path outside the project, and lines that aren't any
    for (path, lines, query) in [
        ("../a.md", None, "path=..%2Fa.md"),
        ("a.md", Some("2-1"), "path=a.md&lines=2-1"),
    ] {
        assert!(matches!(
            annotations_of(&workspaces, &work, &app, path, None, lines),
            Err(AppError::Invalid(_))
        ));
        assert_eq!(rest(&home, &format!("{p}/annotations"), query).0, 400);
    }
    assert!(matches!(
        reviews_of(
            &workspaces,
            &work,
            &app,
            ReviewFilters {
                status: vec!["merged".into()],
                ..ReviewFilters::default()
            }
        ),
        Err(AppError::Invalid(_))
    ));
    assert_eq!(rest(&home, &format!("{p}/reviews"), "status=merged").0, 400);
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// Each read command, its arguments, and what the plain function behind it answers (for a state folder made by
/// `a_state_with_a_project`, its commit `head`); `list_projects` last, as it opens `work`
#[allow(clippy::too_many_lines)] // reason: one entry per read command, the table growing with them
fn expected_answers(
    workspaces: &atm_lib::Workspaces,
    head: &str,
) -> Vec<(&'static str, Value, Value)> {
    let (work, app) = work_and_app();
    let (readme, pixel) = (document_at("README.md"), document_at("pixel.png"));
    let revision = ObjectId::parse(head).expect("the commit's ID");
    let at = json!({"workspace": "work", "project": "abcd1234"});
    let with = |extra: Value| {
        let mut args = at.clone();
        if let (Some(args), Some(extra)) = (args.as_object_mut(), extra.as_object()) {
            args.extend(extra.clone());
        }
        args
    };
    vec![
        ("version", json!({}), json!(atm_common::VERSION)),
        ("shell", json!({}), json!(windows::shell_of())),
        (
            "list_workspaces",
            json!({}),
            json!(workspaces_of(workspaces)),
        ),
        (
            "workspace_members",
            json!({"workspace": "work"}),
            json!(members_of(workspaces, &work).expect("the members")),
        ),
        (
            "search",
            json!({"workspace": "work", "q": "needle"}),
            json!(search_in(workspaces, &work, "needle").expect("search")),
        ),
        (
            "project_tasks",
            with(json!({"filters": {"status": ["todo"]}})),
            fresh(fresh_tasks(
                workspaces,
                &work,
                &app,
                TaskFilters {
                    status: vec!["todo".into()],
                    ..TaskFilters::default()
                },
                None,
            )),
        ),
        (
            "project_stats",
            with(json!({"tasks": ["T-1"], "from": null, "to": null})),
            serde_json::to_value(
                stats_of(
                    workspaces,
                    &work,
                    &app,
                    Some(vec!["T-1".into()]),
                    None,
                    None,
                )
                .expect("stats"),
            )
            .expect("json"),
        ),
        (
            "project_sync",
            with(json!({})),
            serde_json::to_value(sync_of(workspaces, &work, &app).expect("sync")).expect("json"),
        ),
        (
            "project_tally",
            with(json!({"filters": {"collection": "inbox"}})),
            serde_json::to_value(
                tally_of(
                    workspaces,
                    &work,
                    &app,
                    TaskFilters {
                        collection: atm_common::Collection::Inbox,
                        ..TaskFilters::default()
                    },
                )
                .expect("tally"),
            )
            .expect("json"),
        ),
        (
            "project_graph",
            with(json!({})),
            serde_json::to_value(graph_of(workspaces, &work, &app).expect("graph")).expect("json"),
        ),
        (
            "project_sprints",
            with(json!({})),
            serde_json::to_value(sprints_of(workspaces, &work, &app).expect("sprints"))
                .expect("json"),
        ),
        (
            "project_releases",
            with(json!({})),
            serde_json::to_value(releases_of(workspaces, &work, &app).expect("releases"))
                .expect("json"),
        ),
        (
            "project_work",
            with(json!({})),
            serde_json::to_value(work_of(workspaces, &work, &app).expect("work")).expect("json"),
        ),
        (
            "project_history",
            with(json!({})),
            serde_json::to_value(history_of(workspaces, &work, &app).expect("history"))
                .expect("json"),
        ),
        (
            "project_clashes",
            with(json!({})),
            serde_json::to_value(clashes_of(workspaces, &work, &app).expect("clashes"))
                .expect("json"),
        ),
        (
            "project_task",
            with(json!({"key": "T-1"})),
            serde_json::to_value(
                task_of(
                    workspaces,
                    &work,
                    &app,
                    atm_common::Collection::Tasks,
                    "T-1",
                )
                .expect("task"),
            )
            .expect("json"),
        ),
        (
            "claims",
            at.clone(),
            fresh(fresh_claims(workspaces, &work, &app, None)),
        ),
        (
            "worktrees",
            at.clone(),
            fresh(fresh_worktrees(workspaces, &work, &app, None)),
        ),
        (
            "document",
            with(json!({"path": "README.md"})),
            serde_json::to_value(
                document_of(workspaces, &work, &app, &readme, None).expect("document"),
            )
            .expect("json"),
        ),
        (
            "project_documents",
            with(json!({"q": "read"})),
            serde_json::to_value(documents_of(workspaces, &work, &app, "read").expect("documents"))
                .expect("json"),
        ),
        (
            "project_reviews",
            with(json!({"filters": {}})),
            serde_json::to_value(
                reviews_of(workspaces, &work, &app, ReviewFilters::default()).expect("reviews"),
            )
            .expect("json"),
        ),
        (
            "file",
            with(json!({"path": "pixel.png"})),
            serde_json::to_value(file_of(workspaces, &work, &app, &pixel, None).expect("file"))
                .expect("json"),
        ),
        (
            "file",
            with(json!({"path": "pixel.png", "at": head})),
            serde_json::to_value(
                file_of(workspaces, &work, &app, &pixel, Some(&revision)).expect("file at HEAD"),
            )
            .expect("json"),
        ),
        (
            "logo",
            at.clone(),
            serde_json::to_value(logo_of(workspaces, &work, &app).expect("logo")).expect("json"),
        ),
        ("unsubscribe", json!({"id": 99}), json!(false)),
        (
            "list_projects",
            json!({"workspace": "work"}),
            fresh(fresh_projects(workspaces, &work, None)),
        ),
    ]
}

/// A reload's answer as JSON
fn fresh<T: serde::Serialize>(answer: Result<ReloadAnswer<T>, AppError>) -> Value {
    serde_json::to_value(answer.expect("a reload's answer")).expect("json")
}

/// Pages that may call no command: a remote one, one from `CompMD`'s own scheme, where its sandbox frames are
/// (ADR-004), and one from atm's asset scheme, which serves no page (T-503)
const ELSEWHERE: [&str; 5] = [
    "https://example.com",
    "compmd://localhost",
    "http://compmd.localhost",
    "atm://localhost",
    "http://atm.localhost",
];

/// ATM-677, audit A6: Tauri counts every scheme the app registers as local, `compmd:` among them, so the window's
/// capability alone lets a call from the `CompMD` frames through; the app's guard refuses it by its `Origin`, and still
/// answers the app's page
#[test]
fn a_call_from_compmds_frames_is_refused_though_the_capability_covers_it() {
    let home = scratch("frames");
    let from = |origin: &str| {
        let mut request = ipc_request("version", &json!({}), origin);
        request.headers.insert(
            "origin",
            tauri::http::HeaderValue::from_str(origin).expect("a header"),
        );
        request
    };
    let serving_compmd = |builder: tauri::Builder<tauri::test::MockRuntime>| {
        builder
            .manage(state_in(&home))
            .register_uri_scheme_protocol("compmd", |_context, _request| {
                tauri::http::Response::new(Vec::new())
            })
    };
    // Without the guard: the capability lets CompMD's frames call the app
    let open = serving_compmd(tauri::test::mock_builder())
        .invoke_handler(tauri::generate_handler![version])
        .build(context())
        .expect("the mock app");
    let window = tauri::WebviewWindowBuilder::new(&open, "main", tauri::WebviewUrl::default())
        .build()
        .expect("a window");
    assert!(
        tauri::test::get_ipc_response(&window, from(PLATFORM_FRAMES)).is_ok(),
        "Tauri counts compmd: as local: without the guard a frame calls the app"
    );
    // With it, as the app runs: refused, and the page still answered
    let guarded = serving_compmd(tauri::test::mock_builder())
        .invoke_handler(navigation::guarded(tauri::generate_handler![version]))
        .build(context())
        .expect("the mock app");
    let window = tauri::WebviewWindowBuilder::new(&guarded, "main", tauri::WebviewUrl::default())
        .build()
        .expect("a window");
    let refused = tauri::test::get_ipc_response(&window, from(PLATFORM_FRAMES))
        .expect_err("a call from CompMD's frames");
    assert!(
        refused.to_string().contains("only the app's page"),
        "{refused}"
    );
    assert!(tauri::test::get_ipc_response(&window, from(PLATFORM_PAGE)).is_ok());
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// Through the app's own context, so its capability is what lets the window call them
#[test]
fn the_main_windows_capability_lets_it_call_the_commands() {
    let home = a_state_with_a_project("ipc");
    let workspaces = workspaces_in(&home);
    let (_app, window) = app_with_the_reads(&home);
    let request = ipc_request;
    // Each command reaches its atm-lib call: it answers what the plain function does. `work` is opened first, as
    // list_projects (last) opens it
    workspaces
        .opened(&workspace_named("work"))
        .expect("recent.json");
    for (command, args, expected) in expected_answers(&workspaces, &head_of(&home)) {
        let answer = tauri::test::get_ipc_response(&window, request(command, &args, PLATFORM_PAGE))
            .expect(command);
        assert_eq!(
            answer.deserialize::<Value>().expect("json"),
            expected,
            "{command}"
        );
        // A page from anywhere else gets nothing (docs/guides/tauri.md)
        for elsewhere in ELSEWHERE {
            let refused =
                tauri::test::get_ipc_response(&window, request(command, &args, elsewhere));
            assert!(
                refused.is_err(),
                "{command} answered a page from {elsewhere}"
            );
        }
    }
    // Connecting agents (T-458): the status reads the harnesses atm knows; connecting reaches atm-lib's install,
    // which refuses a harness it doesn't know before writing anything (so this test writes nowhere), and a page
    // from anywhere else can't ask for it
    let status =
        tauri::test::get_ipc_response(&window, request("agents_status", &json!({}), PLATFORM_PAGE))
            .expect("agents_status")
            .deserialize::<Value>()
            .expect("json");
    assert_eq!(status[0]["harness"], json!("claude"), "{status}");
    let unknown = tauri::test::get_ipc_response(
        &window,
        request("connect_agents", &json!({"harness": "nope"}), PLATFORM_PAGE),
    )
    .expect_err("an unknown harness");
    assert_eq!(unknown["kind"], json!("invalid"), "{unknown}");
    let remote = tauri::test::get_ipc_response(
        &window,
        request(
            "connect_agents",
            &json!({"harness": "claude"}),
            "https://example.com",
        ),
    );
    assert!(remote.is_err(), "connect_agents answered a remote page");
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// A command's refusal reaches the page as atm's kind, with its message: no such workspace; a path or a revision
/// the command parses, as the route refuses it (a name that moves, ATM-671; a path atm never serves). A workspace or
/// project that can't be an ID is refused as an argument, by Tauri
#[test]
fn a_commands_refusal_reaches_the_page_as_atms_kind() {
    let home = a_state_with_a_project("ipc-refused");
    let (_app, window) = app_with_the_reads(&home);
    let refused = |command: &str, args: Value| {
        tauri::test::get_ipc_response(&window, ipc_request(command, &args, PLATFORM_PAGE))
            .expect_err("refused")
    };
    assert_eq!(
        refused("claims", json!({"workspace": "nope", "project": "x"})),
        json!({"kind": "not_found", "message": "unknown workspace"})
    );
    let at = |extra: Value| {
        let mut args = json!({"workspace": "work", "project": "abcd1234"});
        args.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        args
    };
    let head = refused("file", at(json!({"path": "pixel.png", "at": "HEAD"})));
    assert_eq!(head["kind"], json!("invalid"), "{head}");
    let secret = refused("file", at(json!({"path": ".env"})));
    assert_eq!(secret["kind"], json!("refused"), "{secret}");
    for (workspace, project) in [("../x", "abcd1234"), ("work", "a/b")] {
        let bad = refused(
            "file",
            json!({"workspace": workspace, "project": project, "path": "pixel.png"}),
        );
        assert!(
            bad.as_str().is_some_and(|m| m.contains("invalid args")),
            "{bad}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// A mock app on the state folder `home`, in the app's own context, with the read commands, and its `main` window
fn app_with_the_reads(
    home: &Path,
) -> (
    tauri::App<tauri::test::MockRuntime>,
    tauri::WebviewWindow<tauri::test::MockRuntime>,
) {
    let app = tauri::test::mock_builder()
        .manage(state_in(home))
        .invoke_handler(tauri::generate_handler![
            version,
            shell,
            list_workspaces,
            list_projects,
            workspace_members,
            search,
            project_tasks,
            project_stats,
            project_sync,
            project_tally,
            project_task,
            project_graph,
            project_sprints,
            project_releases,
            project_work,
            project_clashes,
            project_history,
            claims,
            worktrees,
            document,
            project_documents,
            file,
            logo,
            project_reviews,
            project_review,
            unsubscribe,
            agents_status,
            connect_agents,
        ])
        .build(context())
        .expect("the mock app");
    let window = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("a window");
    (app, window)
}

/// A call of `command` with `args` from a page at `url`.
fn ipc_request(command: &str, args: &Value, url: &str) -> tauri::webview::InvokeRequest {
    tauri::webview::InvokeRequest {
        cmd: command.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: url.parse().expect("a URL"),
        body: tauri::ipc::InvokeBody::Json(args.clone()),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_string(),
    }
}

/// The review commands (ATM-572) reach atm-lib's review requests, which refuse a body that isn't the request and
/// a review that isn't there before changing anything; a page from anywhere else can't call them
#[test]
fn the_review_commands_reach_atm_lib_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("review-ipc");
    let app = tauri::test::mock_builder()
        .manage(state_in(&home))
        .invoke_handler(tauri::generate_handler![
            create_review,
            close_review,
            set_review_tasks,
            set_review_baseline,
            submit_review_decision,
            add_review_comment,
            update_review_comment,
            reply_to_review_comment,
            reopen_review,
        ])
        .build(context())
        .expect("the mock app");
    let window = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("a window");
    let request = ipc_request;
    let on = |extra: Value| {
        let mut args = json!({"workspace": "work", "project": "abcd1234", "review": "CR-9"});
        args.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        args
    };
    let calls = [
        (
            "add_review_comment",
            on(json!({"comment": {"body": "Why?"}})),
        ),
        (
            "reply_to_review_comment",
            on(json!({"comment": "c1", "body": "Done."})),
        ),
        (
            "update_review_comment",
            on(json!({"comment": "c1", "update": {"resolved": true}})),
        ),
        (
            "submit_review_decision",
            on(json!({"decision": {"decision": "approve"}})),
        ),
        (
            "close_review",
            on(json!({"closing": {"status": "closed", "reason": "No."}})),
        ),
        ("set_review_tasks", on(json!({"tasks": []}))),
        ("set_review_baseline", on(json!({"baseline": "HEAD"}))),
        ("reopen_review", on(json!({"reason": "Again."}))),
    ];
    for (command, args) in &calls {
        let missing = tauri::test::get_ipc_response(&window, request(command, args, PLATFORM_PAGE))
            .expect_err(command);
        assert_eq!(missing["kind"], json!("not_found"), "{command}: {missing}");
        for elsewhere in ELSEWHERE {
            assert!(
                tauri::test::get_ipc_response(&window, request(command, args, elsewhere)).is_err(),
                "{command} answered a page from {elsewhere}"
            );
        }
    }
    let not_one = tauri::test::get_ipc_response(
        &window,
        request(
            "add_review_comment",
            &on(json!({"comment": {"body": "x", "author": "claude:x"}})),
            PLATFORM_PAGE,
        ),
    )
    .expect_err("not a comment");
    assert_eq!(not_one["kind"], json!("invalid"), "{not_one}");
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// I25, T-511: a window the app opens (`window-<n>`) may call the commands as the main window does; a window by any
/// other label may call none
#[test]
fn a_window_the_app_opens_has_the_main_windows_capability_and_no_other() {
    let home = scratch("windows");
    let app = tauri::test::mock_builder()
        .manage(state_in(&home))
        .invoke_handler(tauri::generate_handler![
            version,
            shell,
            list_workspaces,
            unsubscribe
        ])
        .build(context())
        .expect("the mock app");
    let window = |label: &str| {
        tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::default())
            .build()
            .expect("a window")
    };
    let (opened, stranger) = (window("window-1"), window("other"));
    for (command, args) in [
        ("version", json!({})),
        ("shell", json!({})),
        ("list_workspaces", json!({})),
        ("unsubscribe", json!({"id": 1})),
    ] {
        let request = || tauri::webview::InvokeRequest {
            cmd: command.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: PLATFORM_PAGE.parse().expect("a URL"),
            body: tauri::ipc::InvokeBody::Json(args.clone()),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        };
        assert!(
            tauri::test::get_ipc_response(&opened, request()).is_ok(),
            "{command} from window-1"
        );
        assert!(
            tauri::test::get_ipc_response(&stranger, request()).is_err(),
            "{command} answered a window the capability doesn't name"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-551: the window opens an external link only through the app's `open_url`, which refuses what isn't a web or
/// mail link with a typed error; the opener plugin's own commands are refused, as the page has no permission of
/// the plugin's. (Only refusals are asked for here: an accepted URL would open the browser.)
#[test]
fn the_window_opens_links_only_through_open_url() {
    let home = scratch("open-url");
    let app = with_plugins(tauri::test::mock_builder())
        .manage(state_in(&home))
        .invoke_handler(tauri::generate_handler![open_url])
        .build(context())
        .expect("the mock app");
    let window = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("a window");
    let request = |command: &str, url: &str, from: &str| tauri::webview::InvokeRequest {
        cmd: command.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: from.parse().expect("a URL"),
        body: tauri::ipc::InvokeBody::Json(json!({ "url": url })),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_string(),
    };
    for url in [
        "file:///etc/passwd",
        "atm://projects/abc",
        "javascript:alert(1)",
    ] {
        let refused =
            tauri::test::get_ipc_response(&window, request("open_url", url, PLATFORM_PAGE))
                .expect_err(url);
        assert_eq!(refused["kind"], json!("refused"), "{url}: {refused}");
    }
    let invalid =
        tauri::test::get_ipc_response(&window, request("open_url", "/projects/abc", PLATFORM_PAGE))
            .expect_err("a path");
    assert_eq!(invalid["kind"], json!("invalid"), "{invalid}");
    // The plugins' own commands: no permission, from the window or anywhere else; the dialog's (ATM-844) and the file
    // system's it brings too, which the page reaches only through `choose_folder`
    for from in std::iter::once(PLATFORM_PAGE).chain(ELSEWHERE) {
        for command in [
            "plugin:opener|open_url",
            "plugin:opener|open_path",
            "plugin:dialog|open",
            "plugin:dialog|save",
            "plugin:fs|read_file",
            "plugin:fs|read_dir",
        ] {
            let refused = tauri::test::get_ipc_response(
                &window,
                request(command, "https://example.invalid/", from),
            );
            assert!(refused.is_err(), "{command} answered a page from {from}");
        }
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// A mock app on `home`'s state with the app's context and `handler`, and its windows by label.
fn mock_app(
    home: &Path,
    handler: impl Fn(tauri::ipc::Invoke<tauri::test::MockRuntime>) -> bool + Send + Sync + 'static,
    labels: &[&str],
) -> (
    tauri::App<tauri::test::MockRuntime>,
    Vec<tauri::WebviewWindow<tauri::test::MockRuntime>>,
) {
    let app = tauri::test::mock_builder()
        .manage(state_in(home))
        .invoke_handler(handler)
        .build(context())
        .expect("the mock app");
    let windows = labels
        .iter()
        .map(|label| {
            tauri::WebviewWindowBuilder::new(&app, *label, tauri::WebviewUrl::default())
                .build()
                .expect("a window")
        })
        .collect();
    (app, windows)
}

/// `command` with `args` from `window`'s page, the app's own: its answer, or its error.
fn call(
    window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    command: &str,
    args: &Value,
) -> Result<Value, Value> {
    tauri::test::get_ipc_response(window, ipc_request(command, args, PLATFORM_PAGE))
        .map(|answer| answer.deserialize::<Value>().expect("json"))
}

/// A command's arguments: `args` with `extra`'s fields added, both objects
fn merged(mut args: Value, extra: &Value) -> Value {
    args.as_object_mut()
        .expect("an object")
        .extend(extra.as_object().expect("an object").clone());
    args
}

/// A comment added on CR-1, replied to and edited: each answer the review's and the comment's IDs (a reply's with the
/// comment it answers), and the chain the change is in, for the page to apply it (ATM-982)
fn the_comment_commands_answer_with_the_chain_they_changed(
    window: &tauri::WebviewWindow<tauri::test::MockRuntime>,
    review: &dyn Fn(Value) -> Value,
) {
    let added = call(
        window,
        "add_review_comment",
        &review(json!({"comment": {"body": "Why?"}})),
    )
    .expect("a comment");
    let comment = added["comment"].as_str().expect("its ID").to_owned();
    let top = |answer: &Value| answer["change"]["chain"]["comments"][0].clone();
    let without_change = |mut answer: Value| {
        answer.as_object_mut().expect("an object").remove("change");
        answer
    };
    assert_eq!(top(&added)["body"], json!("Why?"), "{added}");
    assert_eq!(
        without_change(added),
        json!({"review": "CR-1", "comment": comment})
    );
    let replied = call(
        window,
        "reply_to_review_comment",
        &review(json!({"comment": comment, "body": "Because."})),
    )
    .expect("a reply");
    let reply = replied["comment"].as_str().expect("its ID").to_owned();
    assert_ne!(reply, comment);
    assert_eq!(top(&replied)["replies"][0]["body"], json!("Because."));
    assert_eq!(
        without_change(replied),
        json!({"review": "CR-1", "comment": reply, "reply_to": comment})
    );
    let edited = call(
        window,
        "update_review_comment",
        &review(json!({"comment": comment, "update": {"body": "Why so?"}})),
    )
    .expect("edited");
    assert_eq!(top(&edited)["body"], json!("Why so?"));
    assert_eq!(
        without_change(edited),
        json!({"review": "CR-1", "comment": comment})
    );
}

/// ATM-572: each review command answers what the page reads, after atm-lib did it: a review's header for those that
/// change the review, the review's and the comment's IDs for those on a comment (a reply's with the comment it
/// answers)
#[test]
fn each_review_command_answers_what_the_page_reads() {
    let home = a_state_with_a_project("review-flow");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![
            create_review,
            close_review,
            set_review_tasks,
            set_review_baseline,
            add_review_comment,
            update_review_comment,
            reply_to_review_comment,
            poke_review,
            reopen_review,
        ],
        &["main"],
    );
    let window = &windows[0];
    let on = |extra: Value| merged(json!({"workspace": "work", "project": "abcd1234"}), &extra);
    // A change to review: the README, edited in the working copy
    std::fs::write(
        home.join("project").join("README.md"),
        "# App\n\nTwo needles.\n",
    )
    .expect("README.md");
    let opened = call(
        window,
        "create_review",
        &on(json!({"opening": {"title": "The README", "change": {"uncommitted": true}}})),
    )
    .expect("a review");
    assert_eq!(opened["reference"], json!("CR-1"), "{opened}");
    assert_eq!(opened["title"], json!("The README"), "{opened}");
    let review = |extra: Value| merged(on(json!({"review": "CR-1"})), &extra);
    the_comment_commands_answer_with_the_chain_they_changed(window, &review);
    // ATM-611: a poke, as the user at the machine
    let poked = call(
        window,
        "poke_review",
        &review(json!({"body": "Where are we?"})),
    )
    .expect("a poke");
    assert_eq!(poked["review"], json!("CR-1"), "{poked}");
    assert!(poked["poke"].is_string(), "{poked}");
    let tasks = call(
        window,
        "set_review_tasks",
        &review(json!({"tasks": ["T-1"]})),
    )
    .expect("its tasks");
    assert_eq!(tasks["reference"], json!("CR-1"), "{tasks}");
    assert_eq!(tasks["tasks"], json!(["T-1"]), "{tasks}");
    let closed = call(
        window,
        "close_review",
        &review(json!({"closing": {"status": "closed", "reason": "Not now."}})),
    )
    .expect("closed");
    assert_eq!(closed["status"], json!("closed"), "{closed}");
    // ATM-1111: reopened, with why
    let reopened = call(
        window,
        "reopen_review",
        &review(json!({"reason": "Needed after all."})),
    )
    .expect("reopened");
    assert_eq!(reopened["status"], json!("waiting"), "{reopened}");
    // ATM-1123: a live review's baseline, a revision resolved to its commit
    let live = call(
        window,
        "create_review",
        &on(json!({"opening": {"title": "As it is", "start": "live", "change": {}}})),
    )
    .expect("a live review");
    assert_eq!(live["reference"], json!("CR-2"), "{live}");
    let based = call(
        window,
        "set_review_baseline",
        &merged(on(json!({"review": "CR-2"})), &json!({"baseline": "HEAD"})),
    )
    .expect("its baseline");
    assert_eq!(based["baseline"], live["baseline"], "{based}");
    // A body of the wrong shape is refused before atm-lib is asked
    let wrong = call(
        window,
        "create_review",
        &on(json!({"opening": {"title": "x", "color": "red"}})),
    )
    .expect_err("not an opening");
    assert_eq!(wrong["kind"], json!("invalid"), "{wrong}");
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-612: the user's drafts on a review, as atm-lib answers: listed (none here, so the test writes nothing to the
/// state folder, which it doesn't pick), and each change refused as atm-lib refuses it, before it keeps anything
#[test]
fn the_draft_commands_answer_as_atm_lib_does() {
    let home = a_state_with_a_project("review-drafts");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![
            create_review,
            list_review_drafts,
            add_review_draft,
            update_review_draft,
            remove_review_draft,
        ],
        &["main"],
    );
    let window = &windows[0];
    let on = |extra: Value| {
        let mut args = json!({"workspace": "work", "project": "abcd1234", "review": "CR-1"});
        args.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        args
    };
    // A change to review: the README, edited in the working copy
    std::fs::write(
        home.join("project").join("README.md"),
        "# App\n\nTwo needles.\n",
    )
    .expect("README.md");
    call(
        window,
        "create_review",
        &on(json!({"opening": {"title": "The README", "change": {"uncommitted": true}}})),
    )
    .expect("a review");
    assert_eq!(
        call(window, "list_review_drafts", &on(json!({}))),
        Ok(json!({"review": "CR-1", "drafts": []}))
    );
    let empty = call(
        window,
        "add_review_draft",
        &on(json!({"draft": {"body": " "}})),
    )
    .expect_err("an empty draft");
    assert_eq!(empty["message"], json!("the draft is empty"), "{empty}");
    let shape = call(
        window,
        "add_review_draft",
        &on(json!({"draft": {"body": "x", "author": "claude:x"}})),
    )
    .expect_err("not a draft");
    assert_eq!(shape["kind"], json!("invalid"), "{shape}");
    for (command, args) in [
        ("update_review_draft", json!({"draft": "d9", "body": "x"})),
        ("remove_review_draft", json!({"draft": "d9"})),
    ] {
        let none = call(window, command, &on(args)).expect_err("no such draft");
        assert_eq!(
            none["message"],
            json!("you have no draft d9 on CR-1"),
            "{command}: {none}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-518: a window's page saves its tabs (checked: none of the dashboard's pages is refused) and asks, once, for
/// those it comes back with
#[test]
fn a_windows_page_saves_its_tabs_and_gets_back_those_it_comes_back_with() {
    let home = scratch("tabs");
    let (app, windows) = mock_app(
        &home,
        tauri::generate_handler![save_tabs, restored_tabs, reload_window],
        &["main", "window-1"],
    );
    let (main, other) = (&windows[0], &windows[1]);
    assert_eq!(call(main, "restored_tabs", &json!({})), Ok(Value::Null));
    // The first pinned, the others closing on quit (ATM-808): a Reload brings back them all
    let tabs = session::Tabs {
        addresses: vec!["/board".into(), "/projects/abc".into()],
        active: 1,
        pinned: 1,
        open_close_on_quit: true,
        workspace: None,
        active_pinned: None,
    };
    app.state::<AppState>()
        .session()
        .restore("main", tabs.clone());
    let back = json!({"addresses": ["/board", "/projects/abc"], "active": 1, "pinned": 1, "open_close_on_quit": true});
    assert_eq!(call(other, "restored_tabs", &json!({})), Ok(Value::Null));
    assert_eq!(call(main, "restored_tabs", &json!({})), Ok(back.clone()));
    assert_eq!(call(main, "restored_tabs", &json!({})), Ok(Value::Null));
    // Saving: only the dashboard's pages, kept for the window that saved them
    let refused = call(
        main,
        "save_tabs",
        &json!({"tabs": {"addresses": ["/api/v2/workspaces"], "active": 0}}),
    )
    .expect_err("no page of the dashboard's");
    assert_eq!(refused["kind"], json!("invalid"), "{refused}");
    assert_eq!(
        call(other, "save_tabs", &json!({"tabs": back})),
        Ok(Value::Null)
    );
    let saved = app.state::<AppState>().session().saved();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].tabs, tabs);
    // ATM-584: a Reload loads the window's page again, which gets back the tabs it showed, once
    assert_eq!(call(other, "reload_window", &json!({})), Ok(Value::Null));
    assert_eq!(call(other, "restored_tabs", &json!({})), Ok(back));
    assert_eq!(call(other, "restored_tabs", &json!({})), Ok(Value::Null));
    assert_eq!(
        call(main, "reload_window", &json!({})),
        Ok(Value::Null),
        "no tabs said yet"
    );
    assert_eq!(call(main, "restored_tabs", &json!({})), Ok(Value::Null));
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-842: the pinned tabs are the workspace's, the app's windows' alike: one window sets them, every window reads
/// them; a workspace that can't be an ID is refused as an argument, an address that isn't a page dropped
#[test]
fn the_pinned_tabs_are_set_by_one_window_and_read_by_every_one() {
    let home = scratch("pins");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![pinned_tabs, set_pinned_tabs],
        &["main", "window-1"],
    );
    let (main, other) = (&windows[0], &windows[1]);
    assert_eq!(call(other, "pinned_tabs", &json!({})), Ok(json!({})));
    assert_eq!(
        call(
            main,
            "set_pinned_tabs",
            &json!({"workspace": "work", "addresses": ["/w/work/board", "https://x.example"]})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(other, "pinned_tabs", &json!({})),
        Ok(json!({"work": ["/w/work/board"]}))
    );
    let refused = call(
        other,
        "set_pinned_tabs",
        &json!({"workspace": "../x", "addresses": []}),
    )
    .expect_err("not a workspace");
    assert!(
        refused
            .as_str()
            .is_some_and(|m| m.contains("invalid args `workspace`")),
        "{refused}"
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-520: the app reads what needs the user from the workspace itself (the page names only the workspace), and
/// keeps what it saw for the next notification; an unknown workspace is its error
#[test]
fn needs_you_reads_the_workspace_and_remembers_what_it_saw() {
    let home = a_state_with_a_project("needs-you");
    let (app, windows) = mock_app(&home, tauri::generate_handler![needs_you], &["main"]);
    // Settings' choice (ATM-1094): every kind, of every task
    let choice = json!({
        "review": true, "code_reviews": true, "blocked": true, "together": true, "active_sprint_only": false
    });
    let unknown = call(
        &windows[0],
        "needs_you",
        &json!({"workspace": "nope", "choice": choice, "badge": true, "notify": true}),
    )
    .expect_err("no such workspace");
    assert_eq!(
        unknown,
        json!({"kind": "not_found", "message": "unknown workspace"})
    );
    for badge in [true, false] {
        assert_eq!(
            call(
                &windows[0],
                "needs_you",
                &json!({"workspace": "work", "choice": choice, "badge": badge, "notify": false}),
            ),
            Ok(Value::Null)
        );
    }
    // It saw the project with nothing waiting: one task more is news
    let (work, project) = work_and_app();
    let more = [badge::ProjectNeed {
        id: project,
        name: "App".into(),
        count: 1,
    }];
    assert_eq!(
        app.state::<AppState>().needs_you().update(&work, &more),
        ["App: 1 thing needs you"]
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-512, ATM-846: the menus' places are the workspaces (by their labels: no name or icon here, their IDs) and the
/// shown workspace's projects, by name
#[test]
fn the_go_menus_places_are_the_workspaces_and_the_shown_ones_projects() {
    let home = a_state_with_a_project("places");
    let workspaces = workspaces_in(&home);
    let (work, app) = work_and_app();
    let ids = vec![
        (WorkspaceId::default_workspace(), "default".to_owned()),
        (work.clone(), "work".to_owned()),
    ];
    assert_eq!(
        menu::places_of(&workspaces, Some(&work)),
        menu::Places {
            workspaces: ids.clone(),
            projects: vec![(app, "App".into())],
        }
    );
    assert_eq!(
        menu::places_of(&workspaces, Some(&workspace_named("nope"))),
        menu::Places {
            workspaces: ids,
            projects: vec![],
        }
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-512, T-513: each window's page reports its own menu state, and gets its own menus with it checked and its
/// workspace's projects in Go; a window not in front doesn't remake the menu bar
#[test]
fn each_windows_menu_shows_what_its_page_reports() {
    let home = a_state_with_a_project("menus");
    let workspaces = workspaces_in(&home);
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![menu, menu_state],
        &["main", "window-1"],
    );
    let (main, other) = (&windows[0], &windows[1]);
    // `main` is in front (nothing focused yet), so window-1's report changes no menu bar
    assert_eq!(
        call(
            other,
            "menu_state",
            &json!({"shown": {"view": "list", "workspace": "work"}}),
        ),
        Ok(Value::Null)
    );
    let shown = menu::MenuState {
        view: Some("list".into()),
        workspace: Some(workspace_named("work")),
        ..menu::MenuState::default()
    };
    let expected = |shown: &menu::MenuState| {
        serde_json::to_value(menu::definition(
            menu::Platform::current(),
            shown,
            &menu::places_of(&workspaces, shown.workspace.as_ref()),
        ))
        .expect("json")
    };
    assert_eq!(call(other, "menu", &json!({})), Ok(expected(&shown)));
    assert_eq!(
        call(main, "menu", &json!({})),
        Ok(expected(&menu::MenuState::default()))
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// T-513: the page's window buttons and title reach its own window; the title as the window can show it
#[test]
fn the_window_commands_act_on_the_calling_window() {
    let home = scratch("window-commands");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![
            set_title,
            minimize,
            print_window,
            toggle_maximize,
            start_dragging,
            close_window
        ],
        &["main"],
    );
    let missing = call(&windows[0], "set_title", &json!({})).expect_err("no title");
    assert!(missing.is_string(), "Tauri's own refusal: {missing}");
    // Closing last: the window goes
    for (command, args) in [
        ("set_title", json!({"title": "App\n(2)"})),
        ("minimize", json!({})),
        ("print_window", json!({})),
        ("toggle_maximize", json!({})),
        ("start_dragging", json!({})),
        ("close_window", json!({})),
    ] {
        assert_eq!(
            call(&windows[0], command, &args),
            Ok(Value::Null),
            "{command}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-1182: an inbox item added and its status moved, as the task routes: written to the inbox's file as the user; a
/// body that isn't the request refused; a page from anywhere else can't call them
#[test]
fn the_task_commands_add_and_move_an_inbox_item_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("inbox-flow");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![add_task, move_task_status],
        &["main"],
    );
    let window = &windows[0];
    let on = |extra: Value| {
        let mut args = json!({"workspace": "work", "project": "abcd1234"});
        args.as_object_mut()
            .expect("an object")
            .extend(extra.as_object().expect("an object").clone());
        args
    };
    let added = call(
        window,
        "add_task",
        &on(json!({"task": {"collection": "inbox", "text": "A note"}})),
    )
    .expect("an item");
    assert_eq!(added["item"]["id"], json!("IN-1"), "{added}");
    // As the user at the machine: the inbox refuses an agent
    assert!(
        !added["item"]["created_by"]
            .as_str()
            .unwrap_or_default()
            .starts_with("claude:")
    );
    let discarded = call(
        window,
        "move_task_status",
        &on(json!({"key": "IN-1", "status": {"status": "discarded", "reason": "Done"}})),
    )
    .expect("a move");
    assert_eq!(discarded["item"]["state"], json!("discarded"));
    let stored = std::fs::read_to_string(home.join("project/.agentic-task-manager/inbox.json"))
        .expect("inbox.json");
    assert!(stored.contains("\"discarded\""), "{stored}");
    // Not a request: another author, a task of the tasks, an injection, a list
    for (command, args) in [
        (
            "add_task",
            on(json!({"task": {"collection": "inbox", "text": "x", "created_by": "claude:x"}})),
        ),
        (
            "add_task",
            on(json!({"task": {"collection": "tasks", "text": "x"}})),
        ),
        ("add_task", on(json!({"task": ["inbox", "x"]}))),
        (
            "move_task_status",
            on(json!({"key": "IN-1", "status": {"status": "injected", "tasks": ["T-1"]}})),
        ),
    ] {
        let refused = call(window, command, &args).expect_err(command);
        assert_eq!(refused["kind"], json!("invalid"), "{command}: {refused}");
    }
    // From anywhere but the app's own page: none answers
    for elsewhere in ELSEWHERE {
        assert!(
            tauri::test::get_ipc_response(
                window,
                ipc_request(
                    "add_task",
                    &on(json!({"task": {"collection": "inbox", "text": "x"}})),
                    elsewhere
                )
            )
            .is_err(),
            "add_task answered a page from {elsewhere}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-1171: a task edited, as its REST route: written to the task file as the user; a field the request hasn't
/// refused; a page from anywhere else can't call it
#[test]
fn the_edit_command_writes_the_task_as_the_user_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("task-edit");
    let (_app, windows) = mock_app(&home, tauri::generate_handler![edit_task], &["main"]);
    let window = &windows[0];
    let edit = |edit: Value| json!({"workspace": "work", "project": "abcd1234", "key": "T-1", "edit": edit});
    let edited = call(
        window,
        "edit_task",
        &edit(json!({"name": "Find the haystack", "add_labels": ["ui"]})),
    )
    .expect("edited");
    assert_eq!(edited["changed"], json!(["name", "labels"]), "{edited}");
    let stored: Value = serde_json::from_str(
        &std::fs::read_to_string(home.join("project/.agentic-task-manager/tasks.json"))
            .expect("tasks.json"),
    )
    .expect("JSON");
    let task = &stored["tasks"][0];
    assert_eq!(
        (&task["name"], &task["labels"]),
        (&json!("Find the haystack"), &json!(["ui"]))
    );
    assert!(
        !task["updated_by"]
            .as_str()
            .unwrap_or_default()
            .starts_with("claude:"),
        "as the user at the machine: {task}"
    );
    let error = call(window, "edit_task", &edit(json!({"status": "done"}))).expect_err("refused");
    assert_eq!(error["kind"], json!("invalid"), "{error}");
    for elsewhere in ELSEWHERE {
        assert!(
            tauri::test::get_ipc_response(
                window,
                ipc_request("edit_task", &edit(json!({"name": "x"})), elsewhere)
            )
            .is_err(),
            "edit_task answered a page from {elsewhere}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-814: *Asked of you*, as its REST route: read only; no other project registered, nothing asked; an unknown
/// project its error; a page from anywhere else can't call it
#[test]
fn the_asked_command_reads_what_other_projects_ask_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("inbox-asked");
    let (_app, windows) = mock_app(&home, tauri::generate_handler![inbox_asked], &["main"]);
    let window = &windows[0];
    let at = json!({"workspace": "work", "project": "abcd1234"});
    assert_eq!(call(window, "inbox_asked", &at), Ok(json!({"asked": []})));
    let unknown = call(
        window,
        "inbox_asked",
        &json!({"workspace": "work", "project": "nope"}),
    )
    .expect_err("no such project");
    assert_eq!(unknown["kind"], json!("not_found"), "{unknown}");
    for elsewhere in ELSEWHERE {
        assert!(
            tauri::test::get_ipc_response(window, ipc_request("inbox_asked", &at, elsewhere))
                .is_err(),
            "inbox_asked answered a page from {elsewhere}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// ATM-816: the timeline's commands, as their REST routes: a project's (its window, its bucket) and All projects'
/// (each project's sprints and releases); a window or bucket that isn't one refused; a page from anywhere else can't
/// call them
#[test]
fn the_timeline_commands_answer_what_their_routes_do_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("timeline");
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![project_timeline, timeline],
        &["main"],
    );
    let window = &windows[0];
    let one = call(
        window,
        "project_timeline",
        &json!({"workspace": "work", "project": "abcd1234", "from": "2026-11-01", "to": "2026-11-30", "bucket": "week"}),
    )
    .expect("a timeline");
    assert_eq!(one["from"], json!("2026-11-01T00:00:00Z"), "{one}");
    assert_eq!(one["to"], json!("2026-11-30T23:59:59Z"), "{one}");
    assert_eq!(one["bucket"], json!("week"), "{one}");
    for key in ["sprints", "releases", "tasks", "reviews", "inbox"] {
        assert!(one[key].is_array(), "{key}: {one}");
    }
    // Nothing given: the last 30 days, no bucket
    let recent = call(
        window,
        "project_timeline",
        &json!({"workspace": "work", "project": "abcd1234"}),
    )
    .expect("the last 30 days");
    assert_eq!(recent["bucket"], Value::Null);
    let all = call(
        window,
        "timeline",
        &json!({"workspace": "work", "from": "2026-11-01"}),
    )
    .expect("All projects'");
    assert_eq!(
        all["projects"]
            .as_array()
            .map(|p| p.iter().map(|p| p["id"].clone()).collect::<Vec<_>>()),
        Some(vec![json!("abcd1234")]),
        "{all}"
    );
    assert!(all["projects"][0].get("tasks").is_none(), "{all}");
    for (command, args) in [
        (
            "project_timeline",
            json!({"workspace": "work", "project": "abcd1234", "bucket": "month"}),
        ),
        (
            "project_timeline",
            json!({"workspace": "work", "project": "abcd1234", "from": "yesterday"}),
        ),
        ("timeline", json!({"workspace": "work", "to": "2026-13-01"})),
    ] {
        let refused = call(window, command, &args).expect_err(command);
        assert_eq!(refused["kind"], json!("invalid"), "{command}: {refused}");
    }
    for elsewhere in ELSEWHERE {
        assert!(
            tauri::test::get_ipc_response(
                window,
                ipc_request("timeline", &json!({"workspace": "work"}), elsewhere)
            )
            .is_err(),
            "timeline answered a page from {elsewhere}"
        );
    }
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// The workspaces' files in a state folder, by name, without the times an entry was added and seen
fn workspace_files(home: &Path) -> std::collections::BTreeMap<String, String> {
    let mut files = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(home.join("workspaces"))
        .expect("the workspaces folder")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| !line.contains(".added_at =") && !line.contains(".seen_at ="))
            .collect();
        files.insert(name, kept.join("\n"));
    }
    files
}

/// ATM-840: each workspace command writes what `atm workspace`'s command writes: the same atm-lib call, made here on a
/// twin of the state folder, leaves the same files after every step
#[test]
fn the_workspace_commands_write_what_atm_workspace_writes() {
    let home = a_state_with_a_project("ws-flow");
    let twin = scratch("ws-twin");
    std::fs::create_dir_all(twin.join("workspaces")).expect("the twin's workspaces");
    for name in ["default.conf", "work.conf"] {
        std::fs::copy(
            home.join("workspaces").join(name),
            twin.join("workspaces").join(name),
        )
        .expect("a workspace");
    }
    let cli = in_real_runtime(&twin);
    let (_app, windows) = mock_app(
        &home,
        tauri::generate_handler![
            create_workspace,
            edit_workspace,
            delete_workspace,
            add_workspace_project,
            move_workspace_project,
            remove_workspace_project,
            prune_workspace
        ],
        &["main"],
    );
    let window = &windows[0];
    let project = home.join("project");
    let gone = home.join("gone");
    std::fs::create_dir_all(gone.join(".agentic-task-manager")).expect("a project to lose");
    std::fs::write(
        gone.join(".agentic-task-manager/tasks.json"),
        json!({"meta": {"id": "gone0000", "project": "Gone"}, "tasks": []}).to_string(),
    )
    .expect("its tasks");
    for (i, (command, args, by_cli)) in cli_steps(&cli, &project, &gone).iter().enumerate() {
        // The folder of the project to lose goes before the prune, for both
        if *command == "prune_workspace" {
            std::fs::remove_dir_all(&gone).expect("its folder gone");
        }
        let answer = call(window, command, args).unwrap_or_else(|e| panic!("{command}: {e}"));
        by_cli();
        assert_eq!(
            workspace_files(&home),
            workspace_files(&twin),
            "step {i}, {command}: {answer}"
        );
    }
    assert_eq!(workspaces_of(&workspaces_in(&home)), workspaces_of(&cli));
    std::fs::remove_dir_all(&home).expect("clean up");
    std::fs::remove_dir_all(&twin).expect("clean up");
}

/// A command, its arguments, and what `atm workspace`'s command calls in atm-lib for the same
type Step<'a> = (&'a str, Value, Box<dyn Fn() + 'a>);

/// The steps of [`the_workspace_commands_write_what_atm_workspace_writes`], `cli` the twin's workspaces: every command,
/// a project added both ways and removed, and one lost before the prune
fn cli_steps<'a>(cli: &'a atm_lib::Workspaces, project: &'a Path, gone: &'a Path) -> Vec<Step<'a>> {
    vec![
        (
            "create_workspace",
            json!({"workspace": "home", "look": {"name": "Home", "icon": "house", "color": "green"}}),
            Box::new(|| {
                let home = workspace_named("home");
                assert!(cli.create(&home).expect("made"));
                cli.edit(&home, Some("Home"), Some("house"), Some("green"))
                    .expect("its look");
            }),
        ),
        (
            "edit_workspace",
            json!({"workspace": "home", "edit": {"color": "", "order": {"before": "default"}}}),
            Box::new(|| {
                let home = workspace_named("home");
                cli.edit(&home, None, None, Some(""))
                    .expect("its color cleared");
                cli.move_before(&home, Some(&WorkspaceId::default_workspace()))
                    .expect("moved");
            }),
        ),
        (
            "edit_workspace",
            json!({"workspace": "home", "edit": {"order": {"before": null}}}),
            Box::new(|| {
                cli.move_before(&workspace_named("home"), None)
                    .expect("moved to the end");
            }),
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": {"kind": "known", "workspace": "work", "project": "abcd1234"}}),
            Box::new(|| {
                cli.add_known_project(
                    &workspace_named("home"),
                    &workspace_named("work"),
                    &project_named("abcd1234"),
                )
                .expect("added");
            }),
        ),
        (
            "remove_workspace_project",
            json!({"workspace": "home", "project": "abcd1234"}),
            Box::new(|| {
                let home = cli.get(&workspace_named("home")).expect("home");
                let entry = home.find(&project_named("abcd1234")).expect("listed");
                home.remove_project("abcd1234", &entry.folder())
                    .expect("removed");
            }),
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": {"kind": "folder", "path": project.to_string_lossy()}}),
            Box::new(move || {
                cli.add_folder(&workspace_named("home"), project)
                    .expect("added");
            }),
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": {"kind": "folder", "path": gone.to_string_lossy()}}),
            Box::new(move || {
                cli.add_folder(&workspace_named("home"), gone)
                    .expect("added");
            }),
        ),
        (
            "move_workspace_project",
            json!({"workspace": "home", "project": "gone0000", "before": "abcd1234"}),
            Box::new(|| {
                cli.get(&workspace_named("home"))
                    .expect("home")
                    .move_project(&project_named("gone0000"), Some(&project_named("abcd1234")))
                    .expect("moved");
            }),
        ),
        (
            "prune_workspace",
            json!({"workspace": "home"}),
            Box::new(|| {
                cli.get(&workspace_named("home"))
                    .expect("home")
                    .prune()
                    .expect("pruned");
            }),
        ),
        (
            "delete_workspace",
            json!({"workspace": "home"}),
            Box::new(|| {
                cli.delete(&workspace_named("home")).expect("deleted");
            }),
        ),
    ]
}

/// The mock app with the workspace commands, on `home`, and its main window
fn workspace_app(
    home: &Path,
) -> (
    tauri::App<tauri::test::MockRuntime>,
    tauri::WebviewWindow<tauri::test::MockRuntime>,
) {
    let (app, mut windows) = mock_app(
        home,
        tauri::generate_handler![
            create_workspace,
            edit_workspace,
            delete_workspace,
            add_workspace_project,
            set_up_workspace_project,
            remove_workspace_project,
            prune_workspace
        ],
        &["main"],
    );
    (app, windows.remove(0))
}

/// A picked folder for `add_workspace_project`
fn folder_source(path: &Path) -> Value {
    json!({"kind": "folder", "path": path.to_string_lossy()})
}

/// ATM-840: what the workspace commands refuse, writing nothing: an unknown workspace, `default` deleted, a taken ID, a
/// look that isn't one (no workspace left behind), nothing to change, a file or a relative path for a folder, a
/// symlinked task folder (I6), a project not in the workspace, a source that is neither kind
#[test]
fn the_workspace_commands_refuse_and_write_nothing() {
    let home = a_state_with_a_project("ws-refused");
    let (_app, window) = workspace_app(&home);
    call(
        &window,
        "create_workspace",
        &json!({"workspace": "home", "look": {}}),
    )
    .expect("made");
    let before = workspace_files(&home);
    let file = home.join("file.txt");
    std::fs::write(&file, "text").expect("a file");
    for (command, args, kind) in workspace_refusals(&home, &file) {
        let refused = call(&window, command, &args).expect_err(command);
        assert_eq!(refused["kind"], json!(kind), "{command} {args}: {refused}");
    }
    // A source that is neither: refused by Tauri before the command runs
    let unknown = call(
        &window,
        "add_workspace_project",
        &json!({"workspace": "home", "from": {"kind": "path", "path": "/"}}),
    )
    .expect_err("a kind there isn't");
    assert!(
        unknown
            .as_str()
            .is_some_and(|m| m.contains("unknown variant")),
        "{unknown}"
    );
    // `default` stays; atm-lib says why
    let kept = call(
        &window,
        "delete_workspace",
        &json!({"workspace": "default"}),
    )
    .expect_err("default");
    assert!(
        kept["message"]
            .as_str()
            .is_some_and(|m| m.contains("default")),
        "{kept}"
    );
    assert_eq!(
        workspace_files(&home),
        before,
        "nothing written by a refusal"
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}

/// The refusals of [`the_workspace_commands_refuse_and_write_nothing`]: command, arguments, the error's kind. `file` is
/// a file; it makes a folder whose task folder is a symlink in `home`.
fn workspace_refusals(home: &Path, file: &Path) -> Vec<(&'static str, Value, &'static str)> {
    // Only Unix adds the symlinked task folder's refusal below
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut refusals = vec![
        (
            "create_workspace",
            json!({"workspace": "work", "look": {}}),
            "conflict",
        ),
        (
            "create_workspace",
            json!({"workspace": "../x", "look": {}}),
            "invalid",
        ),
        (
            "create_workspace",
            json!({"workspace": "odd", "look": {"icon": "xy"}}),
            "invalid",
        ),
        (
            "create_workspace",
            json!({"workspace": "odd", "look": {"color": "teal"}}),
            "invalid",
        ),
        (
            "edit_workspace",
            json!({"workspace": "nope", "edit": {"name": "N"}}),
            "not_found",
        ),
        (
            "edit_workspace",
            json!({"workspace": "home", "edit": {}}),
            "invalid",
        ),
        (
            "edit_workspace",
            json!({"workspace": "home", "edit": {"order": {"before": "home"}}}),
            "invalid",
        ),
        (
            "delete_workspace",
            json!({"workspace": "nope"}),
            "not_found",
        ),
        (
            "remove_workspace_project",
            json!({"workspace": "home", "project": "abcd1234"}),
            "not_found",
        ),
        (
            "remove_workspace_project",
            json!({"workspace": "nope", "project": "abcd1234"}),
            "not_found",
        ),
        ("prune_workspace", json!({"workspace": "nope"}), "not_found"),
        (
            "add_workspace_project",
            json!({"workspace": "nope", "from": folder_source(&home.join("project"))}),
            "not_found",
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": {"kind": "known", "workspace": "work", "project": "ffff0000"}}),
            "not_found",
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": folder_source(file)}),
            "invalid",
        ),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": folder_source(Path::new("project"))}),
            "invalid",
        ),
        (
            "set_up_workspace_project",
            json!({"workspace": "home", "path": file.to_string_lossy()}),
            "invalid",
        ),
    ];
    #[cfg(unix)]
    {
        let linked = home.join("linked");
        std::fs::create_dir_all(&linked).expect("a folder");
        std::os::unix::fs::symlink(
            home.join("project/.agentic-task-manager"),
            linked.join(".agentic-task-manager"),
        )
        .expect("a symlinked task folder");
        refusals.push((
            "add_workspace_project",
            json!({"workspace": "home", "from": folder_source(&linked)}),
            "failed",
        ));
        refusals.push((
            "set_up_workspace_project",
            json!({"workspace": "home", "path": linked.to_string_lossy()}),
            "failed",
        ));
    }
    refusals
}

/// ATM-840: what the workspace commands answer: a workspace made with its look, edited and moved; a folder with no
/// project says so, writing nothing, until it is set up there; a page from anywhere else can't call them
#[test]
fn the_workspace_commands_answer_and_only_from_the_apps_page() {
    let home = a_state_with_a_project("ws-answers");
    let (_app, window) = workspace_app(&home);
    let window = &window;
    let folder = folder_source;
    let made = call(
        window,
        "create_workspace",
        &json!({"workspace": "home", "look": {"icon": "house"}}),
    )
    .expect("made");
    assert_eq!(
        made,
        json!({"workspace": "home", "created": true, "icon": "house"})
    );
    let edited = call(
        window,
        "edit_workspace",
        &json!({"workspace": "home", "edit": {"name": "Home", "order": {"before": "default"}}}),
    )
    .expect("edited");
    assert_eq!(edited["name"], json!("Home"), "{edited}");
    assert_eq!(edited["order"], json!(["home", "default", "work"]));
    // A folder with no project: said so, nothing written; set up there, it is added
    let plain = home.join("plain");
    std::fs::create_dir_all(&plain).expect("a folder");
    let none = call(
        window,
        "add_workspace_project",
        &json!({"workspace": "home", "from": folder(&plain)}),
    )
    .expect("an answer");
    assert_eq!(none["result"], json!("no_project"), "{none}");
    assert!(!plain.join(".agentic-task-manager").exists());
    let set_up = call(
        window,
        "set_up_workspace_project",
        &json!({"workspace": "home", "path": plain.to_string_lossy()}),
    )
    .expect("set up");
    assert_eq!(
        (&set_up["result"], &set_up["set_up"]),
        (&json!("added"), &json!(true)),
        "{set_up}"
    );
    assert!(plain.join(".agentic-task-manager/tasks.json").is_file());
    // From anywhere but the app's own page: none answers
    for (command, args) in [
        ("create_workspace", json!({"workspace": "x", "look": {}})),
        (
            "edit_workspace",
            json!({"workspace": "home", "edit": {"name": "X"}}),
        ),
        ("delete_workspace", json!({"workspace": "home"})),
        (
            "add_workspace_project",
            json!({"workspace": "home", "from": folder(&plain)}),
        ),
        (
            "set_up_workspace_project",
            json!({"workspace": "home", "path": plain.to_string_lossy()}),
        ),
        (
            "remove_workspace_project",
            json!({"workspace": "home", "project": "x"}),
        ),
        ("prune_workspace", json!({"workspace": "home"})),
    ] {
        for elsewhere in ELSEWHERE {
            assert!(
                tauri::test::get_ipc_response(window, ipc_request(command, &args, elsewhere))
                    .is_err(),
                "{command} answered a page from {elsewhere}"
            );
        }
    }
    assert!(workspaces_in(&home).get(&workspace_named("home")).is_some());
    assert!(workspaces_in(&home).get(&workspace_named("x")).is_none());
    std::fs::remove_dir_all(&home).expect("clean up");
}

#[test]
fn the_typescript_types_are_written_to_generated() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.generated/app/bindings.ts");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the generated folder");
    commands()
        .export(
            specta_typescript::Typescript::default().header(
                "// Generated by the atm app's tests (app/src-tauri/src/lib.rs): never edit by hand",
            ),
            &path,
        )
        .expect("the bindings");
    let text = std::fs::read_to_string(&path).expect("the bindings file");
    assert!(
        text.contains("listWorkspaces")
            && text.contains("subscribeProject")
            && text.contains("TaskFilters")
            && text.contains("AppError")
            && text.contains("openUrl")
    );
}

/// ADR-006, T-524: the app serves what its page loads of the dashboard's `CompMD` build on `atm:` (`compmd.js` and
/// its `WebAssembly`), at the paths `atm serve` gives them and with its headers; no frame document and no pack's
/// module, which `CompMD`'s plugin serves from the bundle. Read from the built dashboard on disk
#[test]
fn the_pages_compmd_files_come_from_atms_scheme_as_atm_serve_sends_them() {
    use tauri::http::Method;
    let compmd = std::fs::read_dir(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/dist/assets/compmd"),
    )
    .expect("the built dashboard's CompMD folder")
    .filter_map(Result::ok)
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .next()
    .expect("CompMD's version folder");
    // The headers CompMD needs from a host (H1, H2): the table `atm serve` is checked against too
    // (tests/scripts/serve.test.mjs), so the two hosts never drift apart
    let table: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/scripts/compmd-host-headers.json"
    ))
    .expect("the host headers table");
    let files = table["files"].as_object().expect("files");
    let mut served = 0;
    for (file, headers) in files {
        let path = format!("/assets/compmd/{compmd}/{file}");
        let response = assets::respond(ATM_ASSETS, &Method::GET, &path);
        served += 1;
        assert_eq!(response.status(), 200, "{path}");
        for (name, value) in headers.as_object().expect("headers") {
            let sent = response
                .headers()
                .get(name.as_str())
                .and_then(|v| v.to_str().ok());
            assert_eq!(sent, value.as_str(), "{file}: {name}");
        }
    }
    assert!(served >= 3, "compmd.js and its two WebAssembly files");
    // Those alone: the packs' modules are in CompMD's bundle, which its plugin serves
    let embedded: Vec<&str> = ATM_ASSETS.iter().map(|(path, _)| *path).collect();
    assert_eq!(
        embedded,
        [
            format!("assets/compmd/{compmd}/compmd.js"),
            format!("assets/compmd/{compmd}/compmd_host_wasm_bg.wasm"),
            format!("assets/compmd/{compmd}/compmd_wasm_bg.wasm")
        ]
    );
}

/// ATM-559: the build script fills Tauri's asset cache with its own `tauri-codegen`, so that must be the one
/// `generate_context!` (tauri-macros) uses: one version in the lockfile. Two would name the cache's files apart,
/// and the macro would write the page itself again, as two compiles at once can embed it half-written. Read from the
/// lockfile on disk
#[test]
fn the_build_script_fills_the_cache_with_the_macros_tauri_codegen() {
    let lock =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"))
            .expect("the lockfile");
    let versions = lock.matches("name = \"tauri-codegen\"\n").count();
    assert_eq!(
        versions, 1,
        "tauri-codegen in Cargo.lock {versions} times: pin the workspace's to tauri-macros' version"
    );
}
