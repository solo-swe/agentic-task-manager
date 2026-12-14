//! The socket's rules and its handler (ATM-1033): where the socket is and for which server, what a server does about
//! a file in its place, and each call taken to the router as from the server's own page, on an atm of memory parts.
//! Opening the socket and a call over corridor are `integration_tests`'.

use std::path::Path;
use std::sync::Arc;

use atm_common::FakeEnvironment;
use atm_common::home::state_dir_in;
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{
    Call, HttpBody, HttpHeader, HttpHeaders, HttpMethod, MAX_BODY, Reply, RequestPath,
};
use axum::http::{HeaderValue, StatusCode};
use serde_json::{Value, json};

use super::*;
use crate::routes;

const PORT: u16 = 7781;

fn link() -> CorridorLink {
    CorridorLink::new(Arc::new(ServerFacts::of(
        &MemoryRuntime::default().runtime(),
        PORT,
    )))
}

/// What a call's answer is: its status, headers and body as JSON
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

fn block_on<T>(work: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime")
        .block_on(work)
}

fn call(method: HttpMethod, path: &str, headers: &[(&str, &str)], body: &str) -> Call {
    let headers = headers
        .iter()
        .map(|(n, v)| HttpHeader::new(*n, *v).unwrap())
        .collect();
    Call::Http {
        method,
        path: RequestPath::new(path).unwrap(),
        headers: HttpHeaders::new(headers).unwrap(),
        body: HttpBody::new(body.as_bytes().to_vec()).unwrap(),
    }
}

fn answer(link: &CorridorLink, call: Call) -> Answer {
    let Reply::Http {
        status,
        headers,
        body,
    } = block_on(link.answer(call)).expect("an answer");
    Answer {
        status: status.code(),
        headers: Vec::from(headers).into_iter().map(Into::into).collect(),
        body: body.into_bytes(),
    }
}

fn customization() -> &'static str {
    routes::CUSTOMIZATION_PATH.trim_start_matches('/')
}

#[test]
fn the_socket_is_in_the_home_folder_for_the_platforms_state_folder_only() {
    assert_eq!(
        socket_path(Path::new("/home/ana")),
        Path::new("/home/ana/.local/share/atm/corridor.sock")
    );
    let env = FakeEnvironment::of(&[("HOME", "/home/ana")]);
    let platform = state_dir_in(&env);
    assert_eq!(
        served_socket(&platform, &env),
        Some(socket_path(Path::new("/home/ana")))
    );
    assert_eq!(served_socket(Path::new("/tmp/test-state"), &env), None);
    let moved = FakeEnvironment::of(&[("HOME", "/home/ana"), ("ATM_STATE_DIR", "/tmp/test-state")]);
    assert_eq!(served_socket(&platform, &moved), None, "a test's server");
    let homeless = FakeEnvironment::default();
    assert_eq!(served_socket(&state_dir_in(&homeless), &homeless), None);
}

/// The server of the platform's state folder opens its socket there with a handler of its own; one elsewhere opens
/// none, and one that can't open it serves on without it
#[test]
fn the_platforms_server_opens_its_socket_and_serves_on_without_one_it_cant_open() {
    let env = FakeEnvironment::of(&[("HOME", "/home/ana")]);
    let platform = MemoryRuntime::default()
        .in_state_folder(&state_dir_in(&env))
        .in_environment(env)
        .runtime();
    let served = Arc::new(ServerFacts::of(&platform, PORT));
    let opened = open_beside(&platform, &served, |path, link| {
        Ok((path.to_path_buf(), Arc::ptr_eq(&link.served, &served)))
    });
    assert_eq!(
        opened,
        Some((socket_path(Path::new("/home/ana")), true)),
        "at its path, its handler the server's"
    );
    let failed: Option<()> = open_beside(&platform, &served, |_, _| {
        Err(std::io::Error::other("another process answers on it"))
    });
    assert_eq!(failed, None);
    let elsewhere = MemoryRuntime::default().runtime();
    let none: Option<()> = open_beside(&elsewhere, &served, |_, _| panic!("never opened"));
    assert_eq!(none, None);
}

#[test]
fn what_is_in_the_sockets_place_is_told_and_only_a_socket_asked_whether_it_answers() {
    let never = || -> bool { panic!("only a socket is asked") };
    assert_eq!(SocketFile::of(None, never), SocketFile::Missing);
    assert_eq!(SocketFile::of(Some(false), never), SocketFile::Other);
    assert_eq!(SocketFile::of(Some(true), || true), SocketFile::Answering);
    assert_eq!(SocketFile::of(Some(true), || false), SocketFile::Silent);
}

#[test]
fn a_stale_socket_is_replaced_and_anything_else_in_its_place_left_alone() {
    let cases = [
        (SocketFile::Missing, SocketPlan::Bind),
        (SocketFile::Silent, SocketPlan::ReplaceStale),
        (
            SocketFile::Answering,
            SocketPlan::Leave("another process answers on it"),
        ),
        (
            SocketFile::Other,
            SocketPlan::Leave("a file that isn't a socket is in its place"),
        ),
    ];
    for (found, plan) in cases {
        assert_eq!(SocketPlan::for_file(found), plan, "{found:?}");
    }
}

/// A read reaches its route with its method and path, and comes back with the route's status, headers and body; one
/// with the `ETag` it had gets 304
#[test]
fn a_read_reaches_its_route_and_an_unchanged_one_gets_304() {
    let link = link();
    let read = answer(&link, call(HttpMethod::Get, customization(), &[], ""));
    assert_eq!(read.status, 200);
    assert!(
        read.json()["customization"].is_object(),
        "{:?}",
        read.json()
    );
    assert_eq!(read.header("content-type"), Some("application/json"));
    assert_eq!(read.header("cache-control"), Some("no-store"));
    let tag = read.header("etag").expect("an ETag").to_owned();
    let again = answer(
        &link,
        call(
            HttpMethod::Get,
            customization(),
            &[("If-None-Match", &tag)],
            "",
        ),
    );
    assert_eq!((again.status, again.body.len()), (304, 0));
    let head = answer(&link, call(HttpMethod::Head, "__atm/whoami", &[], ""));
    assert_eq!(head.status, 200);
    let unknown = answer(
        &link,
        call(HttpMethod::Get, "api/v2/workspaces/nope/projects", &[], ""),
    );
    assert_eq!(unknown.status, 404);
}

/// A change is made as from the server's own page, its body and `If-Match` reaching the route; the caller's own
/// Origin, Host, token or `Sec-Fetch-Site` are replaced, never trusted
#[test]
fn a_change_is_made_as_from_the_servers_own_page_whatever_the_caller_says_it_is() {
    let link = link();
    let read = answer(&link, call(HttpMethod::Get, customization(), &[], ""));
    let tag = read.header("etag").unwrap().to_owned();
    let mut chosen = read.json()["customization"].clone();
    chosen["timeline_strip"] = json!(true);
    let body = chosen.to_string();
    let forged = [
        ("Content-Type", "application/json"),
        ("If-Match", tag.as_str()),
        ("Origin", "https://example.com"),
        ("Host", "example.com"),
        ("X-Atm-Session", "0000"),
        ("Sec-Fetch-Site", "cross-site"),
        ("Content-Length", "1"),
    ];
    let kept = answer(
        &link,
        call(HttpMethod::Put, customization(), &forged, &body),
    );
    assert_eq!(kept.status, 200, "{:?}", kept.json());
    assert_eq!(kept.json()["customization"]["timeline_strip"], json!(true));
    // The same revision again: the route's own conflict
    let stale = [
        ("Content-Type", "application/json"),
        ("If-Match", tag.as_str()),
    ];
    let conflict = answer(&link, call(HttpMethod::Put, customization(), &stale, &body));
    assert_eq!(conflict.status, 409);
}

/// A change the router refuses is refused the same way as over HTTP from the server's own page
#[test]
fn a_refused_change_is_refused_as_over_http() {
    let link = link();
    let json = [("Content-Type", "application/json")];
    let cases = [
        (
            HttpMethod::Delete,
            "api/v2/workspaces/nope",
            "{}",
            404,
            json!("unknown workspace"),
        ),
        (
            HttpMethod::Put,
            customization(),
            "{",
            400,
            json!("the body isn't JSON"),
        ),
        (
            HttpMethod::Post,
            "api/v2/workspaces",
            "{}",
            400,
            Value::Null,
        ),
    ];
    for (method, path, body, status, error) in cases {
        let refused = answer(&link, call(method, path, &json, body));
        assert_eq!(refused.status, status, "{path}");
        if !error.is_null() {
            assert_eq!(refused.json()["error"], error, "{path}");
        }
    }
    // Not said to be JSON: the same check as the page's
    let plain = answer(&link, call(HttpMethod::Put, customization(), &[], "{}"));
    assert_eq!(
        (plain.status, plain.json()["error"].clone()),
        (415, json!("the body is JSON"))
    );
    // A method no route takes
    let patched = answer(&link, call(HttpMethod::Patch, customization(), &json, "{}"));
    assert_eq!(patched.status, 405);
}

#[test]
fn a_request_the_router_cant_be_given_is_a_bad_request() {
    let link = link();
    for refused in [
        call(HttpMethod::Get, "api/a\"b<c>", &[], ""),
        call(
            HttpMethod::Get,
            customization(),
            &[("X-Note", "a\u{1}b")],
            "",
        ),
    ] {
        let error = block_on(link.answer(refused)).unwrap_err();
        assert_eq!(error.code(), "bad_request", "{error}");
    }
}

/// A response over what a call carries is `too_large`; a header that isn't text is left out
#[test]
fn a_response_too_large_is_refused_and_a_header_not_text_left_out() {
    let large = Response::new(Body::from(vec![b'x'; MAX_BODY + 1]));
    let error = block_on(reply(large)).unwrap_err();
    assert_eq!(error.code(), "too_large");
    let mut response = Response::new(Body::from(vec![b'x'; MAX_BODY]));
    *response.status_mut() = StatusCode::CREATED;
    let headers = response.headers_mut();
    headers.insert("x-text", HeaderValue::from_static("plain"));
    headers.insert("x-bytes", HeaderValue::from_bytes(&[0xff, 0xfe]).unwrap());
    let Reply::Http {
        status,
        headers,
        body,
    } = block_on(reply(response)).unwrap();
    assert_eq!(status.code(), 201);
    let names: Vec<_> = headers.as_slice().iter().map(HttpHeader::name).collect();
    assert_eq!(names, ["x-text"]);
    assert_eq!(body.as_bytes().len(), MAX_BODY, "at the limit, carried");
}
