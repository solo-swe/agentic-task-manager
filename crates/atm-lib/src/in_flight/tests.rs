use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use atm_common::Error;

use super::InFlight;

const GIVEN: Duration = Duration::from_secs(5);

#[test]
fn an_answer_asked_alone_is_worked_out_and_asked_again_after_worked_out_again() {
    let pages: InFlight<&str, usize> = InFlight::default();
    let worked = AtomicUsize::new(0);
    let work = || Ok(worked.fetch_add(1, Ordering::SeqCst) + 1);
    assert_eq!(pages.answer(&"p1", work).unwrap(), 1);
    assert_eq!(pages.answer(&"p1", work).unwrap(), 2);
}

#[test]
fn a_request_asking_what_another_works_out_waits_for_its_answer() {
    let pages = &InFlight::<&str, usize>::default();
    let worked = &AtomicUsize::new(0);
    let (started, on_start) = mpsc::channel();
    let (finish, on_finish) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let first = scope.spawn(move || {
            pages.answer(&"p1", || {
                started.send(()).unwrap();
                on_finish.recv_timeout(GIVEN).unwrap();
                Ok(worked.fetch_add(1, Ordering::SeqCst) + 1)
            })
        });
        on_start.recv_timeout(GIVEN).unwrap();
        let second = scope
            .spawn(move || pages.answer(&"p1", || Ok(worked.fetch_add(1, Ordering::SeqCst) + 1)));
        std::thread::sleep(Duration::from_millis(100));
        finish.send(()).unwrap();
        assert_eq!(first.join().unwrap().unwrap(), 1);
        assert_eq!(second.join().unwrap().unwrap(), 1, "the first's answer");
    });
    assert_eq!(worked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_refusal_is_the_answer_of_every_request_that_waited_for_it() {
    let pages = &InFlight::<&str, usize>::default();
    let (started, on_start) = mpsc::channel();
    let (finish, on_finish) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        let first = scope.spawn(move || {
            pages.answer(&"p1", || {
                started.send(()).unwrap();
                on_finish.recv_timeout(GIVEN).unwrap();
                Err(Error::failed("unreadable"))
            })
        });
        on_start.recv_timeout(GIVEN).unwrap();
        let second = scope.spawn(move || pages.answer(&"p1", || Ok(7)));
        std::thread::sleep(Duration::from_millis(100));
        finish.send(()).unwrap();
        assert!(first.join().unwrap().is_err());
        assert_eq!(
            second.join().unwrap().unwrap_err().to_string(),
            "unreadable"
        );
    });
    assert_eq!(pages.answer(&"p1", || Ok(7)).unwrap(), 7, "not kept");
}

#[test]
fn requests_asking_different_things_never_wait_for_each_other() {
    let pages = &InFlight::<&str, usize>::default();
    let (other_answered, on_other) = mpsc::channel();
    std::thread::scope(|scope| {
        let first = scope.spawn(move || {
            pages.answer(&"p1", || {
                on_other.recv_timeout(GIVEN).unwrap();
                Ok(1)
            })
        });
        let other = pages.answer(&"p2", || Ok(2)).unwrap();
        other_answered.send(other).unwrap();
        assert_eq!(first.join().unwrap().unwrap(), 1);
    });
}
