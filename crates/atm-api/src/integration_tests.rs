//! The server's ports and process for real: a port taken is passed over, the server listens, records itself, answers
//! whoami, and a SIGTERM stops it and removes its record.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::Duration;

use atm_common::ServerRecord;
use atm_common::dashboard::{SERVER_RECORD, whoami_request};
use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;

use crate::ports::{listen, port_in_use};
use crate::serve;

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

#[test]
fn the_server_records_itself_answers_and_stops_on_sigterm() {
    let dir = TestDir::new();
    let runtime = MemoryRuntime::default().with_state_dir(dir.path());
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let record_path = state.join(SERVER_RECORD);
    let atm = runtime.runtime();
    let first = a_free_port();
    let serving = std::thread::spawn(move || serve(&atm, first));
    let record = (0..200)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            ServerRecord::parse(&std::fs::read_to_string(&record_path).ok()?)
        })
        .expect("the server records itself");
    assert_eq!(record.server.pid, std::process::id());
    let answer = whoami_answer(record.server.port);
    assert!(answer.starts_with("HTTP/1.0 200 OK\r\n"), "{answer}");
    assert!(answer.contains(r#""atm": true"#), "{answer}");
    signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
    assert_eq!(serving.join().unwrap(), Ok(()));
    assert!(!record_path.exists(), "its record removed");
}
