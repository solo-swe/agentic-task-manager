//! The menu on a mock app: its places from the app's workspaces, the native menu built for each platform's
//! definition, set when the window in front says what it shows, an item chosen reaching the page in front (a new
//! window made by the app), and the commands a page calls. The definition itself (§6's table) is the inline tests'.
//! Quit is the app's start's to do: `chosen` only says so.

use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::NewWorkspace;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindowBuilder};

use super::*;

/// A mock app on an atm whose `default` workspace lists `p1`, with the window `main`
fn app() -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let store = atm_lib::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new())
        .expect("task data");
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::of(store).workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    let main = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .expect("a window");
    (app, main)
}

fn workspace(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// A channel whose messages come out of the receiver, as JSON text
fn listening() -> (Channel<MenuAction>, std::sync::mpsc::Receiver<String>) {
    let (sent, received) = std::sync::mpsc::channel();
    let channel = Channel::new(move |body| {
        if let tauri::ipc::InvokeResponseBody::Json(text) = body {
            let _ = sent.send(text);
        }
        Ok(())
    });
    (channel, received)
}

/// The places are the workspaces in the user's order, each by its name or else its ID, and the shown workspace's
/// projects (the one opened last when none is shown); a workspace that isn't there has none
#[test]
fn the_places_are_the_workspaces_and_the_shown_ones_projects() {
    let (app, _) = app();
    let workspaces = app.state::<AppState>().inner().workspaces();
    workspaces
        .create_with(&NewWorkspace {
            id: workspace("work"),
            name: Some("Work".into()),
            icon: None,
            color: None,
        })
        .expect("made");
    let places = places_of(workspaces, None);
    assert_eq!(
        places.workspaces,
        [
            (WorkspaceId::default_workspace(), "default".to_string()),
            (workspace("work"), "Work".to_string())
        ]
    );
    assert_eq!(
        places
            .projects
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["p1"]
    );
    for shown in ["work", "gone"] {
        assert_eq!(
            places_of(workspaces, Some(&workspace(shown))).projects,
            Vec::new(),
            "{shown}"
        );
    }
}

/// Each platform's menus build into a native menu, every item and the system's own, and a submenu (the Workspaces
/// menu's Select Workspace, there with the feature on: ATM-964)
#[test]
#[cfg_attr(
    target_os = "macos",
    ignore = "macOS makes a native menu only on the main thread, and a test runs on another"
)]
fn each_platforms_menus_build() {
    let (app, _) = app();
    let places = places_of(app.state::<AppState>().inner().workspaces(), None);
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let shown = MenuState {
            view: Some("kanban".into()),
            sidebar: true,
            workspaces: true,
            ..MenuState::default()
        };
        let menus = definition(platform, &shown, &places);
        assert!(
            menus.iter().any(|m| m
                .entries
                .iter()
                .any(|e| matches!(e, MenuEntry::Submenu { .. }))),
            "{platform:?}: a submenu to build"
        );
        let built = build(app.handle(), &menus).expect("built");
        assert_eq!(
            built.items().expect("its menus").len(),
            menus.len(),
            "{platform:?}"
        );
    }
}

/// The page's menu is the definition for what it shows; what it says it shows is checked from then on. A window not
/// in front sets no bar, nor one in front that says what it said already; setting the bar (`refresh`, which hides
/// each window's menu off macOS) is the app's start's: the mock runtime has no window menus
#[test]
fn a_pages_menu_shows_what_it_says() {
    let (app, main) = app();
    let other = WebviewWindowBuilder::new(&app, "window-1", WebviewUrl::default())
        .build()
        .expect("a window");
    let state = || app.state::<AppState>();
    let places = places_of(state().inner().workspaces(), None);
    assert_eq!(
        block_on(menu(main.clone(), state())),
        Ok(definition(
            Platform::current(),
            &MenuState::default(),
            &places
        ))
    );
    state().focused("main");
    // Another window's change sets no bar
    let shown = MenuState {
        filters: true,
        ..MenuState::default()
    };
    block_on(menu_state(
        app.handle().clone(),
        other.clone(),
        state(),
        shown.clone(),
    ))
    .expect("said");
    assert!(app.menu().is_none());
    assert_eq!(state().menus().state("window-1"), shown);
    assert_eq!(
        block_on(menu(other, state())),
        Ok(definition(Platform::current(), &shown, &places))
    );
    // The window in front saying what it said already
    block_on(menu_state(
        app.handle().clone(),
        main.clone(),
        state(),
        MenuState::default(),
    ))
    .expect("said");
    assert!(app.menu().is_none());
}

/// An item chosen goes to the page of the window in front; New Window makes one; an ID that isn't an item's does
/// nothing
#[test]
fn an_item_chosen_reaches_the_page_in_front_and_new_window_makes_one() {
    let (app, main) = app();
    let (channel, received) = listening();
    block_on(subscribe_menu(main, app.state(), channel)).expect("listening");
    assert!(chosen(app.handle(), "show_kanban").is_continue());
    assert_eq!(
        received.try_iter().collect::<Vec<_>>(),
        [r#"{"kind":"show_kanban"}"#]
    );
    assert!(chosen(app.handle(), "copy").is_continue());
    assert!(chosen(app.handle(), "project:not an ID").is_continue());
    assert_eq!(received.try_iter().count(), 0);
    assert!(chosen(app.handle(), "new_window").is_continue());
    assert!(app.get_webview_window("window-1").is_some());
    assert_eq!(received.try_iter().count(), 0, "the app's, not the page's");
    // A window already there by the next one's label: none made, the app goes on
    WebviewWindowBuilder::new(&app, "window-2", WebviewUrl::default())
        .build()
        .expect("a window");
    assert!(chosen(app.handle(), "new_window").is_continue());
    assert!(app.get_webview_window("window-3").is_none());
    // Quit: the app's start ends the app
    assert!(chosen(app.handle(), "quit").is_break());
    assert_eq!(received.try_iter().count(), 0);
}

/// The bar shows the menus of the window in front, with what its page reports checked and its workspace's places;
/// before its page reports, nothing checked and the workspace opened last's
#[test]
fn the_bar_shows_the_menus_of_the_window_in_front() {
    let (app, _main) = app();
    let state = app.state::<AppState>();
    let places = places_of(state.inner().workspaces(), None);
    state.focused("main");
    assert_eq!(
        front_menus(app.handle()),
        definition(Platform::current(), &MenuState::default(), &places),
        "nothing reported yet"
    );
    let shown = MenuState {
        view: Some("list".into()),
        workspace: Some(workspace("work")),
        ..MenuState::default()
    };
    state.menus().set_state("main", shown.clone());
    assert_eq!(
        front_menus(app.handle()),
        definition(
            Platform::current(),
            &shown,
            &places_of(state.inner().workspaces(), Some(&workspace("work")))
        )
    );
}

/// A page loading again drops its channel until it listens again; what its menu shows stays
#[test]
fn a_page_loading_again_drops_its_channel_and_keeps_its_state() {
    let menus = Menus::default();
    let (channel, _received) = listening();
    menus.subscribe("main", channel);
    let shown = MenuState {
        archived: true,
        ..MenuState::default()
    };
    menus.set_state("main", shown.clone());
    menus.page_started("main");
    assert!(!menus.send("main", MenuAction::Reload));
    assert_eq!(menus.state("main"), shown);
}
