//! A menu's entries made from the menus' definition ([`super::definition`], unit-tested): each made by Tauri as the
//! system's item. macOS makes a native menu only on the process's main thread, where no unit test runs, so this file
//! is an adapter: the app started by hand runs it (ATM-997).

use tauri::menu::{CheckMenuItem, IsMenuItem, MenuItem, Submenu};
use tauri::{AppHandle, Runtime};

use super::MenuEntry;
use super::system_items::predefined;

/// Each of `entries` made and handed to `to`, a submenu's made whole first.
///
/// # Errors
/// When Tauri can't make an item (an accelerator it can't read).
pub fn add<R: Runtime>(
    app: &AppHandle<R>,
    entries: &[MenuEntry],
    to: &dyn Fn(&dyn IsMenuItem<R>) -> tauri::Result<()>,
) -> tauri::Result<()> {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action,
                label,
                accelerator,
                checked,
            } => {
                let (id, keys) = (action.id(), accelerator.as_deref());
                match checked {
                    None => to(&MenuItem::with_id(app, id, label, true, keys)?)?,
                    Some(on) => to(&CheckMenuItem::with_id(app, id, label, true, *on, keys)?)?,
                }
            }
            MenuEntry::System { item } => to(&predefined(app, *item)?)?,
            MenuEntry::Separator => to(&tauri::menu::PredefinedMenuItem::separator(app)?)?,
            MenuEntry::Submenu { label, entries } => {
                let submenu = Submenu::new(app, label, true)?;
                add(app, entries, &|item| submenu.append(item))?;
                to(&submenu)?;
            }
        }
    }
    Ok(())
}
