use super::*;
use atm_common::test_dir::TestDir;

fn tabs(addresses: &[&str], active: u32) -> Tabs {
    Tabs {
        addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
        active,
        pinned: 0,
        open_close_on_quit: false,
        workspace: None,
        active_pinned: None,
    }
}

fn window_tabs(
    addresses: &[&str],
    active: u32,
    workspace: &str,
    active_pinned: Option<u32>,
    tab_focused: bool,
) -> Tabs {
    Tabs {
        workspace: Some(WorkspaceId::parse(workspace).unwrap()),
        active_pinned,
        open_close_on_quit: tab_focused,
        ..tabs(addresses, active)
    }
}

fn pins(of: &[(&str, &[&str])]) -> Pins {
    of.iter()
        .map(|(w, a)| {
            (
                WorkspaceId::parse(w).unwrap(),
                a.iter().map(|x| (*x).to_owned()).collect(),
            )
        })
        .collect()
}

#[test]
fn an_older_files_pinned_tabs_become_their_workspaces() {
    let older = r#"{"version": 1, "windows": [
        {"tabs": {"addresses": ["/board", "/w/work/projects/a", "/projects/b", "/w/work/list"], "active": 3,
                  "pinned": 2, "open_close_on_quit": true}, "frame": null},
        {"tabs": {"addresses": ["/board", "/w/work/board"], "active": 0, "pinned": 2}, "frame": null},
        {"tabs": {"addresses": ["/projects/c"], "active": 0}, "frame": null}
    ]}"#;
    let kept = read(older);
    assert_eq!(
        kept.pins,
        pins(&[
            ("default", &["/board"]),
            ("work", &["/w/work/projects/a", "/w/work/board"])
        ])
    );
    assert_eq!(
        kept.windows
            .iter()
            .map(|w| w.tabs.clone())
            .collect::<Vec<_>>(),
        vec![
            window_tabs(&["/projects/b", "/w/work/list"], 1, "work", None, true),
            window_tabs(&[], 0, "default", Some(0), false),
            tabs(&["/projects/c"], 0),
        ]
    );
    let again = text_with(kept.pins.clone(), kept.windows.clone());
    assert_eq!(read(&again), kept);
    let text = r#"{"version": 1, "pins": {"work": ["/board", "https://x.example"], ".bad": ["/board"]},
        "windows": []}"#;
    assert_eq!(read(text).pins, pins(&[("work", &["/board"])]));
}

#[test]
fn after_a_quit_a_window_of_its_workspace_keeps_no_open_tab() {
    let shown = window_tabs(&["/w/work/a", "/w/work/b"], 1, "work", None, true);
    assert_eq!(shown.after_quit(), window_tabs(&[], 0, "work", None, true));
    let pinned_active = window_tabs(&["/w/work/a"], 0, "work", Some(1), true);
    assert_eq!(
        pinned_active.after_quit(),
        window_tabs(&[], 0, "work", Some(1), true)
    );
    let project = window_tabs(&["/a"], 0, "default", None, false);
    assert_eq!(project.clone().after_quit(), project);
    assert!(window_tabs(&[], 0, "work", None, true).checked().is_some());
    let read_tabs = |workspace: &str| {
        serde_json::from_str::<Tabs>(&format!(
            r#"{{"addresses": ["/board"], "active": 0, "workspace": {workspace}}}"#
        ))
        .unwrap()
    };
    assert_eq!(read_tabs(r#""../x""#).workspace, None);
    assert_eq!(read_tabs("7").workspace, None);
    assert_eq!(
        read_tabs(r#""work""#).workspace,
        Some(WorkspaceId::parse("work").unwrap())
    );
    assert_eq!(read_tabs(r#""../x""#).checked(), Some(tabs(&["/board"], 0)));
    let without_tabs: Tabs =
        serde_json::from_str(r#"{"addresses": [], "active": 0, "workspace": ".x"}"#).unwrap();
    assert_eq!(without_tabs.checked(), None);
    assert_eq!(
        Tabs {
            active_pinned: Some(2),
            ..tabs(&["/board"], 0)
        }
        .checked(),
        Some(tabs(&["/board"], 0))
    );
}

#[test]
fn a_change_to_the_pins_is_kept_and_told_to_the_other_windows() {
    let session = Session::default();
    let told = |label: &'static str, log: std::sync::Arc<Mutex<Vec<String>>>| {
        Channel::new(move |body| {
            let tauri::ipc::InvokeResponseBody::Json(text) = body else {
                return Ok(());
            };
            crate::locked(&log).push(format!("{label}: {text}"));
            Ok(())
        })
    };
    let log = std::sync::Arc::new(Mutex::new(Vec::new()));
    session.listen_for_pins("main", told("main", log.clone()));
    session.listen_for_pins("w2", told("w2", log.clone()));
    let work = WorkspaceId::parse("work").unwrap();
    assert!(session.set_pins("main", &work, &["/w/work/board".into(), "nope".into()]));
    assert_eq!(session.pins(), pins(&[("work", &["/w/work/board"])]));
    assert!(
        !session.set_pins("main", &work, &["/w/work/board".into()]),
        "the same"
    );
    assert!(session.set_pins("w2", &work, &[]));
    assert_eq!(
        session.pins(),
        Pins::new(),
        "none left: the workspace's entry goes"
    );
    let log = crate::locked(&log).clone();
    assert_eq!(log.len(), 2, "{log:?}");
    assert!(
        log[0].starts_with("w2: ") && log[0].contains("/w/work/board"),
        "{log:?}"
    );
    assert!(
        log[1].starts_with("main: ") && log[1].contains("\"addresses\":[]"),
        "{log:?}"
    );
    session.opened("w2");
    session.closing("w2");
    session.opened("main");
    assert!(session.destroyed("w2"));
    session.set_pins(
        "main",
        &WorkspaceId::parse("lab").unwrap(),
        &["/w/lab/board".into()],
    );
    assert_eq!(crate::locked(&session.inner).pin_channels.len(), 1);
}

fn pinned_tabs(addresses: &[&str], active: u32, pinned: u32, tab_focused: bool) -> Tabs {
    Tabs {
        pinned,
        open_close_on_quit: tab_focused,
        ..tabs(addresses, active)
    }
}

#[test]
fn pinned_tabs_are_counted_among_those_that_stay() {
    let kept = pinned_tabs(
        &["/board", "https://example.com", "/projects/a", "/new"],
        3,
        3,
        true,
    )
    .checked();
    assert_eq!(
        kept,
        Some(pinned_tabs(&["/board", "/projects/a", "/new"], 2, 2, true))
    );
    assert_eq!(
        pinned_tabs(&["/board"], 0, 9, false).checked(),
        Some(pinned_tabs(&["/board"], 0, 1, false))
    );
    let old = r#"{"version": 1, "windows": [{"tabs": {"addresses": ["/board"], "active": 0}, "frame": null}]}"#;
    assert_eq!(parse(old)[0].tabs, tabs(&["/board"], 0));
    let windows = vec![SavedWindow {
        tabs: pinned_tabs(&["/board", "/projects/a"], 1, 1, true),
        frame: None,
    }];
    assert_eq!(parse(&text_of(windows.clone())), windows);
}

#[test]
fn after_a_quit_tab_focused_brings_back_only_the_pinned_tabs() {
    let cases = [
        (
            pinned_tabs(&["/a", "/b", "/c", "/d"], 1, 2, true),
            pinned_tabs(&["/a", "/b"], 1, 2, true),
            "the active one pinned",
        ),
        (
            pinned_tabs(&["/a", "/b", "/c"], 2, 2, true),
            pinned_tabs(&["/a", "/b"], 0, 2, true),
            "the active one open: the first",
        ),
        (
            pinned_tabs(&["/a", "/b"], 1, 0, true),
            pinned_tabs(&["/new"], 0, 0, true),
            "none pinned: New Tab",
        ),
        (
            pinned_tabs(&["/a", "/b"], 1, 2, true),
            pinned_tabs(&["/a", "/b"], 1, 2, true),
            "all pinned",
        ),
        (
            pinned_tabs(&["/a", "/b", "/c"], 2, 1, false),
            pinned_tabs(&["/a", "/b", "/c"], 2, 1, false),
            "project-focused: all of them",
        ),
    ];
    for (before, after, why) in cases {
        assert_eq!(before.after_quit(), after, "{why}");
    }
    assert_eq!(
        tabs(&["/new"], 0).checked(),
        Some(tabs(&["/new"], 0)),
        "New Tab is a page"
    );
}

#[test]
fn a_reload_keeps_the_open_tabs_tab_focused_too() {
    let session = Session::default();
    let shown = pinned_tabs(&["/a", "/b", "/c"], 2, 1, true);
    session.show("main", shown.clone());
    assert!(session.reloading("main"));
    assert_eq!(session.restored("main"), Some(shown));
}

const FRAME: Frame = Frame {
    x: 40,
    y: 60,
    width: 1200,
    height: 800,
    maximized: false,
};

#[test]
fn tabs_keep_only_the_dashboards_pages_and_their_active_one() {
    let kept = tabs(&["/projects/abc", "https://example.com", "/board"], 2).checked();
    assert_eq!(kept, Some(tabs(&["/projects/abc", "/board"], 1)));
    let kept = tabs(&["/projects/abc", "/api/v2/workspaces", "/board"], 1).checked();
    assert_eq!(kept, Some(tabs(&["/projects/abc", "/board"], 0)));
    assert_eq!(tabs(&["/board"], 7).checked(), Some(tabs(&["/board"], 0)));
    assert_eq!(tabs(&["/api/x", "//example.com"], 0).checked(), None);
    assert_eq!(tabs(&[], 0).checked(), None);
    let many: Vec<String> = (0..80).map(|n| format!("/projects/p{n}")).collect();
    let many = Tabs {
        addresses: many,
        active: 70,
        ..tabs(&[], 0)
    }
    .checked()
    .expect("tabs");
    assert_eq!((many.addresses.len(), many.active), (MAX_TABS, 0));
}

#[test]
fn the_file_is_written_and_read_back() {
    let windows = vec![
        SavedWindow {
            tabs: tabs(&["/projects/abc/list?task=T-1", "/"], 1),
            frame: Some(FRAME),
        },
        SavedWindow {
            tabs: tabs(&["/w/work/board"], 0),
            frame: None,
        },
    ];
    assert_eq!(parse(&text_of(windows.clone())), windows);
}

#[test]
fn a_bad_file_is_a_fresh_start_and_bad_entries_are_dropped() {
    for text in [
        "",
        "not json",
        "[]",
        r#"{"version": 2, "windows": []}"#,
        r#"{"windows": 3}"#,
    ] {
        assert_eq!(parse(text), Vec::new(), "{text}");
    }
    let text = r#"{"version": 1, "windows": [
        {"tabs": {"addresses": ["/projects/../api"], "active": 0}, "frame": null},
        {"tabs": {"addresses": ["/board", "atm://x"], "active": 0},
         "frame": {"x": 0, "y": 0, "width": 5, "height": 99999, "maximized": false}}
    ]}"#;
    assert_eq!(
        parse(text),
        vec![SavedWindow {
            tabs: tabs(&["/board"], 0),
            frame: None,
        }]
    );
    let many = text_of(
        (0..30)
            .map(|_| SavedWindow {
                tabs: tabs(&["/board"], 0),
                frame: None,
            })
            .collect(),
    );
    assert_eq!(parse(&many).len(), MAX_WINDOWS);
}

#[test]
fn a_frame_comes_back_only_on_a_screen() {
    let screens = [
        Screen {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        Screen {
            x: -1440,
            y: 0,
            width: 1440,
            height: 900,
        },
    ];
    assert!(FRAME.on_screen(&screens));
    assert!(Frame { x: -1000, ..FRAME }.on_screen(&screens));
    assert!(
        !Frame { x: 1900, ..FRAME }.on_screen(&screens),
        "its corner off the right edge"
    );
    assert!(!Frame { y: 5000, ..FRAME }.on_screen(&screens));
    assert!(
        !Frame { x: -3000, ..FRAME }.on_screen(&screens),
        "a screen no longer there"
    );
    assert!(!FRAME.on_screen(&[]));
}

#[test]
fn a_frame_comes_back_only_at_a_size_the_app_makes() {
    let file = |width: u32, height: u32| {
        text_of(vec![SavedWindow {
            tabs: tabs(&["/board"], 0),
            frame: Some(Frame {
                width,
                height,
                ..FRAME
            }),
        }])
    };
    let (min, max) = (*FRAME_SIZES.start(), *FRAME_SIZES.end());
    for (width, height) in [(min, min), (max, max), (min, max)] {
        assert!(
            parse(&file(width, height))[0].frame.is_some(),
            "{width}×{height}"
        );
    }
    for (width, height) in [
        (min - 1, 800),
        (800, min - 1),
        (max + 1, 800),
        (800, max + 1),
    ] {
        let windows = parse(&file(width, height));
        assert_eq!(windows.len(), 1, "{width}×{height}");
        assert_eq!(windows[0].frame, None, "{width}×{height}");
    }
}

#[test]
fn windows_without_a_tab_take_no_place_among_those_that_come_back() {
    let bad = (0..5).map(|_| SavedWindow {
        tabs: tabs(&["/api/x"], 0),
        frame: None,
    });
    let good = (0..MAX_WINDOWS).map(|n| SavedWindow {
        tabs: tabs(&[format!("/projects/p{n}").as_str()], 0),
        frame: None,
    });
    let parsed = parse(&text_of(bad.chain(good).collect()));
    assert_eq!(parsed.len(), MAX_WINDOWS);
    assert_eq!(parsed[0].tabs, tabs(&["/projects/p0"], 0));
}

#[test]
fn a_frame_is_on_a_screen_by_its_corners_last_pixels() {
    let screen = [Screen {
        x: 0,
        y: 0,
        width: 1000,
        height: 800,
    }];
    let at = |x: i32, y: i32| Frame { x, y, ..FRAME }.on_screen(&screen);
    assert!(at(0, 0));
    assert!(at(1000 - ON_SCREEN, 800 - ON_SCREEN));
    assert!(!at(1000 - ON_SCREEN + 1, 0));
    assert!(!at(0, 800 - ON_SCREEN + 1));
    assert!(!at(-1, 0), "its corner left of the screen");
    assert!(!at(0, -1), "its corner above the screen");
    assert!(!at(i32::MAX, i32::MAX));
    assert!(!at(i32::MIN, i32::MIN));
}

#[test]
fn a_frame_is_kept_as_the_window_last_had_it() {
    let session = Session::default();
    session.show("main", tabs(&["/"], 0));
    let maximized = Frame {
        maximized: true,
        ..FRAME
    };
    session.framed("main", maximized);
    assert_eq!(session.saved()[0].frame, Some(maximized));
    let restored = Frame { x: 5, ..FRAME };
    session.framed("main", restored);
    assert_eq!(session.saved()[0].frame, Some(restored));
}

#[test]
fn only_windows_whose_page_said_its_tabs_are_kept_each_once() {
    let session = Session::default();
    session.opened("main");
    session.opened("main");
    session.opened("window-1");
    session.framed("window-1", FRAME);
    assert!(session.show("main", tabs(&["/"], 0)));
    assert_eq!(session.saved().len(), 1, "window-1's page said nothing");
    assert!(!session.destroyed("window-9"));
    assert_eq!(session.saved().len(), 1);
    assert!(session.show("window-2", tabs(&["/board"], 0)));
    assert_eq!(session.saved()[1].tabs, tabs(&["/board"], 0));
    assert!(session.show("main", tabs(&["/", "/board"], 1)));
}

#[test]
fn a_window_closed_while_others_are_open_comes_back_with_nothing() {
    let session = Session::default();
    session.opened("main");
    session.opened("window-1");
    session.restore("window-1", tabs(&["/board"], 0));
    session.closing("window-1");
    assert!(session.destroyed("window-1"));
    assert_eq!(session.restored("window-1"), None);
}

#[test]
fn windows_are_kept_in_order_until_closed_and_kept_when_the_app_quits() {
    let session = Session::default();
    session.opened("main");
    session.opened("window-1");
    session.opened("window-2");
    assert!(session.show("main", tabs(&["/"], 0)));
    assert!(
        !session.show("main", tabs(&["/"], 0)),
        "the same tabs again"
    );
    assert!(session.show("window-2", tabs(&["/board"], 0)));
    assert!(session.show("window-1", tabs(&["/projects/abc"], 0)));
    session.framed("window-1", FRAME);
    session.framed(
        "window-1",
        Frame {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            maximized: true,
        },
    );
    let saved = session.saved();
    assert_eq!(
        saved
            .iter()
            .map(|w| w.tabs.addresses[0].as_str())
            .collect::<Vec<_>>(),
        ["/", "/projects/abc", "/board"]
    );
    assert_eq!(
        saved[1].frame,
        Some(Frame {
            maximized: true,
            ..FRAME
        })
    );
    session.closing("window-2");
    assert!(session.destroyed("window-2"));
    assert_eq!(session.saved().len(), 2);
    assert!(!session.destroyed("window-1"));
    assert!(!session.destroyed("main"));
    assert_eq!(session.saved().len(), 2);
}

#[test]
fn the_last_window_closed_is_kept_until_another_opens() {
    let session = Session::default();
    session.opened("main");
    session.opened("window-1");
    session.show("main", tabs(&["/"], 0));
    session.show("window-1", tabs(&["/board", "/projects/abc"], 1));
    session.closing("main");
    assert!(session.destroyed("main"));
    session.closing("window-1");
    assert!(session.destroyed("window-1"));
    assert_eq!(
        session.saved(),
        vec![SavedWindow {
            tabs: tabs(&["/board", "/projects/abc"], 1),
            frame: None,
        }]
    );
    session.opened("window-2");
    session.show("window-2", tabs(&["/"], 0));
    assert_eq!(session.saved().len(), 1);
    assert_eq!(session.saved()[0].tabs, tabs(&["/"], 0));
}

#[test]
fn a_window_comes_back_with_its_tabs_once() {
    let session = Session::default();
    session.restore("main", tabs(&["/board", "/"], 1));
    assert_eq!(session.restored("main"), Some(tabs(&["/board", "/"], 1)));
    assert_eq!(
        session.restored("main"),
        None,
        "the page loaded again by itself starts from its own"
    );
    assert_eq!(session.restored("window-1"), None);
}

#[test]
fn a_reloaded_window_comes_back_with_the_tabs_it_shows_now() {
    let session = Session::default();
    session.show("main", tabs(&["/board", "/projects/p1/list"], 1));
    session.show("window-1", tabs(&["/"], 0));
    assert!(session.reloading("main"));
    assert_eq!(
        session.restored("main"),
        Some(tabs(&["/board", "/projects/p1/list"], 1))
    );
    assert_eq!(session.restored("main"), None, "once");
    assert_eq!(session.restored("window-1"), None, "not reloaded");
    assert!(!session.reloading("window-2"));
    assert_eq!(session.restored("window-2"), None);
    assert_eq!(session.saved().len(), 2);
}

#[test]
fn a_reload_loads_the_apps_page_at_its_root_whatever_the_address() {
    for (at, page) in [
        (
            "tauri://localhost/projects/p1/list?task=ATM-1#x",
            "tauri://localhost/tasks-dashboard.html",
        ),
        (
            "http://tauri.localhost/projects/p1/reviews/CR-7",
            "http://tauri.localhost/tasks-dashboard.html",
        ),
        (
            "tauri://localhost/tasks-dashboard.html",
            "tauri://localhost/tasks-dashboard.html",
        ),
        (
            "http://localhost:5173/board",
            "http://localhost:5173/tasks-dashboard.html",
        ),
    ] {
        let url = tauri::Url::parse(at).expect("an address");
        assert_eq!(page_url(url).as_str(), page, "{at}");
    }
}

#[test]
fn a_file_that_cant_be_written_is_an_error() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(FILE)).expect("a folder in the file's place");
    let session = Session::default();
    session.show("main", tabs(&["/board"], 0));
    session.keep_in(dir.path().join(FILE));
    assert!(session.write().is_err());
    dir.with_file("blocked", "a file");
    session.keep_in(dir.path().join("blocked").join(FILE));
    assert!(session.write().is_err());
}

#[test]
fn the_file_is_written_where_the_app_keeps_it() {
    let dir = TestDir::new();
    let folder = dir.path().join("data");
    let session = Session::default();
    session.show("main", tabs(&["/board"], 0));
    session.write().expect("nowhere yet: nothing written");
    assert!(!folder.exists());
    session.keep_in(folder.join(FILE));
    session.write().expect("written");
    let text = std::fs::read_to_string(folder.join(FILE)).expect("the file");
    assert_eq!(parse(&text), session.saved());
    assert_eq!(
        std::fs::read_dir(&folder).expect("the folder").count(),
        1,
        "no partial file is left"
    );
}

#[test]
fn writes_at_once_each_succeed_and_leave_the_file_whole() {
    let dir = TestDir::new();
    let session = Session::default();
    session.keep_in(dir.path().join(FILE));
    std::thread::scope(|scope| {
        for n in 0..8 {
            let session = &session;
            scope.spawn(move || {
                for _ in 0..10 {
                    session.show(&format!("w{n}"), tabs(&["/board"], 0));
                    session.write().expect("written");
                }
            });
        }
    });
    let text = std::fs::read_to_string(dir.path().join(FILE)).expect("the file");
    assert_eq!(parse(&text), session.saved());
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("the folder").count(),
        1
    );
}
