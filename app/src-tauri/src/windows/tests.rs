//! The app's windows on a mock app: the shell, titles, the window in front, new windows at a checked address, and the page's window commands.

use super::*;

#[test]
fn the_shell_is_the_platforms() {
    let shell = shell_of();
    assert_eq!(shell.system_menu_bar, cfg!(target_os = "macos"));
    assert_eq!(shell.system_window_buttons, cfg!(target_os = "macos"));
    assert_eq!(shell.system_title_bar, cfg!(target_os = "windows"));
    // The page draws the frame on Linux only
    assert_eq!(page_draws_frame(shell), cfg!(target_os = "linux"));
}

#[test]
fn the_page_draws_the_frame_only_when_the_system_draws_none_of_it() {
    let shell = |system_window_buttons, system_title_bar| Shell {
        system_menu_bar: false,
        system_window_buttons,
        system_title_bar,
    };
    // Linux: nothing of the system's
    assert!(page_draws_frame(shell(false, false)));
    // macOS: its buttons over the page
    assert!(!page_draws_frame(shell(true, false)));
    // Windows: its title bar above the page
    assert!(!page_draws_frame(shell(false, true)));
    assert!(!page_draws_frame(shell(true, true)));
}

#[test]
fn a_title_has_no_control_characters_and_a_limit() {
    assert_eq!(title_of("atm (2)"), "atm (2)");
    assert_eq!(title_of("a\nb\u{7}c"), "abc");
    assert_eq!(title_of(&"x".repeat(500)).chars().count(), MAX_TITLE);
    assert_eq!(title_of(""), "");
    // At the limit it is whole, counted in characters, not bytes; control characters don't count towards it
    let at_limit = "ü".repeat(MAX_TITLE);
    assert_eq!(title_of(&at_limit), at_limit);
    assert_eq!(title_of(&format!("\n{at_limit}")), at_limit);
    assert_eq!(title_of(&format!("{at_limit}x")), at_limit);
}

/// A mock app with the app's state (its workspaces, of an atm of memory parts with nothing in it) and the given
/// windows.
fn app_with(windows: &[&str]) -> tauri::App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_builder()
        .manage(AppState::new(
            atm_lib::runtime::MemoryRuntime::default().workspaces(),
        ))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    for label in windows {
        WebviewWindowBuilder::new(&app, *label, WebviewUrl::default())
            .build()
            .expect("a window");
    }
    app
}

/// The window in front is the one focused last while it is open, else `main`, else any; none without a window
#[test]
fn the_window_in_front_is_the_last_focused_still_open() {
    let front_of = |app: &tauri::App<tauri::test::MockRuntime>| {
        front(app.handle()).map(|w| w.label().to_owned())
    };
    assert_eq!(front_of(&app_with(&[])), None);
    let app = app_with(&[MAIN, "window-1"]);
    assert_eq!(front_of(&app).as_deref(), Some(MAIN), "nothing focused yet");
    app.state::<AppState>().focused("window-1");
    assert_eq!(front_of(&app).as_deref(), Some("window-1"));
    app.state::<AppState>().focused("window-9");
    assert_eq!(
        front_of(&app).as_deref(),
        Some(MAIN),
        "the one focused is gone"
    );
    let others = app_with(&["window-3"]);
    assert_eq!(front_of(&others).as_deref(), Some("window-3"), "no main");
}

/// With the app's configuration, a new window is made from `main`'s, under its own label
#[test]
fn a_new_window_is_made_as_main_is_configured() {
    let app = tauri::test::mock_builder()
        .manage(AppState::new(
            atm_lib::runtime::MemoryRuntime::default().workspaces(),
        ))
        .build(crate::context())
        .expect("the mock app");
    assert!(app.config().app.windows.iter().any(|w| w.label == MAIN));
    let window = build_window(app.handle(), "window-1").expect("made");
    assert_eq!(window.label(), "window-1");
    assert!(app.get_webview_window("window-1").is_some());
}

/// With no window open, a link or a second instance gets a new `main`
#[test]
fn with_no_window_open_main_is_made_again() {
    let app = app_with(&[]);
    let window = front_or_new(app.handle()).expect("a window");
    assert_eq!(window.label(), MAIN);
    assert!(app.get_webview_window(MAIN).is_some());
    // Now there is one: it is the one in front, no other is made
    let again = front_or_new(app.handle()).expect("a window");
    assert_eq!(again.label(), MAIN);
    assert_eq!(app.webview_windows().len(), 1);
}

/// `open_window` checks its address before it makes anything; a page's address waits for the new window's page
#[test]
fn a_new_window_opens_at_a_checked_address_only() {
    let app = app_with(&[MAIN]);
    let open = |address: &str| {
        tauri::async_runtime::block_on(open_window(
            app.handle().clone(),
            app.state::<AppState>(),
            address.to_owned(),
        ))
    };
    for refused in ["/api/v2/workspaces", "https://example.com", ""] {
        assert!(
            matches!(open(refused), Err(AppError::Invalid(_))),
            "{refused}"
        );
    }
    assert_eq!(app.webview_windows().len(), 1, "no window for a refusal");
    assert_eq!(open("/projects/abc/list?task=T-1"), Ok(()));
    assert!(app.get_webview_window("window-1").is_some());
    let state = app.state::<AppState>();
    assert_eq!(
        state
            .links()
            .subscribe("window-1", tauri::ipc::Channel::new(|_| Ok(())))
            .as_deref(),
        Some("/projects/abc/list?task=T-1")
    );
    // The refusals took no label
    assert_eq!(state.new_window_label(), "window-2");
}

/// The page's window buttons and title each reach its window; the shell is the platform's
#[test]
fn the_pages_window_commands_reach_its_window() {
    use tauri::async_runtime::block_on;
    let app = app_with(&[MAIN]);
    let window = app.get_webview_window(MAIN).expect("main");
    assert_eq!(block_on(minimize(window.clone())), Ok(()));
    assert_eq!(block_on(print_window(window.clone())), Ok(()));
    focus(&window);
    assert_eq!(block_on(maximize::toggle_maximize(window.clone())), Ok(()));
    assert_eq!(block_on(start_dragging(window.clone())), Ok(()));
    assert_eq!(block_on(set_title(window.clone(), "a\nb".into())), Ok(()));
    assert_eq!(shell(), shell_of());
    assert_eq!(block_on(close_window(window)), Ok(()));
}

#[test]
fn a_window_opens_only_at_one_of_the_dashboards_pages() {
    for (address, page) in [
        ("/projects/abc/list?task=T-1", "/projects/abc/list?task=T-1"),
        ("/w/work/board", "/w/work/board"),
        ("/", "/"),
    ] {
        assert_eq!(page_address(address).as_deref(), Some(page), "{address}");
    }
    for address in [
        "projects/abc",
        "//example.com/projects",
        "/api/v2/workspaces",
        "/projects/../api",
        "https://example.com",
        "/projects/abc#x",
        "",
    ] {
        assert_eq!(page_address(address), None, "{address}");
    }
}
