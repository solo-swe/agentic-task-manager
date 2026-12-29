use atm_common::project_config::STORE_KEY;
use atm_common::{ConfigValues, ProjectConfig};

use super::{DEFAULT_STORE, store_key};

#[test]
fn a_configuration_names_its_store_or_gets_the_default() {
    assert_eq!(store_key(&ProjectConfig::default()), DEFAULT_STORE);
    let named = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, "sidedb")]).unwrap());
    assert_eq!(store_key(&named), "sidedb");
}
