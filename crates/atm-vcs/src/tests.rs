//! atm-vcs' unit tests: what it works out without running git. Its tests through git, on throwaway repositories, are
//! `integration_tests`.

use super::*;
use crate::paths::normalize;

#[test]
fn only_git_is_a_version_control_atm_knows() {
    assert!(open(Path::new("."), "git").is_ok());
    let error = open(Path::new("."), "hg").unwrap_err();
    assert_eq!(
        error,
        Error::Invalid("the version control \"hg\" isn't one atm knows (git)".into())
    );
}

/// Paths worked out as Python does.
#[test]
fn paths_are_made_relative_as_relpath_does() {
    assert_eq!(
        relative_to(Path::new("/r/a/b.txt"), Path::new("/r")),
        "a/b.txt"
    );
    assert_eq!(relative_to(Path::new("/x"), Path::new("/r")), "../x");
    assert_eq!(relative_to(Path::new("/r"), Path::new("/r")), ".");
    assert_eq!(normalize(Path::new("/r/a/../b")), PathBuf::from("/r/b"));
}
