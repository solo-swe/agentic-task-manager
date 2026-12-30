use std::num::NonZeroU16;
use std::sync::Arc;
use std::time::Duration;

use ::corridor::Error as CorridorError;
use ::corridor::{BuildSource, Fix, LinkLoss, RemoteError, State, Versions};
use atm_common::{
    Error, Instant, Machine, MachineHost, MachineId, MachineUser, ProjectId, WorkspaceId,
};
use atm_protocol::{Call, HttpBody, HttpHeaders, HttpMethod, HttpStatus, Reply, RequestPath};

use super::*;

fn id(text: &str) -> MachineId {
    MachineId::parse(text).unwrap()
}

fn machine(user: Option<&str>, port: Option<u16>) -> Machine {
    Machine::new(
        id("box"),
        "Build box",
        MachineHost::parse("box.lan").unwrap(),
        user.map(|u| MachineUser::parse(u).unwrap()),
        port.map(|p| NonZeroU16::new(p).unwrap()),
        Instant::from_unix_seconds(1_777_622_400),
    )
}

fn whoami() -> Call {
    Call::Http {
        method: HttpMethod::Get,
        path: RequestPath::new("__atm/whoami").unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(Vec::new()).unwrap(),
    }
}

fn ok() -> Reply {
    Reply::Http {
        status: HttpStatus::new(200).unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(b"{}".to_vec()).unwrap(),
    }
}

fn block_on<T>(work: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(work)
}

#[test]
fn a_machines_connection_is_opened_once_kept_and_closed_when_forgotten() {
    let link = Arc::new(FakeMachineLink::answering(|_| Ok(ok())));
    let opener = Arc::new(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let links = MachineLinks::new(Arc::clone(&opener) as Arc<dyn LinkOpener>);
    let first = links.link(&machine(None, None)).unwrap();
    let again = links.link(&machine(None, None)).unwrap();
    assert!(Arc::ptr_eq(&first, &again), "the same connection");
    assert_eq!(opener.opened(), [id("box")], "opened once");
    assert!(links.forget(&id("box")));
    assert!(!links.forget(&id("box")), "none left to forget");
    links.link(&machine(None, None)).unwrap();
    assert_eq!(opener.opened(), [id("box"), id("box")], "opened again");
}

#[test]
fn a_connection_that_cant_be_opened_is_not_kept() {
    let opener = Arc::new(FakeLinkOpener::default());
    let links = MachineLinks::new(Arc::clone(&opener) as Arc<dyn LinkOpener>);
    for _ in 0..2 {
        let error = links.link(&machine(None, None)).err().unwrap();
        assert_eq!(error, Error::failed("Build box can't be reached in a test"));
    }
    assert_eq!(opener.opened().len(), 2, "tried each time");
    assert!(!links.forget(&id("box")));
}

#[test]
fn a_fake_connection_answers_records_its_calls_and_tells_its_state() {
    let link = FakeMachineLink::answering(|_| Ok(ok()));
    let mut states = link.states();
    assert_eq!(*states.borrow(), LinkState::Connected);
    assert_eq!(block_on(link.request(whoami())).unwrap(), ok());
    assert_eq!(link.calls(), [whoami()]);
    link.set_state(LinkState::Offline);
    assert!(states.has_changed().unwrap());
    assert_eq!(*states.borrow_and_update(), LinkState::Offline);
}

fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> RemoteRequest {
    RemoteRequest {
        method: method.into(),
        path: path.into(),
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
            .collect(),
        body: body.to_vec(),
    }
}

#[test]
fn a_request_is_carried_by_a_call_with_each_method_atm_answers() {
    for (text, method) in [
        ("GET", HttpMethod::Get),
        ("HEAD", HttpMethod::Head),
        ("POST", HttpMethod::Post),
        ("PUT", HttpMethod::Put),
        ("PATCH", HttpMethod::Patch),
        ("DELETE", HttpMethod::Delete),
    ] {
        let call = request(text, "api/v1/x?a=1", &[("If-None-Match", "\"t\"")], b"{}")
            .call()
            .unwrap();
        assert_eq!(
            call,
            Call::Http {
                method,
                path: RequestPath::new("api/v1/x?a=1").unwrap(),
                headers: HttpHeaders::new(vec![
                    HttpHeader::new("If-None-Match", "\"t\"").unwrap(),
                    HttpHeader::new("accept-encoding", "gzip").unwrap(),
                    HttpHeader::new("atm-accept-pieces", "yes").unwrap(),
                ])
                .unwrap(),
                body: HttpBody::new(b"{}".to_vec()).unwrap(),
            }
        );
    }
}

#[test]
fn a_request_that_cant_be_carried_is_invalid_or_too_large() {
    let invalid = [
        request("get", "api", &[], b""),
        request("OPTIONS", "api", &[], b""),
        request("GET", "/api", &[], b""),
        request("GET", "api/../x", &[], b""),
        request("GET", "api", &[("a b", "c")], b""),
        request("GET", "api", &[("a", "line\nbreak")], b""),
    ];
    for one in invalid {
        let error = one.clone().call().unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{one:?}: {error}");
    }
    let many: Vec<(String, String)> = (0..=atm_protocol::MAX_HEADERS)
        .map(|n| (format!("x-{n}"), "v".to_string()))
        .collect();
    let too_large = [
        request("GET", &"a".repeat(atm_protocol::MAX_PATH + 1), &[], b""),
        RemoteRequest {
            headers: many,
            ..request("GET", "api", &[], b"")
        },
        request("PUT", "api", &[], &vec![b'x'; atm_protocol::MAX_BODY + 1]),
    ];
    for one in too_large {
        let error = one.call().unwrap_err();
        assert!(matches!(error, Error::TooLarge(_)), "{error}");
    }
}

#[test]
fn a_reply_is_what_a_browser_gets() {
    let reply = Reply::Http {
        status: HttpStatus::new(304).unwrap(),
        headers: HttpHeaders::new(vec![HttpHeader::new("etag", "\"t\"").unwrap()]).unwrap(),
        body: HttpBody::new(Vec::new()).unwrap(),
    };
    assert_eq!(
        RemoteReply::try_from(reply).unwrap(),
        RemoteReply {
            status: 304,
            headers: vec![("etag".into(), "\"t\"".into())],
            body: Vec::new(),
        }
    );
}

#[test]
fn a_call_asks_for_gzip_and_pieces_once_whatever_the_page_asked() {
    let asked = &[("Accept-Encoding", "br"), ("ATM-Accept-Pieces", "no")];
    let Call::Http { headers, .. } = request("GET", "api", asked, b"").call().unwrap() else {
        panic!("not a request")
    };
    let said = |name: &str| -> Vec<String> {
        headers
            .as_slice()
            .iter()
            .filter(|h| h.name().eq_ignore_ascii_case(name))
            .map(|h| h.value().to_owned())
            .collect()
    };
    assert_eq!(said("accept-encoding"), ["gzip"]);
    assert_eq!(said("atm-accept-pieces"), ["yes"]);
}

#[test]
fn a_reply_in_pieces_isnt_one_reply_until_gathered() {
    let pieces = Reply::Pieces {
        status: HttpStatus::new(200).unwrap(),
        headers: HttpHeaders::default(),
        reply: atm_protocol::ReplyKey::new(1),
        count: atm_protocol::PieceCount::new(2).unwrap(),
        first: HttpBody::default(),
    };
    let piece = Reply::Piece {
        body: HttpBody::default(),
    };
    for reply in [pieces, piece] {
        assert!(matches!(
            RemoteReply::try_from(reply),
            Err(Error::Failed { .. })
        ));
    }
}

#[test]
fn a_reply_gathered_from_its_pieces_is_unzipped_as_one_would_be() {
    let tasks = br#"{"id":"T-1"},"#.repeat(1000);
    let headers =
        HttpHeaders::new(vec![HttpHeader::new("content-encoding", "gzip").unwrap()]).unwrap();
    let reply = RemoteReply::of(
        HttpStatus::new(200).unwrap(),
        headers,
        atm_protocol::gzip(&tasks).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (reply.status, reply.headers, reply.body),
        (200, vec![], tasks)
    );
}

#[test]
fn a_gzipped_reply_is_unzipped_as_a_browser_does_its_coding_dropped() {
    let tasks = br#"{"tasks":[{"id":"T-1"}]}"#.to_vec();
    let reply = Reply::Http {
        status: HttpStatus::new(200).unwrap(),
        headers: HttpHeaders::new(vec![
            HttpHeader::new("etag", "\"t\"").unwrap(),
            HttpHeader::new("Content-Encoding", "gzip").unwrap(),
        ])
        .unwrap(),
        body: HttpBody::new(atm_protocol::gzip(&tasks).unwrap()).unwrap(),
    };
    assert_eq!(
        RemoteReply::try_from(reply).unwrap(),
        RemoteReply {
            status: 200,
            headers: vec![("etag".into(), "\"t\"".into())],
            body: tasks,
        }
    );
}

#[test]
fn a_reply_that_says_gzip_and_isnt_fails() {
    let reply = Reply::Http {
        status: HttpStatus::new(200).unwrap(),
        headers: HttpHeaders::new(vec![HttpHeader::new("content-encoding", "gzip").unwrap()])
            .unwrap(),
        body: HttpBody::new(b"not gzip".to_vec()).unwrap(),
    };
    assert!(matches!(
        RemoteReply::try_from(reply),
        Err(Error::Failed { .. })
    ));
}

fn told() -> (
    Arc<std::sync::Mutex<Vec<LinkState>>>,
    impl Fn(LinkState) + Send + 'static,
) {
    let told = Arc::new(std::sync::Mutex::new(Vec::new()));
    let keep = Arc::clone(&told);
    (told, move |state| keep.lock().unwrap().push(state))
}

async fn until(told: &std::sync::Mutex<Vec<LinkState>>, count: usize) {
    while told.lock().unwrap().len() < count {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn a_connections_state_is_told_now_and_at_each_change_until_dropped() {
    let link = FakeMachineLink::answering(|_| Ok(ok()));
    let (states, tell) = told();
    let subscription = tell_states(link.states(), tell);
    until(&states, 1).await;
    link.set_state(LinkState::Offline);
    until(&states, 2).await;
    assert_eq!(
        *states.lock().unwrap(),
        [LinkState::Connected, LinkState::Offline]
    );
    drop(subscription);
    tokio::task::yield_now().await;
    link.set_state(LinkState::Connecting);
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(states.lock().unwrap().len(), 2, "nothing told once dropped");
}

#[tokio::test]
async fn telling_ends_with_the_connection() {
    let link = FakeMachineLink::answering(|_| Ok(ok()));
    let (states, tell) = told();
    let _subscription = tell_states(link.states(), tell);
    until(&states, 1).await;
    drop(link);
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(*states.lock().unwrap(), [LinkState::Connected]);
}

#[test]
fn corridors_states_are_atms() {
    let now = tokio::time::Instant::now();
    let cases = [
        (State::Connecting, LinkState::Connecting),
        (
            State::Installing {
                from: BuildSource::Embedded,
                attempt: 2,
                sent: 10,
                total: 20,
            },
            LinkState::Installing {
                attempt: 2,
                sent: 10,
                total: 20,
            },
        ),
        (
            State::AwaitingApproval {
                url: "https://login.example/a".into(),
            },
            LinkState::AwaitingApproval {
                url: "https://login.example/a".into(),
            },
        ),
        (
            State::Reconnecting {
                attempt: 3,
                at: now + Duration::from_secs(30),
                why: LinkLoss::BridgeSilent,
            },
            LinkState::Reconnecting {
                retry_in: 30,
                why: LinkLoss::BridgeSilent.to_string(),
            },
        ),
        (
            State::Reconnecting {
                attempt: 1,
                at: now.checked_sub(Duration::from_secs(5)).unwrap_or(now),
                why: LinkLoss::Network("connection refused".into()),
            },
            LinkState::Reconnecting {
                retry_in: 0,
                why: LinkLoss::Network("connection refused".into()).to_string(),
            },
        ),
        (State::WaitingForRemoteSide, LinkState::Connecting),
        (State::Offline, LinkState::Offline),
        (
            State::Failed(CorridorError::HostKeyChanged),
            LinkState::HostKeyChanged,
        ),
        (
            State::Failed(CorridorError::LinkLost),
            LinkState::Failed {
                message: CorridorError::LinkLost.to_string(),
            },
        ),
    ];
    for (theirs, ours) in cases {
        assert_eq!(LinkState::of(&theirs, false, now), ours, "{theirs:?}");
    }
    assert_eq!(
        LinkState::of(&State::Connecting, true, now),
        LinkState::Connected,
        "connected, as its connection says"
    );
}

#[tokio::test]
async fn corridors_states_are_forwarded_as_atms_until_they_end() {
    let (theirs, receiver) = tokio::sync::watch::channel(0_u8);
    let read = |n: &u8| match n {
        0 => LinkState::Connecting,
        _ => LinkState::Connected,
    };
    let mut ours = forwarded(receiver, read);
    assert_eq!(*ours.borrow(), LinkState::Connecting);
    theirs.send_replace(1);
    ours.changed().await.unwrap();
    assert_eq!(*ours.borrow_and_update(), LinkState::Connected);
    drop(theirs);
    assert!(ours.changed().await.is_err(), "ended with theirs");
}

#[tokio::test]
async fn forwarding_stops_once_nothing_reads_it() {
    let (theirs, receiver) = tokio::sync::watch::channel(0_u8);
    let ours = forwarded(receiver, |_| LinkState::Offline);
    drop(ours);
    theirs.send_replace(1);
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(
        theirs.receiver_count(),
        0,
        "the task ended, dropping theirs"
    );
}

#[test]
fn a_failure_is_the_state_the_user_acts_on() {
    let mismatch = |fix| CorridorError::VersionMismatch {
        versions: Versions::App {
            client: 2,
            remote: 1,
        },
        fix,
    };
    let cases = [
        (
            CorridorError::EndpointUnavailable {
                reason: "no socket".into(),
            },
            LinkState::EndpointUnavailable,
        ),
        (
            mismatch(Fix::UpdateClient),
            LinkState::VersionMismatch {
                update: UpdateSide::ThisApp,
                here: 2,
                there: 1,
            },
        ),
        (
            mismatch(Fix::UpdateRemote),
            LinkState::VersionMismatch {
                update: UpdateSide::Machine,
                here: 2,
                there: 1,
            },
        ),
        (
            CorridorError::VersionMismatch {
                versions: Versions::Corridor {
                    client: 4,
                    remote: 3,
                },
                fix: Fix::UpdateRemote,
            },
            LinkState::VersionMismatch {
                update: UpdateSide::Machine,
                here: 4,
                there: 3,
            },
        ),
        (
            CorridorError::HostKeyUnknown {
                fingerprint: "SHA256:abc".into(),
            },
            LinkState::HostKeyUnknown {
                fingerprint: "SHA256:abc".into(),
            },
        ),
        (CorridorError::HostKeyChanged, LinkState::HostKeyChanged),
        (
            CorridorError::AuthFailed {
                reason: "denied".into(),
            },
            LinkState::AuthFailed {
                reason: "denied".into(),
            },
        ),
        (
            CorridorError::UnsupportedPlatform {
                os: "FreeBSD".into(),
                arch: "amd64".into(),
            },
            LinkState::UnsupportedPlatform {
                os: "FreeBSD".into(),
                arch: "amd64".into(),
            },
        ),
        (
            CorridorError::InstallFailed {
                reason: "disk full".into(),
            },
            LinkState::InstallFailed {
                reason: "disk full".into(),
            },
        ),
        (
            CorridorError::LinkLost,
            LinkState::Failed {
                message: CorridorError::LinkLost.to_string(),
            },
        ),
    ];
    for (error, state) in cases {
        assert_eq!(LinkState::failed(&error), state, "{error:?}");
    }
}

#[test]
fn each_state_but_connected_has_words_for_the_user() {
    let cases = [
        (LinkState::Connecting, "Connecting to box…"),
        (
            LinkState::Installing {
                attempt: 1,
                sent: 0,
                total: 0,
            },
            "Installing corridor's bridge on box…",
        ),
        (
            LinkState::AwaitingApproval { url: "u".into() },
            "Approve the connection to box in your browser",
        ),
        (
            LinkState::Reconnecting {
                retry_in: 30,
                why: "w".into(),
            },
            "box offline · retrying in 30 s",
        ),
        (
            LinkState::Reconnecting {
                retry_in: 0,
                why: "w".into(),
            },
            "box offline · retrying…",
        ),
        (LinkState::Offline, "box offline · waiting for the network"),
        (
            LinkState::EndpointUnavailable,
            "atm isn't running on box: install atm there if it isn't, then run atm service start there (atm service \
             install starts it at every login)",
        ),
        (
            LinkState::VersionMismatch {
                update: UpdateSide::ThisApp,
                here: 2,
                there: 3,
            },
            "atm on box is newer than this app's (its protocol version 3, this app's 2): update this app",
        ),
        (
            LinkState::VersionMismatch {
                update: UpdateSide::Machine,
                here: 3,
                there: 2,
            },
            "atm on box is older than this app's (its protocol version 2, this app's 3): update atm on box",
        ),
        (
            LinkState::HostKeyUnknown {
                fingerprint: "SHA256:abc".into(),
            },
            "box's host key isn't known yet: confirm its fingerprint, SHA256:abc",
        ),
        (
            LinkState::HostKeyChanged,
            "box's host key changed since it was trusted: check with whoever runs it that it was reinstalled or its \
             key replaced. atm won't connect until the old key is removed from atm's known hosts",
        ),
        (
            LinkState::AuthFailed {
                reason: "publickey".into(),
            },
            "box refused the login (publickey): set up an ssh key for it (ssh-copy-id) and check that ssh box logs \
             in without a password",
        ),
        (
            LinkState::UnsupportedPlatform {
                os: "FreeBSD".into(),
                arch: "amd64".into(),
            },
            "box runs FreeBSD on amd64, which corridor has no bridge for: it works with Linux and macOS",
        ),
        (
            LinkState::InstallFailed {
                reason: "disk full".into(),
            },
            "corridor's bridge couldn't be installed on box (disk full): check its disk space and that your home \
             folder there can be written to",
        ),
        (
            LinkState::Failed {
                message: "denied".into(),
            },
            "box: denied",
        ),
    ];
    for (state, words) in cases {
        assert_eq!(state.words("box").as_deref(), Some(words), "{state:?}");
    }
    assert_eq!(LinkState::Connected.words("box"), None);
}

#[test]
fn a_page_reads_a_state_by_its_kind_with_its_fields() {
    let cases = [
        (LinkState::Connected, r#"{"kind":"connected"}"#),
        (
            LinkState::Reconnecting {
                retry_in: 30,
                why: "lost".into(),
            },
            r#"{"kind":"reconnecting","retry_in":30,"why":"lost"}"#,
        ),
        (
            LinkState::VersionMismatch {
                update: UpdateSide::ThisApp,
                here: 2,
                there: 3,
            },
            r#"{"kind":"version_mismatch","update":"this_app","here":2,"there":3}"#,
        ),
        (
            LinkState::EndpointUnavailable,
            r#"{"kind":"endpoint_unavailable"}"#,
        ),
        (LinkState::HostKeyChanged, r#"{"kind":"host_key_changed"}"#),
        (
            LinkState::AuthFailed {
                reason: "publickey".into(),
            },
            r#"{"kind":"auth_failed","reason":"publickey"}"#,
        ),
        (
            LinkState::UnsupportedPlatform {
                os: "FreeBSD".into(),
                arch: "amd64".into(),
            },
            r#"{"kind":"unsupported_platform","os":"FreeBSD","arch":"amd64"}"#,
        ),
    ];
    for (state, json) in cases {
        assert_eq!(serde_json::to_string(&state).unwrap(), json);
    }
}

#[test]
fn a_calls_failure_is_atms_error_the_handlers_refusals_by_their_code() {
    let remote = |code: &str| CorridorError::Remote(RemoteError::new(code, "said"));
    assert_eq!(
        call_failure("box", &remote("too_large")),
        Error::TooLarge("said".into())
    );
    assert_eq!(
        call_failure("box", &remote("bad_request")),
        Error::Invalid("said".into())
    );
    assert_eq!(
        call_failure("box", &remote("internal")),
        Error::failed(format!("box: {}", remote("internal")))
    );
    assert_eq!(
        call_failure("box", &CorridorError::TooLarge),
        Error::TooLarge(CorridorError::TooLarge.to_string())
    );
    let missing = CorridorError::EndpointUnavailable {
        reason: "no socket".into(),
    };
    assert_eq!(
        call_failure("box", &missing),
        Error::failed(LinkState::EndpointUnavailable.words("box").unwrap())
    );
}

#[test]
fn a_call_lost_under_a_stopped_connection_is_told_in_the_words_of_why() {
    let stopped = [
        LinkState::HostKeyChanged,
        LinkState::AuthFailed {
            reason: "no key".into(),
        },
        LinkState::EndpointUnavailable,
        LinkState::Failed {
            message: "gone".into(),
        },
    ];
    for state in stopped {
        for lost in [CorridorError::LinkLost, CorridorError::Canceled] {
            assert_eq!(
                call_failure_in("box", &lost, &state),
                Error::failed(state.words("box").unwrap()),
                "{state:?} {lost:?}"
            );
        }
    }
}

#[test]
fn what_ssh_said_is_read_as_the_step_that_failed() {
    use UnreachedHost::{NoAnswer, NotFound, Refused};
    let cases = [
        (
            "ssh: Could not resolve hostname nosuchhost: Temporary failure in name resolution",
            Some(NotFound),
        ),
        (
            "ssh: Could not resolve hostname x: Name or service not known",
            Some(NotFound),
        ),
        (
            "ssh: Could not resolve hostname x: nodename nor servname provided, or not known",
            Some(NotFound),
        ),
        (
            "ssh: Could not resolve hostname x: No such host is known. ",
            Some(NotFound),
        ),
        (
            "ssh: connect to host box port 2299: Connection refused",
            Some(Refused),
        ),
        (
            "ssh: connect to host 192.0.2.1 port 22: Connection timed out",
            Some(NoAnswer),
        ),
        (
            "ssh: connect to host 10.0.0.9 port 22: No route to host",
            Some(NoAnswer),
        ),
        (
            "ssh: connect to host 10.0.0.9 port 22: Network is unreachable",
            Some(NoAnswer),
        ),
        ("the bridge stopped answering", Some(NoAnswer)),
        ("CONNECTION REFUSED", Some(Refused)),
        (
            "kex_exchange_identification: read: Connection reset by peer",
            None,
        ),
        ("", None),
    ];
    for (why, step) in cases {
        assert_eq!(UnreachedHost::of(why), step, "{why}");
    }
}

#[test]
fn a_first_connection_that_cant_be_opened_says_which_step_failed() {
    let retrying = |why: &str| LinkState::Reconnecting {
        retry_in: 0,
        why: why.into(),
    };
    let cases = [
        (
            "ssh: Could not resolve hostname box: Name or service not known",
            "box wasn't found (ssh: Could not resolve hostname box: Name or service not known): check its name, or \
             the Host entry for it in ~/.ssh/config",
        ),
        (
            "ssh: connect to host box port 22: Connection refused",
            "box refused the connection (ssh: connect to host box port 22: Connection refused): check that ssh runs \
             there, on the port you gave",
        ),
        (
            "the bridge stopped answering",
            "box didn't answer (the bridge stopped answering): check that it is on and on your network (a VPN or \
             tailnet you use for it)",
        ),
        ("something else", "box couldn't be reached (something else)"),
    ];
    for (why, words) in cases {
        for lost in [CorridorError::LinkLost, CorridorError::Canceled] {
            assert_eq!(
                first_connection_failure("box", &lost, &retrying(why)),
                Error::failed(words),
                "{why} {lost:?}"
            );
        }
    }
    for state in [
        LinkState::EndpointUnavailable,
        LinkState::AuthFailed {
            reason: "no key".into(),
        },
        LinkState::Connecting,
    ] {
        assert_eq!(
            first_connection_failure("box", &CorridorError::LinkLost, &state),
            call_failure_in("box", &CorridorError::LinkLost, &state),
            "{state:?}"
        );
    }
}

#[test]
fn a_call_lost_while_the_connection_goes_on_is_told_in_the_words_of_what_it_is_doing() {
    let cases = [
        (
            LinkState::Reconnecting {
                retry_in: 3,
                why: "Connection refused".into(),
            },
            "box isn't answering (Connection refused): try again once it is back",
        ),
        (
            LinkState::Connecting,
            "box isn't answering yet: its connection is still opening, try again in a moment",
        ),
        (
            LinkState::Installing {
                attempt: 1,
                sent: 10,
                total: 100,
            },
            "box isn't answering yet: its connection is still opening, try again in a moment",
        ),
        (
            LinkState::Connected,
            "box's connection dropped during the call and is back: try again",
        ),
        (LinkState::Offline, "box offline · waiting for the network"),
        (
            LinkState::AwaitingApproval { url: "u".into() },
            "Approve the connection to box in your browser",
        ),
    ];
    let lost_words = call_failure("box", &CorridorError::LinkLost);
    for (state, words) in cases {
        for lost in [CorridorError::LinkLost, CorridorError::Canceled] {
            let told = call_failure_in("box", &lost, &state);
            assert_eq!(told, Error::failed(words), "{state:?} {lost:?}");
            assert_ne!(told, lost_words, "{state:?} {lost:?}");
        }
    }
}

#[test]
fn a_failure_that_isnt_a_loss_is_the_calls_own_whatever_the_state() {
    let refused = CorridorError::Remote(RemoteError::new("bad_request", "said"));
    for state in [
        LinkState::HostKeyChanged,
        LinkState::Connecting,
        LinkState::Connected,
    ] {
        assert_eq!(
            call_failure_in("box", &refused, &state),
            Error::Invalid("said".into()),
            "{state:?}"
        );
    }
}

#[test]
fn which_states_stopped_and_which_go_on() {
    let stopped = [
        LinkState::EndpointUnavailable,
        LinkState::VersionMismatch {
            update: UpdateSide::Machine,
            here: 2,
            there: 1,
        },
        LinkState::HostKeyUnknown {
            fingerprint: "SHA256:x".into(),
        },
        LinkState::HostKeyChanged,
        LinkState::AuthFailed { reason: "r".into() },
        LinkState::UnsupportedPlatform {
            os: "FreeBSD".into(),
            arch: "amd64".into(),
        },
        LinkState::InstallFailed { reason: "r".into() },
        LinkState::Failed {
            message: "m".into(),
        },
    ];
    assert!(stopped.iter().all(LinkState::stopped));
    let going = [
        LinkState::Connecting,
        LinkState::Installing {
            attempt: 1,
            sent: 0,
            total: 0,
        },
        LinkState::AwaitingApproval { url: "u".into() },
        LinkState::Connected,
        LinkState::Reconnecting {
            retry_in: 1,
            why: "w".into(),
        },
        LinkState::Offline,
    ];
    assert!(!going.iter().any(LinkState::stopped));
}

#[tokio::test]
async fn after_a_loss_the_state_it_is_in_or_the_first_past_underway() {
    let (tell, states) = watch::channel(LinkState::HostKeyChanged);
    assert_eq!(
        after_loss(states, Duration::from_secs(3600)).await,
        LinkState::HostKeyChanged
    );
    drop(tell);
    let (tell, states) = watch::channel(LinkState::Connected);
    let told = tokio::spawn(after_loss(states, Duration::from_secs(3600)));
    tell.send_replace(LinkState::Connecting);
    tell.send_replace(LinkState::HostKeyChanged);
    assert_eq!(told.await.unwrap(), LinkState::HostKeyChanged);
    let (_tell, states) = watch::channel(LinkState::Connecting);
    assert_eq!(
        after_loss(states, Duration::ZERO).await,
        LinkState::Connecting
    );
}

#[test]
fn ssh_is_given_the_host_with_its_user_and_another_port_as_a_uri() {
    let at = |host: &str, user: Option<&str>, port: Option<u16>| {
        let m = Machine::new(
            id("box"),
            "Build box",
            MachineHost::parse(host).unwrap(),
            user.map(|u| MachineUser::parse(u).unwrap()),
            port.map(|p| NonZeroU16::new(p).unwrap()),
            Instant::from_unix_seconds(1_777_622_400),
        );
        ssh_destination(&m).unwrap()
    };
    for (host, user, port, destination) in [
        ("box.lan", None, None, "box.lan"),
        ("box.lan", Some("ana"), None, "ana@box.lan"),
        ("box.lan", Some("ana"), Some(22), "ana@box.lan"),
        ("box.lan", None, Some(22), "box.lan"),
        ("box.lan", Some("ana"), Some(2222), "ssh://ana@box.lan:2222"),
        ("box.lan", None, Some(2222), "ssh://box.lan:2222"),
        ("10.0.0.5", None, Some(2222), "ssh://10.0.0.5:2222"),
        (
            "fe80::1",
            Some("ana"),
            Some(2222),
            "ssh://ana@[fe80::1]:2222",
        ),
        ("fe80::1", None, None, "fe80::1"),
    ] {
        assert_eq!(
            at(host, user, port),
            destination,
            "{host} {user:?} {port:?}"
        );
    }
    let newer: Machine =
        serde_json::from_str(r#"{"id": "box", "host": "box.lan", "route": "carrier-pigeon"}"#)
            .unwrap();
    let unknown = ssh_destination(&newer).unwrap_err();
    assert!(
        matches!(&unknown, Error::Refused(m) if m.contains("newer atm")),
        "{unknown}"
    );
}

fn workspace_id(text: &str) -> WorkspaceId {
    WorkspaceId::parse(text).unwrap()
}

fn project_id(text: &str) -> ProjectId {
    ProjectId::parse(text).unwrap()
}

#[test]
fn a_watch_is_carried_by_its_subscription() {
    use atm_protocol::Subscription as S;
    let remote = |text: &str| RemoteId::new(text).unwrap();
    let cases = [
        (
            RemoteWatch::Workspace(workspace_id("default")),
            S::Workspace {
                workspace: remote("default"),
            },
        ),
        (
            RemoteWatch::Project(workspace_id("w"), project_id("-odd.one")),
            S::Project {
                workspace: remote("w"),
                project: remote("-odd.one"),
            },
        ),
        (
            RemoteWatch::WorkingCopy(workspace_id("w"), project_id(".p")),
            S::WorkingCopy {
                workspace: remote("w"),
                project: remote(".p"),
            },
        ),
    ];
    for (watch, subscription) in cases {
        assert_eq!(watch.subscription().unwrap(), subscription, "{watch:?}");
    }
    assert!(matches!(remote_id("a b"), Err(Error::Invalid(_))));
}

struct SentEvents(
    tokio::sync::mpsc::UnboundedReceiver<std::result::Result<Update<Event>, CorridorError>>,
);

impl RemoteEvents for SentEvents {
    fn next(
        &mut self,
    ) -> Pin<
        Box<
            dyn Future<Output = Option<std::result::Result<Update<Event>, CorridorError>>>
                + Send
                + '_,
        >,
    > {
        Box::pin(async move { self.0.recv().await })
    }
}

#[tokio::test]
async fn each_update_is_told_until_the_subscription_is_dropped() {
    let (send, updates) = tokio::sync::mpsc::unbounded_channel();
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
    let subscription = tell_updates(
        Box::new(SentEvents(updates)),
        Arc::new(move || {
            let _ = tell.send(());
        }),
    );
    send.send(Ok(Update::Event(Event::Changed))).unwrap();
    send.send(Err(CorridorError::ProtocolViolation {
        reason: "not an event".into(),
    }))
    .unwrap();
    send.send(Ok(Update::Resubscribed)).unwrap();
    assert_eq!(told.recv().await, Some(()));
    assert_eq!(told.recv().await, Some(()));
    tokio::task::yield_now().await;
    assert!(told.try_recv().is_err(), "the unreadable one told nothing");
    drop(subscription);
    tokio::task::yield_now().await;
    assert!(send.is_closed(), "dropped: its updates dropped");
    assert_eq!(told.recv().await, None, "and its callback");

    let (send, updates) = tokio::sync::mpsc::unbounded_channel();
    let (tell, mut told) = tokio::sync::mpsc::unbounded_channel::<()>();
    let _subscription = tell_updates(
        Box::new(SentEvents(updates)),
        Arc::new(move || {
            let _ = tell.send(());
        }),
    );
    drop(send);
    assert_eq!(told.recv().await, None, "ended: nothing more told");
}
