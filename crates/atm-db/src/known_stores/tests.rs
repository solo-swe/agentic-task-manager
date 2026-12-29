use std::sync::Arc;

use atm_common::ProjectConfig;
use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use super::{DEFAULT_STORE, register_known_stores};
use crate::StoreRegistry;

pub(crate) fn known() -> StoreRegistry {
    let git = Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>);
    register_known_stores(StoreRegistry::default(), &git)
}

#[test]
fn every_store_and_the_local_record_are_registered_and_ask_for_a_root() {
    let registry = known();
    assert!(registry.keys().count() > 1);
    assert!(registry.keys().any(|key| key == DEFAULT_STORE));
    for key in registry.keys() {
        let refused = registry
            .open_store(key, &ProjectConfig::default(), None)
            .err()
            .unwrap();
        assert!(
            refused.to_string().contains("says no root"),
            "{key}: {refused}"
        );
    }
    let refused = registry
        .open_local_record(&ProjectConfig::default())
        .err()
        .unwrap();
    assert!(refused.to_string().contains("says no root"), "{refused}");
}
