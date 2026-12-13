//! The machine's processes, asked, started and stopped for real: every line of the adapters run.

use std::path::Path;
use std::time::Duration;

use atm_common::test_dir::TestDir;
use atm_common::{CommandLine, Instant, PathText, Processes};

use super::SystemProcesses;

/// Not a test: what [`sleeping`] runs, this test binary sleeping. Run only by it (`--ignored`, by name)
#[test]
#[ignore = "run by `sleeping`, as its process"]
fn sleeper() {
    std::thread::sleep(Duration::from_secs(60));
}

/// This test binary, sleeping: a process to stop. No shell (I5): atm starts only git and itself (I24).
fn sleeper_line() -> CommandLine {
    let own = std::env::current_exe().expect("the test binary");
    CommandLine::of(
        &own,
        [
            "--ignored",
            "--exact",
            "processes::integration_tests::sleeper",
        ],
    )
}

/// Whether `pid` is gone within a few seconds.
fn ends(pid: u32) -> bool {
    (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        SystemProcesses.started(pid).is_none()
    })
}

#[test]
fn this_process_runs_started_before_now_and_is_no_atm_server() {
    let me = std::process::id();
    let processes = SystemProcesses;
    assert!(processes.exists(me));
    assert!(
        processes
            .started(me)
            .is_some_and(|t| t > Instant::EPOCH && t <= Instant::real_now())
    );
    let line = processes.command_line(me).expect("its program");
    assert_eq!(line.program, std::env::current_exe().unwrap());
    assert!(!line.is_atm_server());
    assert!(processes.command_line(u32::MAX).is_none());
    assert!(!processes.exists(u32::MAX) && processes.started(u32::MAX).is_none());
}

#[test]
fn the_shell_and_the_user_are_found() {
    let processes = SystemProcesses;
    let shell = processes.shell();
    assert_ne!(shell, 0);
    assert!(processes.exists(shell));
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let dir = TestDir::new();
        let mine = std::fs::metadata(dir.path()).unwrap().uid();
        assert_eq!(processes.user(), Some(mine));
    }
    #[cfg(not(unix))]
    assert_eq!(processes.user(), None);
}

/// A process started detached writes to its log, runs in the folder given, and is stopped as its platform stops one:
/// by its SIGTERM on Unix; on Windows, which has no SIGTERM, the request isn't sent and it runs on until it is ended
/// (`atm service stop` goes straight to ending it there). Gone then, a signal finds nothing to send to
#[test]
fn a_detached_process_logs_and_is_stopped_as_its_platform_stops_one() {
    let dir = TestDir::new();
    let log = dir.path().join("sleeper.log");
    let processes = SystemProcesses;
    let pid = processes
        .start_detached(&sleeper_line(), dir.path(), Some(&log))
        .expect("it starts");
    assert!(processes.started(pid).is_some());
    let logged = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        std::fs::read_to_string(&log).is_ok_and(|t| t.contains("running 1 test"))
    });
    assert!(logged, "its output (the test harness's) is in its log");
    if cfg!(unix) {
        assert!(processes.signal(pid, false), "its SIGTERM is sent");
        assert!(ends(pid), "gone after its SIGTERM");
    } else {
        assert!(!processes.signal(pid, false), "no SIGTERM to send");
        assert!(processes.started(pid).is_some(), "it runs on");
        assert!(processes.signal(pid, true), "ended instead");
        assert!(ends(pid), "gone once ended");
    }
    // Not reaped (no one waits for it): there, without a start time; or reaped, not there at all
    let _ = processes.exists(pid);
    // Without a log, its output goes nowhere; a SIGKILL ends it too
    let quiet = processes
        .start_detached(&sleeper_line(), Path::new("."), None)
        .unwrap();
    assert!(processes.signal(quiet, true));
    assert!(ends(quiet));
    assert!(!processes.signal(u32::MAX, true), "no such process");
}

#[test]
fn a_program_or_a_log_that_cant_be_had_is_refused() {
    let dir = TestDir::new();
    let missing = CommandLine::of(&dir.path().join("no-such-program"), [""; 0]);
    // Each named as atm shows a path, `/` between every part (T-480, ATM-995)
    let refused = SystemProcesses
        .start_detached(&missing, dir.path(), None)
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with(&format!("can't start {}: ", missing.program.shown())),
        "{refused}"
    );
    let unwritable = dir.path().join("no-such-folder").join("log");
    let refused = SystemProcesses
        .start_detached(&sleeper_line(), dir.path(), Some(&unwritable))
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with(&format!("{}: ", unwritable.shown())),
        "{refused}"
    );
}

/// A port that answers nothing in time, or nothing listening, is no atm server; one answering whoami as an atm server
/// is, asked its route
#[test]
fn a_port_is_an_atm_server_only_when_it_answers_as_one() {
    use std::io::{Read, Write};
    let silent = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = silent.local_addr().unwrap().port();
    assert!(
        SystemProcesses
            .whoami(port, Duration::from_millis(200))
            .is_none()
    );
    drop(silent);
    assert!(
        SystemProcesses
            .whoami(port, Duration::from_millis(200))
            .is_none()
    );
    let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = server.local_addr().unwrap().port();
    let answering = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut asked = [0u8; 512];
        let read = stream.read(&mut asked).unwrap();
        let body = format!(r#"{{"atm": true, "pid": 7, "port": {port}}}"#);
        write!(stream, "HTTP/1.0 200 OK\r\n\r\n{body}").unwrap();
        String::from_utf8_lossy(&asked[..read]).into_owned()
    });
    let identity = SystemProcesses
        .whoami(port, Duration::from_secs(5))
        .expect("an atm server");
    assert_eq!((identity.pid, identity.port), (7, port));
    assert!(
        answering
            .join()
            .unwrap()
            .starts_with("GET /__atm/whoami HTTP/1.0\r\n")
    );
}
