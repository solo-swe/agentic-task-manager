use atm_common::Revision;
use serde_json::json;

use super::{CopyStamp, StoreStamp};
use crate::working::WorkingCopy;

fn at(writes: u64) -> Revision {
    Revision::counted(writes)
}

#[test]
fn a_store_without_data_has_no_task_data() {
    assert!(!StoreStamp::default().has_tasks());
    let some = StoreStamp {
        tasks: Some(at(1)),
        claims: Some(at(3)),
        ..StoreStamp::default()
    };
    assert!(some.has_tasks());
}

#[test]
fn a_store_stamp_is_served_by_part_each_copy_as_a_pair() {
    let main = WorkingCopy {
        path: "/p".into(),
        branch: Some(atm_common::BranchName::parse("main").unwrap()),
        main: true,
    };
    let stamp = StoreStamp {
        tasks: Some(at(1)),
        head: Some(at(4)),
        copies: vec![CopyStamp(main, Some(at(1)))],
        size: atm_common::ByteCount::new(10),
        ..StoreStamp::default()
    };
    assert_eq!(
        json!(stamp).to_string(),
        json!({
            "tasks": "1",
            "claims": null,
            "head": "4",
            "copies": [[{"path": "/p", "branch": "main", "main": true}, "1"]],
            "size": 10
        })
        .to_string()
    );
}
