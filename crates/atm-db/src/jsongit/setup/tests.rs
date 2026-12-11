//! The merge driver's command and the paths git is given, worked out without git; the task folder set up in git on a
//! scripted git (the driver registered once, `.gitattributes`' lines added and staged, nothing outside git), and what
//! git is asked of a file.

use std::path::Path;
use std::sync::Arc;

use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;
use atm_fs::git::scripted::ScriptedGit;

use super::{
    ensure_archive_merge, ensure_inbox_merge, ensure_merge_driver, ensure_review_merge, in_git,
    is_tracked, launcher_command, rel, stage,
};
use crate::jsongit::paths::{Paths, find_paths};
use crate::test_support::{outside_git, scripted};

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

/// git in a repository: `rev-parse --git-dir` answers, the driver's config not set yet (its writes' answers aren't
/// read), staging succeeding
fn in_a_repository() -> ScriptedGit {
    ScriptedGit::new()
        .answers(&["rev-parse", "--git-dir"], ".git")
        .answers_starting(&["add", "--"], "")
}

fn paths_on(dir: &TestDir, script: &Arc<ScriptedGit>) -> Paths {
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    find_paths(dir.path(), &scripted(script)).unwrap()
}

fn attributes(dir: &TestDir) -> String {
    std::fs::read_to_string(dir.path().join(TASK_DIR).join(".gitattributes")).unwrap_or_default()
}

#[test]
fn outside_git_nothing_is_set_up() {
    let dir = TestDir::new();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    assert!(!in_git(&paths));
    for ensure in [
        ensure_merge_driver,
        ensure_archive_merge,
        ensure_review_merge,
        ensure_inbox_merge,
    ] {
        assert!(!ensure(&paths).unwrap());
    }
    assert_eq!(attributes(&dir), "");
}

/// In git: the driver registered in the clone's config, pointing at this atm, and `tasks.json merge=atm` written and
/// staged; once there, neither is done again
#[test]
fn in_git_the_driver_is_registered_and_the_task_files_line_written_and_staged_once() {
    let dir = TestDir::new();
    let script = Arc::new(in_a_repository());
    let paths = paths_on(&dir, &script);
    assert!(ensure_merge_driver(&paths).unwrap());
    let asked = script.asked_args();
    let driver = launcher_command();
    assert!(asked.contains(&vec![
        "config".to_owned(),
        "merge.atm.driver".to_owned(),
        driver
    ]));
    assert!(asked.contains(&vec![
        "add".to_owned(),
        "--".to_owned(),
        ".agentic-task-manager/.gitattributes".to_owned()
    ]));
    assert!(attributes(&dir).ends_with("tasks.json merge=atm\n"));
    assert!(!ensure_merge_driver(&paths).unwrap(), "already there");
}

/// A driver registered as this atm's already: its config isn't written again
#[test]
fn a_driver_already_registered_is_left_as_it_is() {
    let dir = TestDir::new();
    let script = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--git-dir"], ".git")
            .answers(
                &["config", "--get", "merge.atm.name"],
                "atm: merge tasks.json task by task",
            )
            .answers(
                &["config", "--get", "merge.atm.driver"],
                &launcher_command(),
            )
            .answers_starting(&["add", "--"], ""),
    );
    let paths = paths_on(&dir, &script);
    ensure_merge_driver(&paths).unwrap();
    let writes = script
        .asked_args()
        .into_iter()
        .filter(|a| a[0] == "config" && a[1] != "--get")
        .count();
    assert_eq!(writes, 0);
}

/// The archive, the reviews and the inbox each add their lines when first needed, after the task files', keeping what
/// is there (a last line without a newline too), and only those missing
#[test]
fn each_kind_of_file_adds_its_lines_once_keeping_the_users() {
    let dir = TestDir::new();
    let script = Arc::new(in_a_repository());
    let paths = paths_on(&dir, &script);
    std::fs::write(
        dir.path().join(TASK_DIR).join(".gitattributes"),
        "*.md text",
    )
    .unwrap();
    assert!(ensure_archive_merge(&paths).unwrap());
    assert!(ensure_review_merge(&paths).unwrap());
    assert!(ensure_inbox_merge(&paths).unwrap());
    for again in [
        ensure_archive_merge,
        ensure_review_merge,
        ensure_inbox_merge,
    ] {
        assert!(!again(&paths).unwrap());
    }
    let text = attributes(&dir);
    assert!(text.starts_with("*.md text\n# 'atm'"), "{text}");
    assert!(text.ends_with(
        "tasks.json merge=atm\ntasks-archive.json merge=atm\nreviews/*/review.md merge=atm\nreviews/*/comments.md \
         merge=atm\ninbox.json merge=atm\ninbox-archive.json merge=atm\n"
    ));
    // A file whose last line has no newline gets one before the lines added
    std::fs::write(
        dir.path().join(TASK_DIR).join(".gitattributes"),
        "tasks.json merge=atm",
    )
    .unwrap();
    assert!(ensure_inbox_merge(&paths).unwrap());
    assert_eq!(
        attributes(&dir),
        "tasks.json merge=atm\ninbox.json merge=atm\ninbox-archive.json merge=atm\n"
    );
}

/// A `.gitattributes` that is a folder can't be read or written: said
#[test]
fn a_gitattributes_that_cant_be_written_is_an_error() {
    let dir = TestDir::new();
    let script = Arc::new(in_a_repository());
    let paths = paths_on(&dir, &script);
    std::fs::create_dir(dir.path().join(TASK_DIR).join(".gitattributes")).unwrap();
    assert!(ensure_merge_driver(&paths).is_err());
    assert!(ensure_archive_merge(&paths).is_err());
}

/// Whether git tracks a file is `ls-files --error-unmatch` from the root; staging names each file from the root
#[test]
fn a_file_is_tracked_when_git_lists_it_and_staged_by_its_path_from_the_root() {
    let dir = TestDir::new();
    let script = Arc::new(
        ScriptedGit::new()
            .answers(
                &["ls-files", "--error-unmatch", "--", "kept.json"],
                "kept.json",
            )
            .answers_starting(&["add"], ""),
    );
    let paths = paths_on(&dir, &script);
    assert!(is_tracked(&paths, &dir.path().join("kept.json")));
    assert!(!is_tracked(&paths, &dir.path().join("new.json")));
    stage(&paths, &[&dir.path().join("a/b.json"), &paths.tasks]);
    assert_eq!(
        script.asked_args().last().unwrap(),
        &["add", "--", "a/b.json", ".agentic-task-manager/tasks.json"]
    );
}
