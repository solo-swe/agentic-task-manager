use std::time::Duration;

use super::*;

fn at(text: &str) -> Instant {
    text.parse().unwrap()
}

/// A time is read and written as atm writes it, so a file read and written again is unchanged
#[test]
fn a_time_is_read_and_written_as_atm_writes_it() {
    let time = at("2026-05-01T08:30:00Z");
    assert_eq!(time.unix_seconds(), 1_777_624_200);
    assert_eq!(time.to_string(), "2026-05-01T08:30:00Z");
    assert_eq!(Instant::EPOCH.to_string(), "1970-01-01T00:00:00Z");
    assert_eq!(
        Instant::from_unix_seconds(-1).to_string(),
        "1969-12-31T23:59:59Z"
    );
    assert_eq!(serde_json::to_value(time).unwrap(), "2026-05-01T08:30:00Z");
    let read: Instant = serde_json::from_value(serde_json::json!("2026-05-01T08:30:00Z")).unwrap();
    assert_eq!(read, time);
}

/// Any other text is no time: refused with what it was, by parsing and by serde alike
#[test]
fn a_text_that_isnt_a_time_is_refused() {
    for bad in [
        "",
        "soon",
        "2026-05-01",
        "2026-05-01T08:30:00",
        "2026-05-01T08:30:00.5Z",
        "2025-02-29T00:00:00Z",
    ] {
        assert_eq!(Instant::parse(bad), None, "{bad}");
        let error = bad.parse::<Instant>().unwrap_err();
        assert!(error.to_string().contains("isn't a time"), "{error}");
        assert!(serde_json::from_value::<Instant>(serde_json::json!(bad)).is_err());
    }
    assert!(
        serde_json::from_value::<Instant>(serde_json::json!(5)).is_err(),
        "not text"
    );
}

/// Times are ordered and moved by durations, in whole seconds; how long one is after another is none before it
#[test]
fn times_are_ordered_and_moved_by_durations() {
    let (early, late) = (at("2026-05-01T08:00:00Z"), at("2026-05-01T08:01:30Z"));
    assert!(early < late);
    assert_eq!(early + Duration::from_secs(90), late);
    assert_eq!(late - Duration::from_secs(90), early);
    assert_eq!(
        early + Duration::from_millis(999),
        early,
        "a fraction of a second"
    );
    assert_eq!(late.duration_since(early), Some(Duration::from_secs(90)));
    assert_eq!(early.duration_since(early), Some(Duration::ZERO));
    assert_eq!(early.duration_since(late), None);
    assert_eq!(early.seconds_since(late), -90);
    assert_eq!(
        Instant::from_unix_seconds(i64::MAX) + Duration::from_secs(1),
        Instant::from_unix_seconds(i64::MAX)
    );
}

/// Calendar fields in UTC and in the local zone; due dates counted from the local day, ending at its last second
#[test]
fn calendar_fields_and_due_dates() {
    let time = at("2026-05-12T22:38:00Z");
    assert_eq!(time.civil(), (2026, 5, 12, 22, 38));
    assert_eq!(time.date(), "2026-05-12");
    assert_eq!(Instant::EPOCH.date(), "1970-01-01");
    let (year, month, day, _, _) = time.local_civil();
    let today = Date::parse(&format!("{year:04}-{month:02}-{day:02}")).unwrap();
    assert_eq!(time.days_until(&today), Some(0));
    let end = Instant::end_of_day(&today).unwrap();
    assert!(end >= time);
    assert_eq!(end.local_civil().3, 23);
    let no_day = Date::parse("2026-02-30").unwrap();
    assert_eq!(Instant::end_of_day(&no_day), None);
    assert_eq!(time.days_until(&Date::parse("2026-13-01").unwrap()), None);
}

/// A time written by hand in RFC 3339 is read to the second, an offset taken off, a missing one as UTC
#[test]
fn a_time_written_by_hand_is_read_as_rfc_3339() {
    for (text, read) in [
        ("2026-05-01T08:30:00Z", Some("2026-05-01T08:30:00Z")),
        ("2026-05-01T10:30:00+02:00", Some("2026-05-01T08:30:00Z")),
        ("2026-05-01T08:30:00.75Z", Some("2026-05-01T08:30:00Z")),
        ("2026-05-01T08:30:00", Some("2026-05-01T08:30:00Z")),
        ("2026-05-01", Some("2026-05-01T00:00:00Z")),
        ("08:30:00", None),
        ("yesterday", None),
        ("", None),
    ] {
        assert_eq!(
            Instant::parse_rfc3339(text)
                .map(|at| at.to_string())
                .as_deref(),
            read,
            "{text}"
        );
    }
}

/// A reading of the system's clock is the time it says, to the second, before 1970 too
#[test]
fn a_system_time_is_the_time_it_says_to_the_second() {
    let reading = std::time::UNIX_EPOCH + Duration::from_millis(1_777_624_200_900);
    assert_eq!(Instant::from(reading), at("2026-05-01T08:30:00Z"));
    assert_eq!(Instant::from(std::time::UNIX_EPOCH), Instant::EPOCH);
    let before = std::time::UNIX_EPOCH - Duration::from_secs(60);
    assert_eq!(Instant::from(before).to_string(), "1969-12-31T23:59:00Z");
}

/// Milliseconds (the dashboard's) and nanoseconds (a file stamp's) since 1970 are read to the second, a fraction of
/// one dropped towards the earlier second; a time is given back in milliseconds whole
#[test]
fn milliseconds_and_nanoseconds_since_1970_are_read_to_the_second() {
    let half_past = at("2026-05-01T08:30:00Z");
    assert_eq!(Instant::from_unix_millis(1_777_624_200_900), half_past);
    assert_eq!(Instant::from_unix_millis(-1), at("1969-12-31T23:59:59Z"));
    assert_eq!(half_past.unix_millis(), 1_777_624_200_000);
    assert_eq!(
        Instant::from_unix_millis(half_past.unix_millis()),
        half_past
    );
    assert_eq!(
        Instant::from_unix_nanos(1_777_624_200_999_999_999),
        half_past
    );
    assert_eq!(Instant::from_unix_nanos(0), Instant::EPOCH);
    assert_eq!(
        Instant::from_unix_nanos(u128::MAX),
        Instant::from_unix_seconds(i64::MAX),
        "past i64's seconds, the latest time"
    );
}

#[test]
fn now_is_a_time_after_atms_first() {
    assert!(Instant::now() > at("2023-11-14T22:13:20Z"));
    assert!(Instant::real_now() > at("2023-11-14T22:13:20Z"));
}
