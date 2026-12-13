//! The paths and pathspecs git is given, worked out without git; the diffs asked of a scripted git (`scripted`).

mod scripted;

use super::{pathspec, plain};
use std::path::Path;

#[test]
fn git_gets_paths_without_the_extended_prefix() {
    // (path, as git gets it)
    for (path, plain_path) in [
        (r"\\?\C:\Temp\repo", r"C:\Temp\repo"),
        (r"\\?\UNC\host\share\repo", r"\\host\share\repo"),
        ("/tmp/repo", "/tmp/repo"),
        (r"C:\Temp\repo", r"C:\Temp\repo"),
    ] {
        assert_eq!(plain(Path::new(path)), Path::new(plain_path), "{path}");
    }
}

#[test]
fn a_pathspec_leaves_out_its_folders_and_is_none_when_nothing_is_left_out() {
    assert_eq!(pathspec(&[]), Vec::<String>::new());
    assert_eq!(
        pathspec(&[".agentic-task-manager", "target"]),
        [
            "--",
            ".",
            ":(exclude).agentic-task-manager",
            ":(exclude)target"
        ]
    );
}
