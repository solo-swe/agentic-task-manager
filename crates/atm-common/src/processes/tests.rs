use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{CommandLine, Ending, FakeProcesses, ProcessIdentity, Processes, StartedProcess};
use crate::{Instant, ServerIdentity};

fn line(program: &str, arguments: &[&str]) -> CommandLine {
    CommandLine::of(Path::new(program), arguments.iter().copied())
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn server(pid: u32, port: u16) -> ServerIdentity {
    ServerIdentity {
        pid,
        port,
        version: None,
        build: None,
        checkout: None,
        home: None,
        folder: None,
    }
}

#[test]
fn a_command_line_sets_no_variables_unless_given_them_in_their_order() {
    assert_eq!(line("/usr/bin/atm", &["_serve"]).environment, []);
    let given = line("/usr/bin/atm", &["_serve"])
        .with_variable("MALLOC_ARENA_MAX", "2")
        .with_variable("LANG", "C");
    assert_eq!(
        given.environment,
        [
            super::EnvironmentVariable {
                name: "MALLOC_ARENA_MAX".into(),
                value: "2".into(),
            },
            super::EnvironmentVariable {
                name: "LANG".into(),
                value: "C".into(),
            },
        ]
    );
    assert!(
        given.is_atm_server(),
        "its variables don't change what it runs"
    );
}

#[test]
fn an_atm_server_is_atms_program_serving() {
    for (program, arguments, server) in [
        ("/usr/bin/atm", &["_serve", "/state", "8080"][..], true),
        ("C:/atm/atm.exe", &["_serve"][..], true),
        ("/usr/bin/atm", &["service"][..], false),
        ("/usr/bin/atm", &[][..], false),
        ("/usr/bin/python", &["_serve"][..], false),
        ("/usr/bin/atmosphere", &["_serve"][..], false),
    ] {
        assert_eq!(
            line(program, arguments).is_atm_server(),
            server,
            "{program} {arguments:?}"
        );
    }
}

#[test]
fn a_process_is_its_pid_and_its_start_time() {
    let processes = FakeProcesses::default().with_process(7, at("2026-01-01T00:00:00Z"), None);
    let found = ProcessIdentity::find(&processes, 7).unwrap();
    assert_eq!(found.started, at("2026-01-01T00:00:00Z"));
    assert!(found.alive(&processes));
    assert!(ProcessIdentity::find(&processes, 8).is_none());
    let later = ProcessIdentity {
        started: at("2026-01-01T00:00:01Z"),
        ..found
    };
    assert!(!later.alive(&processes));
    assert!(
        !later.signal(&processes, true),
        "another start time: never signaled"
    );
    assert_eq!(processes.signals(), [] as [(u32, bool); 0]);
    assert!(found.signal(&processes, false));
    assert!(!found.alive(&processes) && !found.signal(&processes, false));
    assert_eq!(processes.signals(), [(7, false)]);
}

#[test]
fn a_fake_process_is_found_by_its_pid_until_a_signal_ends_it() {
    let processes = FakeProcesses::default()
        .with_process(
            7,
            at("2026-01-01T00:00:00Z"),
            Some(line("/bin/atm", &["_serve"])),
        )
        .with_process(8, at("2026-01-01T00:00:00Z"), None)
        .ending_on(8, Ending::Kill)
        .with_process(9, at("2026-01-01T00:00:00Z"), None)
        .ending_on(9, Ending::Never)
        .with_process(10, at("2026-01-01T00:00:00Z"), None)
        .ended(10)
        .ending_on(99, Ending::Never)
        .ended(99)
        .with_server(8080, server(7, 8080));
    assert_eq!(processes.started(7), Some(at("2026-01-01T00:00:00Z")));
    assert_eq!(
        processes.command_line(7),
        Some(line("/bin/atm", &["_serve"]))
    );
    assert_eq!(processes.command_line(8), None, "its program unread");
    assert_eq!(processes.command_line(5), None);
    assert!(processes.exists(10) && !processes.runs(10));
    assert!(!processes.exists(5) && !processes.signal(5, false));
    assert_eq!(
        processes.whoami(8080, Duration::ZERO),
        Some(server(7, 8080))
    );
    assert!(processes.signal(7, false));
    assert!(!processes.runs(7));
    assert_eq!(processes.whoami(8080, Duration::ZERO), None);
    assert!(processes.signal(8, false) && processes.runs(8));
    assert!(processes.signal(8, true) && !processes.runs(8));
    assert!(processes.signal(9, true) && processes.runs(9));
    assert_eq!(
        processes.signals(),
        [(7, false), (8, false), (8, true), (9, true)]
    );
    processes.end(9);
    assert!(!processes.exists(9));
}

#[test]
fn a_fake_start_adds_a_process_running_what_it_was_given() {
    let processes = FakeProcesses::default().starting_at(at("2026-05-01T08:00:00Z"));
    let serve = line("/bin/atm", &["_serve"]);
    let pid = processes
        .start_detached(&serve, Path::new("/state"), Some(Path::new("/state/log")))
        .unwrap();
    assert_eq!(processes.started(pid), Some(at("2026-05-01T08:00:00Z")));
    assert_eq!(processes.command_line(pid), Some(serve.clone()));
    let started = processes.started_processes();
    assert_eq!(
        (
            started[0].pid,
            &started[0].folder,
            started[0].log.as_deref()
        ),
        (pid, &PathBuf::from("/state"), Some(Path::new("/state/log")))
    );
    let second = processes
        .start_detached(&serve, Path::new("/"), None)
        .unwrap();
    assert_eq!((pid, second), (1000, 1001), "each its own pid");
    assert_eq!(processes.started_processes()[1].log, None);
    processes.serve(9000, server(pid, 9000));
    assert!(processes.whoami(9000, Duration::ZERO).is_some());
    processes.stop_serving(9000);
    assert!(processes.whoami(9000, Duration::ZERO).is_none());
    let refusing = FakeProcesses::default().failing_to_start();
    assert!(
        refusing
            .start_detached(&serve, Path::new("/"), None)
            .is_err()
    );
    assert_eq!(refusing.started_processes(), [] as [StartedProcess; 0]);
}

#[test]
fn a_fake_says_who_runs_atm() {
    let plain = FakeProcesses::default();
    assert_eq!((plain.shell(), plain.user()), (0, None));
    assert_eq!(plain.started_processes()[..], []);
    let processes = FakeProcesses::default().run_from(41).as_user(501);
    assert_eq!((processes.shell(), processes.user()), (41, Some(501)));
}
