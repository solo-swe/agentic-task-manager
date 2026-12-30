use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atm_common::FakeEnvironment;
use atm_common::home::state_dir_in;
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{
    Call, HttpBody, HttpHeader, HttpHeaders, HttpMethod, MAX_BODY, MAX_UNZIPPED, PieceIndex, Reply,
    RequestPath,
};
use axum::http::{HeaderValue, StatusCode};
use serde_json::{Value, json};

use super::*;
use crate::routes;
use crate::routes::test_support;

const PORT: u16 = 7781;

fn link() -> CorridorLink {
    CorridorLink::new(Arc::new(ServerFacts::of(
        &MemoryRuntime::default().runtime(),
        PORT,
    )))
}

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
    let (status, headers, body) = http(block_on(link.answer(call)).expect("an answer"));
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
    let stale = [
        ("Content-Type", "application/json"),
        ("If-Match", tag.as_str()),
    ];
    let conflict = answer(&link, call(HttpMethod::Put, customization(), &stale, &body));
    assert_eq!(conflict.status, 409);
}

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
    let plain = answer(&link, call(HttpMethod::Put, customization(), &[], "{}"));
    assert_eq!(
        (plain.status, plain.json()["error"].clone()),
        (415, json!("the body is JSON"))
    );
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

const PLAIN: ReplyForm = ReplyForm {
    gzip: false,
    pieces: false,
};
const GZIP_ONLY: ReplyForm = ReplyForm {
    gzip: true,
    pieces: false,
};
const PIECES_ONLY: ReplyForm = ReplyForm {
    gzip: false,
    pieces: true,
};

fn replied(response: Response, form: ReplyForm) -> Result<Reply, RemoteError> {
    block_on(reply(
        response,
        form,
        &PieceShelf::default(),
        Instant::now(),
    ))
}

fn http(reply: Reply) -> (HttpStatus, HttpHeaders, HttpBody) {
    match reply {
        Reply::Http {
            status,
            headers,
            body,
        } => (status, headers, body),
        other => panic!("not one reply: {other:?}"),
    }
}

#[test]
fn a_response_too_large_is_refused_and_a_header_not_text_left_out() {
    let large = Response::new(Body::from(vec![b'x'; MAX_BODY + 1]));
    let error = replied(large, PLAIN).unwrap_err();
    assert_eq!(error.code(), "too_large");
    let mut response = Response::new(Body::from(vec![b'x'; MAX_BODY]));
    *response.status_mut() = StatusCode::CREATED;
    let headers = response.headers_mut();
    headers.insert("x-text", HeaderValue::from_static("plain"));
    headers.insert("x-bytes", HeaderValue::from_bytes(&[0xff, 0xfe]).unwrap());
    let (status, headers, body) = http(replied(response, PLAIN).unwrap());
    assert_eq!(status.code(), 201);
    let names: Vec<_> = headers.as_slice().iter().map(HttpHeader::name).collect();
    assert_eq!(names, ["x-text"]);
    assert_eq!(body.as_bytes().len(), MAX_BODY, "at the limit, carried");
}

#[test]
fn asked_for_gzip_a_reply_past_a_calls_limit_comes_gzipped_and_says_so() {
    let tasks = br#"{"id":"T-1","name":"a task","status":"todo"},"#.repeat(MAX_BODY / 40 * 2);
    assert!(tasks.len() > MAX_BODY);
    let mut response = Response::new(Body::from(tasks.clone()));
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, HeaderValue::from(tasks.len()));
    let (_, headers, body) = http(replied(response, GZIP_ONLY).unwrap());
    assert!(headers.says_gzip());
    assert!(
        !headers
            .as_slice()
            .iter()
            .any(|h| h.name().eq_ignore_ascii_case("content-length")),
        "the unzipped length isn't the body's"
    );
    assert!(body.as_bytes().len() < MAX_BODY);
    assert_eq!(atm_protocol::gunzip(body.as_bytes()).unwrap(), tasks);
}

#[test]
fn gzip_only_when_asked_and_never_over_a_coding_the_router_set() {
    let plain = |gzip: bool, coded: bool| {
        let mut response = Response::new(Body::from("{}"));
        if coded {
            response
                .headers_mut()
                .insert(header::CONTENT_ENCODING, HeaderValue::from_static("br"));
        }
        let form = ReplyForm {
            gzip,
            pieces: false,
        };
        let (_, headers, body) = http(replied(response, form).unwrap());
        (headers.says_gzip(), body.into_bytes())
    };
    assert_eq!(plain(false, false), (false, b"{}".to_vec()));
    assert_eq!(plain(true, true), (false, b"{}".to_vec()));
    assert!(plain(true, false).0);
}

fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

#[test]
fn a_reply_that_even_gzipped_is_past_a_calls_limit_is_refused_unless_pieces_were_asked_for() {
    let error = replied(Response::new(Body::from(noise(MAX_BODY + 1024))), GZIP_ONLY).unwrap_err();
    assert_eq!(error.code(), "too_large");
    let both = ReplyForm {
        gzip: true,
        pieces: true,
    };
    let reply = replied(Response::new(Body::from(noise(MAX_BODY + 1024))), both).unwrap();
    assert!(matches!(reply, Reply::Pieces { headers, .. } if headers.says_gzip()));
}

#[test]
fn asked_for_pieces_a_reply_past_a_calls_limit_comes_first_piece_first_the_rest_kept_to_take() {
    let shelf = PieceShelf::default();
    let now = Instant::now();
    let bytes = noise(MAX_BODY * 2 + 10);
    let mut response = Response::new(Body::from(bytes.clone()));
    *response.status_mut() = StatusCode::CREATED;
    response
        .headers_mut()
        .insert("etag", HeaderValue::from_static("\"e1\""));
    let Reply::Pieces {
        status,
        headers,
        reply: key,
        count,
        first,
    } = block_on(reply(response, PIECES_ONLY, &shelf, now)).unwrap()
    else {
        panic!("not in pieces")
    };
    assert_eq!((status.code(), count.get()), (201, 3));
    assert_eq!(headers.as_slice()[0].value(), "\"e1\"");
    let mut gathered = first.into_bytes();
    for index in count.later() {
        gathered.extend(shelf.take(key, index, now).unwrap().into_bytes());
    }
    assert_eq!(gathered, bytes);
}

#[test]
fn asked_for_pieces_a_reply_that_fits_comes_whole_and_one_past_every_limit_is_refused() {
    let (_, _, body) = http(replied(Response::new(Body::from("{}")), PIECES_ONLY).unwrap());
    assert_eq!(body.as_bytes(), b"{}");
    let huge = Response::new(Body::from(vec![0; MAX_UNZIPPED + 1]));
    assert_eq!(replied(huge, PIECES_ONLY).unwrap_err().code(), "too_large");
}

#[test]
fn a_piece_is_answered_from_the_shelf_once_and_not_after() {
    let link = link();
    let key = link
        .shelf
        .keep(vec![HttpBody::new(vec![1, 2]).unwrap()], Instant::now());
    let piece = Call::Piece {
        reply: key,
        index: PieceIndex::new(1).unwrap(),
    };
    assert_eq!(
        block_on(link.answer(piece.clone())).unwrap(),
        Reply::Piece {
            body: HttpBody::new(vec![1, 2]).unwrap()
        }
    );
    let error = block_on(link.answer(piece.clone())).unwrap_err();
    assert_eq!(error.code(), "not_found");
    assert_eq!(link.request(piece).unwrap_err().code(), "bad_request");
}

#[test]
fn the_calls_accept_encoding_and_accept_pieces_arent_the_routers() {
    let link = link();
    let request = link
        .request(call(
            HttpMethod::Get,
            customization(),
            &[("Accept-Encoding", "gzip"), ("atm-accept-pieces", "yes")],
            "",
        ))
        .unwrap();
    assert!(request.headers().get(header::ACCEPT_ENCODING).is_none());
    assert!(request.headers().get(ACCEPT_PIECES).is_none());
}

fn link_of(atm: &MemoryRuntime) -> CorridorLink {
    CorridorLink::new(Arc::new(ServerFacts::of(&atm.runtime(), PORT)))
}

fn counted() -> (OnChange, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    (
        Arc::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }),
        count,
    )
}

fn remote(id: &str) -> RemoteId {
    RemoteId::new(id).unwrap()
}

fn project_p1() -> Subscription {
    Subscription::Project {
        workspace: remote("default"),
        project: remote("p1"),
    }
}

fn claimed() -> MemoryRuntime {
    let atm = MemoryRuntime::of(test_support::project(&json!([
        {"id": "T-1", "name": "One", "status": "in_progress"}
    ])));
    test_support::claim(&atm, "T-1", "claude:a", "main", "2026-05-01T10:00:00Z");
    atm
}

#[test]
fn a_projects_subscription_is_told_what_its_page_shows_changing_until_dropped() {
    let atm = claimed();
    let (on_change, count) = counted();
    let watching = link_of(&atm).watch(&project_p1(), on_change).unwrap();
    test_support::claim(&atm, "T-1", "claude:a", "main", "2026-05-01T10:05:00Z");
    assert_eq!(count.load(Ordering::SeqCst), 0, "a lease renewed alone");
    test_support::claim(&atm, "T-1", "claude:b", "main", "2026-05-01T10:05:00Z");
    assert_eq!(count.load(Ordering::SeqCst), 1, "a new holder");
    test_support::add_task(&atm, &json!({"id": "T-2", "name": "Two"}));
    assert_eq!(count.load(Ordering::SeqCst), 2, "a task added");
    drop(watching);
    test_support::add_task(&atm, &json!({"id": "T-3", "name": "Three"}));
    assert_eq!(count.load(Ordering::SeqCst), 2, "dropped: nothing more");
}

#[test]
fn a_workspaces_subscription_is_told_of_its_projects_changes() {
    let atm = claimed();
    let (on_change, count) = counted();
    let workspace = Subscription::Workspace {
        workspace: remote("default"),
    };
    let _watching = link_of(&atm).watch(&workspace, on_change).unwrap();
    test_support::add_task(&atm, &json!({"id": "T-2", "name": "Two"}));
    assert!(count.load(Ordering::SeqCst) >= 1, "told");
}

#[test]
fn a_subscription_to_what_isnt_there_is_refused_by_its_kind() {
    let atm = claimed();
    let link = link_of(&atm);
    let refusals = [
        (
            Subscription::Workspace {
                workspace: remote("elsewhere"),
            },
            "not_found",
        ),
        (
            Subscription::Project {
                workspace: remote("default"),
                project: remote("p9"),
            },
            "not_found",
        ),
        (
            Subscription::Project {
                workspace: remote(&"w".repeat(100)),
                project: remote("p1"),
            },
            "invalid",
        ),
        (
            Subscription::WorkingCopy {
                workspace: remote("default"),
                project: remote("p1"),
            },
            "refused",
        ),
    ];
    for (subscription, kind) in refusals {
        let (on_change, _) = counted();
        let refused = link.watch(&subscription, on_change).expect_err("refused");
        assert_eq!(refused.code(), kind, "{subscription:?}: {refused:?}");
        assert_ne!(refused.message(), "");
    }
}

#[test]
fn each_error_kind_has_its_code() {
    use atm_common::Error as E;
    let kinds = [
        (E::NotFound(String::new()), "not_found"),
        (E::Invalid(String::new()), "invalid"),
        (E::Refused(String::new()), "refused"),
        (E::TooLarge(String::new()), "too_large"),
        (E::Conflict(String::new()), "conflict"),
        (E::failed(""), "failed"),
    ];
    for (error, code) in kinds {
        assert_eq!(error_kind(&error), code);
    }
}
