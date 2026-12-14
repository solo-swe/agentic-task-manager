//! `atm service` among the processes a test gives (ATM-954), on its state folder and clock: the server started as
//! `atm _serve`, waited for until it answers, ends or the time is up; found running or not; stopped by its SIGTERM,
//! then a SIGKILL, only when it is the recorded server or an atm server; refreshed when outdated; the browser opened.

use std::ffi::OsString;
use std::sync::Arc;

use atm_common::processes::Ending;
use atm_common::{CommandLine, Instant};

use super::super::super::test_project::printed_json;
use super::*;

const PORT: u16 = 7777;
const PID: u32 = 42;
/// The pid the first process atm starts gets
const FIRST: u32 = 1000;

/// When the running server started: an hour before the test's time
fn an_hour_ago() -> Instant {
    Instant::parse("2026-01-02T02:04:05Z").unwrap()
}

/// The state folder of a test's atm in `dir`
fn home_in(dir: &TestDir) -> PathBuf {
    dir.path().join("state")
}

/// The server `pid` of the state folder `home` on `port`, serving this atm's dashboard
fn server(home: &Path, pid: u32, port: u16) -> ServerIdentity {
    let (version, build) = page_tags(PAGE);
    ServerIdentity {
        pid,
        port,
        version: Some(version),
        build: Some(build),
        home: Some(home_id(home)),
        folder: None,
    }
}

/// `server`'s record kept by `runtime`, saying it started `at`
fn write_record(runtime: &MemoryRuntime, server: &ServerIdentity, at: Instant) {
    let record = ServerRecord {
        server: server.clone(),
        plugin_root: None,
        started_at: Some(at),
    };
    runtime.server_record().keep(&record).unwrap();
}

/// `atm _serve <home> <port>`
fn serving(home: &Path, port: u16) -> CommandLine {
    let arguments: [OsString; 3] = ["_serve".into(), home.into(), port.to_string().into()];
    CommandLine::of(Path::new("/usr/local/bin/atm"), arguments)
}

/// The server of `home`, running since an hour ago, answering on [`PORT`]
fn running(home: &Path) -> FakeProcesses {
    FakeProcesses::default()
        .with_process(PID, an_hour_ago(), Some(serving(home, PORT)))
        .with_server(PORT, server(home, PID, PORT))
}

/// `dir`'s atm among `processes`, the server of its state folder recorded as `recorded` (none: no record)
fn among<'a>(
    dir: &'a TestDir,
    processes: FakeProcesses,
    recorded: Option<&ServerIdentity>,
) -> (WorkingFolder<'a>, MemoryRuntime) {
    let (folder, runtime) = folder_among(dir, processes);
    if let Some(server) = recorded {
        write_record(&runtime, server, an_hour_ago());
    }
    (folder, runtime)
}

/// The process atm starts writes its record and answers at the first pause: a server that starts, always under the
/// start lock
fn starts_meanwhile(runtime: &MemoryRuntime, home: &Path, port: u16) {
    let (home, processes) = (home.to_path_buf(), Arc::clone(runtime.processes()));
    let recording = runtime.clone();
    runtime.clock().meanwhile(move || {
        assert!(
            recording
                .server_record()
                .try_start_lock()
                .unwrap()
                .is_none(),
            "started under the lock"
        );
        let started = server(&home, FIRST, port);
        write_record(&recording, &started, an_hour_ago());
        processes.serve(port, started);
    });
}

/// What status says of the login item when it isn't installed: nothing on Windows, where atm has none (ATM-1046)
fn not_at_login() -> &'static str {
    if cfg!(any(target_os = "macos", target_os = "linux")) {
        "It doesn't start at login (`atm service install` makes it).\n"
    } else {
        ""
    }
}

/// `starts_at_login` in status's `--json` when the item isn't installed
fn not_at_login_json() -> Value {
    if cfg!(any(target_os = "macos", target_os = "linux")) {
        json!(false)
    } else {
        Value::Null
    }
}

fn overview(action: &str) -> ServiceArgs {
    ServiceArgs {
        all: true,
        ..args(action)
    }
}

#[test]
fn status_says_whether_the_server_runs_and_which_others_answer() {
    let dir = TestDir::new();
    let (folder, _) = among(&dir, FakeProcesses::default(), None);
    service(&args("status"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!("Dashboard server is not running.\n{}", not_at_login())
    );
    service(&args("status"), JSON, &folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"running": false, "url": null, "tunnel": null, "starts_at_login": not_at_login_json(),
               "unrecorded": [], "older_atms": []})
    );

    let dir = TestDir::new();
    let home = home_in(&dir);
    let (version, _) = page_tags(PAGE);
    let stray = server(&home, 43, PORT + 1);
    let processes = running(&home).with_server(PORT + 1, stray);
    let (folder, _) = among(&dir, processes, Some(&server(&home, PID, PORT)));
    service(&args("status"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!(
            "Dashboard server running: http://localhost:7777/ (pid 42, dashboard {version}, up 1h 0m)\nFrom \
             another machine of yours: ssh -N -L 7777:127.0.0.1:7777 <this machine>, then open \
             http://localhost:7777/ there.\n{}Also running, without a record: pid 43 on port 7778 (dashboard \
             {version}); `atm service stop` stops it.\n",
            not_at_login()
        )
    );
    service(&args("status"), JSON, &folder).unwrap();
    let said = printed_json();
    assert_eq!(
        (
            &said["running"],
            &said["pid"],
            &said["url"],
            &said["tunnel"]
        ),
        (
            &json!(true),
            &json!(42),
            &json!("http://localhost:7777/"),
            &json!("ssh -N -L 7777:127.0.0.1:7777 <this machine>")
        )
    );
    assert_eq!(
        said["unrecorded"],
        json!([{"pid": 43, "port": 7778, "version": version}])
    );
}

/// The successor of an older atm's folder (T-501) reports that atm's server still running there, and never stops it
#[test]
fn an_older_atms_server_is_reported() {
    let dir = TestDir::new();
    let legacy = dir.path().join("legacy");
    let (version, _) = page_tags(PAGE);
    let older = server(&legacy, 44, PORT);
    let (_, runtime) = among(
        &dir,
        FakeProcesses::default().with_server(PORT, older),
        None,
    );
    let atm = runtime.runtime();
    let service = DashboardService {
        legacy: Some(legacy),
        ..DashboardService::of(&atm)
    };
    service.serve_status(false, PORT);
    assert_eq!(
        printed(),
        format!(
            "Dashboard server is not running.\n{}Also running: an older atm's server, still on \
             ~/.agentic-task-manager: pid 44 on port 7777 (dashboard {version}). It shows only the projects that atm \
             listed; upgrade it, or stop it with its own `atm service stop`.\n",
            not_at_login()
        )
    );
}

/// A record whose server doesn't answer, or answers for another state folder, is stale: removed, nothing running
#[test]
fn a_record_whose_server_doesnt_answer_for_this_folder_is_removed() {
    for answering in [None, Some(7)] {
        let dir = TestDir::new();
        let home = home_in(&dir);
        let mut processes = FakeProcesses::default();
        if let Some(pid) = answering {
            processes = processes.with_server(PORT, server(&home, pid, PORT));
        }
        let (folder, runtime) = among(&dir, processes, Some(&server(&home, PID, PORT)));
        service(&args("status"), TEXT, &folder).unwrap();
        assert!(
            printed().starts_with("Dashboard server is not running.\n"),
            "{answering:?}"
        );
        assert!(runtime.server_record().record().is_none(), "{answering:?}");
    }
}

/// None running: the server is started as `atm _serve <state folder> <port>` there, its output in its log, and its
/// address said once its record names it and it answers; then the one running is used
#[test]
fn start_runs_the_server_and_waits_for_it_to_answer() {
    let dir = TestDir::new();
    let home = home_in(&dir);
    let (folder, runtime) = among(&dir, FakeProcesses::default(), None);
    starts_meanwhile(&runtime, &home, PORT);
    service(&overview("start"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "Dashboard server started: http://localhost:7777/\n"
    );
    let started = runtime.processes().started_processes();
    let [only] = started.as_slice() else {
        panic!("one start: {started:?}")
    };
    assert_eq!(only.line.program, std::env::current_exe().unwrap());
    let expected: Vec<OsString> = vec!["_serve".into(), home.clone().into(), "7777".into()];
    assert_eq!(only.line.arguments, expected);
    assert_eq!(
        (&only.folder, only.log.as_deref()),
        (&home, Some(home.join(SERVER_LOG).as_path()))
    );
    service(&overview("start"), JSON, &folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"url": "http://localhost:7777/", "started": false, "listed": null, "migrated": []})
    );
    assert_eq!(runtime.processes().started_processes().len(), 1);
}

/// A server that can't be started, one that ends before it answers, one that never answers in time (another's record
/// meanwhile): each refused, the log named
#[test]
fn a_server_that_doesnt_start_is_refused() {
    let dir = TestDir::new();
    let (folder, _) = among(&dir, FakeProcesses::default().failing_to_start(), None);
    let refused = service(&overview("start"), TEXT, &folder).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("can't start the dashboard server: "),
        "{refused}"
    );
    let did_not = |dir: &TestDir| {
        format!(
            "the dashboard server did not start; see {}",
            home_in(dir).join(SERVER_LOG).shown()
        )
    };
    let dir = TestDir::new();
    let (folder, runtime) = among(&dir, FakeProcesses::default(), None);
    let processes = Arc::clone(runtime.processes());
    runtime.clock().meanwhile(move || processes.end(FIRST));
    let refused = service(&overview("start"), TEXT, &folder).unwrap_err();
    assert_eq!(refused.to_string(), did_not(&dir));
    let dir = TestDir::new();
    let home = home_in(&dir);
    let (folder, runtime) = among(&dir, FakeProcesses::default(), None);
    let (processes, recording) = (Arc::clone(runtime.processes()), runtime.clone());
    runtime.clock().meanwhile(move || {
        let other = server(&home, 7, PORT);
        write_record(&recording, &other, an_hour_ago());
        processes.serve(PORT, other);
    });
    let refused = service(&overview("start"), TEXT, &folder).unwrap_err();
    assert_eq!(refused.to_string(), did_not(&dir));
    assert!(runtime.processes().runs(FIRST), "left to its log");
}

/// Started for a project: the folder's project is migrated, joins the dashboard's list and gets the project's address;
/// a folder without a task file has nothing to serve
#[test]
fn start_for_a_project_shows_the_projects_page() {
    let dir = TestDir::new();
    let (folder, runtime) = among(&dir, FakeProcesses::default(), None);
    let refused = service(&args("start"), TEXT, &folder).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "no tasks.json to serve. Run /atm-create-tasks first."
    );
    assert!(
        runtime.processes().started_processes().is_empty(),
        "refused before a server is started"
    );
    dir.with_file(".agentic-task-manager/tasks.json", r#"{"tasks": []}"#);
    starts_meanwhile(&runtime, &home_in(&dir), PORT);
    service(&args("start"), JSON, &folder).unwrap();
    let said = printed_json();
    assert!(
        said["url"]
            .as_str()
            .unwrap()
            .starts_with("http://localhost:7777/projects/"),
        "{said}"
    );
    assert_eq!(
        (&said["started"], &said["listed"]),
        (&json!(true), &json!(true))
    );
    // One that isn't listed on the dashboard: the overview's address, and said why
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"meta": {"dashboard": {"listed": false}}, "tasks": []}"#,
    );
    service(&args("start"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "This project isn't listed on the dashboard (meta.dashboard.listed is false).\n\
         Dashboard server already running: http://localhost:7777/\n"
    );
}

/// `--open`: the dashboard's address opened in the browser by the system's opener, never a shell; without one, said
#[test]
fn open_starts_the_browser_on_the_address_or_says_to_open_it() {
    let dir = TestDir::new();
    let (folder, runtime) = among(
        &dir,
        running(&home_in(&dir)),
        Some(&server(&home_in(&dir), PID, PORT)),
    );
    let opened = ServiceArgs {
        open: true,
        ..overview("start")
    };
    service(&opened, TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "Dashboard server already running: http://localhost:7777/\n"
    );
    let started = runtime.processes().started_processes();
    assert_eq!(started[0].line, browser_opener("http://localhost:7777/"));
    let expected: Vec<OsString> = vec!["http://localhost:7777/".into()];
    assert_eq!(started[0].line.arguments, expected);
    let program = started[0].line.program.to_string_lossy().into_owned();
    assert!(["open", "explorer.exe", "xdg-open"].contains(&program.as_str()));
    open_browser(
        &FakeProcesses::default().failing_to_start(),
        "http://localhost:1/",
        dir.path(),
    );
    assert_eq!(
        printed(),
        "Could not open a browser; open http://localhost:1/ yourself.\n"
    );
}

/// Stop: none running, said; a stale record removed and said; the recorded server stopped by its SIGTERM, its record
/// removed
#[test]
fn stop_stops_the_recorded_server_or_says_none_runs() {
    let dir = TestDir::new();
    let (folder, _) = among(&dir, FakeProcesses::default(), None);
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(printed(), "Dashboard server is not running.\n");

    let dir = TestDir::new();
    let home = home_in(&dir);
    let (folder, runtime) = among(
        &dir,
        FakeProcesses::default(),
        Some(&server(&home, PID, PORT)),
    );
    service(&args("stop"), JSON, &folder).unwrap();
    assert_eq!(printed_json(), json!({"stopped": [], "stale_record": 42}));
    assert!(runtime.server_record().record().is_none());
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(printed(), "Dashboard server is not running.\n");
    write_record(&runtime, &server(&home, PID, PORT), an_hour_ago());
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "Dashboard server is not running (removed a stale record for pid 42).\n"
    );

    let dir = TestDir::new();
    let home = home_in(&dir);
    let (folder, runtime) = among(&dir, running(&home), Some(&server(&home, PID, PORT)));
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(printed(), "Dashboard server stopped (pid 42).\n");
    assert_eq!(runtime.processes().signals(), [(PID, false)]);
    assert!(runtime.server_record().record().is_none());
}

/// A server that outlives its SIGTERM gets a SIGKILL; one that outlives both is reported, its record kept
#[test]
fn a_server_outliving_its_sigterm_is_killed_or_reported() {
    let dir = TestDir::new();
    let home = home_in(&dir);
    let processes = running(&home).ending_on(PID, Ending::Kill);
    let (folder, runtime) = among(&dir, processes, Some(&server(&home, PID, PORT)));
    service(&args("stop"), JSON, &folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"stopped": [{"pid": 42, "port": 7777, "recorded": true}], "stale_record": null})
    );
    let signals = runtime.processes().signals();
    assert_eq!(signals.first(), Some(&(PID, false)));
    assert_eq!(signals.last(), Some(&(PID, true)));

    let dir = TestDir::new();
    let home = home_in(&dir);
    let processes = running(&home).ending_on(PID, Ending::Never);
    let (folder, runtime) = among(&dir, processes, Some(&server(&home, PID, PORT)));
    let refused = service(&args("stop"), TEXT, &folder).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the dashboard server (pid 42) didn't stop; its record is kept"
    );
    assert!(runtime.server_record().record().is_some() && runtime.processes().runs(PID));
}

/// ATM-673, audit C14 and C6: the recorded pid is stopped only if it started when the record says; a server the record
/// doesn't name only if it is `atm _serve`; the others are left running, said, and the rest still stopped
#[test]
fn only_the_recorded_server_or_an_atm_server_is_stopped() {
    let dir = TestDir::new();
    let home = home_in(&dir);
    let later = FakeProcesses::default()
        .with_process(PID, Instant::parse("2026-01-02T03:00:00Z").unwrap(), None)
        .with_server(PORT, server(&home, PID, PORT));
    let (folder, runtime) = among(&dir, later, Some(&server(&home, PID, PORT)));
    let refused = service(&args("stop"), TEXT, &folder).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "pid 42 isn't the server its record names (it started at another time): it is left running"
    );
    assert!(runtime.processes().signals().is_empty(), "left running");

    let dir = TestDir::new();
    let home = home_in(&dir);
    let python = CommandLine::of(Path::new("/usr/bin/python3"), ["_serve"]);
    let strays = FakeProcesses::default()
        .with_process(43, an_hour_ago(), Some(serving(&home, PORT + 1)))
        .with_server(PORT + 1, server(&home, 43, PORT + 1))
        .with_process(44, an_hour_ago(), Some(python))
        .with_server(PORT + 2, server(&home, 44, PORT + 2));
    let (folder, runtime) = among(&dir, strays, None);
    let refused = service(&args("stop"), TEXT, &folder).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "pid 44 answered as a dashboard server but isn't one (not `atm _serve`): it is left running"
    );
    let (out, err) = crate::output::printed();
    assert_eq!(out, "", "a refusal prints its error, not what was done");
    assert!(
        err.starts_with("atm: port 7779: pid 44 answered as a dashboard server"),
        "{err}"
    );
    assert_eq!(runtime.processes().signals(), [(43, false)]);
    assert!(runtime.processes().runs(44));
}

/// A server the record doesn't name, stopped, is said apart; one gone by the time it is stopped is forgotten
#[test]
fn a_server_the_record_doesnt_name_is_stopped_and_said() {
    let dir = TestDir::new();
    let home = home_in(&dir);
    let processes = running(&home)
        .with_process(43, an_hour_ago(), Some(serving(&home, PORT + 1)))
        .with_server(PORT + 1, server(&home, 43, PORT + 1));
    let (folder, _) = among(&dir, processes, Some(&server(&home, PID, PORT)));
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "Dashboard server stopped (pid 42).\nStopped a dashboard server the record didn't name (pid 43, port 7778).\n"
    );

    // Answering for the record, but gone from the process table by the time it is stopped: its record forgotten
    let dir = TestDir::new();
    let home = home_in(&dir);
    let gone = FakeProcesses::default().with_server(PORT, server(&home, PID, PORT));
    let (folder, runtime) = among(&dir, gone, Some(&server(&home, PID, PORT)));
    service(&args("stop"), TEXT, &folder).unwrap();
    assert_eq!(printed(), "Dashboard server stopped (pid 42).\n");
    assert!(runtime.server_record().record().is_none());
    assert!(
        runtime.processes().signals().is_empty(),
        "nothing to signal"
    );
}

/// A server that ended is waited for until it is reaped, or its pid is a later process's; one never reaped counts as
/// gone once the wait is over
#[test]
fn a_server_gone_is_waited_for_until_reaped() {
    let dir = TestDir::new();
    let home = home_in(&dir);
    let (_, runtime) = among(&dir, running(&home).ended(PID), None);
    let atm = runtime.runtime();
    let dashboard = DashboardService::of(&atm);
    let server = ProcessIdentity {
        pid: PID,
        started: an_hour_ago(),
    };
    assert!(
        dashboard.wait_gone(server, STOP_WAIT, false),
        "never reaped"
    );
    // Reaped meanwhile, or its pid given to a later process
    let processes = Arc::clone(runtime.processes());
    runtime.clock().meanwhile(move || processes.end(PID));
    assert!(dashboard.wait_gone(server, STOP_WAIT, false));
    let later = FakeProcesses::default().with_process(
        PID,
        Instant::parse("2026-01-02T03:00:00Z").unwrap(),
        None,
    );
    let (_, runtime) = among(&TestDir::new(), later, None);
    let atm = runtime.runtime();
    assert!(DashboardService::of(&atm).wait_gone(server, STOP_WAIT, true));
    assert!(
        runtime.processes().signals().is_empty(),
        "a later process is never signaled"
    );
}

/// The server of `home`, its dashboard older than this atm's
fn outdated_server(home: &Path) -> ServerIdentity {
    ServerIdentity {
        version: Some("0.0.1".into()),
        ..server(home, PID, PORT)
    }
}

/// Refresh: an outdated server running is stopped and started again on its port; one outdated but gone has its record
/// removed and none started; none recorded, or one up to date, is nothing to do, and takes no lock
#[test]
fn refresh_restarts_an_outdated_server_only() {
    let refreshed = ServiceArgs {
        refresh: true,
        ..args("start")
    };
    let (version, _) = page_tags(PAGE);
    for (context, said) in [
        (
            JSON,
            json!({"restarted": true, "version": version, "url": "http://localhost:7777/"})
                .to_string(),
        ),
        (
            TEXT,
            format!(
                "Dashboard server restarted with dashboard {version}: http://localhost:7777/\n"
            ),
        ),
    ] {
        let dir = TestDir::new();
        let home = home_in(&dir);
        let old = outdated_server(&home);
        let processes = running(&home).with_server(PORT, old.clone());
        let (folder, runtime) = among(&dir, processes, Some(&old));
        starts_meanwhile(&runtime, &home, PORT);
        service(&refreshed, context, &folder).unwrap();
        if context.json {
            assert_eq!(printed_json().to_string(), said);
        } else {
            assert_eq!(printed(), said);
        }
        assert_eq!(runtime.processes().signals(), [(PID, false)]);
        let started = runtime.processes().started_processes();
        assert_eq!(started.len(), 1);
        assert_eq!(
            started[0].line.arguments[2],
            OsString::from("7777"),
            "on its port"
        );
    }

    let dir = TestDir::new();
    let home = home_in(&dir);
    let old = outdated_server(&home);
    let (folder, runtime) = among(&dir, FakeProcesses::default(), Some(&old));
    service(&refreshed, TEXT, &folder).unwrap();
    assert_eq!(printed(), "");
    assert!(
        runtime.server_record().record().is_none(),
        "gone: its record removed"
    );
    assert!(
        runtime.processes().started_processes().is_empty(),
        "none started in its place"
    );

    for recorded in [None, Some(server(&home, PID, PORT))] {
        let dir = TestDir::new();
        let (folder, runtime) = among(&dir, running(&home_in(&dir)), recorded.as_ref());
        // Held by another: a refresh that took it would be refused after its wait
        let _held = runtime.server_record().try_start_lock().unwrap();
        service(&refreshed, JSON, &folder).expect("no lock taken");
        assert_eq!(
            printed_json(),
            json!({"restarted": false, "version": null, "url": null})
        );
    }
}

/// Another `atm service` holding the start lock past the wait: refused; let go while it waits: taken (ATM-987: the
/// lock is the runtime's server record store's, in memory here, so no process another test starts can hold it)
#[test]
fn the_start_lock_is_waited_for_then_refused() {
    let dir = TestDir::new();
    let (_, runtime) = among(&dir, FakeProcesses::default(), None);
    let (records, clock) = (runtime.server_record(), &**runtime.clock());
    let held = records.try_start_lock().unwrap();
    let refused = take_start_lock(records, clock).expect_err("held");
    assert_eq!(
        refused.to_string(),
        "another `atm service` has been starting the server for too long; try again"
    );
    clock.meanwhile(move || drop(held));
    assert!(
        take_start_lock(records, clock).is_ok(),
        "let go while waiting"
    );
}

/// ATM-1046: install writes atm's login item in the home folder the environment names, starting this atm; status says
/// it starts at login; install again changes nothing; uninstall removes it, and again finds nothing to remove. A dry run
/// names the file and writes nothing. Nothing is started or stopped
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn install_and_uninstall_write_and_remove_the_login_item() {
    let dir = TestDir::new();
    let (folder, runtime) = among(&dir, FakeProcesses::default(), None);
    let item = LoginItem::on(std::env::consts::OS, &**runtime.runtime().environment()).unwrap();
    assert!(
        item.file.starts_with(dir.path().join("home")),
        "the test's home"
    );
    let file = item.file.shown();
    service(&args("install"), DRY, &folder).unwrap();
    assert_eq!(
        printed(),
        format!("[dry-run] would install atm's login item: {file}\n")
    );
    assert!(!item.installed());

    service(&args("install"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!(
            "atm service now starts at login: {file}. From your next login on; `atm service start` starts it now.\n"
        )
    );
    assert!(item.installed());
    let program = lasting_program(&std::env::current_exe().unwrap());
    assert_eq!(
        std::fs::read_to_string(&item.file).unwrap(),
        item.text(&program)
    );
    service(&args("install"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!(
            "atm service already starts at login: {file}. From your next login on; `atm service start` starts it \
             now.\n"
        )
    );
    // Another atm's item (an older install, say) is written again for this one
    std::fs::write(&item.file, item.text(Path::new("/elsewhere/atm"))).unwrap();
    service(&args("install"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!(
            "atm service now starts at login (its login item rewritten for this atm): {file}. From your next login \
             on; `atm service start` starts it now.\n"
        )
    );
    assert_eq!(
        std::fs::read_to_string(&item.file).unwrap(),
        item.text(&program)
    );
    service(&args("install"), JSON, &folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"action": "unchanged", "file": file, "link": item.link.as_deref().map(PathText::shown)})
    );
    service(&args("status"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "Dashboard server is not running.\nIt starts at login (`atm service uninstall` stops that).\n"
    );
    service(&args("status"), JSON, &folder).unwrap();
    assert_eq!(printed_json()["starts_at_login"], json!(true));

    service(&args("uninstall"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        format!(
            "atm service no longer starts at login: {file} removed. A server running now runs on; `atm service stop` \
             stops it.\n"
        )
    );
    assert!(!item.installed() && !item.file.exists());
    service(&args("uninstall"), TEXT, &folder).unwrap();
    assert_eq!(
        printed(),
        "atm service wasn't starting at login: nothing to remove.\n"
    );
    service(&args("uninstall"), JSON, &folder).unwrap();
    assert_eq!(printed_json(), json!({"removed": false, "file": file}));
    assert_eq!(
        runtime.processes().started_processes().len(),
        0,
        "nothing started"
    );
}

/// Where atm has no login item (Windows), install and uninstall are refused, and status says nothing of it
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
#[test]
fn install_is_refused_where_atm_has_no_login_item() {
    let dir = TestDir::new();
    let (folder, _) = among(&dir, FakeProcesses::default(), None);
    for action in ["install", "uninstall"] {
        let refused = service(&args(action), TEXT, &folder).unwrap_err();
        assert!(
            refused
                .to_string()
                .starts_with("atm can't start at login on "),
            "{refused}"
        );
    }
}
