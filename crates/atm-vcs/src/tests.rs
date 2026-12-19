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
    let git = || crate::git::test_support::scripted(&std::sync::Arc::default());
    assert!(open(&config("git"), git()).is_ok());
    assert_eq!(
        open(&config("hg"), git()).err(),
        Some(Error::Invalid(
            "the version control \"hg\" isn't one atm knows (git)".into()
        ))
    );
    assert_eq!(
        open(&ProjectConfig::default(), git()).err(),
        Some(Error::Invalid(
            "git's configuration says no working copy (no root)".into()
        ))
    );
}

/// The clone's data folder: `atm/` in git's common folder, from this root when git names it relatively (a clone's
/// own `.git`) and as named when elsewhere (a worktree's, the clone's); none outside a repository
#[test]
fn the_clones_data_folder_is_atm_in_gits_common_folder() {
    use atm_fs::git::scripted::ScriptedGit;
    let at = |answer: Option<&str>| {
        let asked = ["rev-parse", "--git-common-dir"];
        let git = match answer {
            Some(common) => ScriptedGit::new().answers(&asked, &format!("{common}\n")),
            None => ScriptedGit::new().fails(&asked, 128, "fatal: not a git repository"),
        };
        crate::git::test_support::vcs(&std::sync::Arc::new(git)).data_folder()
    };
    let root = crate::git::test_support::vcs(&std::sync::Arc::new(ScriptedGit::new()))
        .root
        .clone();
    assert_eq!(at(Some(".git")), Some(root.join(".git").join("atm")));
    let elsewhere = root.join("elsewhere").join(".git");
    assert_eq!(
        at(Some(elsewhere.to_str().unwrap())),
        Some(elsewhere.join("atm"))
    );
    assert_eq!(at(None), None);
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
    assert_eq!(normalize(Path::new("/r/./a/.")), PathBuf::from("/r/a"));
    // Only a leading `.` is a part of its own
    assert_eq!(normalize(Path::new("./a")), PathBuf::from("a"));
}

/// A path's links resolved through the folders that exist; one with no folder that does is only normalized
#[test]
fn a_path_is_real_from_its_nearest_existing_folder() {
    let dir = atm_common::test_dir::TestDir::new();
    assert_eq!(real_path(dir.path()), dir.path());
    assert_eq!(
        real_path(&dir.path().join("new/../a/b.md")),
        dir.path().join("a").join("b.md")
    );
    assert_eq!(
        real_path(Path::new("no-such/./x")),
        PathBuf::from("no-such/x")
    );
}
