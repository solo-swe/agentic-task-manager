//! The stores this atm registers, and the key a configuration names.

use atm_common::project_config::STORE_KEY;
use atm_common::{ConfigValues, ProjectConfig};
use atm_db::StoreRegistry;

use super::{DEFAULT_STORE, register_known_stores, store_key};

#[test]
fn jsongit_and_sidedb_are_registered() {
    let registry = register_known_stores(StoreRegistry::default());
    assert_eq!(registry.keys().collect::<Vec<_>>(), ["json-git", "sidedb"]);
    // Each refuses a configuration that says no root, before reading anything
    for key in ["json-git", "sidedb"] {
        let refused = registry
            .open_store(key, &ProjectConfig::default())
            .err()
            .unwrap();
        assert!(
            refused.to_string().contains("says no root"),
            "{key}: {refused}"
        );
    }
}

#[test]
fn a_configuration_naming_no_store_names_jsongit() {
    assert_eq!(store_key(&ProjectConfig::default()), DEFAULT_STORE);
    assert_eq!(DEFAULT_STORE, "json-git");
    let sidedb = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, "sidedb")]).unwrap());
    assert_eq!(store_key(&sidedb), "sidedb");
}
