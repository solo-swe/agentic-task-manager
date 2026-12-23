//! The quick add's shortcut: what text names one, what the file keeps (the default when it keeps none), what the
//! commands read and set, and a press reaching the page in front. Registering with the system is the plugin's, which
//! the mock app hasn't: the commands skip it there.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use tauri::async_runtime::block_on;
use tauri::ipc::Channel;
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindowBuilder};

use super::*;
use crate::menu::subscribe_menu;

/// A mock app with the window `main`, the shortcut kept in `dir` when one is given
fn app(dir: Option<&TestDir>) -> App<MockRuntime> {
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::default().workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .expect("a window");
    if let Some(dir) = dir {
        start(app.handle(), Some(dir.path().to_path_buf()));
    }
    app
}

/// The default is Ctrl+Alt+Space, its text the one the file and the page read
#[test]
fn the_default_is_ctrl_alt_space() {
    assert_eq!(default_shortcut().to_string(), "control+alt+Space");
    assert_eq!(parse("control+alt+Space"), Ok(default_shortcut()));
}

/// Modifiers first and one key, case and spaces around them ignored, name a shortcut; anything else is refused
#[test]
fn text_names_a_shortcut_with_its_modifiers_first() {
    let ctrl_shift_k = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyK);
    for text in ["Control+Shift+KeyK", "ctrl+shift+k", " Shift + Ctrl + K "] {
        assert_eq!(parse(text), Ok(ctrl_shift_k), "{text}");
    }
    for text in [
        "",
        "Control+Shift",
        "KeyK+Control",
        "Control++K",
        "Control+Nothing",
    ] {
        assert!(
            matches!(parse(text), Err(AppError::Invalid(m)) if m.contains("isn’t a shortcut")),
            "{text}"
        );
    }
}

/// The file's text: its shortcut, or the default when it names none
#[test]
fn the_file_reads_as_its_shortcut_or_the_default() {
    assert_eq!(
        read("alt+F5\n"),
        Shortcut::new(Some(Modifiers::ALT), Code::F5)
    );
    for text in ["", "not a shortcut", "alt+"] {
        assert_eq!(read(text), default_shortcut(), "{text:?}");
    }
}

/// Before the app knows its data folder, the default, and a shortcut set is kept in memory only; once it knows, the
/// file's is read (the default with no file), and one set is written there
#[test]
fn the_shortcut_is_kept_in_the_data_folder() {
    let keeper = QuickAdd::default();
    assert_eq!(keeper.shortcut(), default_shortcut());
    let alt_f5 = Shortcut::new(Some(Modifiers::ALT), Code::F5);
    keeper.set(alt_f5).expect("set");
    assert_eq!(keeper.shortcut(), alt_f5);

    let dir = TestDir::new();
    let keeper = QuickAdd::default();
    assert_eq!(keeper.keep_in(dir.path().join(FILE)), default_shortcut());
    keeper.set(alt_f5).expect("set");
    assert_eq!(
        std::fs::read_to_string(dir.path().join(FILE)).expect("the file"),
        "alt+F5"
    );
    assert_eq!(QuickAdd::default().keep_in(dir.path().join(FILE)), alt_f5);
}

/// A file that can't be written: the shortcut stays as it was
#[test]
fn a_shortcut_that_cant_be_kept_stays_as_it_was() {
    let dir = TestDir::new();
    std::fs::write(dir.path().join("file"), "").expect("a file");
    let keeper = QuickAdd::default();
    keeper.keep_in(dir.path().join("file").join(FILE));
    assert!(
        keeper
            .set(Shortcut::new(Some(Modifiers::ALT), Code::F5))
            .is_err()
    );
    assert_eq!(keeper.shortcut(), default_shortcut());
}

/// The commands: the shortcut as its text; one set is kept and given back as its text, the same one again changes
/// nothing, one that isn't refused with nothing kept
#[test]
fn the_commands_read_and_set_the_shortcut() {
    let dir = TestDir::new();
    let app = app(Some(&dir));
    let state = || app.state::<AppState>();
    assert_eq!(
        block_on(quick_add_shortcut(state())),
        Ok("control+alt+Space".into())
    );
    assert_eq!(
        block_on(set_quick_add_shortcut(
            app.handle().clone(),
            state(),
            "Ctrl+Shift+KeyK".into()
        )),
        Ok("shift+control+KeyK".into())
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join(FILE)).expect("the file"),
        "shift+control+KeyK"
    );
    assert_eq!(
        block_on(quick_add_shortcut(state())),
        Ok("shift+control+KeyK".into())
    );
    std::fs::remove_file(dir.path().join(FILE)).expect("removed");
    assert_eq!(
        block_on(set_quick_add_shortcut(
            app.handle().clone(),
            state(),
            "shift+control+k".into()
        )),
        Ok("shift+control+KeyK".into())
    );
    assert!(!dir.path().join(FILE).exists(), "the same: nothing written");
    assert!(matches!(
        block_on(set_quick_add_shortcut(
            app.handle().clone(),
            state(),
            "Shift".into()
        )),
        Err(AppError::Invalid(_))
    ));
    assert_eq!(
        block_on(quick_add_shortcut(state())),
        Ok("shift+control+KeyK".into())
    );
}

/// The app starting with no data folder: the default, nothing written
#[test]
fn with_no_data_folder_the_shortcut_is_the_default() {
    let app = app(None);
    start(app.handle(), None);
    assert_eq!(
        app.state::<AppState>().quick_add().shortcut(),
        default_shortcut()
    );
}

/// A press opens the quick add on the page in front; a release does nothing
#[test]
fn a_press_opens_the_quick_add_on_the_page_in_front() {
    let app = app(None);
    let main = app.get_webview_window("main").expect("main");
    let (sent, received) = std::sync::mpsc::channel();
    let channel = Channel::new(move |body| {
        if let tauri::ipc::InvokeResponseBody::Json(text) = body {
            let _ = sent.send(text);
        }
        Ok(())
    });
    block_on(subscribe_menu(main, app.state(), channel)).expect("listening");
    pressed(
        app.handle(),
        &ShortcutEvent {
            id: default_shortcut().id(),
            state: ShortcutState::Released,
        },
    );
    assert_eq!(received.try_iter().count(), 0);
    pressed(
        app.handle(),
        &ShortcutEvent {
            id: default_shortcut().id(),
            state: ShortcutState::Pressed,
        },
    );
    assert_eq!(
        received.try_iter().collect::<Vec<_>>(),
        [r#"{"kind":"quick_add"}"#]
    );
}
