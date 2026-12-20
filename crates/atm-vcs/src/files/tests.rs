//! Files asked of a scripted git, in a working copy at `/repo` that isn't on the disk: a commit's blobs and submodule
//! links read from `ls-tree`, ignore rules failing closed, the working state from `git status`, and the listing.

use std::sync::Arc;

use atm_common::ObjectId;

use crate::Rev;
use crate::git::GitAnswer;
use crate::git::test_support::vcs;
use atm_fs::git::scripted::ScriptedGit;

mod disk;

const IN_REPO: [&str; 2] = ["rev-parse", "--git-dir"];
const B1: &str = "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";
const B2: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const S1: &str = "5151515151515151515151515151515151515151";

fn object(id: &str) -> ObjectId {
    ObjectId::parse(id).unwrap()
}

fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

fn ls_tree_long(path: &str) -> Vec<&str> {
    vec![
        "ls-tree",
        "-z",
        "--long",
        "--end-of-options",
        "c1",
        "--",
        path,
    ]
}

#[test]
fn a_regular_file_in_a_commit_is_its_size_and_blob_and_anything_else_none() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &ls_tree_long("a.md"),
                &format!("100644 blob {B1}      42\ta.md\0"),
            )
            .answers(
                &ls_tree_long("run.sh"),
                &format!("100755 blob {B2}       7\trun.sh\0"),
            )
            .answers(&ls_tree_long("short"), "100644 blob b1       7\tshort\0")
            .answers(&ls_tree_long("link"), "120000 blob b3       4\tlink\0")
            .answers(&ls_tree_long("lib"), "160000 commit s1       -\tlib\0")
            .answers(
                &ls_tree_long("other"),
                "100644 blob b4       1\tother-name\0",
            )
            .answers(&ls_tree_long("empty"), "")
            .fails(&ls_tree_long("bad"), 128, "fatal: not a tree"),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.blob_in(&rev("c1"), "a.md"), Some((42, object(B1))));
    assert_eq!(vcs.blob_in(&rev("c1"), "run.sh"), Some((7, object(B2))));
    for none in [
        "link",
        "lib",
        "other",
        "empty",
        "bad",
        "unscripted",
        "short",
    ] {
        assert_eq!(vcs.blob_in(&rev("c1"), none), None, "{none}");
    }
}

#[test]
fn a_submodules_commit_is_its_link_in_the_tree() {
    let args = |path: &'static str| vec!["ls-tree", "-z", "--end-of-options", "t1", "--", path];
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&args("lib"), &format!("160000 commit {S1}\tlib\0"))
            .answers(&args("short"), "160000 commit s1\tshort\0")
            .answers(&args("a.md"), "100644 blob b1\ta.md\0")
            .fails(&args("bad"), 128, ""),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.gitlink_in(&rev("t1"), "lib"), Some(object(S1)));
    assert_eq!(
        vcs.gitlink_in(&rev("t1"), "short"),
        None,
        "not a full object ID"
    );
    assert_eq!(vcs.gitlink_in(&rev("t1"), "a.md"), None);
    assert_eq!(vcs.gitlink_in(&rev("t1"), "bad"), None);
    assert_eq!(vcs.gitlink_in(&rev("t1"), "none"), None);
}

/// ADR-018 §4.2: a commit's submodules are its tree's links, however deep, each a full object ID at a path; files,
/// folders and malformed entries aren't; a commit git can't list is git's failure
#[test]
fn a_commits_submodules_are_the_links_its_whole_tree_lists() {
    let args = |rev: &'static str| {
        vec![
            "ls-tree",
            "-r",
            "-z",
            "--full-tree",
            "--end-of-options",
            rev,
        ]
    };
    let listing = format!(
        "100644 blob {B1}\ta.md\0160000 commit {S1}\tlib\0160000 commit {B2}\tvendor/deep/x\0\
         160000 commit s1\tshort\0160000 commit {S1}\t/absolute\0040000 tree {B1}\tdir\0no tab\0"
    );
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&args("c1^{commit}"), &listing)
            .answers(&args("empty^{commit}"), "")
            .fails(
                &args("gone^{commit}"),
                128,
                "fatal: Not a valid object name gone^{commit}",
            ),
    );
    let vcs = vcs(&git);
    let links: Vec<_> = vcs
        .submodules_at(&rev("c1"))
        .unwrap()
        .into_iter()
        .map(|link| (link.path.to_string(), link.commit))
        .collect();
    assert_eq!(
        links,
        [
            ("lib".to_owned(), object(S1)),
            ("vendor/deep/x".to_owned(), object(B2)),
        ]
    );
    assert_eq!(vcs.submodules_at(&rev("empty")).unwrap(), []);
    assert_eq!(
        vcs.submodules_at(&rev("gone")).unwrap_err().to_string(),
        "git ls-tree failed: fatal: Not a valid object name gone^{commit}"
    );
    assert_eq!(
        vcs.submodules_at(&rev("unscripted"))
            .unwrap_err()
            .to_string(),
        "git isn't available"
    );
}

#[test]
fn a_blobs_bytes_are_gits_and_a_missing_one_not_found() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&["cat-file", "blob", "--end-of-options", "b1"], "bytes")
            .fails(
                &["cat-file", "blob", "--end-of-options", "b2"],
                128,
                "fatal",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.blob_bytes(&rev("b1")).unwrap(), b"bytes");
    assert_eq!(
        vcs.blob_bytes(&rev("b2")).unwrap_err().to_string(),
        "b2: no such blob"
    );
    assert_eq!(
        vcs.blob_bytes(&rev("b3")).unwrap_err().to_string(),
        "git isn't available"
    );
}

#[test]
fn a_file_is_ignored_unless_git_says_it_isnt_and_never_outside_a_repository() {
    let check = |file: &'static str| vec!["check-ignore", "-q", "--", file];
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .fails(&check("kept.md"), 1, "")
            .answers(&check("build.log"), "")
            .fails(&check("odd.md"), 128, "fatal"),
    );
    let vcs = vcs(&git);
    assert!(!vcs.ignored("kept.md"));
    assert!(vcs.ignored("build.log"));
    assert!(vcs.ignored("odd.md"), "an error counts as ignored");
    assert!(vcs.ignored("unscripted.md"), "git not answering too");
    let outside = Arc::new(ScriptedGit::new());
    assert!(!crate::git::test_support::vcs(&outside).ignored("any.md"));
}

#[test]
fn whether_any_of_a_burst_is_not_ignored_is_asked_once_and_fails_open() {
    let args = ["check-ignore", "--stdin", "-z"];
    let names = ["a.log".to_string(), "b.md".to_string()];
    let some = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .answers(&args, "a.log\0"),
    );
    assert!(vcs(&some).any_not_ignored(&names), "b.md isn't ignored");
    assert_eq!(
        some.asked().last().unwrap().input.as_deref(),
        Some(&b"a.log\0b.md\0"[..])
    );
    let all = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .answers(&args, "a.log\0b.md\0"),
    );
    assert!(!vcs(&all).any_not_ignored(&names));
    let none = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .fails(&args, 1, ""),
    );
    assert!(vcs(&none).any_not_ignored(&names), "none is ignored");
    let silent = Arc::new(ScriptedGit::new().answers(&IN_REPO, ".git"));
    assert!(
        vcs(&silent).any_not_ignored(&names),
        "git couldn't say: the burst counts"
    );
    assert!(!vcs(&silent).any_not_ignored(&[]));
    let outside = Arc::new(ScriptedGit::new());
    assert!(
        vcs(&outside).any_not_ignored(&names),
        "outside a repository every file counts"
    );
}

#[test]
fn the_working_state_is_head_and_each_change_outside_the_task_folder() {
    let status = ["status", "--porcelain", "-z", "--untracked-files=all"];
    let listed = " M a.md\0R  new.md\0old.md\0?? .agentic-task-manager/tasks.json\0?? é.md\0x\0";
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--verify", "-q", "HEAD"], "c1\n")
            .answers(&status, listed),
    );
    assert_eq!(
        vcs(&git).working_state().unwrap(),
        "c1\n M a.md\t\nR  new.md\0old.md\t\n?? é.md\t"
    );
    let failing = Arc::new(ScriptedGit::new().fails(&status, 128, ""));
    assert_eq!(vcs(&failing).working_state(), None);
    // No commit yet: an empty head
    let fresh = Arc::new(ScriptedGit::new().answers(&status, ""));
    assert_eq!(vcs(&fresh).working_state().as_deref(), Some(""));
}

#[test]
fn the_uncommitted_files_are_each_path_git_status_lists_outside_the_task_folder() {
    let status = ["status", "--porcelain", "-z", "--untracked-files=all"];
    // A change, a rename (its new name; the old one is no line of its own), the task folder, a multibyte name, a
    // record too short to be one
    let listed = " M a.md\0R  new.md\0old.md\0?? .agentic-task-manager/tasks.json\0?? é.md\0x\0";
    let git = Arc::new(ScriptedGit::new().answers(&status, listed));
    let paths: Vec<String> = vcs(&git)
        .uncommitted_files()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(paths, ["a.md", "new.md", "é.md"]);
    let clean = Arc::new(ScriptedGit::new().answers(&status, ""));
    assert_eq!(vcs(&clean).uncommitted_files(), Some(Vec::new()));
    let failing = Arc::new(ScriptedGit::new().fails(&status, 128, ""));
    assert_eq!(vcs(&failing).uncommitted_files(), None, "not a repository");
}

#[test]
fn whether_git_tracks_a_file_and_none_outside_a_repository() {
    let git = Arc::new(ScriptedGit::new().answers(&IN_REPO, ".git").answers(
        &[
            "--literal-pathspecs",
            "ls-files",
            "--error-unmatch",
            "--",
            "a.md",
        ],
        "a.md",
    ));
    let vcs = vcs(&git);
    assert_eq!(vcs.tracked("a.md"), Some(true));
    assert_eq!(vcs.tracked("new.md"), Some(false));
    assert_eq!(
        crate::git::test_support::vcs(&Arc::new(ScriptedGit::new())).tracked("a.md"),
        None
    );
    assert_eq!(vcs.submodule_of("a.md"), None, "not in a submodule");
}

#[test]
fn the_listing_is_the_tracked_files_once_the_submodules_and_the_untracked_not_ignored() {
    let tracked =
        "100644 b1 0\ta.md\x00100644 b2 1\tc.md\x00100644 b3 2\tc.md\x00160000 s1 0\tlib\0";
    let untracked = "n.md\0nested-repo/\0";
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .answers(
                &["--literal-pathspecs", "ls-files", "-z", "--stage"],
                tracked,
            )
            .answers(
                &[
                    "--literal-pathspecs",
                    "ls-files",
                    "-z",
                    "--others",
                    "--exclude-standard",
                ],
                untracked,
            ),
    );
    let listing = vcs(&git).listed_files().unwrap();
    let files: Vec<(&str, bool)> = listing
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.tracked))
        .collect();
    assert_eq!(files, [("a.md", true), ("c.md", true), ("n.md", false)]);
    assert_eq!(listing.submodules.len(), 1);
    assert_eq!(
        (
            listing.submodules[0].path.as_str(),
            listing.submodules[0].checked_out
        ),
        ("lib", false)
    );
    let failing = Arc::new(ScriptedGit::new().answers(&IN_REPO, ".git").answers_with(
        &["--literal-pathspecs", "ls-files", "-z", "--stage"],
        GitAnswer {
            code: Some(128),
            ..GitAnswer::default()
        },
    ));
    assert_eq!(vcs(&failing).listed_files(), None);
    assert_eq!(
        vcs(&Arc::new(ScriptedGit::new())).listed_files(),
        None,
        "outside a repository"
    );
}

#[test]
fn a_file_not_on_the_disk_isnt_one_atm_reads() {
    let vcs = vcs(&Arc::new(ScriptedGit::new()));
    assert_eq!(vcs.file_stamp("a.md"), None);
    assert_eq!(
        vcs.read_file("a.md").unwrap_err().to_string(),
        "a.md: no such file"
    );
    assert_eq!(vcs.read_file_start("a.md", 10), None);
}
