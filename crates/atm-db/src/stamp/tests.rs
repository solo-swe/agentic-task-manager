use atm_common::FileStamp;
use serde_json::json;

use super::{CopyStamp, StoreStamp};
use crate::working::WorkingCopy;

/// A file of `size` bytes
const fn at(size: u64) -> FileStamp {
    FileStamp { size, modified: 7 }
}

#[test]
fn a_store_without_files_has_no_task_data() {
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
        branch: Some("main".into()),
        main: true,
    };
    let stamp = StoreStamp {
        tasks: Some(at(1)),
        head: Some(at(4)),
        copies: vec![CopyStamp(main, Some(at(1)))],
        ..StoreStamp::default()
    };
    assert_eq!(
        json!(stamp).to_string(),
        json!({
            "tasks": [1, "7"],
            "archive": null,
            "claims": null,
            "head": [4, "7"],
            "copies": [[{"path": "/p", "branch": "main", "main": true}, [1, "7"]]],
            "inbox": null
        })
        .to_string()
    );
}
