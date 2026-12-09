//! The merge driver's command and the paths git is given, worked out without git.

use std::path::Path;

use super::{launcher_command, rel};

#[test]
fn the_launcher_is_quoted_for_the_shell() {
    let command = launcher_command();
    assert!(command.starts_with('\'') && command.ends_with("' db merge-driver %O %A %B %P"));
}

#[test]
fn a_path_is_given_to_git_from_the_root_with_slashes() {
    assert_eq!(rel(Path::new("/p"), Path::new("/p/a/b")), "a/b");
    assert_eq!(rel(Path::new("/p"), Path::new("/p")), "");
    assert_eq!(rel(Path::new("/p"), Path::new("/q")), "/q");
}
