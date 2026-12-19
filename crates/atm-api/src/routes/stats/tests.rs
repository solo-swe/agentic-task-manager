//! The stats route on a project in memory: the slice and the period read from the query, atm-lib's figures answered
//! untagged, and the refusals by their kind.

use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use atm_lib::runtime::MemoryRuntime;

use crate::routes::test_support::{answer, project, query};

#[test]
fn the_slice_and_the_period_come_from_the_query() {
    let q = stats_query(&query("tasks=T-1,T-2&tasks=ATM-3&from=10&to=20&x=y")).unwrap();
    assert_eq!(
        q.tasks.unwrap().into_iter().collect::<Vec<_>>(),
        ["ATM-3", "T-1", "T-2"]
    );
    assert_eq!((q.from, q.to), (Some(10), Some(20)));
    // None given: the whole project, all time; a blank value is no value, as on every route (the dashboard asks for
    // no slice of none: it shows that no task matches)
    let all = stats_query(&query("")).unwrap();
    assert!(all.tasks.is_none() && all.from.is_none() && all.to.is_none());
    assert_eq!(stats_query(&query("tasks=")).unwrap().tasks, None);
    // A period of one instant is one
    assert!(stats_query(&query("from=5&to=5")).is_ok());
}

#[test]
fn a_period_that_isnt_one_is_refused() {
    for bad in ["from=soon", "to=1.5", "from=20&to=10"] {
        assert!(
            matches!(stats_query(&query(bad)), Err(Error::Invalid(_))),
            "{bad}"
        );
    }
}

#[test]
fn the_stats_are_atm_libs_for_the_slice_untagged_and_a_bad_query_400() {
    let member = MemoryRuntime::of(project(&json!([
        {"id": "T-1", "name": "One", "status": "done"},
        {"id": "T-2", "name": "Two", "status": "todo"}
    ])))
    .member("p1");
    let whole = answer(get_stats(&member, &query("")));
    assert_eq!(whole.status, StatusCode::OK);
    assert_eq!(whole.tag(), "", "never cached: it runs to now");
    let sliced = answer(get_stats(&member, &query("tasks=T-1")));
    assert_eq!(sliced.status, StatusCode::OK);
    assert_ne!(
        whole.unstamped(),
        sliced.unstamped(),
        "the slice is atm-lib's to count"
    );
    let bad = answer(get_stats(&member, &query("from=x")));
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad.error(), "from: a time in ms since 1970, not x");
}

#[test]
fn task_data_too_large_is_413() {
    let mut member =
        MemoryRuntime::of(project(&json!([{"id": "T-1", "name": "One"}]))).member("p1");
    member.stamp = StoreStamp {
        size: MAX_SERVED_BYTES.next(),
        ..member.stamp.clone()
    };
    let refused = answer(get_stats(&member, &query("")));
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(refused.json(), json!({"error": "larger than 100 MB"}));
}
