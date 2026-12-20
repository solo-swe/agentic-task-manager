use atm_common::Revision;
use serde_json::json;

use super::{CopyStamp, StoreStamp};
use crate::working::WorkingCopy;

/// A part after `writes` writes
fn at(writes: u64) -> Revision {
    Revision::counted(writes)
}

#[test]
fn a_store_without_data_has_no_task_data() {
    let none = StoreStamp::default();
    assert!(!none.has_tasks());
    assert_eq!(none.task_data(), (None, None));
    let some = StoreStamp {
        tasks: Some(at(1)),
        archive: Some(at(2)),
        claims: Some(at(3)),
        ..StoreStamp::default()
    };
    assert!(some.has_tasks());
    // The claims aren't the task data
    assert_eq!(some.task_data(), (Some(at(1)), Some(at(2))));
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
            "archive": null,
            "claims": null,
            "head": "4",
            "copies": [[{"path": "/p", "branch": "main", "main": true}, "1"]],
            "inbox": null,
            "size": 10
        })
        .to_string()
    );
}
