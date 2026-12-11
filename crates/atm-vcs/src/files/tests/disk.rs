//! A working copy on the disk (a test's own folder) with a scripted git: the files atm reads (through no symbolic link,
//! a start of one), the working state's sizes, and submodules, a folder with a checkout of its own (`.git`) that git
//! records as a commit, down to a nested one.

use std::path::Path;
use std::sync::Arc;

use atm_common::test_dir::TestDir;

use crate::GitVcs;
use crate::git::GitCommands;
use crate::git::test_support::ScriptedGit;

const IN_REPO: [&str; 2] = ["rev-parse", "--git-dir"];
const HEAD: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";

fn on(root: &Path, git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs::with_git(root, Arc::clone(git) as Arc<dyn GitCommands>)
}

/// `ls-files --stage` of one folder, as the submodule lookup asks it.
fn staged(folder: &str) -> Vec<&str> {
    vec!["--literal-pathspecs", "ls-files", "--stage", "--", folder]
}

/// A project with a submodule at `lib` (with `inner`, a submodule of its own, in it) and a folder `vendor` with a
/// checkout of its own that the project doesn't record as one.
fn project() -> (TestDir, Arc<ScriptedGit>) {
    let dir = TestDir::new();
    dir.with_file("lib/.git", "gitdir: ../.git/modules/lib");
    dir.with_file("lib/b.md", "b");
    dir.with_file("lib/inner/.git", "gitdir: ../../.git/modules/inner");
    dir.with_file("vendor/.git/HEAD", "ref: refs/heads/main");
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&IN_REPO, ".git")
            .answers(&staged("lib"), "160000 5151 0\tlib\n")
            .answers(&staged("inner"), "160000 5252 0\tinner\n")
            .answers(&staged("vendor"), "100644 b1 0\tvendor-other\n")
            .answers(&["check-ignore", "-q", "--", "b.md"], "")
            .answers(
                &[
                    "--literal-pathspecs",
                    "ls-files",
                    "--error-unmatch",
                    "--",
                    "b.md",
                ],
                "b.md",
            )
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "HEAD^{commit}",
                ],
                HEAD,
            )
            .answers(&["remote", "get-url", "origin"], "git@github.com:o/lib.git"),
    );
    (dir, git)
}

#[test]
fn a_file_is_read_through_no_symbolic_link_and_its_start_no_further_than_asked() {
    let dir = TestDir::new();
    dir.with_file("docs/a.md", "0123456789");
    let vcs = on(dir.path(), &Arc::new(ScriptedGit::new()));
    assert_eq!(vcs.read_file("docs/a.md").unwrap(), b"0123456789");
    assert_eq!(vcs.read_file_start("docs/a.md", 4).unwrap(), b"0123");
    assert_eq!(
        vcs.read_file_start("docs/a.md", 100).unwrap(),
        b"0123456789"
    );
    assert!(vcs.file_stamp("docs/a.md").is_some());
    assert_eq!(
        vcs.read_file_start("docs", 4),
        None,
        "a folder isn't a file"
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path().join("docs"), dir.path().join("linked")).unwrap();
        assert_eq!(vcs.read_file_start("linked/a.md", 4), None);
        assert_eq!(vcs.file_stamp("linked/a.md"), None);
    }
}

#[test]
fn a_changed_file_on_the_disk_is_in_the_working_state_with_its_size() {
    let dir = TestDir::new();
    dir.with_file("a.md", "four");
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--verify", "-q", "HEAD"], "c1")
            .answers(
                &["status", "--porcelain", "-z", "--untracked-files=all"],
                " M a.md\0",
            ),
    );
    let state = on(dir.path(), &git).working_state().unwrap();
    let (entry, version) = state.lines().nth(1).unwrap().split_once('\t').unwrap();
    assert_eq!(entry, " M a.md");
    let (size, modified) = version.split_once(':').unwrap();
    assert_eq!(size, "4");
    assert_ne!(modified, "0", "its modification time");
}

#[test]
fn a_submodule_is_a_folder_with_a_checkout_that_git_records_as_a_commit() {
    let (dir, git) = project();
    let vcs = on(dir.path(), &git);
    assert_eq!(
        vcs.submodule("lib/b.md"),
        Some(("lib".to_string(), "b.md".to_string()))
    );
    assert_eq!(
        vcs.submodule("vendor/x.md"),
        None,
        "a checkout git doesn't record"
    );
    assert_eq!(vcs.submodule("docs/a.md"), None, "no checkout");
    let (sub, inside) = vcs.in_submodule("lib/b.md").unwrap();
    assert_eq!(inside, "b.md");
    assert_eq!(
        sub.shown_folder(),
        None,
        "beside the project, not opened from it"
    );
}

#[test]
fn a_file_in_a_submodule_is_judged_by_the_submodules_own_repository() {
    let (dir, git) = project();
    let vcs = on(dir.path(), &git);
    assert!(vcs.ignored("lib/b.md"), "the submodule's git says it is");
    assert_eq!(vcs.tracked("lib/b.md"), Some(true));
    let submodule = vcs.submodule_of("lib/b.md").unwrap();
    assert_eq!(submodule.path.as_str(), "lib");
    assert_eq!(submodule.commit.unwrap().as_str(), HEAD);
    assert_eq!(
        submodule.repository.as_deref(),
        Some("https://github.com/o/lib")
    );
    let nested = vcs.submodule_of("lib/inner/c.md").unwrap();
    assert_eq!(
        nested.path.as_str(),
        "lib/inner",
        "the innermost one, from the root"
    );
    assert_eq!(vcs.submodule_of("docs/a.md"), None);
}

#[test]
fn a_submodules_repository_is_opened_from_its_folder_and_found_from_a_folder_in_it() {
    let (dir, git) = project();
    let vcs = on(dir.path(), &git);
    let lib = vcs.submodule_at("lib/").unwrap();
    assert_eq!(lib.shown_folder(), Some("lib"));
    assert_eq!(
        lib.submodule_at("inner").unwrap().shown_folder(),
        Some("lib/inner")
    );
    assert!(
        vcs.submodule_at("lib/inner").is_none(),
        "name the outer one"
    );
    assert!(vcs.submodule_at("vendor").is_none());
    assert_eq!(
        vcs.submodule_containing(&dir.path().join("lib/inner")),
        Some("lib".to_string())
    );
    assert_eq!(vcs.submodule_containing(dir.path()), None, "the root");
    assert_eq!(
        vcs.submodule_containing(&dir.path().join("docs")),
        None,
        "in none"
    );
    let elsewhere = TestDir::new();
    assert_eq!(vcs.submodule_containing(elsewhere.path()), None, "outside");
}
