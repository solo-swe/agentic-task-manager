//! Setting the menu bar: the native menus of the window in front ([`super::front_menus`], unit-tested), set on the
//! app, and on Windows and Linux hidden in every window (the page draws them). Tauri's mock runtime has no window
//! menus, and a real menu is made only on the main thread, so no test sets one: the app's start's (ATM-955), and a
//! workspace change's ([`remake`], ATM-997).

use tauri::menu::{Menu, Submenu, WINDOW_SUBMENU_ID};
use tauri::{AppHandle, Manager, Runtime};

use super::native::add;
use super::{MenuDef, Platform, front_menus, system_bar};

/// The native menu of `menus`.
///
/// # Errors
/// When Tauri can't make an item (an accelerator it can't read).
pub fn build<R: Runtime>(app: &AppHandle<R>, menus: &[MenuDef]) -> tauri::Result<Menu<R>> {
    let bar = Menu::new(app)?;
    for def in menus {
        let submenu = if def.windows {
            Submenu::with_id(app, WINDOW_SUBMENU_ID, &def.label, true)?
        } else {
            Submenu::new(app, &def.label, true)?
        };
        add(app, &def.entries, &|item| submenu.append(item))?;
        bar.append(&submenu)?;
    }
    Ok(bar)
}

/// Show the menu of the window in front.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    match build(app, &system_bar(Platform::current(), front_menus(app))) {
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

/// The menus made again after a change to what they list (a workspace), where the app has them (it sets them as it
/// starts): on the main thread, where menus are made, without waiting for it.
pub fn remake<R: Runtime>(app: &AppHandle<R>) {
    if app.menu().is_some() {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || refresh(&handle));
    }
}
