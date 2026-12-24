use super::*;

const T: fn(i64) -> SyncTime = SyncTime::from_unix_millis;

fn failed(at: i64) -> (SyncTime, String) {
    (T(at), "offline".to_string())
}

/// ATM-1215: offline when the latest failure is later than the latest success, to the millisecond
#[test]
fn the_state_is_offline_when_the_last_failure_is_later_than_the_last_success() {
    for (success, failure, state) in [
        (None, None, SyncState::NeverSynced),
        (None, Some(failed(1_000)), SyncState::Offline),
        (Some(T(1_000)), None, SyncState::Synced),
        (Some(T(2_000)), Some(failed(1_000)), SyncState::Synced),
        (Some(T(1_000)), Some(failed(2_000)), SyncState::Offline),
        // In one second: the order of the milliseconds decides
        (Some(T(10_200)), Some(failed(10_800)), SyncState::Offline),
        (Some(T(10_800)), Some(failed(10_200)), SyncState::Synced),
    ] {
        assert_eq!(
            SyncStatus::of(success, failure.clone(), WriteQueue::Empty).state,
            state,
            "{success:?} {failure:?}"
        );
    }
}

#[test]
fn a_status_keeps_its_times_to_the_second_its_message_and_its_writes() {
    let status = SyncStatus::of(Some(T(1_500)), Some(failed(2_999)), WriteQueue::Waiting);
    assert_eq!(status.last_success, Some(Instant::from_unix_seconds(1)));
    assert_eq!(
        status.last_failure,
        Some(SyncFailure {
            at: Instant::from_unix_seconds(2),
            message: "offline".into()
        })
    );
    assert_eq!(status.writes, WriteQueue::Waiting);
    assert_eq!(
        serde_json::to_value(&status).unwrap(),
        serde_json::json!({
            "state": "offline",
            "last_success": "1970-01-01T00:00:01Z",
            "last_failure": { "at": "1970-01-01T00:00:02Z", "message": "offline" },
            "writes": "waiting"
        })
    );
}
