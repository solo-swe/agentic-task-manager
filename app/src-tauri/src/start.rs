use tauri::Manager;

use super::{
    app, commands, context, menu, page_started, quick_add, session, started, unreadable, windows,
};

mod events;

/// Start the app: one instance (opening it again focuses the window in front), the user's workspaces in its state, the
/// `atm://` links it is opened with sent to the page of the window in front (T-459, T-511). When atm's configuration
/// can't be read, it says why instead, and stops.
///
/// # Panics
/// When Tauri can't start (no window system, a broken build).
pub fn run() {
    let environment = std::sync::Arc::new(atm_common::SystemEnvironment);
    let loaded = atm_lib::AtmRuntime::load_in(environment, &atm_common::ConfigValues::default());
    let workspaces = match loaded {
        Ok(runtime) => {
            let git = atm_lib::ProjectRuntime::git(&runtime);
            let stores = atm_lib::register_known_stores(atm_lib::StoreRegistry::default(), git);
            runtime.with_stores(stores).keeping_projects().workspaces()
        }
        Err(error) => return unreadable::say(&error),
    };
    let one = tauri_plugin_single_instance::init(|app, _args, _cwd| {
        windows::front_or_new(app).inspect(windows::focus);
    });
    let commands = commands();
    let shortcut = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| quick_add::pressed(app, &event))
        .build();
    let built = app(tauri::Builder::default().plugin(one), workspaces, &commands)
        .plugin(shortcut)
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Started {
                page_started(webview.app_handle(), webview.label());
            }
        })
        .on_menu_event(|app, event| {
            if menu::chosen(app, event.id().as_ref()).is_break() {
                app.exit(0);
            }
        })
        .setup(move |app| {
            commands.mount_events(app);
            menu::refresh(app.handle());
            let monitors = app.available_monitors().unwrap_or_default();
            let screens: Vec<session::Screen> = monitors.iter().map(events::screen).collect();
            started(app.handle(), app.path().app_data_dir().ok(), &screens);
            Ok(())
        })
        .build(context());
    built.expect("the atm app").run(events::on_event);
}
