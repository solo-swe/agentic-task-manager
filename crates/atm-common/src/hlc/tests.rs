use serde_json::json;

use super::{FieldClocks, Hlc, ReplicaId};
use crate::Instant;

fn replica(text: &str) -> ReplicaId {
    ReplicaId::parse(text).unwrap()
}

fn clock(text: &str) -> Hlc {
    Hlc::parse(text).unwrap()
}

fn at(seconds: i64) -> Instant {
    Instant::from_unix_seconds(seconds)
}

#[test]
fn a_change_later_than_the_latest_clock_should_take_its_wall_time_with_a_count_of_zero() {
    let latest = clock("4000.7@aa");
    assert_eq!(
        Hlc::after(at(5), Some(&latest), &replica("bb")),
        clock("5000.0@bb")
    );
    assert_eq!(Hlc::after(at(5), None, &replica("bb")), clock("5000.0@bb"));
}

#[test]
fn a_clock_more_than_a_minute_after_the_wall_time_should_be_far_ahead_of_it() {
    for (wall, far) in [
        ("70000.0@aa", false),
        ("70001.0@aa", true),
        ("9999999.0@aa", true),
        ("10000.0@aa", false),
    ] {
        assert_eq!(clock(wall).far_ahead_of(at(10)), far, "{wall}");
    }
}

#[test]
fn a_clocks_wall_time_should_say_its_moment_how_far_it_is_after_now_and_whether_it_is_later() {
    let ahead = clock("90500.3@aa");
    assert_eq!(ahead.moment(), at(90));
    assert_eq!(ahead.seconds_after(at(10)), Some(80));
    assert_eq!(ahead.seconds_after(at(100)), None);
    assert!(ahead.wall_after(&clock("90000.9@bb")));
    assert!(
        !ahead.wall_after(&clock("90500.0@bb")),
        "counted on from it, the same wall time"
    );
}

#[test]
fn a_change_at_or_before_the_latest_clock_should_count_on_from_it() {
    let latest = clock("5000.7@aa");
    assert_eq!(
        Hlc::after(at(5), Some(&latest), &replica("bb")),
        clock("5000.8@bb")
    );
    assert_eq!(
        Hlc::after(at(2), Some(&latest), &replica("bb")),
        clock("5000.8@bb"),
        "a wall clock stepped back"
    );
}

#[test]
fn clocks_should_order_by_wall_time_then_count_then_replica() {
    let mut clocks = [
        clock("2000.0@aa"),
        clock("1000.1@aa"),
        clock("1000.0@bb"),
        clock("1000.0@aa"),
        clock("1000.0@"),
    ];
    clocks.sort();
    let texts: Vec<String> = clocks.iter().map(ToString::to_string).collect();
    assert_eq!(
        texts,
        [
            "1000.0@",
            "1000.0@aa",
            "1000.0@bb",
            "1000.1@aa",
            "2000.0@aa"
        ]
    );
}

#[test]
fn a_clocks_ordered_text_should_sort_as_the_clocks_do_and_read_back_the_same() {
    let mut clocks = [
        clock("1000.10@aa"),
        clock("1000.9@aa"),
        clock("999.0@bb"),
        clock("18446744073709551615.4294967295@aa"),
        clock("1000.9@"),
    ];
    clocks.sort();
    let mut texts: Vec<String> = clocks.iter().map(Hlc::ordered_text).collect();
    let in_clock_order = texts.clone();
    texts.sort();
    assert_eq!(texts, in_clock_order);
    assert_eq!(texts[0], "00000000000000000999.0000000000@bb");
    for (text, clock) in texts.iter().zip(&clocks) {
        assert_eq!(Hlc::parse(text).as_ref(), Some(clock));
    }
}

#[test]
fn a_clock_should_write_as_its_text_and_read_back_the_same() {
    let written = clock("1798617977000.3@0193a1b2-c3d4");
    assert_eq!(
        serde_json::to_value(&written).unwrap(),
        json!("1798617977000.3@0193a1b2-c3d4")
    );
    assert_eq!(
        serde_json::from_value::<Hlc>(json!("1798617977000.3@0193a1b2-c3d4")).unwrap(),
        written
    );
}

#[test]
fn text_that_isnt_a_clock_should_read_as_none() {
    for text in [
        "",
        "1000.0",
        "1000@aa",
        "x.0@aa",
        "1000.y@aa",
        ".0@aa",
        "1000.@aa",
        "1000.0@AA",
        "1000.0@a@b",
        "-1000.0@aa",
        "99999999999999999999.0@aa",
    ] {
        assert_eq!(Hlc::parse(text), None, "{text:?}");
    }
    assert!(serde_json::from_value::<Hlc>(json!(7)).is_err());
    assert!(serde_json::from_value::<Hlc>(json!("soon")).is_err());
}

#[test]
fn a_field_written_before_clocks_should_take_its_records_written_time_and_no_replica() {
    assert_eq!(Hlc::before_clocks(Some(at(3))), clock("3000.0@"));
    assert_eq!(Hlc::before_clocks(None), clock("0.0@"));
    assert_eq!(Hlc::before_clocks(Some(at(-3))), clock("0.0@"));
    assert!(Hlc::before_clocks(Some(at(3))) < clock("3000.0@aa"));
}

#[test]
fn field_clocks_should_keep_the_readable_clocks_and_leave_out_the_rest() {
    let clocks: FieldClocks = serde_json::from_value(json!({
        "status": "1000.0@aa",
        "name": "soon",
        "priority": 7,
        "labels": "2000.1@bb",
    }))
    .unwrap();
    assert_eq!(clocks.of("status"), Some(&clock("1000.0@aa")));
    assert_eq!(clocks.of("name"), None);
    assert_eq!(clocks.of("priority"), None);
    assert_eq!(clocks.latest(), Some(&clock("2000.1@bb")));
    assert_eq!(
        serde_json::to_value(&clocks).unwrap(),
        json!({"labels": "2000.1@bb", "status": "1000.0@aa"})
    );
    assert!(serde_json::from_value::<FieldClocks>(json!("1000.0@aa")).is_err());
}

#[test]
fn field_clocks_set_should_replace_a_fields_clock_and_empty_ones_hold_none() {
    let mut clocks = FieldClocks::default();
    assert!(clocks.is_empty());
    assert_eq!(clocks.latest(), None);
    clocks.set("status", clock("1000.0@aa"));
    clocks.set("status", clock("2000.0@aa"));
    assert_eq!(clocks.of("status"), Some(&clock("2000.0@aa")));
    assert!(!clocks.is_empty());
}

#[test]
fn a_new_replica_id_should_differ_from_every_other_and_read_back_as_itself() {
    let one = ReplicaId::new();
    let two = ReplicaId::new();
    assert_ne!(one, two);
    assert_eq!(ReplicaId::parse(one.as_str()), Some(one));
    assert_eq!(ReplicaId::parse(""), Some(ReplicaId::default()));
    for not_one in ["AB", "a b", "a@b", "g1"] {
        assert_eq!(ReplicaId::parse(not_one), None, "{not_one:?}");
    }
}
