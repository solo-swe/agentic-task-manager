use atm_common::Task;
use atm_db::MemoryStore;

use super::{SyncOutcome, sync};
use crate::runtime::MemoryRuntime;

/// A store that doesn't sync itself says its data travels with git, and nothing changes
#[test]
fn a_store_that_doesnt_sync_itself_travels_with_git() {
    let task: Task = serde_json::from_value(
        serde_json::json!({"id": "T-1", "name": "One", "type": "feature", "status": "todo"}),
    )
    .unwrap();
    let store = MemoryStore::new(vec![task], Vec::new(), &serde_json::Map::new()).unwrap();
    let mut project = MemoryRuntime::of(store).open("p1");
    assert_eq!(sync(&mut project).unwrap(), SyncOutcome::WithGit);
    assert_eq!(project.store().list_tasks().unwrap().len(), 1);
}
