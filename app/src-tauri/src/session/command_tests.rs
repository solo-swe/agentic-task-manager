//! The session's commands, each called as a page calls it from a window of a mock app, its session kept in a folder
//! of the test's own: the tabs a window shows kept and written, those it comes back with handed over once, the
//! pinned tabs kept, written and told to the other windows only, and a reload coming back with the tabs shown. The
//! session's rules (what is kept, when) are its own tests'. Restoring the windows at the start builds real windows on
//! the system's screens: the integration tests'.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindowBuilder};

use super::*;

/// A mock app with the windows `main` and `window-1`, its session kept in `dir`
fn app(dir: &TestDir) -> (App<MockRuntime>, [WebviewWindow<MockRuntime>; 2]) {
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::default().workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    app.state::<AppState>()
        .session()
        .keep_in(dir.path().join(FILE));
    let window = |label: &str| {
        WebviewWindowBuilder::new(&app, label, WebviewUrl::default())
            .build()
            .expect("a window")
    };
    let windows = [window("main"), window("window-1")];
    (app, windows)
}

fn tabs(addresses: &[&str], active: u32) -> Tabs {
    Tabs {
        addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
        active,
        pinned: 0,
        open_close_on_quit: false,
        workspace: None,
        active_pinned: None,
    }
}

/// What the session's file holds now
fn written(dir: &TestDir) -> SessionContents {
    read(&std::fs::read_to_string(dir.path().join(FILE)).expect("the session's file"))
}

/// A window's tabs are kept and written, only its dashboard pages; tabs none of which is one are refused, nothing
/// kept
#[test]
fn a_windows_tabs_are_kept_and_written() {
    let dir = TestDir::new();
    let (app, [main, _]) = app(&dir);
    block_on(save_tabs(
        main.clone(),
        app.state(),
        tabs(&["/board", "https://x.example"], 0),
    ))
    .expect("saved");
    assert_eq!(
        written(&dir)
            .windows
            .iter()
            .map(|w| w.tabs.clone())
            .collect::<Vec<_>>(),
        [tabs(&["/board"], 0)]
    );
    assert_eq!(
        block_on(save_tabs(
            main,
            app.state(),
            tabs(&["https://x.example"], 0)
        )),
        Err(AppError::Invalid(
            "no tab is one of the dashboard's pages".into()
        ))
    );
    assert_eq!(written(&dir).windows.len(), 1);
}

/// The tabs a window comes back with are its own, handed over once
#[test]
fn a_window_comes_back_with_its_own_tabs_once() {
    let dir = TestDir::new();
    let (app, [main, other]) = app(&dir);
    app.state::<AppState>()
        .session()
        .restore("main", tabs(&["/board"], 0));
    assert_eq!(block_on(restored_tabs(other, app.state())), Ok(None));
    assert_eq!(
        block_on(restored_tabs(main.clone(), app.state())),
        Ok(Some(tabs(&["/board"], 0)))
    );
    assert_eq!(block_on(restored_tabs(main, app.state())), Ok(None));
}

/// A window's change to the pinned tabs is kept, written, and told to the other windows' pages, not its own
#[test]
fn pinned_tabs_are_kept_written_and_told_to_the_other_windows() {
    let dir = TestDir::new();
    let (app, [main, other]) = app(&dir);
    let listening = |window: WebviewWindow<MockRuntime>| {
        let (sent, received) = std::sync::mpsc::channel();
        block_on(subscribe_pinned_tabs(
            window,
            app.state(),
            Channel::new(move |body| {
                let _ = sent.send(body);
                Ok(())
            }),
        ))
        .expect("listening");
        received
    };
    let (to_main, to_other) = (listening(main.clone()), listening(other));
    let work = WorkspaceId::parse("work").expect("a workspace ID");
    block_on(set_pinned_tabs(
        main.clone(),
        app.state(),
        work.clone(),
        vec!["/w/work/board".into()],
    ))
    .expect("pinned");
    let pinned: Pins = [(work.clone(), vec!["/w/work/board".to_string()])].into();
    assert_eq!(block_on(pinned_tabs(app.state())), Ok(pinned.clone()));
    assert_eq!(written(&dir).pins, pinned);
    assert_eq!(to_main.try_iter().count(), 0, "never told back to its own");
    assert_eq!(to_other.try_iter().count(), 1);
    // The same again changes nothing, tells nothing
    block_on(set_pinned_tabs(
        main,
        app.state(),
        work,
        vec!["/w/work/board".into()],
    ))
    .expect("pinned");
    assert_eq!(to_other.try_iter().count(), 0);
}

/// A reload comes back with the tabs the window shows, loading the app's page
#[test]
fn a_reload_comes_back_with_the_tabs_shown() {
    let dir = TestDir::new();
    let (app, [main, _]) = app(&dir);
    block_on(save_tabs(main.clone(), app.state(), tabs(&["/board"], 0))).expect("saved");
    block_on(reload_window(main.clone(), app.state())).expect("reloaded");
    assert_eq!(
        block_on(restored_tabs(main, app.state())),
        Ok(Some(tabs(&["/board"], 0)))
    );
}

/// A mock window's frame is its place and size, not maximized
#[test]
fn a_windows_frame_is_its_place_and_size() {
    let dir = TestDir::new();
    let (_app, [main, _]) = app(&dir);
    let frame = frame_of(&main).expect("a frame");
    assert!(!frame.maximized);
}
