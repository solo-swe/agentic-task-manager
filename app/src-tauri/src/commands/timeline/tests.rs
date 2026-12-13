//! The timeline's commands, called as the page calls them from a mock app whose state is an atm of memory parts on
//! its fixed clock: each answers atm-lib's timeline for the window and bucket asked, at the clock's minute, and each
//! refusal is atm-lib's kind. What a timeline holds is atm-lib's.

use atm_lib::runtime::MemoryRuntime;
use serde_json::json;
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(tasks_with(
        &json!([{"id": "APP-1", "name": "One", "status": "done"}]),
        &json!({"project": "App", "key": "APP", "sprints": [{"id": "S1"}]}),
    ))
}

fn default() -> WorkspaceId {
    WorkspaceId::default_workspace()
}

/// The fixture's clock, to the minute
fn minute(atm: &MemoryRuntime) -> Instant {
    let seconds = atm.workspaces().runtime().clock().now().unix_seconds();
    Instant::from_unix_seconds(seconds - seconds.rem_euclid(60))
}

/// A project's timeline is atm-lib's for the window (the last 30 days without one) and the bucket (none when blank)
#[test]
fn a_projects_timeline_is_atm_libs_for_the_window_and_bucket() {
    let atm = fixture();
    let app = app_on(&atm);
    let now = minute(&atm);
    let project = atm.open("p1");
    let lib = |from: Option<&str>, to: Option<&str>, bucket: Option<Bucket>| {
        Json(json!(
            timeline::timeline(
                &project,
                window_of(from, to, now).expect("a window"),
                bucket,
                now
            )
            .expect("its timeline")
        ))
    };
    let asked = |from: Option<&str>, to: Option<&str>, bucket: Option<&str>| {
        block_on(project_timeline(
            app.state(),
            default(),
            project_id("p1"),
            from.map(String::from),
            to.map(String::from),
            bucket.map(String::from),
        ))
    };
    assert_eq!(asked(None, None, None), Ok(lib(None, None, None)));
    assert_eq!(asked(None, None, Some(" ")), Ok(lib(None, None, None)));
    assert_eq!(
        asked(Some("2026-01-01"), Some("2026-02-01"), Some("week")),
        Ok(lib(
            Some("2026-01-01"),
            Some("2026-02-01"),
            Some(Bucket::parse("week").expect("a bucket"))
        ))
    );
}

/// All projects' timeline is atm-lib's for the workspace and window
#[test]
fn all_projects_timeline_is_atm_libs() {
    let atm = fixture();
    let app = app_on(&atm);
    let now = minute(&atm);
    let workspace = atm.workspaces().workspace(&default()).expect("default");
    assert_eq!(
        block_on(timeline(app.state(), default(), None, None)),
        Ok(Json(json!(timeline::of_workspace(
            &workspace,
            window_of(None, None, now).expect("a window"),
            now
        ))))
    );
}

/// A window or bucket that isn't one is the request's fault; a workspace or project that isn't there, atm-lib's
#[test]
fn a_window_bucket_workspace_or_project_that_isnt_one_is_refused() {
    let atm = fixture();
    let app = app_on(&atm);
    let state = || app.state::<AppState>();
    let p1 = || project_id("p1");
    assert!(matches!(
        block_on(project_timeline(
            state(),
            default(),
            p1(),
            Some("soon".into()),
            None,
            None
        )),
        Err(AppError::Invalid(_))
    ));
    assert!(matches!(
        block_on(project_timeline(
            state(),
            default(),
            p1(),
            None,
            None,
            Some("hour".into())
        )),
        Err(AppError::Invalid(_))
    ));
    assert!(matches!(
        block_on(project_timeline(
            state(),
            default(),
            project_id("p9"),
            None,
            None,
            None
        )),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        block_on(timeline(state(), default(), None, Some("later".into()))),
        Err(AppError::Invalid(_))
    ));
    assert!(matches!(
        block_on(timeline(state(), workspace_id("gone"), None, None)),
        Err(AppError::NotFound(_))
    ));
}

/// A project whose archive can't be read has no timeline: atm-lib's refusal
#[test]
fn a_project_whose_archive_cant_be_read_has_no_timeline() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(".agentic-task-manager/tasks.json", r#"{"tasks": []}"#);
    dir.with_file(".agentic-task-manager/tasks-archive.json", "not json");
    let atm = MemoryRuntime::default().listing_folder("default", "p1", dir.path());
    let app = app_on(&atm);
    let refused = block_on(project_timeline(
        app.state(),
        default(),
        project_id("p1"),
        None,
        None,
        None,
    ));
    assert!(refused.is_err(), "{refused:?}");
}
