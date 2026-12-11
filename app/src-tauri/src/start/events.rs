//! What the real app's windows tell it, handed to the app's functions (`window_focused`, `window_destroyed`, …, each
//! tested on Tauri's mock runtime). Only the real app runs this.

use tauri::{AppHandle, Manager, RunEvent, WindowEvent, Wry};

use crate::{AppState, menu, session};
use crate::{window_destroyed, window_focused, window_framed};

/// The part of the desktop `monitor` shows.
pub fn screen(monitor: &tauri::Monitor) -> session::Screen {
    let (place, size) = (monitor.position(), monitor.size());
    session::Screen {
        x: place.x,
        y: place.y,
        width: size.width,
        height: size.height,
    }
}

/// The window in front is the one links, a second instance and the menu go to; a closed one's subscriptions end. A
/// window closed by the user (or its page's last tab) is forgotten; one destroyed as the app quits is kept, to come
/// back (T-518): the windows' last frames are written as it quits.
pub fn on_event(app: &AppHandle<Wry>, event: RunEvent) {
    match event {
        RunEvent::WindowEvent { label, event, .. } => match event {
            WindowEvent::Focused(true) => {
                if window_focused(app, &label) {
                    menu::refresh(app);
                }
            }
            WindowEvent::CloseRequested { .. } => app.state::<AppState>().session().closing(&label),
            WindowEvent::Destroyed => window_destroyed(app, &label),
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => window_framed(app, &label),
            _ => {}
        },
        RunEvent::Exit => {
            let _ = app.state::<AppState>().session().write();
        }
        // macOS hands the app the links it is opened with (the scheme is in Info.plist)
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let links: Vec<&str> = urls.iter().map(tauri::Url::as_str).collect();
            if let Some(window) = crate::windows::front_or_new(app) {
                if crate::opened_with(app, window.label(), &links) {
                    crate::windows::focus(&window);
                }
            }
        }
        _ => {}
    }
}
