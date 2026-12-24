use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindowBuilder};

use super::*;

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

fn written(dir: &TestDir) -> SessionContents {
    read(&std::fs::read_to_string(dir.path().join(FILE)).expect("the session's file"))
}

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
    std::fs::remove_file(dir.path().join(FILE)).expect("removed");
    block_on(save_tabs(main.clone(), app.state(), tabs(&["/board"], 0))).expect("saved");
    assert!(!dir.path().join(FILE).exists());
    app.state::<AppState>().session().write().expect("written");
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

fn starting_app() -> App<MockRuntime> {
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::default().workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .expect("the main window");
    app
}

#[test]
fn the_windows_kept_come_back_at_the_start() {
    let dir = TestDir::new();
    let path = dir.path().join(FILE);
    let workspace = WorkspaceId::default_workspace();
    let mut pins = Pins::new();
    pins.insert(workspace.clone(), vec!["/projects/p1/kanban".into()]);
    let frame = Frame {
        x: 10,
        y: 20,
        width: 800,
        height: 600,
        maximized: true,
    };
    let kept = vec![
        SavedWindow {
            tabs: tabs(&["/board"], 0),
            frame: None,
        },
        SavedWindow {
            tabs: tabs(&["/projects/p1/list", "/board"], 1),
            frame: Some(frame),
        },
    ];
    std::fs::write(&path, text_with(pins.clone(), kept)).expect("the session's file");
    let app = starting_app();
    let screen = Screen {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    restore(app.handle(), path.clone(), &[screen]);
    let state = app.state::<AppState>();
    let session = state.session();
    assert_eq!(session.pins(), pins);
    assert_eq!(session.restored("main"), Some(tabs(&["/board"], 0)));
    let others: Vec<String> = app
        .webview_windows()
        .into_keys()
        .filter(|label| label != "main")
        .collect();
    assert_eq!(others.len(), 1, "{others:?}");
    assert_eq!(
        session.restored(&others[0]),
        Some(tabs(&["/projects/p1/list", "/board"], 1))
    );
    std::fs::remove_file(&path).expect("removed");
    session.write().expect("written");
    let frames: Vec<Option<Frame>> = written(&dir).windows.iter().map(|w| w.frame).collect();
    assert_eq!(frames, [None, Some(frame)]);
}

#[test]
fn a_frame_on_no_screen_isnt_put_back() {
    let dir = TestDir::new();
    let path = dir.path().join(FILE);
    let kept = vec![SavedWindow {
        tabs: tabs(&["/board"], 0),
        frame: Some(Frame {
            x: 5000,
            y: 0,
            width: 800,
            height: 600,
            maximized: false,
        }),
    }];
    std::fs::write(&path, text_with(Pins::new(), kept)).expect("the session's file");
    let app = starting_app();
    let screen = Screen {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    restore(app.handle(), path, &[screen]);
    let state = app.state::<AppState>();
    state.session().write().expect("written");
    assert_eq!(written(&dir).windows[0].frame, None);
}

#[test]
fn without_the_main_window_the_first_kept_doesnt_come_back() {
    let dir = TestDir::new();
    let path = dir.path().join(FILE);
    let kept = vec![
        SavedWindow {
            tabs: tabs(&["/board"], 0),
            frame: None,
        },
        SavedWindow {
            tabs: tabs(&["/projects/p1/list"], 0),
            frame: None,
        },
    ];
    std::fs::write(&path, text_with(Pins::new(), kept)).expect("the session's file");
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::default().workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    restore(app.handle(), path, &[]);
    let labels: Vec<String> = app.webview_windows().into_keys().collect();
    assert_eq!(labels.len(), 1, "{labels:?}");
    let state = app.state::<AppState>();
    assert_eq!(
        state.session().restored(&labels[0]),
        Some(tabs(&["/projects/p1/list"], 0))
    );
}

#[test]
fn without_a_file_no_window_comes_back() {
    let dir = TestDir::new();
    let app = starting_app();
    restore(app.handle(), dir.path().join(FILE), &[]);
    let state = app.state::<AppState>();
    assert_eq!(state.session().restored("main"), None);
    assert_eq!(app.webview_windows().len(), 1);
    state.session().write().expect("written");
    assert_eq!(written(&dir).windows, Vec::new());
}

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
    block_on(set_pinned_tabs(
        main,
        app.state(),
        work,
        vec!["/w/work/board".into()],
    ))
    .expect("pinned");
    assert_eq!(to_other.try_iter().count(), 0);
}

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

#[test]
fn a_windows_frame_is_its_place_and_size() {
    let dir = TestDir::new();
    let (_app, [main, _]) = app(&dir);
    let frame = frame_of(&main).expect("a frame");
    assert!(!frame.maximized);
}
