//! The fake repository answers as git would of what it holds: its history, commits made through it, the diffs and
//! trees worked out from its files, and its working copy's changes.

use atm_common::{ObjectId, ProjectPath, TASK_DIR};

use super::{CommitLogEntry, FakeRepository, id, tree_id};
use crate::{MergeTrial, Rev};

fn rev(text: &str) -> Rev {
    Rev::new(text).unwrap()
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

/// a, then b on it, then c on it, `HEAD` at c; x on no branch
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "feat(T-1): a", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("b", "feat(T-2): b", &[("b.md", Some(b"b\n"))]);
    repo.commit_on_head(
        "c",
        "fix: c\n\nbody\n",
        &[("a.md", Some(b"1\nTWO\n")), ("b.md", None)],
    );
    repo.commit("x", &[("x.md", b"x\n")]);
    repo
}

#[test]
fn revisions_resolve_by_head_name_id_its_start_or_parent() {
    let vcs = history().handle();
    for (name, to) in [
        ("HEAD", Some(id("c"))),
        ("b", Some(id("b"))),
        (id("a").as_str(), Some(id("a"))),
        (&id("b").as_str()[..7], Some(id("b"))),
        ("c^", Some(id("b"))),
        ("nope", None),
        ("abc", None),
    ] {
        assert_eq!(vcs.resolve(&rev(name)), to, "{name}");
    }
    assert_eq!(vcs.head(), Some(id("c")));
}

#[test]
fn heads_history_is_its_parents_oldest_first_between_two_commits() {
    let vcs = history().handle();
    assert!(vcs.in_history(&Rev::of(&id("a"))));
    assert!(!vcs.in_history(&Rev::of(&id("x"))), "on no branch");
    assert_eq!(vcs.message(&rev("c")).unwrap(), "fix: c\n\nbody\n");
    assert!(vcs.message(&rev("nope")).is_err());
    assert_eq!(
        vcs.commits_between(&rev("a"), &rev("c")).unwrap(),
        [
            (id("b"), "feat(T-2): b".to_string()),
            (id("c"), "fix: c\n\nbody".to_string())
        ]
    );
    assert_eq!(vcs.commits_between(&rev("c"), &rev("c")).unwrap(), []);
    assert!(vcs.commits_between(&rev("a"), &rev("nope")).is_err());
    assert_eq!(vcs.first_commit_adding("b.md"), Some(id("b")));
    assert_eq!(vcs.first_commit_adding("a.md"), Some(id("a")));
    assert_eq!(vcs.first_commit_adding("x.md"), None);
}

/// A commit's author as the test recorded it; one with none, or a commit the repository hasn't, can't say
#[test]
fn a_commits_author_is_the_one_recorded() {
    let mut repo = history();
    let ann = crate::CommitAuthor {
        person: atm_common::Person::of("Ann", None).unwrap(),
        at: atm_common::Instant::parse("2026-12-01T10:00:00Z").unwrap(),
    };
    repo.commits.get_mut(&id("b")).unwrap().author = Some(ann.clone());
    let vcs = repo.handle();
    assert_eq!(vcs.author(&rev("b")).unwrap(), ann);
    assert!(vcs.author(&rev("a")).is_err(), "none recorded");
    assert!(vcs.author(&rev("nope")).is_err());
}

/// As git's `merge-base --is-ancestor` (checked against git in the integration tests): a commit is in its own history,
/// an ancestor is in its descendants', a commit on no branch is in no other's, and one the repository hasn't is an error
#[test]
fn a_commit_descends_from_its_ancestors_and_itself_and_one_not_held_is_an_error() {
    let vcs = history().handle();
    for (ancestor, descendant, is) in [
        ("a", "c", true),
        ("b", "c", true),
        ("c", "c", true),
        ("c", "a", false),
        ("x", "c", false),
        ("a", "x", false),
    ] {
        assert_eq!(
            vcs.is_ancestor(&rev(ancestor), &rev(descendant)).unwrap(),
            is,
            "{ancestor} in {descendant}'s history"
        );
    }
    for (ancestor, descendant) in [("nope", "c"), ("a", "nope")] {
        assert_eq!(
            vcs.is_ancestor(&rev(ancestor), &rev(descendant))
                .unwrap_err()
                .to_string(),
            "git merge-base failed: fatal: Not a valid commit name nope"
        );
    }
    // HEAD named, though the repository holds no commit of it
    let orphan = FakeRepository {
        head: Some(id("gone")),
        ..FakeRepository::default()
    };
    assert!(
        orphan
            .handle()
            .is_ancestor(&rev("HEAD"), &rev("HEAD"))
            .is_err()
    );
}

#[test]
fn a_range_is_diffed_from_its_commits_files_the_folders_left_out() {
    let mut repo = history();
    repo.commit_on_head(
        "d",
        "atm",
        &[(&format!("{TASK_DIR}/tasks.json"), Some(b"{}\n"))],
    );
    let vcs = repo.handle();
    let diff = vcs.diff_range(&rev("b"), &rev("d"), &[TASK_DIR]).unwrap();
    let files: Vec<(&str, char)> = diff
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.status))
        .collect();
    assert_eq!(files, [("a.md", 'M'), ("b.md", 'D')]);
    assert!(diff.patch.contains("-2\n+TWO\n"), "{}", diff.patch);
    // Not left out: in it
    let all = vcs.diff_range(&rev("b"), &rev("d"), &[]).unwrap();
    assert_eq!(all.files.len(), 3);
    assert!(vcs.diff_range(&rev("b"), &rev("nope"), &[]).is_err());
}

#[test]
fn a_tree_from_a_patch_is_refused_where_it_doesnt_apply_and_diffs_as_its_files() {
    let repo = history();
    let vcs = repo.handle();
    let patch = vcs.diff_range(&rev("a"), &rev("c"), &[]).unwrap().patch;
    // On the commit it was made from: c's files
    let tree_of_a = vcs.tree_of(&rev("a")).unwrap();
    assert_eq!(tree_of_a, tree_id(&id("a")));
    let made = vcs
        .tree_after(Some(&Rev::of(&tree_of_a)), &patch, &[])
        .unwrap();
    assert_eq!(
        vcs.file_in(&Rev::of(&made), "a.md").as_deref(),
        Some("1\nTWO\n")
    );
    assert_eq!(
        vcs.diff_between(&Rev::of(&made), &rev("c"), &[], &[])
            .unwrap(),
        crate::Diff::default()
    );
    // On the empty tree, it doesn't apply
    let refused = vcs.tree_after(None, &patch, &[]).unwrap_err();
    assert!(refused.to_string().contains("does not exist"), "{refused}");
    // The empty tree to it: every file added; only those named
    let empty = vcs.empty_tree().unwrap();
    let from_empty = vcs
        .diff_between(&Rev::of(&empty), &Rev::of(&made), &["a.md".into()], &[])
        .unwrap();
    assert_eq!(from_empty.files.len(), 1);
    assert!(vcs.tree_of(&rev("nope")).is_err());
    // A tree made through one handle is known to another of the same repository, not to another repository
    assert_eq!(
        repo.handle().file_in(&Rev::of(&made), "a.md").as_deref(),
        Some("1\nTWO\n")
    );
    assert_eq!(history().handle().file_in(&Rev::of(&made), "a.md"), None);
}

#[test]
fn a_tree_with_files_as_a_commit_has_them_takes_them_or_removes_them() {
    let vcs = history().handle();
    // b's tree, with a.md as c has it and b.md removed as c has none
    let tree = vcs
        .tree_with(&rev("b"), &rev("c"), &["a.md".into(), "b.md".into()])
        .unwrap();
    assert_eq!(
        vcs.file_in(&Rev::of(&tree), "a.md").as_deref(),
        Some("1\nTWO\n")
    );
    assert_eq!(vcs.file_in(&Rev::of(&tree), "b.md"), None);
    assert_eq!(
        vcs.diff_between(&Rev::of(&tree), &rev("c"), &[], &[])
            .unwrap(),
        crate::Diff::default()
    );
    assert!(vcs.tree_with(&rev("nope"), &rev("c"), &[]).is_err());
    assert!(vcs.tree_with(&rev("b"), &rev("nope"), &[]).is_err());
}

#[test]
fn a_whole_diff_rebuilds_the_second_tree_from_the_first() {
    let vcs = history().handle();
    let whole = vcs.diff_trees_whole(&rev("b"), &rev("c")).unwrap();
    assert_eq!(whole, vcs.diff_trees(&rev("b"), &rev("c"), &[]).unwrap());
    let rebuilt = vcs.tree_after(Some(&rev("b")), &whole, &[]).unwrap();
    assert_eq!(
        vcs.diff_between(&Rev::of(&rebuilt), &rev("c"), &[], &[])
            .unwrap(),
        crate::Diff::default()
    );
    assert!(vcs.diff_trees_whole(&rev("nope"), &rev("c")).is_err());
}

#[test]
fn the_working_copy_is_diffed_against_a_commit_new_files_in_ignored_ones_not() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[("a.md", "1\nTWO\n"), ("new.md", "n\n")]).working;
    repo.file("cache.md").ignored = true;
    let diff = repo.handle().diff_working(&rev("c"), &[]).unwrap();
    assert_eq!(
        diff.files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<Vec<_>>(),
        ["new.md"]
    );
    let whole = repo.handle().diff_files(&[path("a.md")]).unwrap();
    assert!(whole.patch.contains("new file mode"));
    assert!(repo.handle().diff_files(&[path("nope.md")]).is_err());
}

#[test]
fn a_commit_through_a_handle_moves_its_head_and_is_recorded() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[("a.md", "new\n"), ("c.md", "c\n")]).working;
    repo.file("c.md").tracked = false;
    let vcs = repo.handle();
    let paths = vcs.paths(&["./c.md".into(), "c.md".into()], None).unwrap();
    assert_eq!(paths, ["c.md"]);
    let sha = vcs.commit(&paths, "feat(T-3): c").unwrap();
    assert_eq!(vcs.head(), Some(sha.clone()));
    assert!(vcs.in_history(&Rev::of(&id("c"))));
    assert_eq!(vcs.tracked(&path("c.md")), Some(true));
    assert_eq!(
        repo.commit_log(),
        [CommitLogEntry {
            sha: sha.clone(),
            files: vec![path("c.md")],
            message: "feat(T-3): c".into()
        }]
    );
    // What it holds: c's files and the one named, not a.md's change
    assert_eq!(
        vcs.file_in(&Rev::of(&sha), "a.md").as_deref(),
        Some("1\nTWO\n")
    );
    assert_eq!(vcs.file_in(&Rev::of(&sha), "c.md").as_deref(), Some("c\n"));
}

#[test]
fn a_commit_or_its_files_is_refused_as_git_refuses_it() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[("a.md", "x\n")]).working;
    let vcs = repo.handle();
    for (name, says) in [
        (".", "whole tree"),
        ("../x", "outside the repository"),
        ("/etc/x", "outside the repository"),
        ("nope.md", "no such file"),
    ] {
        let refused = vcs.paths(&[name.into()], None).unwrap_err();
        assert!(refused.to_string().contains(says), "{name}: {refused}");
    }
    // A file HEAD has, gone from the working copy, can be named (its removal committed)
    repo.working.clear();
    assert_eq!(
        repo.handle().paths(&["a.md".into()], None).unwrap(),
        ["a.md"]
    );
    let hooked = FakeRepository {
        refusing_hook: Some("the hook said no".into()),
        ..history()
    };
    assert_eq!(
        hooked.handle().commit(&[], "x").unwrap_err().to_string(),
        "the hook said no"
    );
    let outside = FakeRepository {
        not_a_repository: true,
        ..FakeRepository::default()
    };
    assert!(outside.handle().commit(&[], "x").is_err());
    assert_eq!(hooked.commit_log(), []);
}

#[test]
fn changes_under_a_folder_are_its_new_changed_and_gone_files() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[
            ("src/kept.rs", Some(b"k\n")),
            ("src/gone.rs", Some(b"g\n")),
            ("src/same.rs", Some(b"s\n")),
        ],
    );
    repo.working = FakeRepository::with_files(&[
        ("src/kept.rs", "changed\n"),
        ("src/same.rs", "s\n"),
        ("src/new.rs", "n\n"),
        ("docs/a.md", "a\n"),
    ])
    .working;
    repo.file("src/ignored.rs").ignored = true;
    let vcs = repo.handle();
    assert_eq!(
        vcs.changes_under(&["src".into()], None).unwrap(),
        ["src/gone.rs", "src/kept.rs", "src/new.rs"]
    );
    for (folder, says) in [
        (".", "not the repository itself"),
        ("..", "not the repository itself"),
        (TASK_DIR, "the task folder"),
        ("docs/a.md", "is a file"),
        ("lib", "nothing changed"),
    ] {
        let refused = vcs.changes_under(&[folder.into()], None).unwrap_err();
        assert!(refused.to_string().contains(says), "{folder}: {refused}");
    }
}

#[test]
fn a_submodule_is_a_repository_of_its_own_where_checked_out() {
    let mut lib = FakeRepository::with_files(&[("a.md", "in lib\n")]);
    lib.shown_folder = Some("lib".into());
    let mut repo = FakeRepository::default();
    repo.submodules.push(("lib".into(), Some(lib)));
    repo.submodules.push(("vendor".into(), None));
    let vcs = repo.handle();
    assert_eq!(
        vcs.submodule_at("lib").unwrap().shown_folder().as_deref(),
        Some("lib")
    );
    assert!(vcs.submodule_at("vendor").is_none());
    let (sub, inside) = vcs.in_submodule("lib/a.md").unwrap();
    assert_eq!(
        (sub.read_file(&path(&inside)).unwrap(), inside),
        (b"in lib\n".to_vec(), "a.md".to_string())
    );
    // A file in a commit, as git reads it: by the project's path, none outside the submodule's folder
    let mut committed = FakeRepository::default();
    committed.commit_on_head("s1", "s1", &[("b.md", Some(b"b\n"))]);
    let mut outer = FakeRepository::default();
    outer.submodules.push(("lib".into(), Some(committed)));
    let in_lib = outer.handle().submodule_at("lib").unwrap();
    assert_eq!(
        in_lib.file_in(&rev("s1"), "lib/b.md").as_deref(),
        Some("b\n")
    );
    for outside in ["b.md", "library/b.md", "lib"] {
        assert_eq!(in_lib.file_in(&rev("s1"), outside), None, "{outside}");
    }
    assert_eq!(vcs.gitlink_in(&rev("HEAD"), "lib"), Some(id("lib")));
    assert_eq!(vcs.gitlink_in(&rev("HEAD"), "src"), None);
    assert_eq!(vcs.listed_files().unwrap().submodules.len(), 2);
    assert_eq!(
        vcs.submodule_containing(std::path::Path::new("lib")),
        None,
        "the fake has no folders on the disk"
    );
}

/// ADR-018 §4.2: each commit holds its submodules' pointers, carried on by the commits after it (made on `HEAD` or
/// through a handle) until one moves, adds or removes one; a commit not held is git's failure
#[test]
fn a_commits_submodules_are_its_own_pointers_carried_on_until_moved() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.rs", Some(b"a"))]);
    repo.point_submodule("add", "lib", Some(id("s1")));
    repo.point_submodule("add-deep", "vendor/x", Some(id("v1")));
    repo.commit_on_head("edit", "edit", &[("a.rs", Some(b"b"))]);
    repo.point_submodule("move", "lib", Some(id("s2")));
    repo.point_submodule("remove", "vendor/x", None);
    repo.commit("loose", &[("a.rs", b"a")]);
    let vcs = repo.handle();
    let made = vcs.commit(&[], "through the handle").unwrap();
    let at = |rev: &Rev| -> Vec<(String, ObjectId)> {
        vcs.submodules_at(rev)
            .unwrap()
            .into_iter()
            .map(|link| (link.path.to_string(), link.commit))
            .collect()
    };
    let link = |path: &str, name: &str| (path.to_owned(), id(name));
    let cases = [
        ("base", vec![]),
        ("add", vec![link("lib", "s1")]),
        ("add-deep", vec![link("lib", "s1"), link("vendor/x", "v1")]),
        ("edit", vec![link("lib", "s1"), link("vendor/x", "v1")]),
        ("move", vec![link("lib", "s2"), link("vendor/x", "v1")]),
        ("remove", vec![link("lib", "s2")]),
        ("loose", vec![]),
    ];
    for (name, links) in cases {
        assert_eq!(at(&rev(name)), links, "{name}");
    }
    assert_eq!(
        at(&Rev::of(&made)),
        [link("lib", "s2")],
        "a handle's commit"
    );
    // A tree made from a patch holds none
    let tree = vcs.tree_after(Some(&rev("base")), "", &[]).unwrap();
    assert_eq!(at(&Rev::of(&tree)), [], "a tree");
    assert_eq!(
        vcs.submodules_at(&rev("gone")).unwrap_err().to_string(),
        "git ls-tree failed: fatal: Not a valid object name gone^{tree}"
    );
}

#[test]
fn a_history_ends_at_a_commit_the_repository_doesnt_hold() {
    let mut repo = FakeRepository::default();
    repo.commits.insert(
        id("orphan"),
        super::RepositoryCommit {
            message: "orphan".into(),
            parent: Some(id("gone")),
            ..super::RepositoryCommit::default()
        },
    );
    repo.head = Some(id("orphan"));
    let vcs = repo.handle();
    assert!(vcs.in_history(&Rev::of(&id("orphan"))));
    assert!(!vcs.in_history(&Rev::of(&id("gone"))));
}

#[test]
fn a_history_git_cant_list_fails_to_list() {
    let repo = FakeRepository {
        unlisted_history: true,
        ..history()
    };
    assert_eq!(
        repo.handle()
            .commits_between(&rev("a"), &rev("c"))
            .unwrap_err()
            .to_string(),
        "git log failed"
    );
}

#[test]
fn a_working_copy_answers_whether_a_burst_counts_and_which_base_a_branch_has() {
    let mut repo = FakeRepository::with_files(&[("a.md", "a\n")]);
    repo.file("cache.log").ignored = true;
    let vcs = repo.handle();
    assert!(vcs.any_not_ignored(&[path("cache.log"), path("a.md")]));
    assert!(!vcs.any_not_ignored(&[path("cache.log")]));
    assert_eq!(vcs.default_base(), atm_common::BranchName::main());
    assert_eq!(vcs.user(), None, "no user set");
    let ana = atm_common::Person::of("Ana", Some("ana@example.com"));
    repo.user.clone_from(&ana);
    assert_eq!(repo.handle().user(), ana);
    let outside = FakeRepository {
        not_a_repository: true,
        ..FakeRepository::default()
    }
    .handle();
    assert_eq!(outside.working_state(), None);
    assert_eq!(outside.listed_files(), None);
    assert_eq!(outside.uncommitted_files(), None);
}

#[test]
fn the_uncommitted_files_are_those_that_differ_from_heads_outside_the_task_folder() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.md", Some(b"a\n"))]);
    repo.file("a.md").data = b"a\n".to_vec();
    let uncommitted = |repo: &FakeRepository| -> Vec<String> {
        repo.handle()
            .uncommitted_files()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(
        uncommitted(&repo),
        Vec::<String>::new(),
        "the working copy is HEAD's"
    );
    repo.file("new.md").data = b"new\n".to_vec();
    repo.file(".agentic-task-manager/tasks.json").data = b"{}\n".to_vec();
    assert_eq!(uncommitted(&repo), ["new.md"]);
    repo.file("a.md").data = b"changed\n".to_vec();
    assert_eq!(uncommitted(&repo), ["a.md", "new.md"]);
}

#[test]
fn committing_a_file_gone_from_the_working_copy_removes_it() {
    let mut repo = history();
    repo.working.clear();
    let vcs = repo.handle();
    let sha = vcs.commit(&[path("a.md")], "remove a").unwrap();
    assert_eq!(vcs.file_in(&Rev::of(&sha), "a.md"), None);
}

#[test]
fn a_diffs_file_changes_are_of_the_commits_or_trees_named_and_refused_for_others() {
    use crate::{ChangeKind, DiffOptions};
    let vcs = history().handle();
    let kinds: Vec<ChangeKind> = vcs
        .file_changes(&rev("a"), &rev("c"), &DiffOptions::default())
        .unwrap()
        .into_iter()
        .map(|c| c.kind)
        .collect();
    assert_eq!(kinds, [ChangeKind::Modified { path: path("a.md") }]);
    let refused = vcs
        .file_changes(&rev("nope"), &rev("c"), &DiffOptions::default())
        .unwrap_err();
    assert_eq!(refused.to_string(), "nope isn't a commit or a tree here");
    assert!(
        vcs.file_changes(&rev("a"), &rev("nope"), &DiffOptions::default())
            .is_err()
    );
}

/// The data folder it was given, none outside a repository
#[test]
fn the_clones_data_folder_is_the_one_given_and_none_outside_a_repository() {
    let mut repo = FakeRepository::default();
    assert_eq!(repo.handle().data_folder(), None);
    let folder = atm_common::test_path::absolute("clone-data");
    repo.data_folder = Some(folder.clone());
    assert_eq!(repo.handle().data_folder(), Some(folder));
    repo.not_a_repository = true;
    assert_eq!(repo.handle().data_folder(), None);
}

fn branch(name: &str) -> atm_common::BranchName {
    atm_common::BranchName::parse(name).unwrap()
}

/// `main` and `atm/ATM-12` made from `base` (a.md, b.md and c.md), `main` checked out; `main` changes `shared` to
/// `a.md`, the task's branch `task` to `b.md`, and `c.md` each to its own text when `conflicting`.
fn forked(conflicting: bool) -> FakeRepository {
    let mut repo = FakeRepository::with_files(&[("a.md", "a\n"), ("b.md", "b\n"), ("c.md", "c\n")]);
    repo.commit_on_head(
        "base",
        "base",
        &[
            ("a.md", Some(b"a\n")),
            ("b.md", Some(b"b\n")),
            ("c.md", Some(b"c\n")),
        ],
    );
    let mut on_main: Vec<(&str, Option<&[u8]>)> = vec![("a.md", Some(b"shared\n"))];
    let mut on_task: Vec<(&str, Option<&[u8]>)> = vec![("b.md", Some(b"task\n"))];
    if conflicting {
        on_main.push(("c.md", Some(b"main's\n")));
        on_task.push(("c.md", Some(b"task's\n")));
    }
    let task = {
        repo.commit_on_head("task", "task", &on_task);
        id("task")
    };
    repo.head = Some(id("base"));
    let shared = repo.commit_on_head("shared", "shared", &on_main);
    repo.names.insert("main".to_owned(), shared.clone());
    repo.names.insert("atm/ATM-12".to_owned(), task);
    repo.checked_out = Some("main".to_owned());
    for (path, data) in &repo.commits[&shared].files.clone() {
        repo.file(path).data.clone_from(data);
    }
    repo
}

/// As git's, which `integration_tests::merge` checks: made from a branch's tip, switched to by name, the files
/// following it and changes not committed carried along unless in the way
#[test]
fn a_switch_moves_head_to_the_branch_made_or_named_and_its_files_follow() {
    let mut repo = forked(false);
    repo.file("notes.md").data = b"not committed\n".to_vec();
    let fake = repo.handle();
    let new = branch("atm/ATM-7");
    fake.switch_branch(&new, Some(&branch("main"))).unwrap();
    assert_eq!(fake.head(), Some(id("shared")));
    assert_eq!(fake.resolve(&Rev::branch(&new)), Some(id("shared")));
    assert!(fake.switch_branch(&new, Some(&branch("main"))).is_err());
    assert!(fake.switch_branch(&branch("atm/ATM-99"), None).is_err());
    // To the task's branch: its b.md comes, the note stays
    fake.switch_branch(&branch("atm/ATM-12"), None).unwrap();
    assert_eq!(fake.head(), Some(id("task")));
    assert_eq!(fake.read_file(&path("b.md")).unwrap(), b"task\n");
    assert_eq!(fake.read_file(&path("a.md")).unwrap(), b"a\n");
    assert_eq!(
        fake.read_file(&path("notes.md")).unwrap(),
        b"not committed\n"
    );
    // A commit there moves the branch checked out
    let sha = fake.commit(&[path("notes.md")], "notes").unwrap();
    assert_eq!(fake.resolve(&Rev::branch(&branch("atm/ATM-12"))), Some(sha));
    // A change in the way is refused, nothing switched
    let mut repo = forked(false);
    repo.file("b.md").data = b"mine\n".to_vec();
    let fake = repo.handle();
    assert!(fake.switch_branch(&branch("atm/ATM-12"), None).is_err());
    assert_eq!(fake.head(), Some(id("shared")));
}

/// As git's, which `integration_tests::merge` checks: contained, clean (and landed on the shared branch with both
/// tips as parents), or conflicted in each file both changed
#[test]
fn a_trial_merge_is_contained_clean_or_conflicted_and_a_clean_one_lands_on_both_tips() {
    let (main, task) = (branch("main"), branch("atm/ATM-12"));
    let fake = forked(false).handle();
    assert_eq!(
        fake.merge_base(&Rev::branch(&main), &Rev::branch(&task)),
        Some(id("base"))
    );
    let MergeTrial::Clean { tree } = fake.merge_trial(&main, &task).unwrap() else {
        panic!("not clean");
    };
    let merge = fake
        .land_merge(&main, &task, &tree, "Merge atm/ATM-12")
        .unwrap();
    assert_eq!(fake.resolve(&Rev::branch(&main)), Some(merge.clone()));
    assert_eq!(fake.head(), Some(merge.clone()));
    assert!(
        fake.is_ancestor(&Rev::of(&id("task")), &Rev::of(&merge))
            .unwrap()
    );
    assert!(
        fake.is_ancestor(&Rev::of(&id("shared")), &Rev::of(&merge))
            .unwrap()
    );
    assert_eq!(fake.file_in(&Rev::of(&merge), "a.md").unwrap(), "shared\n");
    assert_eq!(fake.file_in(&Rev::of(&merge), "b.md").unwrap(), "task\n");
    assert_eq!(fake.message(&Rev::of(&merge)).unwrap(), "Merge atm/ATM-12");
    assert_eq!(
        fake.merge_trial(&main, &task).unwrap(),
        MergeTrial::Contained
    );
    // Both changed c.md
    let fake = forked(true).handle();
    assert_eq!(
        fake.merge_trial(&main, &task).unwrap(),
        MergeTrial::Conflicted {
            paths: vec![path("c.md")]
        }
    );
    // A branch not there
    let gone = branch("atm/ATM-99");
    assert!(matches!(
        fake.merge_trial(&main, &gone),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(matches!(
        fake.land_merge(&main, &gone, &tree, "m"),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(fake.land_merge(&main, &task, &id("no tree"), "m").is_err());
    assert_eq!(
        fake.merge_base(&Rev::branch(&main), &Rev::branch(&gone)),
        None
    );
}

/// As git's, which `integration_tests::keep` checks: kept once for good, a commit it hasn't refused
#[test]
fn a_commit_is_kept_under_a_name_once_another_under_it_is_refused() {
    let round = |n: &str| crate::KeepName::new(&["rounds", "CR-1", n]).unwrap();
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"a\n"))]);
    repo.commit_on_head("work", "work", &[("a.md", Some(b"b\n"))]);
    let fake = repo.handle();
    assert_eq!(fake.kept(&round("1")), None);
    for _ in 0..2 {
        assert_eq!(
            fake.keep(&round("1"), &Rev::of(&id("work"))).unwrap(),
            id("work")
        );
    }
    assert_eq!(fake.kept(&round("1")), Some(id("work")));
    assert!(matches!(
        fake.keep(&round("1"), &Rev::of(&id("base"))),
        Err(atm_common::Error::Conflict(_))
    ));
    assert!(matches!(
        fake.keep(&round("2"), &Rev::of(&id("gone"))),
        Err(atm_common::Error::NotFound(_))
    ));
    assert_eq!(fake.kept(&round("2")), None);
}
