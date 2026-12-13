//! The workspaces' files watched by the file system, for real. Through its files alone, the backend's tests are
//! `tests`.

use std::time::Duration;

use atm_common::{ProjectEntry, ProjectId, WorkspaceId};

use super::FileWorkspaceStore;
use crate::test_support::{quiet, told};
use crate::workspace_store::WorkspaceStore;
use atm_common::test_dir::TestDir;

/// T-555: the subscription tells when a workspace's list changes, and when a workspace is made; nothing once dropped
#[test]
fn a_subscription_tells_when_a_list_or_the_workspaces_change() {
    let dir = TestDir::new();
    let store = FileWorkspaceStore::at(dir.path(), None);
    let default = WorkspaceId::default_workspace();
    store.update(&default, &mut |_| Ok(true)).unwrap();
    let (on_change, received) = told();
    let subscription = store.subscribe(on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    store
        .update(&default, &mut |record| {
            record.add(ProjectEntry::new(
                &ProjectId::parse("one").unwrap(),
                "one",
                "/w/one",
                atm_common::Instant::parse("2026-12-10T00:00:00Z").unwrap(),
            ));
            Ok(true)
        })
        .unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the list's change");
    let _ = quiet(&received);
    assert!(store.create(&WorkspaceId::parse("work").unwrap()).unwrap());
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of a workspace made");
    drop(subscription);
    std::thread::sleep(Duration::from_millis(100));
    store
        .update(&default, &mut |record| {
            Ok(!record.take(|_| true).is_empty())
        })
        .unwrap();
    assert!(quiet(&received), "nothing once dropped");
}
