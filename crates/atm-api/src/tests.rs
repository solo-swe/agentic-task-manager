//! The server's own unit tests (ATM-926): its facts, every request as it takes it (the Host, the methods, the page,
//! whoami, reads from another site, a change's checks), and its record. On an atm of memory parts; the ports it binds
//! and the signals it waits for are the CLI suite's (`atm service`).

use std::sync::Arc;

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use serde_json::{Value, json};

use super::*;

const PORT: u16 = 7781;
const HOST: &str = "localhost:7781";

fn facts() -> ServerFacts {
    ServerFacts::of(&MemoryRuntime::default().runtime(), PORT)
}

/// What a response is: its status, headers and body
struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    }
}

/// `request` taken by a server of `facts`, as axum hands it over
fn take(facts: &Arc<ServerFacts>, request: Request) -> Answer {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let response = serve_request(State(Arc::clone(facts)), request).await;
        let status = response.status();
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the body")
            .to_vec();
        Answer {
            status,
            headers,
            body,
        }
    })
}

/// A request of `method` for `path`, to this server's Host unless `headers` name another, with `headers` and `body`
fn request(method: Method, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
    let mut builder = Request::builder().method(method).uri(path);
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("host")) {
        builder = builder.header(header::HOST, HOST);
    }
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    builder
        .body(Body::from(body.to_owned()))
        .expect("a request")
}

fn get(path: &str, headers: &[(&str, &str)]) -> Request {
    request(Method::GET, path, headers, "")
}

#[test]
fn a_servers_facts_are_its_page_its_state_folder_and_a_session_of_its_own() {
    let dir = TestDir::new();
    let runtime = MemoryRuntime::default()
        .with_state_dir(dir.path())
        .runtime();
    let facts = ServerFacts::of(&runtime, PORT);
    let (version, build) = page_tags(PAGE);
    assert_eq!(
        facts.identity,
        ServerIdentity {
            pid: std::process::id(),
            port: PORT,
            version: Some(version),
            build: Some(build),
            home: Some(home_id(runtime.config().state_dir())),
            folder: None,
        }
    );
    assert_eq!(facts.hashes, script_hashes(PAGE));
    assert_eq!(facts.page, with_session(PAGE, &facts.session));
    // 64 hex digits, another each start
    assert_eq!(facts.session.len(), 64);
    assert!(facts.session.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(ServerFacts::of(&runtime, PORT).session, facts.session);
}

#[test]
fn the_session_token_goes_right_after_the_pages_head() {
    assert_eq!(
        with_session(b"<html><head><title>x</title>", "t0k"),
        br#"<html><head><meta name="atm-session" content="t0k"><title>x</title>"#
    );
    // No head: the page as it is
    assert_eq!(with_session(b"<p>x</p>", "t0k"), b"<p>x</p>");
}

#[test]
fn tokens_are_the_same_only_byte_for_byte() {
    for (a, b, same) in [
        ("abc", "abc", true),
        ("", "", true),
        ("abc", "abd", false),
        ("abc", "ab", false),
        ("abc", "", false),
    ] {
        assert_eq!(same_token(a, b), same, "{a} {b}");
    }
}

#[test]
fn only_post_patch_put_and_delete_change_something() {
    for (method, changes) in [
        (Method::GET, false),
        (Method::HEAD, false),
        (Method::OPTIONS, false),
        (Method::POST, true),
        (Method::PATCH, true),
        (Method::PUT, true),
        (Method::DELETE, true),
    ] {
        assert_eq!(changes_something(&method), changes, "{method}");
    }
}

/// ATM-671: another site's page, as the browser says (`Sec-Fetch-Site`) or by its `Origin`; this machine's at any
/// port, and a client that says neither, isn't
#[test]
fn a_request_from_another_site_is_told_by_its_headers() {
    for (headers, other) in [
        (vec![], false),
        (vec![("sec-fetch-site", "cross-site")], true),
        (vec![("sec-fetch-site", "Cross-Site")], true),
        (vec![("sec-fetch-site", "same-origin")], false),
        (vec![("origin", "http://localhost:5173")], false),
        (vec![("origin", "http://127.0.0.1")], false),
        (vec![("origin", "https://example.com")], true),
        (vec![("origin", "http://localhost.example.com")], true),
        (vec![("origin", "null")], true),
    ] {
        let mut map = HeaderMap::new();
        for (name, value) in &headers {
            map.insert(*name, HeaderValue::from_static(value));
        }
        assert_eq!(from_another_site(&map), other, "{headers:?}");
    }
}

/// DNS rebinding: only this machine's names are this server, on any port (an SSH tunnel's local end, ATM-1030)
#[test]
fn only_this_machines_names_are_served_on_any_port() {
    let facts = Arc::new(facts());
    for (host, served) in [
        (HOST, true),
        ("127.0.0.1:7781", true),
        ("[::1]:7781", true),
        // A tunnel's local end: another port than the server's
        ("localhost:9000", true),
        ("127.0.0.1:1", true),
        ("[::1]:65535", true),
        // The browser leaves out port 80
        ("localhost", true),
        ("[::1]", true),
        // Another name pointed at this machine, or no name
        ("evil.example:7781", false),
        ("localhost.evil.example:7781", false),
        ("127.0.0.2:7781", false),
        ("::1:7781", false),
        ("", false),
        // Not a port
        ("localhost:", false),
        ("localhost:0", false),
        ("localhost:65536", false),
        ("localhost:123456", false),
        ("localhost:+80", false),
        ("localhost:80:80", false),
        ("LOCALHOST:7781", false),
    ] {
        let answer = take(&facts, get(WHOAMI, &[("host", host)]));
        assert_eq!(answer.status == StatusCode::OK, served, "{host}");
        if !served {
            assert_eq!(answer.status, StatusCode::FORBIDDEN);
            assert_eq!(answer.json(), json!({"error": "unexpected Host header"}));
        }
    }
}

/// Reads only, but for the changes on reviews, tasks and the workspaces; no preflight is ever answered; the inbox's own
/// routes are gone (ATM-1182)
#[test]
fn only_reads_are_taken_but_on_what_may_change() {
    let facts = Arc::new(facts());
    for (method, path) in [
        (Method::OPTIONS, "/api/v2/workspaces"),
        (Method::POST, WHOAMI),
        (Method::DELETE, "/"),
        (Method::PUT, "/api/v2/workspaces/default/projects/p1/stats"),
        (Method::POST, "/api/v2/workspaces/default/projects/p1/inbox"),
    ] {
        let answer = take(&facts, request(method.clone(), path, &[], "{}"));
        assert_eq!(
            answer.status,
            StatusCode::METHOD_NOT_ALLOWED,
            "{method} {path}"
        );
    }
}

/// The page with its session token and the policy of its own origin, opened from anywhere; whoami and the page's
/// version check say this server's facts
#[test]
fn the_page_whoami_and_the_version_are_this_servers() {
    let facts = Arc::new(facts());
    let page = take(&facts, get("/", &[("sec-fetch-site", "cross-site")]));
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.header("content-type"), "text/html; charset=utf-8");
    assert_eq!(page.body, facts.page);
    assert_eq!(
        page.header("content-security-policy"),
        page_csp(&facts.hashes, &format!("http://{HOST}"))
    );
    assert_eq!(page.header("x-content-type-options"), "nosniff");
    let whoami = take(&facts, get(WHOAMI, &[]));
    assert_eq!(
        whoami.json(),
        json!({"atm": true, "pid": std::process::id(), "port": PORT, "version": facts.identity.version,
            "build": facts.identity.build, "home": facts.identity.home,
            "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
            "api": atm_common::API_VERSION.to_string()})
    );
    assert_eq!(
        take(&facts, get(APP_VERSION, &[])).json(),
        json!({"version": facts.identity.version})
    );
}

/// ATM-671: a read from another site's page is refused; its assets aren't (an unknown one is simply not there), and
/// the read API answers this machine's page
#[test]
fn a_read_from_another_site_is_refused_but_the_assets() {
    let facts = Arc::new(facts());
    let elsewhere = [("origin", "https://example.com")];
    let refused = take(&facts, get("/api/v2/workspaces", &elsewhere));
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(
        refused.json(),
        json!({"error": "a read comes from atm's own page"})
    );
    assert_eq!(
        take(&facts, get("/assets/none.js", &elsewhere)).status,
        StatusCode::NOT_FOUND
    );
    let read = take(
        &facts,
        get("/api/v2/workspaces", &[("origin", "http://localhost:5173")]),
    );
    assert_eq!(read.status, StatusCode::OK);
    assert_eq!(read.json()["workspaces"][0]["id"], json!("default"));
}

/// docs/code-review-design.md §3.12: a change comes from this server's page, with its token, as JSON, of at most a
/// megabyte; each refused before its route runs, and one that passes reaches its route
#[test]
fn a_change_is_checked_before_its_route_runs() {
    let facts = Arc::new(facts());
    let own = format!("http://{HOST}");
    let token = facts.session.clone();
    let path = "/api/v2/workspaces/nope";
    let change = |headers: &[(&str, &str)], body: &str| {
        take(&facts, request(Method::DELETE, path, headers, body))
    };
    let all = |origin: &str, token: &str, kind: &str| {
        vec![
            ("origin", origin.to_owned()),
            (SESSION_HEADER, token.to_owned()),
            ("content-type", kind.to_owned()),
        ]
    };
    let refused = |headers: Vec<(&str, String)>, body: &str| {
        let headers: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let answer = change(&headers, body);
        (answer.status, answer.json()["error"].clone())
    };
    let forbidden = |why: &str| (StatusCode::FORBIDDEN, json!(why));
    let from_page = "a change comes from atm's own page";
    // Its origin: none, another site's, this machine's at another port, or not the Host it was sent to
    assert_eq!(refused(Vec::new(), "{}"), forbidden(from_page));
    for origin in [
        "https://example.com",
        "http://localhost:5173",
        "http://127.0.0.1:7781",
    ] {
        assert_eq!(
            refused(all(origin, &token, "application/json"), "{}"),
            forbidden(from_page),
            "{origin}"
        );
    }
    // Its token: none, or not this server's
    let no_token = vec![
        ("origin", own.clone()),
        ("content-type", "application/json".to_owned()),
    ];
    let not_ours = "no session token, or not this server's";
    assert_eq!(refused(no_token, "{}"), forbidden(not_ours));
    assert_eq!(
        refused(all(&own, "0".repeat(64).as_str(), "application/json"), "{}"),
        forbidden(not_ours)
    );
    // Its body: not said to be JSON, not JSON, or too large
    assert_eq!(
        refused(all(&own, &token, "text/plain"), "{}"),
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!("the body is JSON")
        )
    );
    assert_eq!(
        refused(all(&own, &token, "application/json"), "{"),
        (StatusCode::BAD_REQUEST, json!("the body isn't JSON"))
    );
    let large = format!("\"{}\"", "x".repeat(MAX_CHANGE_BYTES));
    assert_eq!(
        refused(all(&own, &token, "application/json"), &large),
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            json!("the body is too large")
        )
    );
    // All there (JSON with its charset): the route's answer
    assert_eq!(
        refused(all(&own, &token, "Application/JSON; charset=utf-8"), "{}"),
        (StatusCode::NOT_FOUND, json!("unknown workspace"))
    );
}

/// ATM-1030: through an SSH tunnel's local end (another port than the server's), a change from the page as the
/// browser reached it is taken; one whose Origin is another port's page, or this server's own port, is not
#[test]
fn a_change_through_a_tunnels_port_comes_from_the_page_on_that_port() {
    let facts = Arc::new(facts());
    let token = facts.session.clone();
    let through = |origin: &str| {
        let headers = [
            ("host", "localhost:9000"),
            ("origin", origin),
            (SESSION_HEADER, token.as_str()),
            ("content-type", "application/json"),
        ];
        let answer = take(
            &facts,
            request(Method::DELETE, "/api/v2/workspaces/nope", &headers, "{}"),
        );
        (answer.status, answer.json()["error"].clone())
    };
    assert_eq!(
        through("http://localhost:9000"),
        (StatusCode::NOT_FOUND, json!("unknown workspace"))
    );
    for origin in [
        "http://localhost:5173",
        "http://localhost:7781",
        "http://127.0.0.1:9000",
    ] {
        assert_eq!(
            through(origin),
            (
                StatusCode::FORBIDDEN,
                json!("a change comes from atm's own page")
            ),
            "{origin}"
        );
    }
}

/// ATM-1030: a page reached through a tunnel's port gets a policy naming that port, so its own requests are allowed
#[test]
fn the_page_through_a_tunnels_port_names_that_port_in_its_policy() {
    let facts = Arc::new(facts());
    let answer = take(&facts, get("/", &[("host", "localhost:9000")]));
    assert_eq!(answer.status, StatusCode::OK);
    assert!(
        answer
            .header("content-security-policy")
            .contains("http://localhost:9000"),
        "{}",
        answer.header("content-security-policy")
    );
}

/// A change that passes its checks reaches the tasks' routes, the reviews' or the workspaces', by its path
#[test]
fn a_change_reaches_the_routes_its_path_names() {
    let facts = Arc::new(facts());
    let own = format!("http://{HOST}");
    let headers = [
        ("origin", own.as_str()),
        (SESSION_HEADER, facts.session.as_str()),
        ("content-type", "application/json"),
    ];
    let project = "/api/v2/workspaces/default/projects/p1";
    // A method neither route has for the collection: each route's own refusal
    for path in [format!("{project}/tasks"), format!("{project}/reviews")] {
        let answer = take(&facts, request(Method::DELETE, &path, &headers, "{}"));
        assert_eq!(
            (answer.status, answer.json()["error"].clone()),
            (
                StatusCode::METHOD_NOT_ALLOWED,
                json!("not with this method")
            ),
            "{path}"
        );
    }
}

/// ATM-903: the customization is read with a GET and changed with a checked PUT, whose `If-Match` reaches its route;
/// any other change of it, or one without the checks, is refused
#[test]
fn the_customization_is_read_and_a_checked_put_names_the_revision_it_was_made_from() {
    let facts = Arc::new(facts());
    let own = format!("http://{HOST}");
    let read = take(&facts, get(routes::CUSTOMIZATION_PATH, &[]));
    assert_eq!(read.status, StatusCode::OK);
    let tag = read.header("etag").to_string();
    let mut chosen = read.json()["customization"].clone();
    chosen["timeline_strip"] = json!(true);
    // The cards' labels, as color (ATM-905)
    chosen["card_chips"][2] = json!({"chip": "labels", "shown": true, "look": "color"});
    let body = chosen.to_string();
    let put = |if_match: &str| {
        let headers = [
            ("origin", own.as_str()),
            (SESSION_HEADER, facts.session.as_str()),
            ("content-type", "application/json"),
            ("if-match", if_match),
        ];
        take(
            &facts,
            request(Method::PUT, routes::CUSTOMIZATION_PATH, &headers, &body),
        )
    };
    let kept = put(&tag);
    assert_eq!(kept.status, StatusCode::OK);
    assert_eq!(kept.json()["customization"]["timeline_strip"], json!(true));
    assert_eq!(
        kept.json()["customization"]["card_chips"][2],
        json!({"chip": "labels", "shown": true, "look": "color"})
    );
    // The same tag again: another window changed it since
    assert_eq!(put(&tag).status, StatusCode::CONFLICT);
    // Unchecked: refused before its route
    let unchecked = take(
        &facts,
        request(Method::PUT, routes::CUSTOMIZATION_PATH, &[], &body),
    );
    assert_eq!(unchecked.status, StatusCode::FORBIDDEN);
    let preflight = take(
        &facts,
        request(Method::OPTIONS, routes::CUSTOMIZATION_PATH, &[], ""),
    );
    assert_eq!(preflight.status, StatusCode::METHOD_NOT_ALLOWED);
}

/// ATM-672: a header the response builder refuses is a bare 500 with the security headers, never a 200 without them
#[test]
fn a_header_that_cant_be_sent_is_a_bare_500_with_the_security_headers() {
    let response = send(
        StatusCode::OK,
        b"x".to_vec(),
        "text/plain",
        None,
        &[("x-bad", "a\nb")],
    );
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let headers = response.headers();
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(headers["cross-origin-resource-policy"], "same-origin");
    assert!(headers.get("content-type").is_none());
}

/// ATM-897: the registry proxy's path is answered by it, on a thread of its own; one that names no pack asks no
/// registry
#[test]
fn the_registry_proxys_path_is_answered_by_it() {
    let facts = Arc::new(facts());
    let path = format!(
        "/assets/compmd/{}/compmd/registry/-/tarball",
        assets::COMPMD_VERSION
    );
    let answer = take(&facts, get(&path, &[]));
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(answer.header("x-content-type-options"), "nosniff");
}

/// A port is ours on both addresses; not free when `[::1]` on it is another's; ours on `127.0.0.1` alone without IPv6
#[test]
fn a_port_is_listened_on_with_ipv6_where_there_is_one() {
    use std::io::{Error, ErrorKind};
    assert_eq!(with_ipv6(4, Ok(6)), Some((4, Some(6))));
    assert_eq!(
        with_ipv6(4, Err::<u8, _>(Error::from(ErrorKind::AddrInUse))),
        None
    );
    for no_ipv6 in [
        ErrorKind::AddrNotAvailable,
        ErrorKind::Unsupported,
        ErrorKind::Other,
    ] {
        assert_eq!(
            with_ipv6(4, Err::<u8, _>(Error::from(no_ipv6))),
            Some((4, None))
        );
    }
}

/// What no free port says, and the program serving, as the record names it: this one, as atm shows a path
#[test]
fn no_free_port_names_the_ports_tried_and_the_program_is_this_one() {
    assert_eq!(no_free_port(7777), "no free port in 7777-7876");
    assert_eq!(no_free_port(u16::MAX - 1), "no free port in 65534-65535");
    assert_eq!(program_serving(), std::env::current_exe().unwrap().shown());
}

/// The record says this process, its port, the page's tags, the program and the state folder (how it is kept, and
/// forgotten only by the process it names, is atm-db's `ServerRecordStore`)
#[test]
fn the_record_says_this_process_its_page_its_program_and_when_it_started() {
    let facts = facts();
    let record = facts.record("/opt/atm/bin/atm", MemoryRuntime::NOW);
    assert_eq!(
        serde_json::to_value(&record).expect("JSON"),
        json!({"pid": std::process::id(), "port": PORT, "version": facts.identity.version,
            "build": facts.identity.build, "home": facts.identity.home, "plugin_root": "/opt/atm/bin/atm",
            "started_at": "2026-05-01T08:00:30Z"})
    );
}
