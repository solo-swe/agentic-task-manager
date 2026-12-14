//! The window's page frozen (I26, ATM-1016, `docs/windows-mermaid-freeze-prototype.md`): `Object.prototype` frozen
//! before the page's first script, in the top frame only. Tauri's `freezePrototype` is off: on Windows wry runs it in
//! every frame, `CompMD`'s too, where the override mistake in a library Mermaid bundles stops a diagram drawing.

use tauri::Runtime;
use tauri::plugin::TauriPlugin;

/// The script, guarded by `window.top === window`: Tauri asks for the main frame only, which wry honors on macOS and
/// Linux but not on Windows, so the guard is what keeps the frames out there. The e2e suite runs the same file.
pub const SCRIPT: &str = include_str!("freeze.js");

/// The plugin that adds [`SCRIPT`] to every webview the app makes: the configuration's window and `build_window`'s.
#[must_use]
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("atm-freeze")
        .js_init_script(SCRIPT)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_freezes_object_prototype_in_the_top_frame_only() {
        let code: Vec<&str> = SCRIPT
            .lines()
            .filter(|line| !line.trim_start().starts_with("//") && !line.trim().is_empty())
            .collect();
        assert_eq!(
            code,
            ["if (window.top === window) Object.freeze(Object.prototype);"]
        );
    }
}
