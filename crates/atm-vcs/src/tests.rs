//! atm-vcs' unit tests: what it works out without running git. Its tests through git, on throwaway repositories, are
//! `integration_tests`.

use super::*;
use crate::paths::normalize;

/// ATM-929: the version control a configuration names (git when it names none), of the working copy at its root;
/// one atm doesn't know, or one nowhere, refused
#[test]
fn only_git_is_a_version_control_atm_knows() {
    let config = |vcs: &str| {
        ProjectConfig::of(atm_common::ConfigValues::of(&[(VCS_KEY, vcs)]).unwrap())
            .at(Path::new("/work/app"))
    };
    assert_eq!(
        VcsKind::of(&ProjectConfig::default()).unwrap(),
        VcsKind::Git
    );
    assert_eq!(VcsKind::of(&config("git")).unwrap(), VcsKind::Git);
    assert_eq!(VcsKind::ALL.map(VcsKind::name), ["git"]);
    assert!(open(&config("git")).is_ok());
    assert_eq!(
        open(&config("hg")).err(),
        Some(Error::Invalid(
            "the version control \"hg\" isn't one atm knows (git)".into()
        ))
    );
    assert_eq!(
        open(&ProjectConfig::default()).err(),
        Some(Error::Invalid(
            "git's configuration says no working copy (no root)".into()
        ))
    );
}

/// Paths worked out by their text: normalized, relative, resolved.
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
