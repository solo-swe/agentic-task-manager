//! Diffs of throwaway repositories, through git.

use super::ChangedFile;
use crate::{GitVcs, Rev};

/// A revision, by a name the test gives.
fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

struct Repo(std::path::PathBuf);
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn repo() -> (Repo, GitVcs) {
    // A count too: tests run at once, and two can start in the same nanosecond
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "atm-vcs-diff-{}-{count}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    // Without Windows' `\\?\` prefix, as atm and git name the folder (a submodule's URL too)
    let dir = atm_common::pathtext::canonical(&dir).unwrap();
    let vcs = crate::integration_tests::on_system_git(&dir);
    git(&vcs, &["init", "-q"]);
    (Repo(dir), vcs)
}
fn git(vcs: &GitVcs, args: &[&str]) -> String {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend_from_slice(args);
    vcs.git_with(&all, &[], None).unwrap()
}
fn write(vcs: &GitVcs, path: &str, text: &str) {
    std::fs::write(vcs.root.join(path), text).unwrap();
}
fn commit(vcs: &GitVcs, message: &str) -> Rev {
    git(vcs, &["add", "-A"]);
    git(vcs, &["commit", "-q", "-m", message]);
    head(vcs)
}
fn head(vcs: &GitVcs) -> Rev {
    Rev::object_id(git(vcs, &["rev-parse", "HEAD"]).trim()).unwrap()
}

#[test]
fn a_ranges_diff_has_its_text_files_and_lists_a_binary_one() {
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "one\n");
    let base = commit(&vcs, "base");
    write(&vcs, "a.txt", "one\ntwo\n");
    std::fs::write(vcs.root.join("logo.png"), [0u8, 159, 146, 150, 0, 1]).unwrap();
    let head = commit(&vcs, "head");
    let diff = vcs.diff_range(&base, &head, &[]).unwrap();
    assert!(diff.patch.contains("+two"), "{}", diff.patch);
    assert!(
        diff.patch.contains("Binary files"),
        "only named, never carried"
    );
    assert_eq!(
        diff.files,
        [
            ChangedFile {
                path: "a.txt".into(),
                status: 'M',
                from: None,
                binary: false
            },
            ChangedFile {
                path: "logo.png".into(),
                status: 'A',
                from: None,
                binary: true
            },
        ]
    );
}

#[test]
fn the_working_trees_diff_has_new_files_and_leaves_the_users_index_alone() {
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "one\n");
    write(&vcs, ".gitignore", "secret\n");
    let base = commit(&vcs, "base");
    write(&vcs, "a.txt", "one\nstaged\n");
    git(&vcs, &["add", "a.txt"]);
    write(&vcs, "a.txt", "one\nstaged\nnot staged\n");
    write(&vcs, "new.txt", "brand new\n");
    write(&vcs, "secret", "never\n");
    let staged_before = git(&vcs, &["diff", "--cached"]);
    let diff = vcs.diff_working(&base, &[]).unwrap();
    assert!(
        diff.patch.contains("+not staged") && diff.patch.contains("+brand new"),
        "{}",
        diff.patch
    );
    assert!(!diff.patch.contains("never"), "ignored files stay out");
    assert_eq!(
        git(&vcs, &["diff", "--cached"]),
        staged_before,
        "the user's index is untouched"
    );
    let status = git(&vcs, &["status", "--porcelain"]);
    assert!(status.contains("?? new.txt"), "{status}");
}

#[test]
fn a_folder_left_out_is_in_neither_diff() {
    let (_repo, vcs) = repo();
    std::fs::create_dir(vcs.root.join(".agentic-task-manager")).unwrap();
    write(&vcs, ".agentic-task-manager/tasks.json", "{}\n");
    write(&vcs, "a.txt", "one\n");
    let base = commit(&vcs, "base");
    write(
        &vcs,
        ".agentic-task-manager/tasks.json",
        "{\"changed\": true}\n",
    );
    write(&vcs, "a.txt", "one\ntwo\n");
    let working = vcs.diff_working(&base, &[".agentic-task-manager"]).unwrap();
    assert_eq!(
        working
            .files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["a.txt"]
    );
    assert!(!working.patch.contains("changed"));
    let head = commit(&vcs, "head");
    let range = vcs
        .diff_range(&base, &head, &[".agentic-task-manager"])
        .unwrap();
    assert_eq!(range.files.len(), 1);
    assert!(!range.patch.contains("tasks.json"));
}

#[test]
fn git_gets_revisions_never_as_options() {
    use atm_common::Error;
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "a\n");
    git(&vcs, &["add", "-A"]);
    git(&vcs, &["commit", "-q", "-m", "a"]);
    // A revision that would be an option to git is no Rev, so none reaches a diff (ATM-659)
    for bad in ["--output=x", "-p", ""] {
        assert!(matches!(Rev::new(bad), Err(Error::Invalid(_))), "{bad}");
    }
    assert!(!vcs.root.join("x").exists());
    assert!(matches!(
        vcs.diff_range(&rev("no-such"), &Rev::head(), &[]),
        Err(Error::NotFound(_))
    ));
}

/// ATM-670 (audit R14): without -z, git C-quoted a path with a tab or a quote ("a\tb.md"), and that was the name
#[cfg(unix)]
#[test]
fn a_path_with_a_tab_a_quote_or_a_rename_is_listed_as_it_is() {
    let (_repo, vcs) = repo();
    write(&vcs, "plain.md", "one\ntwo\nthree\nfour\n");
    let base = commit(&vcs, "base");
    write(&vcs, "a\tb \"c\".md", "new\n");
    git(&vcs, &["mv", "plain.md", "éé moved.md"]);
    let head = commit(&vcs, "head");
    let diff = vcs.diff_range(&base, &head, &[]).unwrap();
    let mut files: Vec<(String, char, Option<String>)> = diff
        .files
        .into_iter()
        .map(|f| (f.path, f.status, f.from))
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            ("a\tb \"c\".md".to_string(), 'A', None),
            ("éé moved.md".to_string(), 'R', Some("plain.md".to_string())),
        ]
    );
}

#[test]
fn files_as_they_are_are_a_diff_from_nothing() {
    let (_repo, vcs) = repo();
    write(&vcs, "plan.md", "# Plan\n\nDo it.\n");
    commit(&vcs, "plan");
    let diff = vcs.diff_files(&["plan.md".into()]).unwrap();
    assert!(
        diff.patch.contains("new file mode") && diff.patch.contains("+# Plan"),
        "{}",
        diff.patch
    );
    assert_eq!(diff.files[0].status, 'A');
}

/// A repository with the submodule `lib` (its own repository, one commit), committed: (the repo, its vcs, the
/// submodule's repository, kept alive as long as the test, its vcs in the checkout).
fn with_submodule() -> (Repo, GitVcs, Repo, GitVcs) {
    let (sub_repo, sub) = repo();
    write(&sub, "b.txt", "one\n");
    commit(&sub, "sub base");
    let (repo, vcs) = repo();
    write(&vcs, "a.txt", "one\n");
    let source = sub.root.to_string_lossy().into_owned();
    git(
        &vcs,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            &source,
            "lib",
        ],
    );
    commit(&vcs, "base");
    let checkout = crate::integration_tests::on_system_git(&vcs.root.join("lib"));
    (repo, vcs, sub_repo, checkout)
}

/// ATM-1027: a rebuilt tree leaves binary files out; `tree_with` takes them from the commit, changed, added or gone
#[test]
fn a_rebuilt_tree_takes_its_binary_files_from_the_commit() {
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "one\n");
    std::fs::write(vcs.root.join("old.png"), [0u8, 1, 2]).unwrap();
    std::fs::write(vcs.root.join("gone.png"), [0u8, 9]).unwrap();
    let base = commit(&vcs, "base");
    write(&vcs, "a.txt", "one\ntwo\n");
    std::fs::write(vcs.root.join("old.png"), [0u8, 1, 2, 3]).unwrap();
    std::fs::write(vcs.root.join("new.png"), [0u8, 4]).unwrap();
    std::fs::remove_file(vcs.root.join("gone.png")).unwrap();
    let head = commit(&vcs, "head");
    let diff = vcs.diff_range(&base, &head, &[]).unwrap();
    let binary: Vec<String> = diff
        .files
        .iter()
        .filter(|f| f.binary)
        .map(|f| f.path.clone())
        .collect();
    assert_eq!(binary.len(), 3, "{:?}", diff.files);
    let text_only = Rev::of(&vcs.tree_after(Some(&base), &diff.patch, &binary).unwrap());
    assert_ne!(text_only.as_str(), vcs.tree_of(&head).unwrap().as_str());
    let tree = vcs.tree_with(&text_only, &head, &binary).unwrap();
    assert_eq!(
        tree,
        vcs.tree_of(&head).unwrap(),
        "the head's tree, binary files and all"
    );
    // A path the commit never had is only removed; none named, the tree as it was
    let without = vcs
        .tree_with(&Rev::of(&tree), &head, &["never.png".to_string()])
        .unwrap();
    assert_eq!(without, tree);
    assert_eq!(
        vcs.tree_with(&text_only, &head, &[]).unwrap(),
        text_only.as_str()
    );
}

/// CR-520: the whole change from one tree to another, binary files changed, added and gone with their bytes, rebuilds
/// the second from the first; between the same tree, nothing
#[test]
fn a_whole_diff_rebuilds_the_tree_binary_files_and_all() {
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "one\n");
    std::fs::write(vcs.root.join("old.png"), [0u8, 1, 2]).unwrap();
    std::fs::write(vcs.root.join("gone.png"), [0u8, 9]).unwrap();
    let base = commit(&vcs, "base");
    write(&vcs, "a.txt", "one\ntwo\n");
    write(&vcs, "renamed.txt", "moved\nhere\n");
    std::fs::write(vcs.root.join("old.png"), [0u8, 1, 2, 3]).unwrap();
    std::fs::write(vcs.root.join("new.png"), [0u8, 4]).unwrap();
    std::fs::remove_file(vcs.root.join("gone.png")).unwrap();
    let head = commit(&vcs, "head");
    let whole = vcs.diff_trees_whole(&base, &head).unwrap();
    assert!(whole.contains("GIT binary patch"), "{whole}");
    assert_eq!(
        vcs.tree_after(Some(&base), &whole, &[]).unwrap(),
        vcs.tree_of(&head).unwrap(),
        "the head's tree, binary files and all"
    );
    assert_eq!(vcs.diff_trees_whole(&head, &head).unwrap(), "");
}

#[test]
fn a_range_that_moves_a_submodule_lists_it_and_rebuilds_its_tree() {
    let (_repo, vcs, _sub, lib) = with_submodule();
    let base = head(&vcs);
    write(&lib, "b.txt", "one\ntwo\n");
    commit(&lib, "sub change");
    write(&vcs, "a.txt", "one\nchanged\n");
    let head = commit(&vcs, "move lib");
    let diff = vcs.diff_range(&base, &head, &[]).unwrap();
    assert!(diff.patch.contains("+Subproject commit "), "{}", diff.patch);
    assert!(
        diff.files
            .iter()
            .any(|f| f.path == "lib" && f.status == 'M')
    );
    let tree = vcs.tree_after(Some(&base), &diff.patch, &[]).unwrap();
    assert_eq!(
        tree,
        vcs.tree_of(&head).unwrap(),
        "the round's tree is the head's"
    );
}

#[test]
fn uncommitted_changes_with_a_moved_and_dirty_submodule_rebuild_their_tree() {
    let (_repo, vcs, _sub, lib) = with_submodule();
    let base = head(&vcs);
    write(&lib, "b.txt", "one\ntwo\n");
    commit(&lib, "sub change");
    write(&lib, "b.txt", "one\ntwo\nthree, not committed\n");
    write(&vcs, "a.txt", "one\nchanged\n");
    let diff = vcs.diff_working(&base, &[]).unwrap();
    let tree = vcs.tree_after(Some(&base), &diff.patch, &[]);
    assert!(tree.is_ok(), "{tree:?}\n{}", diff.patch);
}

#[test]
fn a_submodules_repository_diffs_its_commits_with_the_projects_paths() {
    let (_repo, vcs, _sub, lib) = with_submodule();
    let base = head(&lib);
    write(&lib, "b.txt", "one\ntwo\n");
    write(&lib, "c.txt", "new\n");
    let head = commit(&lib, "sub change");
    let sub = vcs.submodule_at("lib").expect("lib is a submodule");
    assert_eq!(sub.shown_folder(), Some("lib"));
    let diff = sub.diff_range(&base, &head, &[]).unwrap();
    assert!(
        diff.patch.contains("diff --git a/lib/b.txt b/lib/b.txt")
            && diff.patch.contains("+++ b/lib/c.txt"),
        "{}",
        diff.patch
    );
    assert_eq!(
        diff.files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["lib/b.txt", "lib/c.txt"]
    );
    // Its round's files rebuild in its own repository, read and compared by the project's paths
    let tree = Rev::of(&sub.tree_after(Some(&base), &diff.patch, &[]).unwrap());
    assert_eq!(tree, Rev::of(&sub.tree_of(&head).unwrap()));
    assert_eq!(sub.file_in(&tree, "lib/b.txt").unwrap(), "one\ntwo\n");
    assert_eq!(
        sub.file_in(&tree, "b.txt"),
        None,
        "a path outside it is none"
    );
    let between = sub.diff_trees(&base, &tree, &["lib/b.txt".into()]).unwrap();
    assert!(
        between.contains("+++ b/lib/b.txt") && between.contains("+two"),
        "{between}"
    );
    assert!(matches!(
        sub.diff_trees(&base, &tree, &["a.txt".into()]),
        Err(atm_common::Error::Invalid(_))
    ));
    // Uncommitted changes in it, and its files as they are
    write(&lib, "b.txt", "one\ntwo\nthree\n");
    let working = sub.diff_working(&head, &[]).unwrap();
    assert_eq!(working.files[0].path, "lib/b.txt");
    let whole = sub.diff_files(&["lib/b.txt".into()]).unwrap();
    assert!(whole.patch.contains("+++ b/lib/b.txt"), "{}", whole.patch);
    assert!(sub.tree_after(None, &whole.patch, &[]).is_ok());
}

#[test]
fn only_a_checked_out_submodules_folder_opens_its_repository() {
    let (_repo, vcs, _sub, _lib) = with_submodule();
    assert!(
        vcs.submodule_at("lib/").is_some(),
        "a trailing slash is the same folder"
    );
    for not_one in ["", ".", "a.txt", "nothing", "lib/inner"] {
        assert!(vcs.submodule_at(not_one).is_none(), "{not_one}");
    }
    assert_eq!(
        vcs.submodule_containing(&vcs.root.join("lib")).as_deref(),
        Some("lib")
    );
    std::fs::create_dir(vcs.root.join("lib/deeper")).unwrap();
    assert_eq!(
        vcs.submodule_containing(&vcs.root.join("lib/deeper"))
            .as_deref(),
        Some("lib")
    );
    assert_eq!(vcs.submodule_containing(&vcs.root), None);
    assert_eq!(vcs.submodule_containing(&std::env::temp_dir()), None);
    assert_eq!(vcs.shown_folder(), None);
}

#[test]
fn a_rounds_files_are_rebuilt_from_its_base_and_patch_and_two_rounds_compare() {
    let (_repo, vcs) = repo();
    write(&vcs, "a.txt", "one\ntwo\nthree\n");
    let base = commit(&vcs, "base");
    write(&vcs, "a.txt", "one\nTWO\nthree\n");
    let round1 = vcs.diff_working(&base, &[]).unwrap();
    write(&vcs, "a.txt", "one\nTWO\nthree\nfour\n");
    let round2 = vcs.diff_working(&base, &[]).unwrap();

    let tree1 = Rev::of(&vcs.tree_after(Some(&base), &round1.patch, &[]).unwrap());
    let tree2 = Rev::of(&vcs.tree_after(Some(&base), &round2.patch, &[]).unwrap());
    assert_eq!(vcs.file_in(&tree1, "a.txt").unwrap(), "one\nTWO\nthree\n");
    let between = vcs.diff_trees(&tree1, &tree2, &["a.txt".into()]).unwrap();
    assert!(
        between.contains("+four") && !between.contains("+TWO"),
        "{between}"
    );
    // Files reviewed whole rebuild from nothing
    let empty = vcs.tree_after(None, "", &[]).unwrap();
    assert_eq!(empty, vcs.empty_tree().unwrap());
}
