//! Setting the menu bar: the native menus of the window in front ([`super::front_menus`], unit-tested), set on the
//! app, and on Windows and Linux hidden in every window (the page draws them). Tauri's mock runtime has no window
//! menus, and a real menu is made only on the main thread, so no test sets one: the app's start's (ATM-955).

use tauri::{AppHandle, Manager, Runtime};

use super::{Platform, build, front_menus};

/// Show the menu of the window in front.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    match build(app, &front_menus(app)) {
        Ok(menu) => {
            let _ = app.set_menu(menu);
            if Platform::current() != Platform::Mac {
                for window in app.webview_windows().values() {
                    let _ = window.hide_menu();
                }
            }
        }
        Err(e) => eprintln!("atm-app: the menu: {e}"),
    }
}
