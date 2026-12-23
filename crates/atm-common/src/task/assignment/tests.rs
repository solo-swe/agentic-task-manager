use super::*;

const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

fn ago(minutes: u64) -> Instant {
    Instant::from_unix_seconds(1_777_622_400 - i64::try_from(minutes * 60).unwrap())
}

#[test]
fn a_worker_is_alive_until_thirty_minutes_without_a_heartbeat() {
    let cases = [(0, true), (29, true), (30, false), (90, false)];
    for (minutes, alive) in cases {
        let beat = Heartbeat::new(ago(minutes), HeartbeatSource::Command);
        assert_eq!(beat.alive_at(NOW), alive, "{minutes} min ago");
    }
    // Another machine's clock ahead: now
    let ahead = Heartbeat::new(NOW + Duration::from_mins(5), HeartbeatSource::Command);
    assert!(ahead.alive_at(NOW));
    // Dated far ahead (a forged one): no task is held by it
    let years = Heartbeat::new(
        NOW + Duration::from_hours(24 * 365),
        HeartbeatSource::Command,
    );
    assert!(!years.alive_at(NOW));
    let at_the_edge = Heartbeat::new(NOW + WORKER_GONE_AFTER, HeartbeatSource::Command);
    assert!(!at_the_edge.alive_at(NOW));
}

#[test]
fn only_a_watchs_recent_heartbeat_says_its_worker_listens() {
    let cases = [
        (HeartbeatSource::Watch, 0, true),
        (HeartbeatSource::Watch, 14, true),
        (HeartbeatSource::Watch, 15, false),
        (HeartbeatSource::Command, 0, false),
    ];
    for (from, minutes, listening) in cases {
        let beat = Heartbeat::new(ago(minutes), from);
        assert_eq!(
            beat.listening_at(NOW),
            listening,
            "{from:?} {minutes} min ago"
        );
    }
    let soon = Heartbeat::new(NOW + Duration::from_mins(5), HeartbeatSource::Watch);
    assert!(soon.listening_at(NOW));
    let years = Heartbeat::new(NOW + Duration::from_hours(24 * 365), HeartbeatSource::Watch);
    assert!(!years.listening_at(NOW));
}

#[test]
fn a_heartbeat_is_renewed_every_ten_minutes_a_watchs_first() {
    use HeartbeatSource::{Command, Watch};
    // (renewed by, renewed by now, minutes ago, due)
    let cases = [
        (Command, Command, 9, false),
        (Command, Command, 10, true),
        (Watch, Watch, 9, false),
        (Watch, Watch, 10, true),
        (Command, Watch, 0, true),
        (Watch, Command, 10, false),
        (Watch, Command, 14, false),
        (Watch, Command, 15, true),
    ];
    for (last, by, minutes, due) in cases {
        let beat = Heartbeat::new(ago(minutes), last);
        assert_eq!(
            beat.due_at(NOW, by),
            due,
            "{last:?} {minutes} min ago, by {by:?}"
        );
    }
    let ahead = Heartbeat::new(NOW + Duration::from_mins(5), Command);
    assert!(!ahead.due_at(NOW, Command));
}

#[test]
fn they_are_written_as_their_fields() {
    let worker = Assignment::new(Actor::from("claude:1"), NOW);
    assert_eq!(
        serde_json::to_value(&worker).unwrap(),
        serde_json::json!({"who": "claude:1", "since": "2026-05-01T08:00:00Z"})
    );
    assert_eq!(*worker.who(), "claude:1");
    assert_eq!(worker.since(), NOW);
    let beat = Heartbeat::new(NOW, HeartbeatSource::Watch);
    assert_eq!(
        serde_json::to_value(beat).unwrap(),
        serde_json::json!({"at": "2026-05-01T08:00:00Z", "from": "watch"})
    );
    assert_eq!((beat.at(), beat.from()), (NOW, HeartbeatSource::Watch));
}
