//! A project on no sidedb store has git carry its data, and `sync` touches nothing. A project on sidedb, synced with a
//! real remote, is tested as users run it (tests/scripts/sync.test.mjs).

use atm_db::MemoryStore;
use serde_json::json;

use super::{DataCarrier, sync};
use crate::runtime::MemoryRuntime;

#[test]
fn a_project_on_no_sidedb_store_has_git_carry_its_data() {
    let store = MemoryStore::new(Vec::new(), Vec::new(), json!({}).as_object().unwrap()).unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    assert_eq!(sync(&project).unwrap(), DataCarrier::Git);
    assert_eq!(
        serde_json::to_value(DataCarrier::Git).unwrap(),
        json!("git")
    );
}
