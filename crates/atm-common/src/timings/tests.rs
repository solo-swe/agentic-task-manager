//! A phase's time, said as one line when timings are on and not at all when they are off.

use std::time::Duration;

use super::{phase, timing_line, timings_on};

#[test]
fn a_phases_line_is_its_name_and_milliseconds_to_a_tenth() {
    assert_eq!(
        timing_line("load", Duration::from_micros(12_345)),
        "atm timing: load 12.3 ms"
    );
    assert_eq!(
        timing_line("write", Duration::ZERO),
        "atm timing: write 0.0 ms"
    );
}

#[test]
fn a_phase_is_said_only_when_timings_are_on() {
    let timer = phase("change");
    let mut said = Vec::new();
    timer.report(false, &mut said);
    assert_eq!(String::from_utf8_lossy(&said), "");
    timer.report(true, &mut said);
    let line = String::from_utf8(said).unwrap();
    assert!(line.starts_with("atm timing: change "), "{line}");
    assert!(line.ends_with(" ms\n"), "{line}");
}

/// The unit tests run without `ATM_TIMINGS`: a dropped phase says nothing
#[test]
fn without_the_variable_timings_are_off() {
    assert!(!timings_on());
    drop(phase("quiet"));
}
