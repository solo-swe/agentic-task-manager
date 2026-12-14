//! The server's ports, socket and process for real: a port taken is passed over, the server listens, records itself,
//! answers whoami, and a SIGTERM stops it and removes its record; corridor's socket is owner-only, takes a stale one's
//! place, and answers a call over corridor (ATM-1033).

use std::fs::Permissions;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use atm_common::dashboard::whoami_request;
use atm_common::home::state_dir_in;
use atm_common::test_dir::TestDir;
use atm_common::{FakeEnvironment, PathText};
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{AtmProtocol, Call, HttpBody, HttpHeaders, HttpMethod, Reply, RequestPath};
use corridor::{Client, Target};

use crate::corridor_link::{CorridorLink, open_beside, socket_path};
use crate::corridor_socket::OpenSocket;
use crate::ports::{listen, port_in_use};
use crate::{ServerFacts, serve};

/// A handler of a server of memory parts
fn link() -> CorridorLink {
    CorridorLink::new(Arc::new(ServerFacts::of(
        &MemoryRuntime::default().runtime(),
        7781,
    )))
}

/// A port the system just gave out, free again
fn a_free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

#[test]
fn a_port_taken_is_passed_over_and_none_free_is_none() {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    assert!(port_in_use(port));
    assert!(listen(port, 1).is_none(), "the only one tried is taken");
    if let Some((v4, _)) = listen(port, 20) {
        assert_ne!(v4.local_addr().unwrap().port(), port);
    }
    drop(taken);
    assert!(!port_in_use(port));
}

/// What the server on `port` answers to whoami, as text
fn whoami_answer(port: u16) -> String {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(whoami_request(port).as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// ATM-1033: the socket and its folder owner-only, a stale socket replaced, a live one or another file left alone,
/// and only its own removed when it closes
#[tokio::test]
async fn the_socket_is_owner_only_replaces_a_stale_one_and_removes_only_its_own() {
    let home = TestDir::new();
    let path = socket_path(home.path());
    let folder = path.parent().unwrap();
    std::fs::create_dir_all(folder).unwrap();
    std::fs::set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
    // A crashed server's socket: there, but nothing answers on it
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    let socket = OpenSocket::open(&path, link()).expect("the stale one replaced");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(folder), 0o700);
    let second = OpenSocket::open(&path, link()).err().map(|e| e.to_string());
    assert_eq!(second.as_deref(), Some("another process answers on it"));
    OpenSocket::close(Some(socket));
    assert!(!path.exists(), "removed as it closes");
    // Another's socket in its place by then is left
    let socket = OpenSocket::open(&path, link()).unwrap();
    std::fs::remove_file(&path).unwrap();
    let _another = std::os::unix::net::UnixListener::bind(&path).unwrap();
    OpenSocket::close(Some(socket));
    assert!(path.exists(), "another's left");
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, "not a socket").unwrap();
    let other = OpenSocket::open(&path, link()).err().map(|e| e.to_string());
    assert_eq!(
        other.as_deref(),
        Some("a file that isn't a socket is in its place")
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "not a socket");
}

/// ATM-1033: the server of the platform's state folder opens the socket in the home folder, and a call over corridor's
/// `Local` transport, its bridge started as SSH would, reaches the router through it and comes back as its reply; a
/// second server finds it taken and serves on without it
#[tokio::test(flavor = "multi_thread")]
async fn a_call_over_corridor_reaches_the_router_through_the_socket() {
    let home = TestDir::new();
    let environment = FakeEnvironment::of(&[("HOME", &home.path().shown())]);
    let runtime = MemoryRuntime::default()
        .in_state_folder(&state_dir_in(&environment))
        .in_environment(environment)
        .runtime();
    let served = Arc::new(ServerFacts::of(&runtime, 7781));
    let socket = open_beside(&runtime, &served, OpenSocket::open);
    assert!(socket.is_some());
    let taken = open_beside(&runtime, &served, OpenSocket::open);
    assert!(taken.is_none(), "taken");
    let client = Client::<AtmProtocol>::connect(Target::local(home.path())).unwrap();
    let whoami = Call::Http {
        method: HttpMethod::Get,
        path: RequestPath::new("__atm/whoami").unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(Vec::new()).unwrap(),
    };
    let reply = tokio::time::timeout(Duration::from_secs(60), client.call(whoami)).await;
    let Reply::Http { status, body, .. } = reply.expect("in time").expect("a reply");
    assert_eq!(status.code(), 200);
    let text = String::from_utf8(body.into_bytes()).unwrap();
    assert!(text.contains(r#""atm": true"#), "{text}");
    client.close().await;
    OpenSocket::close(socket);
    assert!(!socket_path(home.path()).exists());
}

#[test]
fn the_server_records_itself_answers_and_stops_on_sigterm() {
    let runtime = MemoryRuntime::default();
    let atm = runtime.runtime();
    let first = a_free_port();
    let serving = std::thread::spawn(move || serve(&atm, first));
    let record = (0..200)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            runtime.server_record().record()
        })
        .expect("the server records itself");
    assert_eq!(record.server.pid, std::process::id());
    let answer = whoami_answer(record.server.port);
    assert!(answer.starts_with("HTTP/1.0 200 OK\r\n"), "{answer}");
    assert!(answer.contains(r#""atm": true"#), "{answer}");
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    assert_eq!(serving.join().unwrap(), Ok(()));
    assert_eq!(runtime.server_record().record(), None, "its record removed");
}
