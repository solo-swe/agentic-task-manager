use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::NewWorkspace;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindowBuilder};

use super::*;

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
    block_on(menu_state(
        app.handle().clone(),
        main.clone(),
        state(),
        MenuState::default(),
    ))
    .expect("said");
    assert!(app.menu().is_none());
}

#[test]
fn an_item_chosen_reaches_the_page_in_front_and_new_window_makes_one() {
    let (app, main) = app();
    let (channel, received) = listening();
    block_on(subscribe_menu(main, app.state(), channel)).expect("listening");
    assert!(chosen(app.handle(), "view:kanban").is_continue());
    assert_eq!(
        received.try_iter().collect::<Vec<_>>(),
        [r#"{"kind":"view","id":"kanban"}"#]
    );
    assert!(chosen(app.handle(), "copy").is_continue());
    assert!(chosen(app.handle(), "project:not an ID").is_continue());
    assert!(chosen(app.handle(), "view:Not A Tab").is_continue());
    assert_eq!(received.try_iter().count(), 0);
    assert!(chosen(app.handle(), "new_window").is_continue());
    assert!(app.get_webview_window("window-1").is_some());
    assert_eq!(received.try_iter().count(), 0, "the app's, not the page's");
    WebviewWindowBuilder::new(&app, "window-2", WebviewUrl::default())
        .build()
        .expect("a window");
    assert!(chosen(app.handle(), "new_window").is_continue());
    assert!(app.get_webview_window("window-3").is_none());
    assert!(chosen(app.handle(), "quit").is_break());
    assert_eq!(received.try_iter().count(), 0);
}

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
