//! A watch's cursor and reminder as kept: a reminder's time in seconds since 1970, a cursor without its time read as
//! an older atm wrote it.

use super::{WatchCursor, WatchReminder};
use crate::Instant;
use crate::review::ReviewRef;

#[test]
fn a_reminder_keeps_its_time_in_seconds_and_what_had_changed() {
    let at = Instant::parse("2026-05-01T08:00:00Z").unwrap();
    let reminder = WatchReminder::new(at, vec![ReviewRef("CR-1".into())]);
    assert_eq!(reminder.at(), at);
    let text = serde_json::to_string(&reminder).unwrap();
    assert_eq!(text, r#"{"at":1777622400,"changed":["CR-1"]}"#);
    assert_eq!(
        serde_json::from_str::<WatchReminder>(&text).unwrap(),
        reminder
    );
}

#[test]
fn a_cursor_without_its_time_is_an_older_atms() {
    let older: WatchCursor = serde_json::from_str(r#"{"seen":["a"],"statuses":{}}"#).unwrap();
    assert_eq!(older.written, None);
    assert!(!serde_json::to_string(&older).unwrap().contains("written"));
}
