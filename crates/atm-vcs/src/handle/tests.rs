//! Git as the version-control interface: each question asked through [`Vcs`] reaches git's own answer, here a git
//! that can't answer anything, so each says what it says when git can't (none, false, or an error).

use std::path::Path;
use std::sync::Arc;

use atm_common::ProjectPath;

use super::Vcs;
use crate::Rev;
use crate::git::test_support::vcs;
use atm_fs::git::scripted::ScriptedGit;

#[test]
fn every_question_goes_to_git_and_says_so_when_git_cant_answer() {
    let git = Arc::new(ScriptedGit::new());
    let handle = Vcs::from(vcs(&git));
    let rev = Rev::new("main").unwrap();
    let names = ["a.md".to_string()];
    let file = atm_common::ProjectPath::parse("a.md").unwrap();
    let files = [file.clone()];
    assert!(format!("{handle:?}").starts_with("GitVcs"));
    assert!(!handle.in_repository());
    assert_eq!(handle.shown_folder(), None);
    assert!(handle.submodule_at("lib").is_none());
    assert_eq!(
        handle.submodule_containing(&atm_common::test_path::absolute("repo/lib")),
        None
    );
    assert!(handle.in_submodule("lib/a.md").is_none());
    assert_eq!(handle.submodule_of(&file), None);
    assert_eq!(handle.file_stamp(&file), None);
    assert!(handle.read_file(&file).is_err());
    assert_eq!(handle.read_file_start(&file, 8), None);
    assert!(
        !handle.ignored(&file),
        "outside a repository nothing is ignored"
    );
    assert!(
        handle.any_not_ignored(&files),
        "outside a repository every file counts"
    );
    assert_eq!(handle.tracked(&file), None);
    assert_eq!(handle.working_state(), None);
    assert_eq!(handle.uncommitted_files(), None);
    assert_eq!(handle.listed_files(), None);
    assert!(handle.paths(&names, None).is_err());
    assert!(handle.changes_under(&["build".into()], None).is_err());
    assert!(handle.commit(&files, "m").is_err());
    assert_eq!(handle.remote_url(), None);
    assert_eq!(handle.default_base(), atm_common::BranchName::main());
    assert_eq!(handle.user(), None);
    assert_eq!(handle.head(), None);
    assert_eq!(handle.resolve(&rev), None);
    assert_eq!(handle.resolve_tree(&rev), None);
    assert!(!handle.in_history(&rev));
    assert!(handle.is_ancestor(&rev, &rev).is_err());
    assert!(handle.submodules_at(&rev).is_err());
    assert!(
        handle
            .blame(&rev, &rev, &ProjectPath::parse("a.md").unwrap())
            .is_err()
    );
    assert!(
        handle
            .line_origins(&rev, &ProjectPath::parse("a.md").unwrap())
            .is_err()
    );
    assert!(
        handle
            .blame_reverse(&rev, &rev, &ProjectPath::parse("a.md").unwrap())
            .is_err()
    );
    let first = crate::LineNumber(1);
    assert!(
        handle
            .line_history(
                &rev,
                &rev,
                &ProjectPath::parse("a.md").unwrap(),
                crate::LineRange::new(first, first).unwrap()
            )
            .is_err()
    );
    let range = crate::CommitRange {
        base: rev.clone(),
        head: rev.clone(),
    };
    assert!(handle.compare_ranges(&range, &range).is_err());
    let keep = crate::KeepName::new(&["rounds", "CR-1", "1"]).unwrap();
    assert!(handle.keep(&keep, &rev).is_err());
    assert_eq!(handle.data_folder(), None);
    assert_eq!(handle.kept(&keep), None);
    assert!(
        handle
            .file_changes(&rev, &rev, &crate::DiffOptions::default())
            .is_err()
    );
    assert!(handle.message(&rev).is_err());
    assert!(handle.commits_between(&rev, &rev).is_err());
    assert_eq!(handle.first_commit_adding("a.md"), None);
    assert_eq!(handle.blob_in(&rev, "a.md"), None);
    assert!(handle.blob_bytes(&rev).is_err());
    assert_eq!(handle.gitlink_in(&rev, "lib"), None);
    assert!(handle.diff_range(&rev, &rev, &[]).is_err());
    assert!(handle.diff_working(&rev, &[]).is_err());
    assert!(handle.diff_files(&files).is_err());
    assert!(handle.diff_between(&rev, &rev, &names, &[]).is_err());
    assert!(handle.diff_trees(&rev, &rev, &names).is_err());
    assert!(handle.empty_tree().is_err());
    assert!(handle.tree_of(&rev).is_err());
    assert!(handle.tree_after(None, "", &[]).is_err());
    assert!(handle.tree_with(&rev, &rev, &names).is_err());
    assert_eq!(handle.file_in(&rev, "a.md"), None);
    assert!(!git.asked_args().is_empty(), "each went to git");
}

#[test]
fn git_at_a_folder_is_a_version_control_of_its_own() {
    let handle = Vcs::git(
        Path::new("/nowhere"),
        crate::git::test_support::scripted(&Arc::default()),
    );
    let shared = handle.clone();
    assert!(format!("{shared:?}").contains("/nowhere"));
}
