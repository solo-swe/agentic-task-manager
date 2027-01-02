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
use atm_common::{FakeEnvironment, MachineOs, PathText};
use atm_lib::remote::{
    CorridorMachineLink, CorridorOpener, LinkOpener, LinkState, MachineLink, RemoteWatch,
    call_failure,
};
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{
    AtmProtocol, Call, Event, HttpBody, HttpHeader, HttpHeaders, HttpMethod, Reply, RequestPath,
};
use corridor::{Client, Error as CorridorError, Target, Update};

use crate::corridor_link::{CorridorLink, open_beside, socket_path};
use crate::corridor_socket::OpenSocket;
use crate::ports::{listen, port_in_use};
use crate::routes::test_support;
use crate::{ServerFacts, serve};

fn link() -> CorridorLink {
    CorridorLink::new(Arc::new(ServerFacts::of(
        &MemoryRuntime::default().runtime(),
        7781,
    )))
}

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

#[tokio::test]
async fn the_socket_is_owner_only_replaces_a_stale_one_and_removes_only_its_own() {
    let home = TestDir::new();
    let path = socket_path(home.path());
    let folder = path.parent().unwrap();
    std::fs::create_dir_all(folder).unwrap();
    std::fs::set_permissions(folder, Permissions::from_mode(0o755)).unwrap();
    drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
    let socket = OpenSocket::open(&path, link()).expect("the stale one replaced");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(folder), 0o700);
    let second = OpenSocket::open(&path, link()).err().map(|e| e.to_string());
    assert_eq!(second.as_deref(), Some("another process answers on it"));
    OpenSocket::close(Some(socket));
    assert!(!path.exists(), "removed as it closes");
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
    let Reply::Http { status, body, .. } = reply.expect("in time").expect("a reply") else {
        panic!("not one reply")
    };
    assert_eq!(status.code(), 200);
    let text = String::from_utf8(body.into_bytes()).unwrap();
    assert!(text.contains(r#""atm": true"#), "{text}");
    client.close().await;
    OpenSocket::close(socket);
    assert!(!socket_path(home.path()).exists());
}

async fn ask(
    link: &CorridorMachineLink,
    method: HttpMethod,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> atm_common::Result<(u16, Vec<(String, String)>, String)> {
    let headers = headers
        .iter()
        .map(|(n, v)| HttpHeader::new(*n, *v).unwrap())
        .collect();
    let call = Call::Http {
        method,
        path: RequestPath::new(path).unwrap(),
        headers: HttpHeaders::new(headers).unwrap(),
        body: HttpBody::new(body.as_bytes().to_vec()).unwrap(),
    };
    let asked = tokio::time::timeout(Duration::from_secs(60), link.request(call));
    let Reply::Http {
        status,
        headers,
        body,
    } = asked
        .await
        .expect("in time")
        .map_err(|e| call_failure("box", &e))?
    else {
        panic!("not one reply")
    };
    let headers = Vec::from(headers).into_iter().map(Into::into).collect();
    Ok((
        status.code(),
        headers,
        String::from_utf8(body.into_bytes()).unwrap(),
    ))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machines_connection_reads_gets_304s_and_is_refused_as_over_http() {
    let home = TestDir::new();
    let socket = OpenSocket::open(&socket_path(home.path()), link()).unwrap();
    let machine = CorridorMachineLink::open(Target::local(home.path())).unwrap();
    let path = "api/v1/customization";
    let (status, headers, body) = ask(&machine, HttpMethod::Get, path, &[], "").await.unwrap();
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"customization\""), "{body}");
    let tag = headers
        .iter()
        .find(|(n, _)| n == "etag")
        .map(|(_, v)| v.clone())
        .expect("an ETag");
    let unchanged = [("If-None-Match", tag.as_str())];
    let (status, _, body) = ask(&machine, HttpMethod::Get, path, &unchanged, "")
        .await
        .unwrap();
    assert_eq!((status, body.as_str()), (304, ""));
    let (status, _, body) = ask(&machine, HttpMethod::Put, path, &[], "{}")
        .await
        .unwrap();
    assert_eq!(status, 415, "not said to be JSON: {body}");
    assert!(body.contains("the body is JSON"), "{body}");
    assert_eq!(*machine.states().borrow(), LinkState::Connected);
    assert_eq!(machine.os(), MachineOs::of_rust(std::env::consts::OS));
    assert!(machine.os().is_some());
    OpenSocket::close(Some(socket));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reply_too_large_for_one_message_comes_over_corridor_in_pieces_gathered_whole() {
    let tasks: Vec<_> = (0..1000)
        .map(|n| serde_json::json!({"id": format!("T-{n}"), "name": "A task", "description": "x".repeat(4000)}))
        .collect();
    let home = TestDir::new();
    let atm = MemoryRuntime::of(test_support::project(&serde_json::json!(tasks)));
    let served = CorridorLink::new(Arc::new(ServerFacts::of(&atm.runtime(), 7781)));
    let socket = OpenSocket::open(&socket_path(home.path()), served).unwrap();
    let machine = CorridorMachineLink::open(Target::local(home.path())).unwrap();
    let call = Call::Http {
        method: HttpMethod::Get,
        path: RequestPath::new("api/v1/projects/p1/tasks").unwrap(),
        headers: HttpHeaders::new(vec![HttpHeader::new("atm-accept-pieces", "yes").unwrap()])
            .unwrap(),
        body: HttpBody::default(),
    };
    let first = tokio::time::timeout(Duration::from_secs(60), machine.request(call));
    let Reply::Pieces {
        status,
        reply,
        count,
        first,
        ..
    } = first.await.expect("in time").expect("a reply")
    else {
        panic!("not in pieces")
    };
    assert_eq!(status.code(), 200);
    let mut body = first.into_bytes();
    for index in count.later() {
        let piece = machine.request(Call::Piece { reply, index });
        let Reply::Piece { body: piece } = piece.await.expect("a piece") else {
            panic!("not a piece")
        };
        body.extend(piece.into_bytes());
    }
    assert!(body.len() > atm_protocol::MAX_BODY);
    let read: serde_json::Value = serde_json::from_slice(&body).expect("the whole JSON");
    assert_eq!(read["tasks"].as_array().map(Vec::len), Some(1000));
    OpenSocket::close(Some(socket));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_without_atm_service_says_so() {
    let home = TestDir::new();
    let machine = CorridorMachineLink::open(Target::local(home.path())).unwrap();
    let failed = ask(&machine, HttpMethod::Get, "__atm/whoami", &[], "")
        .await
        .unwrap_err();
    assert_eq!(
        failed,
        atm_common::Error::failed(LinkState::EndpointUnavailable.words("box").unwrap())
    );
    let mut states = machine.states();
    let told = tokio::time::timeout(
        Duration::from_secs(60),
        states.wait_for(|s| *s != LinkState::Connecting),
    );
    let state = told.await.expect("in time").expect("told").clone();
    assert!(
        matches!(
            state,
            LinkState::EndpointUnavailable | LinkState::Reconnecting { .. }
        ),
        "{state:?}"
    );
    assert_eq!(machine.os(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_key_no_connection_waits_on_is_refused() {
    let home = TestDir::new();
    let socket = OpenSocket::open(&socket_path(home.path()), link()).unwrap();
    let machine = CorridorMachineLink::open(Target::local(home.path())).unwrap();
    ask(&machine, HttpMethod::Get, "__atm/whoami", &[], "")
        .await
        .unwrap();
    let refused = machine
        .trust_host_key("SHA256:nothing-waits-on-this")
        .await
        .unwrap_err();
    assert_eq!(
        refused.kind(),
        std::io::ErrorKind::InvalidInput,
        "{refused}"
    );
    assert_eq!(*machine.states().borrow(), LinkState::Connected);
    OpenSocket::close(Some(socket));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_on_the_server_reaches_a_subscription_as_an_event() {
    let home = TestDir::new();
    let atm = MemoryRuntime::of(test_support::project(&serde_json::json!([])));
    let served = CorridorLink::new(Arc::new(ServerFacts::of(&atm.runtime(), 7781)));
    let socket = OpenSocket::open(&socket_path(home.path()), served).unwrap();
    let machine = CorridorMachineLink::open(Target::local(home.path())).unwrap();
    let default = atm_common::WorkspaceId::default_workspace();
    let project = |id: &str| {
        RemoteWatch::Project(default.clone(), atm_common::ProjectId::parse(id).unwrap())
            .subscription()
            .unwrap()
    };
    let mut events = machine.subscribe(project("p1")).unwrap();
    let mut told = None;
    for n in 0..60 {
        let task = serde_json::json!({"id": format!("T-{n}"), "name": "A task"});
        test_support::add_task(&atm, &task);
        if let Ok(update) = tokio::time::timeout(Duration::from_secs(1), events.next()).await {
            told = update;
            break;
        }
    }
    assert!(
        matches!(told, Some(Ok(Update::Event(Event::Changed)))),
        "{told:?}"
    );
    let mut refused = machine.subscribe(project("p9")).unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(60), refused.next())
        .await
        .expect("in time");
    assert!(
        matches!(&ended, Some(Err(CorridorError::Remote(e))) if e.code() == "not_found"),
        "{ended:?}"
    );
    OpenSocket::close(Some(socket));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_opener_starts_a_connection_over_ssh_or_refuses_the_machine() {
    let machine = |port: Option<u16>| {
        atm_common::Machine::new(
            atm_common::MachineId::parse("nowhere").unwrap(),
            "Nowhere",
            atm_common::MachineHost::parse("atm-test.invalid").unwrap(),
            None,
            port.map(|p| std::num::NonZeroU16::new(p).unwrap()),
            atm_common::Instant::from_unix_seconds(1_777_622_400),
        )
    };
    let opened = CorridorOpener.open(&machine(None)).expect("started");
    assert_ne!(*opened.states().borrow(), LinkState::Connected);
    drop(opened);
    let other_port = CorridorOpener.open(&machine(Some(2222))).expect("started");
    assert_ne!(*other_port.states().borrow(), LinkState::Connected);
    drop(other_port);
    let newer: atm_common::Machine = serde_json::from_str(
        r#"{"id": "nowhere", "host": "atm-test.invalid", "route": "carrier-pigeon"}"#,
    )
    .unwrap();
    let refused = CorridorOpener.open(&newer).err().unwrap();
    assert!(
        matches!(refused, atm_common::Error::Refused(_)),
        "{refused}"
    );
}

#[test]
fn the_server_records_itself_answers_and_stops_on_sigterm() {
    let runtime = MemoryRuntime::default();
    let atm = runtime.runtime();
    let first = a_free_port();
    let serving = std::thread::spawn(move || serve(&atm, first, Some("main.4499dac")));
    let record = (0..200)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            runtime.server_record().record()
        })
        .expect("the server records itself");
    assert_eq!(record.server.pid, std::process::id());
    assert_eq!(record.server.checkout.as_deref(), Some("main.4499dac"));
    let answer = whoami_answer(record.server.port);
    assert!(answer.starts_with("HTTP/1.0 200 OK\r\n"), "{answer}");
    assert!(answer.contains(r#""atm": true"#), "{answer}");
    assert!(answer.contains(r#""checkout": "main.4499dac""#), "{answer}");
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    assert_eq!(serving.join().unwrap(), Ok(()));
    assert_eq!(runtime.server_record().record(), None, "its record removed");
}
