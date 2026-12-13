//! A folder and git, for real.

use super::{ensure_archive_merge, ensure_merge_driver, in_git};

#[test]
fn outside_git_there_is_nothing_to_set_up() {
    let dir = atm_common::test_dir::TestDir::new();
    let paths = super::super::paths::find_paths(dir.path(), &crate::git::Git::system()).unwrap();
    if !in_git(&paths) {
        assert!(!ensure_merge_driver(&paths).unwrap());
        assert!(!ensure_archive_merge(&paths).unwrap());
    }
}
