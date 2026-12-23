//! The remote commands' unit tests (ATM-1035), on Tauri's mock runtime: each called as the page calls it, from a window
//! of a mock app whose state is an atm of memory parts, its machine `box` reached through a fake connection. Reaching a
//! machine for real, over corridor, is atm-api's integration tests'.

use std::sync::Arc;
use std::time::Duration;

use atm_common::MachineHost;
use atm_lib::machines::MachineAddress;
use atm_lib::remote::{FakeLinkOpener, FakeMachineLink, LinkState, RemoteRequest};
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{HttpBody, HttpHeader, HttpHeaders, HttpStatus, Reply};
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;
use tauri::{App, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::super::tests::{json_of, recorded};
use super::*;

fn box_id() -> MachineId {
    MachineId::parse("box").unwrap()
}

/// A mock app on `atm`, the machine `box` (called Build box) listed, and its window `main`
fn app(atm: &MemoryRuntime) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let address = MachineAddress {
        host: MachineHost::parse("box.lan").unwrap(),
        user: None,
        port: None,
    };
    let runtime = atm.runtime();
    let added = runtime
        .machines()
        .keep(&address, Some("Build box"))
        .unwrap();
    assert_eq!(added.id(), &box_id());
    let app = tauri::test::mock_builder()
        .manage(AppState::new(atm.workspaces()))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    let window = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .expect("a window");
    (app, window)
}

/// An atm whose `box` is reached through `link`
fn reaching(link: &Arc<FakeMachineLink>) -> MemoryRuntime {
    MemoryRuntime::default().reaching(FakeLinkOpener::default().with(&box_id(), Arc::clone(link)))
}

fn page_request(method: &str) -> PageRequest {
    PageRequest {
        method: method.into(),
        path: "api/v1/customization".into(),
        headers: vec![("If-None-Match".into(), "\"t\"".into())],
        body: b"{}".to_vec(),
    }
}

/// A connection answering every call `304`, with its `ETag`
fn not_modified() -> Arc<FakeMachineLink> {
    Arc::new(FakeMachineLink::answering(|_| {
        Ok(Reply::Http {
            status: HttpStatus::new(304).unwrap(),
            headers: HttpHeaders::new(vec![HttpHeader::new("etag", "\"t\"").unwrap()]).unwrap(),
            body: HttpBody::new(Vec::new()).unwrap(),
        })
    }))
}

#[test]
fn a_remote_request_goes_through_the_machines_connection_and_comes_back_as_fetch_would_get_it() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, _) = app(&atm);
    let answer = block_on(remote_request(app.state(), box_id(), page_request("GET"))).unwrap();
    assert_eq!(
        answer,
        RemoteReply {
            status: 304,
            headers: vec![("etag".into(), "\"t\"".into())],
            body: Vec::new(),
        }
    );
    assert_eq!(
        link.calls(),
        [RemoteRequest::from(page_request("GET")).call().unwrap()]
    );
}

/// A refusal is atm's error, its kind kept (a connection's failure in words is atm-lib's to say)
#[test]
fn a_remote_request_refused_is_atms_error_and_reaches_no_machine() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, _) = app(&atm);
    let gone = MachineId::parse("gone").unwrap();
    let unknown = block_on(remote_request(app.state(), gone, page_request("GET"))).unwrap_err();
    assert!(matches!(unknown, AppError::NotFound(_)), "{unknown:?}");
    let invalid =
        block_on(remote_request(app.state(), box_id(), page_request("TRACE"))).unwrap_err();
    assert!(matches!(invalid, AppError::Invalid(_)), "{invalid:?}");
    assert_eq!(link.calls().len(), 0, "neither sent");
}

/// The machine's state is told now and at each change, with its words naming the machine as the user does, until the
/// window ends the subscription
#[test]
fn a_machines_state_is_told_with_its_words_until_the_window_ends_it() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, main) = app(&atm);
    let (channel, received) = recorded();
    let id = block_on(subscribe_machine(
        main.clone(),
        app.state(),
        box_id(),
        channel,
    ))
    .unwrap();
    let next = || {
        json_of(
            received
                .recv_timeout(Duration::from_secs(10))
                .expect("told"),
        )
    };
    assert_eq!(
        next(),
        json!({"machine": "box", "state": {"kind": "connected"}, "words": null})
    );
    link.set_state(LinkState::EndpointUnavailable);
    assert_eq!(
        next(),
        json!({
            "machine": "box",
            "state": {"kind": "endpoint_unavailable"},
            "words": "atm isn't running on Build box: install atm there if it isn't, then run atm service start there \
                      (atm service install starts it at every login)"
        })
    );
    let ended = block_on(super::super::unsubscribe(main.clone(), app.state(), id));
    assert_eq!(ended, Ok(true));
    link.set_state(LinkState::Offline);
    let told: Vec<Value> = received
        .recv_timeout(Duration::from_millis(200))
        .into_iter()
        .map(json_of)
        .collect();
    assert_eq!(told, Vec::<Value>::new());
}

#[test]
fn a_machine_that_isnt_listed_has_no_state_to_tell() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, main) = app(&atm);
    let gone = MachineId::parse("gone").unwrap();
    let refused = block_on(subscribe_machine(main, app.state(), gone, recorded().0)).unwrap_err();
    assert!(matches!(refused, AppError::NotFound(_)), "{refused:?}");
    assert_eq!(app.state::<AppState>().unwatch_window("main"), 0);
}

/// ATM-1039: *Retry now* opens a new connection to the machine; one that isn't listed opens none
#[test]
fn a_retry_connects_again_and_an_unknown_machine_is_refused() {
    let link = not_modified();
    let opener = FakeLinkOpener::default().with(&box_id(), Arc::clone(&link));
    let atm = MemoryRuntime::default().reaching(opener);
    let (app, _) = app(&atm);
    block_on(remote_request(app.state(), box_id(), page_request("GET"))).unwrap();
    block_on(retry_machine(app.state(), box_id())).unwrap();
    assert_eq!(atm.link_opener().opened(), [box_id(), box_id()]);
    let gone = MachineId::parse("gone").unwrap();
    let refused = block_on(retry_machine(app.state(), gone)).unwrap_err();
    assert!(matches!(refused, AppError::NotFound(_)), "{refused:?}");
    assert_eq!(atm.link_opener().opened().len(), 2);
}

fn page_watch(value: &Value) -> PageWatch {
    serde_json::from_value(value.clone()).expect("a watch")
}

/// ATM-1048: the page's watch, read from its JSON, is atm-lib's, and each one's notice names its workspace and, for a
/// project or its working copy, its project; a watch that isn't one isn't read
#[test]
fn a_pages_watch_is_atm_libs_and_its_notice_names_what_it_watches() {
    let (w, p) = (
        WorkspaceId::parse("default").unwrap(),
        ProjectId::parse("atm").unwrap(),
    );
    let cases = [
        (
            json!({"kind": "workspace", "workspace": "default"}),
            RemoteWatch::Workspace(w.clone()),
            json!({"machine": "box", "workspace": "default", "project": null}),
        ),
        (
            json!({"kind": "project", "workspace": "default", "project": "atm"}),
            RemoteWatch::Project(w.clone(), p.clone()),
            json!({"machine": "box", "workspace": "default", "project": "atm"}),
        ),
        (
            json!({"kind": "working_copy", "workspace": "default", "project": "atm"}),
            RemoteWatch::WorkingCopy(w, p),
            json!({"machine": "box", "workspace": "default", "project": "atm"}),
        ),
    ];
    for (written, watch, notice) in cases {
        assert_eq!(RemoteWatch::from(page_watch(&written)), watch, "{written}");
        assert_eq!(
            serde_json::to_value(RemoteChangeNotice::of(&box_id(), &watch)).unwrap(),
            notice
        );
    }
    for bad in [
        json!({"kind": "machine"}),
        json!({"kind": "project", "workspace": "default"}),
        json!({"kind": "workspace", "workspace": "a b"}),
    ] {
        assert!(
            serde_json::from_value::<PageWatch>(bad.clone()).is_err(),
            "{bad}"
        );
    }
}

/// ATM-1048: a remote project's subscription goes through its machine's connection, and each change atm there pushes
/// is told on its channel, until the window ends it (which ends it there)
#[test]
fn a_remote_projects_changes_are_told_until_the_window_ends_it() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, main) = app(&atm);
    let (channel, received) = recorded();
    let watch = json!({"kind": "project", "workspace": "default", "project": "atm"});
    let id = block_on(subscribe_remote(
        main.clone(),
        app.state(),
        box_id(),
        page_watch(&watch),
        channel,
    ))
    .unwrap();
    assert_eq!(link.subscriptions().len(), 1);
    link.tell_change();
    assert_eq!(
        json_of(
            received
                .recv_timeout(Duration::from_secs(10))
                .expect("told")
        ),
        json!({"machine": "box", "workspace": "default", "project": "atm"})
    );
    let ended = block_on(super::super::unsubscribe(main.clone(), app.state(), id));
    assert_eq!(ended, Ok(true));
    let mut open = link.subscriptions();
    for _ in 0..100 {
        if open.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        open = link.subscriptions();
    }
    assert_eq!(open, [], "ended there");
}

/// ATM-1048: a machine that isn't listed, or a connection that can't open one, keeps no subscription
#[test]
fn a_remote_subscription_refused_keeps_nothing() {
    let link = not_modified();
    let atm = reaching(&link);
    let (app, main) = app(&atm);
    let watch = json!({"kind": "workspace", "workspace": "default"});
    let gone = MachineId::parse("gone").unwrap();
    let unknown = block_on(subscribe_remote(
        main.clone(),
        app.state(),
        gone,
        page_watch(&watch),
        recorded().0,
    ))
    .unwrap_err();
    assert!(matches!(unknown, AppError::NotFound(_)), "{unknown:?}");
    link.close();
    let closed = block_on(subscribe_remote(
        main,
        app.state(),
        box_id(),
        page_watch(&watch),
        recorded().0,
    ))
    .unwrap_err();
    assert!(matches!(closed, AppError::Failed(_)), "{closed:?}");
    assert_eq!(app.state::<AppState>().unwatch_window("main"), 0);
}
