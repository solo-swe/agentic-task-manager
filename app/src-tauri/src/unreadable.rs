//! The real app when atm's configuration can't be read (ADR-013): every command reads the workspaces it keeps, so the
//! app opens no window, and says why in the system's message box. Only the real app runs this.

use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use super::context;

/// Say `error` in the system's message box, and stop when that is dismissed.
pub fn say(error: &atm_common::Error) {
    eprintln!("atm-app: {error}");
    let message = format!("atm's configuration can't be read, so the app can't start.\n\n{error}");
    let mut context = context();
    context.config_mut().app.windows.clear();
    let shown = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let dialog = app.dialog().message(message).title("Agentic Task Manager");
            dialog
                .kind(MessageDialogKind::Error)
                .show(move |_| handle.exit(1));
            Ok(())
        })
        .run(context);
    if let Err(error) = shown {
        eprintln!("atm-app: {error}");
    }
}
