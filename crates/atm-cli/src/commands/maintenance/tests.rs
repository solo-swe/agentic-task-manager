//! `atm doctor` on a project in memory: its verdict, its exit code, and its warnings as printed (those saying the same
//! of several tasks grouped); what a task reference is. `atm service`'s decisions (ATM-927), on a state folder of the
//! test's own: the record read, whether a server answering is the recorded one, whether a process is the one a record
//! names, which servers aren't recorded, whether a server is outdated, the address shown, what a refusal or a dry run
//! says. Starting, asking, signaling and stopping a server among the processes a test gives is `service`'s (ATM-954).

use atm_common::FakeProcesses;
use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_project::{DRY, JSON, TEXT, folder, folder_among, printed};
use super::*;

/// `value` as a record (as the server writes one)
fn record(value: Value) -> ServerRecord {
    serde_json::from_value(value).expect("a record")
}

/// `value` as a whoami answer
fn identity(value: &Value) -> ServerIdentity {
    ServerIdentity::parse(&value.to_string(), 7777).expect("an atm server's answer")
}

fn args(action: &str) -> ServiceArgs {
    ServiceArgs {
        action: action.into(),
        open: false,
        all: false,
        port: 7777,
        dir: None,
        refresh: false,
    }
}

#[test]
fn doctor_says_the_task_data_is_fine_with_its_count_and_its_warnings() {
    let mut fine = folder(
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    let code = doctor(false, TEXT, &mut fine).unwrap();
    assert_eq!(
        (code, printed()),
        (0, "tasks.json is fine (1 tasks)\n".into())
    );
    let mut warned = folder(
        json!([{"id": "T-1", "name": "One", "status": "todo", "type": "chore"}]),
        json!([]),
        json!({}),
    );
    let code = doctor(false, TEXT, &mut warned).unwrap();
    let out = printed();
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("warning: T-1: "), "{out}");
    assert!(
        out.ends_with("tasks.json is fine (1 tasks, 1 warnings)\n"),
        "{out}"
    );
}

#[test]
fn doctor_ends_with_1_on_errors_and_as_json_lists_both() {
    let mut broken = folder(
        json!([{"id": "T-1", "status": "todo", "type": "feature"}, {"id": "T-1", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    assert_eq!(doctor(false, TEXT, &mut broken).unwrap(), 1);
    let out = printed();
    assert!(out.starts_with("error: "), "{out}");
    assert!(!out.contains("is fine"), "{out}");
    assert_eq!(doctor(false, JSON, &mut broken).unwrap(), 1);
    let report: Value = serde_json::from_str(&printed()).unwrap();
    assert!(!report["errors"].as_array().unwrap().is_empty(), "{report}");
    assert!(report["warnings"].is_array(), "{report}");
}

#[test]
fn warnings_saying_the_same_of_several_tasks_are_grouped() {
    let w: Vec<String> = [
        "T-1: its files match no component",
        "meta.x: something",
        "T-2: its files match no component",
        "T-3: another thing",
        "T-4: its files match no component",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        warning_lines(&w, None),
        [
            "warning: its files match no component: 3 tasks",
            "  T-1 T-2 T-4",
            "warning: meta.x: something",
            "warning: T-3: another thing",
        ]
    );
    assert_eq!(warning_lines(&w, Some(10))[1..3], ["  T-1 T-2", "  T-4"]);
}

#[test]
fn task_references_are_ids_keys_and_uuids() {
    for yes in [
        "T-1",
        "ATM-538",
        "~ATM-540",
        "T-P1-03",
        "0195f0a4-1b2c-7d3e-8f40-0123456789ab",
    ] {
        assert!(is_task_reference(yes), "{yes}");
    }
    for no in ["meta.x", "tasks.json", "-1", "T-", "a b-1"] {
        assert!(!is_task_reference(no), "{no}");
    }
}

#[test]
fn the_dashboards_address_is_the_projects_page_or_the_overview() {
    assert_eq!(
        server_url(7777, Some("abcd")),
        "http://localhost:7777/projects/abcd"
    );
    assert_eq!(server_url(7778, None), "http://localhost:7778/");
}

/// The server's record in the state folder: none when it is missing or isn't one (not JSON, not an object, no pid
/// and port that are numbers; `ServerRecord`'s own tests have the rest)
/// The browser is opened by each system's own opener: never `xdg-open` on Windows, which has none (ATM-673)
#[test]
fn each_system_opens_the_browser_with_its_own_opener() {
    for (os, opener) in [
        ("macos", "open"),
        ("windows", "explorer.exe"),
        ("linux", "xdg-open"),
        ("freebsd", "xdg-open"),
    ] {
        assert_eq!(opener_on(os), opener, "{os}");
    }
}

/// The server's lock is taken, waited for while another holds it, or refused as the system refuses it
#[test]
fn a_try_at_the_servers_lock_is_taken_waited_for_or_refused() {
    use std::fs::TryLockError;
    assert!(lock_taken(Ok(())).unwrap());
    assert!(!lock_taken(Err(TryLockError::WouldBlock)).unwrap());
    let refused = lock_taken(Err(TryLockError::Error(std::io::Error::other(
        "no locks here",
    ))));
    assert_eq!(refused.unwrap_err().to_string(), "no locks here");
}

#[test]
fn the_record_is_read_from_the_state_folder() {
    let dir = TestDir::new();
    assert_eq!(read_record(dir.path()), None);
    for unreadable in ["not json", "[1, 2]", "7", r#"{"pid": "42", "port": -1}"#] {
        dir.with_file(SERVER_RECORD, unreadable);
        assert_eq!(read_record(dir.path()), None, "{unreadable}");
    }
    dir.with_file(SERVER_RECORD, r#"{"pid": 42, "port": 7777}"#);
    let read = read_record(dir.path()).expect("a record");
    assert_eq!((read.server.pid, read.server.port), (42, 7777));
}

/// T-501: a server answering on the record's port is the recorded one only with its pid and this state folder's ID
#[test]
fn a_server_answers_for_the_record_with_its_pid_and_this_folder() {
    let dir = TestDir::new();
    let mine = json!(home_id(dir.path()));
    let recorded = record(json!({"pid": 42, "port": 7777}));
    let answers = |mut info: Value| {
        info["atm"] = json!(true);
        info["port"] = json!(7777);
        answers_for(&identity(&info), &recorded, dir.path())
    };
    assert!(answers(json!({"pid": 42, "home": mine})));
    assert!(!answers(json!({"pid": 43, "home": mine})));
    assert!(!answers(json!({"pid": 42, "home": "another"})));
    assert!(!answers(json!({"pid": 42})));
}

/// What a field of a server's says where atm shows it, `None` when it says nothing
#[test]
fn a_servers_field_is_shown_or_none() {
    assert_eq!(shown(Some(7777)), "7777");
    assert_eq!(shown(Some("0.60.0")), "0.60.0");
    assert_eq!(shown(None::<u16>), "None");
}

/// ATM-673, audit C14: a process is the recorded server only if it started within half a minute of the record's time
/// (to the second, fractions ignored); a record without a readable time names no process
#[test]
fn a_process_is_the_recorded_server_only_if_it_started_when_the_record_says() {
    let at = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    let started = |offset: i64| atm_common::Instant::from_unix_seconds(at.unix_seconds() + offset);
    let recorded = record(json!({"pid": 1, "port": 1, "started_at": "2026-05-01T08:00:00.123Z"}));
    let slack = i64::try_from(RECORD_SLACK.as_secs()).unwrap();
    for (offset, same) in [
        (0, true),
        (-slack, true),
        (slack, true),
        (-slack - 1, false),
        (slack + 1, false),
    ] {
        assert_eq!(
            started_as_recorded(started(offset), &recorded),
            same,
            "{offset}"
        );
    }
    for unreadable in [
        json!({"pid": 1, "port": 1}),
        json!({"pid": 1, "port": 1, "started_at": "soon"}),
        json!({"pid": 1, "port": 1, "started_at": 7}),
    ] {
        assert!(
            !started_as_recorded(started(0), &record(unreadable.clone())),
            "{unreadable}"
        );
    }
}

/// The servers of this state folder the record doesn't name; another folder's are none of its business
#[test]
fn unrecorded_servers_are_this_folders_but_the_recorded_one() {
    let dir = TestDir::new();
    let mine = json!(home_id(dir.path()));
    let servers = [
        identity(&json!({"atm": true, "pid": 1, "port": 8765, "home": mine})),
        identity(&json!({"atm": true, "pid": 2, "port": 8766, "home": mine})),
        identity(&json!({"atm": true, "pid": 3, "port": 8767, "home": "another"})),
    ];
    let pids = |found: Vec<ServerIdentity>| found.iter().map(|s| s.pid).collect::<Vec<_>>();
    assert_eq!(pids(unrecorded_servers(dir.path(), &servers, Some(1))), [2]);
    assert_eq!(pids(unrecorded_servers(dir.path(), &servers, None)), [1, 2]);
    // A state folder of its own is no older atm's successor (T-501): no older atm's servers are its to report; the
    // successor of one reports that folder's servers only
    assert_eq!(older_atms_servers(None, &servers), Vec::new());
    let legacy = dir.path().join("legacy");
    let older = identity(&json!({"atm": true, "pid": 4, "port": 8768, "home": home_id(&legacy)}));
    let with_older = [servers.as_slice(), &[older]].concat();
    assert_eq!(pids(older_atms_servers(Some(&legacy), &with_older)), [4]);
}

/// A server is outdated when its dashboard is older than this atm's, or the same version of another build of this
/// install; a newer one, or another install of the same version, is left alone
#[test]
fn a_server_is_outdated_only_when_this_atm_has_a_newer_dashboard() {
    let (version, build) = page_tags(PAGE);
    let own = std::env::current_exe().unwrap().shown();
    let of = |version: &str, build: &str, root: Option<&str>| {
        let mut r = record(json!({"pid": 1, "port": 1, "version": version, "build": build}));
        r.plugin_root = root.map(String::from);
        outdated(&r)
    };
    assert!(of("0.0.1", &build, None), "an older version");
    assert!(!of("999.0.0", "x", None), "a newer version");
    assert!(!of(&version, &build, Some(&own)), "this very dashboard");
    let rebuilt = !build.is_empty();
    assert_eq!(
        of(&version, "another build", None),
        rebuilt,
        "no install named"
    );
    assert_eq!(
        of(&version, "another build", Some(&own)),
        rebuilt,
        "another build of this install"
    );
    assert!(
        !of(&version, "another build", Some("/elsewhere/atm")),
        "another install"
    );
    assert!(
        of("0.0.1", "", Some("/elsewhere/atm")),
        "an older version, whichever install"
    );
}

/// What a service command did, for people or as one JSON object
#[test]
fn a_service_report_is_its_lines_or_its_json() {
    let said = ServiceReport {
        lines: vec!["one".into(), "two".into()],
        answer: json!({"url": "http://localhost:7777/"}),
    };
    said.print(false);
    assert_eq!(printed(), "one\ntwo\n");
    said.print(true);
    assert_eq!(
        serde_json::from_str::<Value>(&printed()).unwrap(),
        json!({"url": "http://localhost:7777/"})
    );
}

/// A `--dir` that isn't a folder is refused; a dry run says what it would do and touches no server
#[test]
fn a_service_command_refuses_a_bad_folder_and_a_dry_run_does_nothing() {
    let dir = TestDir::new();
    let (folder, runtime) = folder_among(&dir, FakeProcesses::default());
    let mut elsewhere = args("start");
    elsewhere.dir = Some("missing".into());
    let refused = service(&elsewhere, TEXT, &folder);
    assert!(
        matches!(&refused, Err(Error::Invalid(m)) if m == "--dir missing: not a directory"),
        "{refused:?}"
    );
    // A folder that is one: the command runs there
    let mut here = args("status");
    here.dir = Some(".".into());
    service(&here, TEXT, &folder).unwrap();
    assert_eq!(printed(), "Dashboard server is not running.\n");
    for (action, refresh, line) in [
        (
            "start",
            false,
            "[dry-run] would start the dashboard server\n",
        ),
        ("stop", false, "[dry-run] would stop the dashboard server\n"),
        (
            "start",
            true,
            "[dry-run] would refresh the dashboard server if outdated\n",
        ),
    ] {
        let mut asked = args(action);
        asked.refresh = refresh;
        service(&asked, DRY, &folder).unwrap();
        assert_eq!(printed(), line, "{action} {refresh}");
    }
    assert!(
        runtime.processes().started_processes().is_empty(),
        "no server started"
    );
    assert!(
        !dir.path().join("state").exists(),
        "no state folder touched"
    );
}

mod service;
