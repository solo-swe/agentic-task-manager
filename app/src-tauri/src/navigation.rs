//! Where the app's webviews may go, and which of their pages may call the app (ATM-677, audit A6, A10). Tauri counts
//! every scheme the app registers as local, so a window's capability covers the `CompMD` frames (`compmd:`) and atm's
//! own files (`atm:`) as well as the app's page: these checks keep the commands to the page, and the webviews to the
//! app's own origins.
//!
//! - **Navigation (ATM-1099):** the main frame loads only the app's page (and `about:`); a link elsewhere opens in
//!   the user's browser through `open_url` (`external`), never in the window. Frames go where the page's `frame-src`
//!   lets them, which `CompMD` gives and checks, with no rule of atm's on top. Tauri's navigation handler gets only the
//!   URL, so where the platform tells it a frame's navigation too (Linux, macOS), the main frame is guarded by the
//!   platform's own means instead ([`may_load`]; ATM-1100 on macOS).
//! - **Invokes:** a command is answered only for a call from the app's page. A call says where it comes from in its
//!   `Origin` header; one from a frame (the `CompMD` sandbox) or from atm's files is refused.

use tauri::{Runtime, Url};

/// The app's page, as each platform serves it (`tauri://localhost`; on Windows and Android `http(s)://tauri.localhost`).
const APP_PAGE: [(&str, &str); 3] = [
    ("tauri", "localhost"),
    ("http", "tauri.localhost"),
    ("https", "tauri.localhost"),
];

/// The other origins a webview loads: the `CompMD` frames and atm's files (each platform's form).
const FRAMES_AND_FILES: [(&str, &str); 4] = [
    ("compmd", "localhost"),
    ("http", "compmd.localhost"),
    ("atm", "localhost"),
    ("http", "atm.localhost"),
];

/// The app's page as this platform serves it, for the tests' calls (ATM-997): Tauri counts a call as the page's own
/// (local, under the window's capability) only from its platform's form, so a test calling from `tauri://localhost`
/// on Windows is a remote page there, refused before the app's guard sees it.
#[cfg(test)]
pub(crate) const PLATFORM_PAGE: &str = if cfg!(any(windows, target_os = "android")) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The `CompMD` frames' origin as this platform serves them, for the tests' calls ([`PLATFORM_PAGE`]'s reason).
#[cfg(test)]
pub(crate) const PLATFORM_FRAMES: &str = if cfg!(any(windows, target_os = "android")) {
    "http://compmd.localhost"
} else {
    "compmd://localhost"
};

/// A development build's page, from the dev server on this machine.
fn dev_page(url: &Url) -> bool {
    cfg!(debug_assertions)
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
}

fn is(url: &Url, origins: &[(&str, &str)]) -> bool {
    origins
        .iter()
        .any(|(scheme, host)| url.scheme() == *scheme && url.host_str() == Some(host))
}

/// Whether the main frame may load `url`: the app's page, or `about:`.
#[must_use]
pub fn main_frame_may_load(url: &Url) -> bool {
    url.scheme() == "about" || is(url, &APP_PAGE) || dev_page(url)
}

/// Whether the main frame may load the page at `uri`, as a platform gives it; one refused is said on stderr.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
fn main_frame_loads(uri: Option<&str>) -> bool {
    let allowed = uri
        .and_then(|uri| Url::parse(uri).ok())
        .is_some_and(|url| main_frame_may_load(&url));
    if !allowed {
        eprintln!(
            "atm-app: the window's navigation to {} was refused",
            uri.unwrap_or("a page without an address")
        );
    }
    allowed
}

/// How the platform's navigation handler is told of a webview's navigations, which says what [`may_load`] guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandlerReach {
    /// The main frame's alone (`WebView2`'s `NavigationStarting`): the handler is the main frame's guard.
    MainFrame,
    /// Every frame's, with no word of which (`WebKitGTK`, and `WebKit` on macOS through wry), while the platform guards
    /// the main frame itself (`main_frame`, `main_frame_macos`): the handler lets frames go to the web.
    EveryFrameMainGuarded,
    /// Every frame's, with no word of which, and no guard of the main frame's own (a platform with none yet): the
    /// handler keeps every frame to the app's own origins.
    EveryFrame,
}

const REACH: HandlerReach = if cfg!(windows) {
    HandlerReach::MainFrame
} else if cfg!(any(target_os = "linux", target_os = "macos")) {
    HandlerReach::EveryFrameMainGuarded
} else {
    HandlerReach::EveryFrame
};

/// Whether the navigation handler lets a webview go to `url`, on this platform ([`may_load_where`]).
#[must_use]
pub fn may_load(url: &Url) -> bool {
    may_load_where(REACH, url)
}

/// Whether the navigation handler lets a webview go to `url`, told of navigations as `reach` says: the main frame's
/// rule where it sees the main frame alone; else also the `CompMD` frames and atm's files, and the web where the main
/// frame has a guard of its own. `file:`, `data:`, `javascript:` and `blob:` never.
fn may_load_where(reach: HandlerReach, url: &Url) -> bool {
    let web = matches!(url.scheme(), "https" | "http");
    main_frame_may_load(url)
        || match reach {
            HandlerReach::MainFrame => false,
            HandlerReach::EveryFrameMainGuarded => is(url, &FRAMES_AND_FILES) || web,
            HandlerReach::EveryFrame => is(url, &FRAMES_AND_FILES),
        }
}

/// Whether a call from `origin` (its `Origin` header, when it has one) may reach a command: only the app's page. A
/// call without one is the app's page's own (Tauri's IPC sends the header for every call from a page).
#[must_use]
pub fn may_invoke(origin: Option<&str>) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    Url::parse(origin).is_ok_and(|url| is(&url, &APP_PAGE) || dev_page(&url))
}

/// `handler`, answering only calls from the app's page ([`may_invoke`]); any other is refused, saying so.
pub fn guarded<R: Runtime>(
    handler: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let origin = invoke.message.headers().get("origin");
        if may_invoke(origin.and_then(|o| o.to_str().ok())) {
            handler(invoke)
        } else {
            invoke
                .resolver
                .reject("only the app's page calls the app's commands");
            true
        }
    }
}

/// Whether a webview goes to `url` ([`may_load`]); one refused is said on stderr.
fn navigates(url: &Url) -> bool {
    let allowed = may_load(url);
    if !allowed {
        eprintln!("atm-app: a webview's navigation to {url} was refused");
    }
    allowed
}

/// The guard on every webview's navigation, as a plugin, so the windows made from the configuration have it too; on
/// Linux and macOS with the main frame's own ([`main_frame`], [`main_frame_macos`]).
#[must_use]
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    let builder =
        tauri::plugin::Builder::new("atm-navigation").on_navigation(|_webview, url| navigates(url));
    #[cfg(target_os = "linux")]
    let builder = main_frame::guarded(builder);
    #[cfg(target_os = "macos")]
    let builder = main_frame_macos::guarded(builder);
    builder.build()
}

#[cfg(target_os = "linux")]
mod main_frame;
#[cfg(target_os = "macos")]
mod main_frame_macos;

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).expect("a URL")
    }

    const APP_PAGES: [&str; 6] = [
        "tauri://localhost/tasks-dashboard.html",
        "tauri://localhost/projects/abc?task=T-1",
        "http://tauri.localhost/tasks-dashboard.html",
        "https://tauri.localhost/",
        "about:blank",
        "about:srcdoc",
    ];

    const FRAMES: [&str; 4] = [
        "compmd://localhost/frames/abc123/frame.html",
        "http://compmd.localhost/frames/abc123/frame.html",
        "atm://localhost/assets/compmd/0.7.0/compmd.js",
        "http://atm.localhost/assets/compmd/0.7.0/compmd.js",
    ];

    const WEB: [&str; 5] = [
        "https://www.youtube-nocookie.com/embed/M7lc1UVf-VE",
        "https://example.com/",
        "http://example.com/",
        "https://localhost.example.com/",
        "http://tauri.localhost.example.com/",
    ];

    const NEVER: [&str; 6] = [
        "tauri://example.com/",
        "compmd://example.com/",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "blob:tauri://localhost/abc",
    ];

    /// The main frame loads the app's page and `about:`, nothing else: not the frames' origins, not the web
    #[test]
    fn the_main_frame_loads_only_the_apps_page() {
        for allowed in APP_PAGES {
            assert!(main_frame_may_load(&url(allowed)), "{allowed}");
        }
        for refused in FRAMES.iter().chain(&WEB).chain(&NEVER) {
            assert!(!main_frame_may_load(&url(refused)), "{refused}");
        }
    }

    /// A page the platform gives by its address: loaded when the main frame may load it; refused when it may not, has
    /// no address or one that isn't a URL
    #[test]
    fn the_main_frame_loads_a_platforms_page_only_when_it_may() {
        assert!(main_frame_loads(Some(
            "tauri://localhost/tasks-dashboard.html"
        )));
        assert!(!main_frame_loads(Some("https://example.com/")));
        assert!(!main_frame_loads(Some("not a url")));
        assert!(!main_frame_loads(None));
    }

    /// What the navigation handler lets through, by how the platform tells it of navigations: the main frame's rule
    /// alone where it sees the main frame alone; the frames' origins too where it sees every frame; the web too where
    /// the main frame has a guard of its own; the other schemes never
    #[test]
    fn the_handler_lets_through_what_its_platform_leaves_to_it() {
        for reach in [
            HandlerReach::MainFrame,
            HandlerReach::EveryFrameMainGuarded,
            HandlerReach::EveryFrame,
        ] {
            for allowed in APP_PAGES {
                assert!(may_load_where(reach, &url(allowed)), "{reach:?} {allowed}");
            }
            for refused in NEVER {
                assert!(!may_load_where(reach, &url(refused)), "{reach:?} {refused}");
            }
            for frame in FRAMES {
                assert_eq!(
                    may_load_where(reach, &url(frame)),
                    reach != HandlerReach::MainFrame,
                    "{reach:?} {frame}"
                );
            }
            for web in WEB {
                assert_eq!(
                    may_load_where(reach, &url(web)),
                    reach == HandlerReach::EveryFrameMainGuarded,
                    "{reach:?} {web}"
                );
            }
        }
    }

    /// Windows' handler sees the main frame alone, so it is the main frame's guard: the web refused
    #[cfg(windows)]
    #[test]
    fn on_windows_the_handler_is_the_main_frames_guard() {
        assert_eq!(REACH, HandlerReach::MainFrame);
        assert!(!may_load(&url("https://example.com/")));
    }

    /// Linux's and macOS's handler sees every frame and lets frames go to the web; the platform's response decision
    /// guards the main frame (`WebKitGTK`'s, ATM-1099; `WebKit`'s, ATM-1100)
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn on_linux_and_macos_the_handler_lets_frames_go_to_the_web() {
        assert_eq!(REACH, HandlerReach::EveryFrameMainGuarded);
        assert!(may_load(&url("https://example.com/")));
    }

    #[test]
    fn only_the_apps_page_calls_the_commands() {
        for allowed in [
            None,
            Some("tauri://localhost"),
            Some("http://tauri.localhost"),
            Some("https://tauri.localhost"),
        ] {
            assert!(may_invoke(allowed), "{allowed:?}");
        }
        for refused in [
            "compmd://localhost",
            "http://compmd.localhost",
            "atm://localhost",
            "http://atm.localhost",
            "https://example.com",
            "null",
            "",
            "tauri://example.com",
        ] {
            assert!(!may_invoke(Some(refused)), "{refused}");
        }
    }

    #[tauri::command]
    fn ping() -> &'static str {
        "pong"
    }

    /// The guarded handler answers a call from the app's page (or one without an origin) and refuses one from any
    /// other origin, saying so, without calling the command
    #[test]
    fn only_the_apps_page_reaches_a_command() {
        let app = tauri::test::mock_builder()
            .invoke_handler(guarded(tauri::generate_handler![ping]))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("the mock app");
        let window = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .expect("a window");
        let call = |origin: Option<&str>| {
            let mut headers = tauri::http::HeaderMap::new();
            if let Some(origin) = origin {
                headers.insert("origin", origin.parse().expect("a header"));
            }
            tauri::test::get_ipc_response(
                &window,
                tauri::webview::InvokeRequest {
                    cmd: "ping".into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: url(PLATFORM_PAGE),
                    body: tauri::ipc::InvokeBody::default(),
                    headers,
                    invoke_key: tauri::test::INVOKE_KEY.to_string(),
                },
            )
            .map(|body| body.deserialize::<String>().expect("text"))
        };
        assert_eq!(call(None), Ok("pong".to_string()));
        assert_eq!(call(Some(PLATFORM_PAGE)), Ok("pong".to_string()));
        assert_eq!(
            call(Some("https://example.com")),
            Err(serde_json::json!(
                "only the app's page calls the app's commands"
            ))
        );
    }

    /// The guard lets a webview go where it may load, and refuses anywhere else
    #[test]
    fn the_guard_lets_a_webview_go_only_where_it_may_load() {
        assert!(navigates(&url("tauri://localhost/tasks-dashboard.html")));
        assert!(!navigates(&url("file:///etc/passwd")));
    }

    /// A development build's page comes from the dev server; a release build's never does
    #[test]
    fn the_dev_server_is_the_page_only_in_a_development_build() {
        let dev = url("http://localhost:1430/tasks-dashboard.html");
        assert_eq!(main_frame_may_load(&dev), cfg!(debug_assertions));
        assert_eq!(
            may_invoke(Some("http://127.0.0.1:1430")),
            cfg!(debug_assertions)
        );
        assert!(!main_frame_may_load(&url("https://localhost:1430/")));
    }
}
