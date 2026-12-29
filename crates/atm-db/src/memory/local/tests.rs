use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atm_common::{CoordinationRecord, Revision, TaskId};
use serde_json::json;

use super::MemoryLocalRecord;
use crate::local_record::LocalRecord;
use crate::working::{WorkLocation, WorkingCopy};

#[test]
fn a_record_is_seeded_with_claims_and_working_copies() {
    let copies = vec![WorkingCopy {
        path: "/wt/main".into(),
        branch: None,
        main: true,
    }];
    let local = MemoryLocalRecord::default()
        .with_copies(copies.clone())
        .with_claims(
            json!({"claims": {"T-1": {"task": "T-1"}}})
                .as_object()
                .unwrap(),
        );
    assert_eq!(local.working_copies(), copies);
    assert_eq!(local.here(), WorkLocation::default(), "in no working copy");
    let here = WorkLocation {
        worktree: atm_common::WorktreePath::parse("/wt/main").ok(),
        branch: atm_common::BranchName::parse("main").ok(),
    };
    assert_eq!(local.clone().at(here.clone()).here(), here);
    assert!(local.read().claim(&TaskId::parse("T-1").unwrap()).is_some());
    let odd = MemoryLocalRecord::default().with_claims(json!({"claims": 1}).as_object().unwrap());
    assert_eq!(json!(odd.read()), json!(CoordinationRecord::default()));
}

#[test]
fn a_change_is_kept_counted_and_told_only_when_it_changed_anything() {
    let local = MemoryLocalRecord::default();
    let told = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&told);
    let subscription = local
        .subscribe(Arc::new(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        }))
        .unwrap();
    assert_eq!(local.revision(), Some(Revision::counted(0)));
    local.write(local.hold().unwrap()).unwrap();
    assert_eq!(
        (local.revision(), told.load(Ordering::Relaxed)),
        (Some(Revision::counted(0)), 0),
        "nothing changed"
    );
    let mut held = local.hold().unwrap();
    held.record.set_hint("archive", "2026-05-01");
    local.write(held).unwrap();
    assert_eq!(local.read().hint("archive"), Some("2026-05-01"));
    assert_eq!(
        (local.revision(), told.load(Ordering::Relaxed)),
        (Some(Revision::counted(1)), 1)
    );
    assert_eq!(local.clone().read().hint("archive"), Some("2026-05-01"));
    drop(subscription);
    let mut held = local.hold().unwrap();
    held.record.set_hint("archive", "2026-06-01");
    local.write(held).unwrap();
    assert_eq!(told.load(Ordering::Relaxed), 1, "no one left to tell");
}
