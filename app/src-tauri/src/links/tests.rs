use super::*;

#[test]
fn a_link_is_one_of_the_dashboards_addresses_and_nothing_else() {
    for (link, address) in [
        (
            "atm://projects/abc/list?task=T-1",
            "/projects/abc/list?task=T-1",
        ),
        // A task by its key, an earlier prefix's key or its UUID (ADR-007 §5, T-546)
        (
            "atm://projects/3f2a9c1e/kanban?task=ATM-527",
            "/projects/3f2a9c1e/kanban?task=ATM-527",
        ),
        (
            "atm://projects/abc?task=TskMan-12",
            "/projects/abc?task=TskMan-12",
        ),
        (
            "atm://projects/abc?task=0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
            "/projects/abc?task=0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
        ),
        ("atm://projects/abc/", "/projects/abc"),
        (
            "atm://w/work/projects/abc?doc=docs/x.md:L3",
            "/w/work/projects/abc?doc=docs/x.md:L3",
        ),
        ("atm://board", "/board"),
        ("atm://", "/"),
        (
            "atm://projects/a%20b?sprint=Library,%20gallery&sprint=backlog",
            "/projects/a%20b?sprint=Library,%20gallery&sprint=backlog",
        ),
    ] {
        assert_eq!(link_address(link).as_deref(), Some(address), "{link}");
    }
    for link in [
        "https://projects/abc",
        "atmx://projects/abc",
        "atm:projects/abc",
        "atm://api/v2/workspaces",
        "atm://p/abc/claims.json",
        "atm://projects/../api/projects",
        "atm://projects/./abc",
        "atm://projects//abc",
        "atm://projects/abc#x",
        "atm://projects/abc?q=<script>",
        "atm://projects/a b",
        "atm://projects/abc\\..",
    ] {
        assert_eq!(link_address(link), None, "{link}");
    }
    assert_eq!(
        link_address(&format!("atm://projects/{}", "a".repeat(MAX_LINK))),
        None
    );
}

/// A remote project's pages (ATM-1040): `<id>@<machine>` as the project's segment, the machine's ID as atm takes one;
/// an `@` anywhere else in the path, or a segment that isn't the form, is refused
#[test]
fn a_remote_projects_page_opens_and_an_at_sign_elsewhere_does_not() {
    for (link, address) in [
        (
            "atm://projects/1f3a9c2e@build-box/kanban",
            "/projects/1f3a9c2e@build-box/kanban",
        ),
        ("atm://projects/atm@box", "/projects/atm@box"),
        (
            "atm://w/work/projects/atm@box/tasks/ATM-7?doc=docs/x.md",
            "/w/work/projects/atm@box/tasks/ATM-7?doc=docs/x.md",
        ),
        ("atm://projects/atm%40box", "/projects/atm%40box"),
    ] {
        assert_eq!(link_address(link).as_deref(), Some(address), "{link}");
    }
    for link in [
        "atm://projects/@box",
        "atm://projects/atm@",
        "atm://projects/atm@-box",
        "atm://projects/atm@box@other",
        "atm://projects/atm@b_x",
        &format!("atm://projects/atm@{}", "m".repeat(33)),
        "atm://projects/atm@box/kan@ban",
        "atm://w/wo@rk/projects/atm",
        "atm://w/work/atm@box",
        "atm://board@box",
    ] {
        assert_eq!(link_address(link), None, "{link}");
    }
}

/// Every one of the dashboard's pages opens, with or without a query; an empty query is none
#[test]
fn each_of_the_dashboards_pages_opens() {
    for page in PAGES {
        assert_eq!(
            link_address(&format!("atm://{page}")),
            Some(format!("/{page}")),
            "{page}"
        );
    }
    assert_eq!(link_address("atm://board?").as_deref(), Some("/board"));
    assert_eq!(
        link_address("atm://?task=T-1").as_deref(),
        Some("/?task=T-1")
    );
    assert_eq!(
        link_address("atm://progress?sprint=S+1&release=0.41.0").as_deref(),
        Some("/progress?sprint=S+1&release=0.41.0")
    );
    // All projects' Timeline at a window (ATM-818)
    assert_eq!(
        link_address("atm://timeline?from=2026-11-01&to=2026-11-30").as_deref(),
        Some("/timeline?from=2026-11-01&to=2026-11-30")
    );
    // The Workspaces screen (ATM-844), on a workspace, adding to it, or a new one
    assert_eq!(
        link_address("atm://workspaces?w=work&add").as_deref(),
        Some("/workspaces?w=work&add")
    );
    assert_eq!(
        link_address("atm://workspaces?draft").as_deref(),
        Some("/workspaces?draft")
    );
    // A review's sub-tab and a comment in view (ATM-697), the Reviews list's filter
    assert_eq!(
        link_address("atm://projects/abc/reviews/CR-7/diffs?file=docs/x.md&comment=c12").as_deref(),
        Some("/projects/abc/reviews/CR-7/diffs?file=docs/x.md&comment=c12")
    );
    assert_eq!(
        link_address("atm://projects/abc/reviews?status=waiting&q=tabs").as_deref(),
        Some("/projects/abc/reviews?status=waiting&q=tabs")
    );
}

/// A query holds only what an address does: no quotes, spaces, angle brackets or another `?`
#[test]
fn a_query_with_other_characters_is_refused() {
    for link in [
        "atm://board?q=\"x\"",
        "atm://board?q=a b",
        "atm://board?q=<",
        "atm://board?a=1?b=2",
        "atm://board?q='x'",
        "atm://board?q=;",
    ] {
        assert_eq!(link_address(link), None, "{link}");
    }
    // A path doesn't take the query's punctuation
    for link in [
        "atm://projects/a=b",
        "atm://projects/a&b",
        "atm://projects/a:b",
    ] {
        assert_eq!(link_address(link), None, "{link}");
    }
}

/// The longest link the app opens is `MAX_LINK` long; one character more is refused
#[test]
fn a_link_at_the_limit_opens_and_one_past_it_does_not() {
    let at = format!(
        "atm://board?q={}",
        "a".repeat(MAX_LINK - "atm://board?q=".len())
    );
    assert_eq!(at.len(), MAX_LINK);
    assert!(link_address(&at).is_some());
    assert_eq!(link_address(&format!("{at}a")), None);
}

/// A channel that hands what it is sent to the returned receiver.
fn recorded() -> (
    Channel<String>,
    std::sync::mpsc::Receiver<tauri::ipc::InvokeResponseBody>,
) {
    let (sent, received) = std::sync::mpsc::channel();
    let channel = Channel::new(move |body| {
        let _ = sent.send(body);
        Ok(())
    });
    (channel, received)
}

fn text(body: tauri::ipc::InvokeResponseBody) -> String {
    let tauri::ipc::InvokeResponseBody::Json(text) = body else {
        panic!("a JSON message");
    };
    text
}

#[test]
fn a_link_before_the_page_subscribes_waits_for_it_and_one_after_goes_to_its_channel() {
    let links = Links::default();
    assert!(!links.open("main", "https://example.com"));
    assert!(links.open("main", "atm://projects/abc"));
    assert!(links.open("main", "atm://projects/def/list"));
    let (channel, received) = recorded();
    // The latest link is the one the app opens at
    assert_eq!(
        links.subscribe("main", channel).as_deref(),
        Some("/projects/def/list")
    );
    assert!(links.open("main", "atm://board"));
    assert_eq!(text(received.recv().expect("a link")), "\"/board\"");
}

/// T-511: each window's page gets its own addresses, and a closed window none
#[test]
fn each_window_gets_its_own_links() {
    let links = Links::default();
    let (main, to_main) = recorded();
    assert_eq!(links.subscribe("main", main), None);
    // A new window's first page waits for its page to subscribe
    links.send("window-1", "/projects/abc".into());
    let (other, to_other) = recorded();
    assert_eq!(
        links.subscribe("window-1", other).as_deref(),
        Some("/projects/abc")
    );
    assert!(links.open("window-1", "atm://board"));
    assert_eq!(text(to_other.recv().expect("a link")), "\"/board\"");
    assert!(
        to_main.try_recv().is_err(),
        "main got another window's link"
    );
    links.forget("window-1");
    links.send("window-1", "/projects/def".into());
    assert!(to_other.try_recv().is_err(), "a closed window got a link");
}

/// A page whose channel fails (it went away) doesn't lose the address: it waits for the page's next subscription
#[test]
fn an_address_its_channel_refuses_waits_for_the_next_subscription() {
    let links = Links::default();
    let broken = Channel::new(|_| Err(tauri::Error::WindowNotFound));
    assert_eq!(links.subscribe("main", broken), None);
    assert!(links.open("main", "atm://board"));
    let (channel, received) = recorded();
    assert_eq!(links.subscribe("main", channel).as_deref(), Some("/board"));
    assert!(received.try_recv().is_err(), "sent once, as the answer");
    // Answered once: the next subscription has nothing waiting
    assert_eq!(links.subscribe("main", recorded().0), None);
}

/// A page that subscribes again (a reload) gets the later addresses on its new channel, not the old one
#[test]
fn a_new_subscription_replaces_the_windows_channel() {
    let links = Links::default();
    let (old, to_old) = recorded();
    let (new, to_new) = recorded();
    links.subscribe("main", old);
    links.subscribe("main", new);
    assert!(links.open("main", "atm://board"));
    assert_eq!(text(to_new.recv().expect("a link")), "\"/board\"");
    assert!(to_old.try_recv().is_err());
}

/// ATM-677, audit A8: a link sent while the page reloads (after its load started, before the new page subscribed)
/// waits for the new page, never reaching the old page's channel; one waiting already stays
#[test]
fn a_link_sent_while_the_page_reloads_waits_for_the_new_page() {
    let links = Links::default();
    let (old, to_old) = recorded();
    links.subscribe("main", old);
    links.page_started("main");
    assert!(links.open("main", "atm://board"));
    assert!(to_old.try_recv().is_err(), "the page that is gone got it");
    let (new, _) = recorded();
    assert_eq!(links.subscribe("main", new).as_deref(), Some("/board"));
    // Waiting before the page started: kept for it
    links.send("window-1", "/projects/abc".into());
    links.page_started("window-1");
    assert_eq!(
        links.subscribe("window-1", recorded().0).as_deref(),
        Some("/projects/abc")
    );
}

/// A link the app doesn't open changes nothing: the address waiting stays
#[test]
fn a_refused_link_leaves_the_waiting_address() {
    let links = Links::default();
    assert!(links.open("main", "atm://projects/abc"));
    assert!(!links.open("main", "atm://api/v2/workspaces"));
    assert_eq!(
        links.subscribe("main", recorded().0).as_deref(),
        Some("/projects/abc")
    );
    // Forgetting a window drops what waits for it too
    links.send("window-1", "/board".into());
    links.forget("window-1");
    assert_eq!(links.subscribe("window-1", recorded().0), None);
}
