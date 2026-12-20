//! The diffs asked of a scripted git: the revisions resolved to commits first, the patch and its files read (binary
//! files marked, renames with both names), the temporary index each working diff uses, a round's tree rebuilt, and a
//! submodule's paths shown under its folder.

use std::sync::Arc;

use crate::git::test_support::vcs;
use crate::{ChangedFile, GitVcs, Rev};
use atm_fs::git::scripted::ScriptedGit;

const BASE: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";
const TREE: &str = "3333333333333333333333333333333333333333";
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const DIFF: [&str; 5] = [
    "-c",
    "core.quotepath=off",
    "diff",
    "--no-color",
    "--no-ext-diff",
];

fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

/// A diff command: the common options, then `format`, then `args`.
fn with<'a>(format: &[&'a str], args: &[&'a str]) -> Vec<&'a str> {
    DIFF.iter().chain(format).chain(args).copied().collect()
}

/// git answering the diff of `args` with `patch`, its binary files `numstat` and its files `names`.
fn diffing(
    git: ScriptedGit,
    args: &[&str],
    patch: &str,
    numstat: &str,
    names: &str,
) -> ScriptedGit {
    git.answers(&with(&["-M"], args), patch)
        .answers(&with(&["--numstat", "--no-renames", "-z"], args), numstat)
        .answers(&with(&["-M", "--name-status", "-z"], args), names)
}

fn resolving(git: ScriptedGit) -> ScriptedGit {
    git.answers(
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            "main^{commit}",
        ],
        BASE,
    )
    .answers(
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            "topic^{commit}",
        ],
        HEAD,
    )
}

fn file(path: &str, status: char, from: Option<&str>, binary: bool) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        status,
        from: from.map(String::from),
        binary,
    }
}

#[test]
fn a_ranges_diff_is_of_the_commits_the_revisions_name_with_its_files() {
    let args = [
        "--end-of-options",
        BASE,
        HEAD,
        "--",
        ".",
        ":(exclude).agentic-task-manager",
    ];
    let git = Arc::new(diffing(
        resolving(ScriptedGit::new()),
        &args,
        "diff --git a/a.md b/a.md\n+two\n",
        "1\t0\ta.md\0-\t-\tlogo.png\0",
        "M\0a.md\0A\0logo.png\0R100\0old.md\0new.md\0",
    ));
    let diff = vcs(&git)
        .diff_range(&rev("main"), &rev("topic"), &[".agentic-task-manager"])
        .unwrap();
    assert_eq!(diff.patch, "diff --git a/a.md b/a.md\n+two\n");
    assert_eq!(
        diff.files,
        [
            file("a.md", 'M', None, false),
            file("logo.png", 'A', None, true),
            file("new.md", 'R', Some("old.md"), false),
        ]
    );
}

/// git's diff of `from` and `to` with what `options` ask: its list of files, then its patch
fn changing(
    git: ScriptedGit,
    renames: &str,
    patch_options: &[&str],
    listed: &str,
    patch: &str,
) -> ScriptedGit {
    let ends = ["--end-of-options", "t1", "t2"];
    let common = ["--ignore-submodules=all", renames];
    let list: Vec<&str> = common
        .iter()
        .copied()
        .chain(["--name-status", "-z"])
        .chain(ends)
        .collect();
    let patched: Vec<&str> = common
        .iter()
        .copied()
        .chain(patch_options.iter().copied())
        .chain(ends)
        .collect();
    git.answers(&with(&[], &list), listed)
        .answers(&with(&[], &patched), patch)
}

#[test]
fn a_diffs_file_changes_are_gits_with_the_options_asked() {
    use crate::{
        BinaryFiles, ChangeKind, ContextLines, DiffAlgorithm, DiffOptions, RenameDetection,
        Similarity,
    };
    let patch = "diff --git a/a.md b/a.md\n@@ -1 +1 @@\n-a\n+b\n";
    let git = Arc::new(changing(
        changing(
            ScriptedGit::new(),
            "--find-renames=50%",
            &["--diff-algorithm=histogram", "-U3"],
            "M\0a.md\0",
            patch,
        ),
        "--no-renames",
        &["--diff-algorithm=patience", "-U0", "--binary"],
        "D\0b.md\0",
        "diff --git a/b.md b/b.md\n",
    ));
    let vcs = vcs(&git);
    let defaults = vcs
        .file_changes(&rev("t1"), &rev("t2"), &DiffOptions::default())
        .unwrap();
    assert_eq!(
        defaults[0].kind,
        ChangeKind::Modified {
            path: atm_common::ProjectPath::parse("a.md").unwrap()
        }
    );
    let others = DiffOptions {
        renames: RenameDetection::Off,
        algorithm: DiffAlgorithm::Patience,
        context: ContextLines(0),
        binary: BinaryFiles::Patched,
    };
    let changes = vcs.file_changes(&rev("t1"), &rev("t2"), &others).unwrap();
    assert!(matches!(changes[0].kind, ChangeKind::Deleted { .. }));
    // A similarity of its own, and git refusing
    let at = DiffOptions {
        renames: RenameDetection::Similar(Similarity::percent(90).unwrap()),
        ..DiffOptions::default()
    };
    assert!(vcs.file_changes(&rev("t1"), &rev("t2"), &at).is_err());
    let asked = git.asked_args();
    assert!(
        asked
            .iter()
            .any(|a| a.contains(&"--find-renames=90%".to_string())),
        "{asked:?}"
    );
}

#[test]
fn a_submodules_file_changes_name_its_files_under_its_folder() {
    let git = Arc::new(changing(
        ScriptedGit::new(),
        "--find-renames=50%",
        &["--diff-algorithm=histogram", "-U3"],
        "A\0b.md\0",
        "diff --git a/b.md b/b.md\n",
    ));
    let changes = submodule(&git)
        .file_changes(&rev("t1"), &rev("t2"), &crate::DiffOptions::default())
        .unwrap();
    assert_eq!(
        changes[0].kind,
        crate::ChangeKind::Added {
            path: atm_common::ProjectPath::parse("lib/b.md").unwrap()
        }
    );
}

#[test]
fn a_revision_that_names_no_commit_is_not_found_and_nothing_is_diffed() {
    let git = Arc::new(resolving(ScriptedGit::new()));
    let missing = vcs(&git)
        .diff_range(&rev("gone"), &rev("topic"), &[])
        .unwrap_err();
    assert_eq!(missing.to_string(), "gone: no such commit");
    assert!(
        !git.asked_args()
            .iter()
            .any(|a| a.contains(&"diff".to_string()))
    );
}

#[test]
fn a_name_status_list_cut_short_ends_the_files_there() {
    let args = ["--end-of-options", BASE, HEAD];
    for names in ["M\0a.md\0M\0", "M\0a.md\0R100\0old.md\0"] {
        let git = Arc::new(diffing(resolving(ScriptedGit::new()), &args, "", "", names));
        let diff = vcs(&git)
            .diff_range(&rev("main"), &rev("topic"), &[])
            .unwrap();
        assert_eq!(diff.files, [file("a.md", 'M', None, false)], "{names:?}");
    }
}

#[test]
fn the_working_trees_diff_goes_through_a_temporary_index_never_the_users() {
    let args = ["--cached", "--end-of-options", BASE];
    let git = Arc::new(
        diffing(
            resolving(ScriptedGit::new()),
            &args,
            "+new\n",
            "",
            "A\0new.md\0",
        )
        .answers_starting(&["rev-parse", "--git-path"], "/repo/.git/atm-index\n")
        .answers(&["read-tree", "--end-of-options", BASE], "")
        .answers(&["add", "-A"], ""),
    );
    let diff = vcs(&git).diff_working(&rev("main"), &[]).unwrap();
    assert_eq!((diff.patch.as_str(), diff.files.len()), ("+new\n", 1));
    let asked = git.asked();
    let staging: Vec<_> = asked
        .iter()
        .filter(|c| {
            c.args
                .first()
                .is_some_and(|a| a == "read-tree" || a == "add")
                || c.args.contains(&"--cached".to_string())
        })
        .collect();
    assert!(staging.len() >= 4, "{asked:?}");
    assert!(
        staging.iter().all(|c| c.env == ["GIT_INDEX_FILE"]),
        "each with the temporary index: {staging:?}"
    );
}

#[test]
fn a_working_diff_git_refuses_says_which_step_failed() {
    let git = Arc::new(
        resolving(ScriptedGit::new())
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .fails(
                &["read-tree", "--end-of-options", BASE],
                128,
                "fatal: bad tree\n",
            ),
    );
    let refused = vcs(&git).diff_working(&rev("main"), &[]).unwrap_err();
    assert_eq!(refused.to_string(), "git read-tree failed: fatal: bad tree");
}

#[test]
fn files_as_they_are_are_a_diff_from_the_empty_tree() {
    let args = ["--cached", EMPTY_TREE];
    let git = Arc::new(
        diffing(ScriptedGit::new(), &args, "+# Plan\n", "", "A\0plan.md\0")
            .answers(
                &["hash-object", "-t", "tree", "--stdin"],
                &format!("{EMPTY_TREE}\n"),
            )
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--empty"], "")
            .answers(&["--literal-pathspecs", "add", "-f", "--", "plan.md"], ""),
    );
    let diff = vcs(&git).diff_files(&["plan.md".into()]).unwrap();
    assert_eq!(diff.files, [file("plan.md", 'A', None, false)]);
    assert_eq!(
        git.asked()[0].input.as_deref(),
        Some(&b""[..]),
        "the empty tree hashed from nothing"
    );
}

#[test]
fn a_rounds_tree_is_its_base_with_its_patch_applied_binary_files_left_out() {
    let patch = "diff --git a/a.md b/a.md\n+x\n";
    let git = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--end-of-options", "main"], "")
            .answers(
                &[
                    "apply",
                    "--cached",
                    "--whitespace=nowarn",
                    "-p1",
                    "--exclude=logo.png",
                    "-",
                ],
                "",
            )
            .answers(&["write-tree"], &format!("{TREE}\n")),
    );
    let tree = vcs(&git)
        .tree_after(Some(&rev("main")), patch, &["logo.png".into()])
        .unwrap();
    assert_eq!(tree, TREE);
    let applied = git
        .asked()
        .into_iter()
        .find(|c| c.args[0] == "apply")
        .unwrap();
    assert_eq!(applied.input.as_deref(), Some(patch.as_bytes()));
    // No patch: the base's tree, nothing applied; a patch that doesn't apply: git's message
    let empty = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--empty"], "")
            .answers(&["write-tree"], &format!("{EMPTY_TREE}\n")),
    );
    assert_eq!(
        vcs(&empty).tree_after(None, "  \n", &[]).unwrap(),
        EMPTY_TREE
    );
    let not_an_id = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--empty"], "")
            .answers(&["write-tree"], "empty\n"),
    );
    assert!(
        vcs(&not_an_id).tree_after(None, "", &[]).is_err(),
        "git answered with no tree's ID"
    );
    let refusing = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--empty"], "")
            .fails(
                &["apply", "--cached", "--whitespace=nowarn", "-p1", "-"],
                1,
                "error: patch failed\n",
            ),
    );
    assert_eq!(
        vcs(&refusing)
            .tree_after(None, patch, &[])
            .unwrap_err()
            .to_string(),
        "git apply failed: error: patch failed"
    );
}

/// The files `tree_with` takes from `HEAD`, and git listing them there: only `shot.png` is in it ([`listed`])
const TAKEN: [&str; 2] = ["shot.png", "gone.png"];
const LS_TREE: [&str; 8] = [
    "--literal-pathspecs",
    "ls-tree",
    "-z",
    "--end-of-options",
    HEAD,
    "--",
    "shot.png",
    "gone.png",
];

fn listed() -> String {
    format!("100644 blob {BASE}\tshot.png\0")
}

/// git reading `TREE` into the temporary index, removing [`TAKEN`] and writing the tree
fn index(git: ScriptedGit) -> ScriptedGit {
    git.answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
        .answers(&["read-tree", "--end-of-options", TREE], "")
        .answers(
            &["update-index", "--force-remove", "--", TAKEN[0], TAKEN[1]],
            "",
        )
        .answers(&["write-tree"], &format!("{EMPTY_TREE}\n"))
}

fn taken() -> Vec<String> {
    TAKEN.iter().map(ToString::to_string).collect()
}

/// ATM-1027: a tree with some files as a commit has them: removed first, then what the commit lists of them added
#[test]
fn a_tree_with_files_as_a_commit_has_them_takes_them_or_removes_them() {
    let (listed, paths) = (listed(), taken());
    let lists = |git: ScriptedGit, answer: &str| git.answers(&LS_TREE, answer);
    let git = Arc::new(
        lists(index(ScriptedGit::new()), &listed)
            .answers(&["update-index", "-z", "--index-info"], ""),
    );
    assert_eq!(
        vcs(&git).tree_with(&rev(TREE), &rev(HEAD), &paths).unwrap(),
        EMPTY_TREE
    );
    let added = git
        .asked()
        .into_iter()
        .find(|c| c.args.contains(&"--index-info".to_string()))
        .expect("the commit's entries added");
    assert_eq!(added.input.as_deref(), Some(listed.as_bytes()));
    // The commit has none of them: only removed
    let none = Arc::new(lists(index(ScriptedGit::new()), ""));
    assert!(vcs(&none).tree_with(&rev(TREE), &rev(HEAD), &paths).is_ok());
    assert!(
        none.asked()
            .iter()
            .all(|c| !c.args.contains(&"--index-info".to_string())),
        "nothing to add"
    );
    // No paths: the tree as it is
    let nothing = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--end-of-options", TREE], "")
            .answers(&["write-tree"], &format!("{TREE}\n")),
    );
    assert_eq!(
        vcs(&nothing)
            .tree_with(&rev(TREE), &rev(HEAD), &[])
            .unwrap(),
        TREE
    );
}

/// git refusing a step of `tree_with`: its message, and no tree written
#[test]
fn a_tree_with_files_as_a_commit_has_them_is_gits_refusal_of_any_step() {
    let (listed, paths) = (listed(), taken());
    let refusing = Arc::new(
        ScriptedGit::new()
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .fails(
                &["read-tree", "--end-of-options", TREE],
                128,
                "fatal: not a tree object\n",
            ),
    );
    assert_eq!(
        vcs(&refusing)
            .tree_with(&rev(TREE), &rev(HEAD), &paths)
            .unwrap_err()
            .to_string(),
        "git read-tree failed: fatal: not a tree object"
    );
    let not_listed =
        Arc::new(index(ScriptedGit::new()).fails(&LS_TREE, 128, "fatal: bad object\n"));
    assert_eq!(
        vcs(&not_listed)
            .tree_with(&rev(TREE), &rev(HEAD), &paths)
            .unwrap_err()
            .to_string(),
        "git ls-tree failed: fatal: bad object"
    );
    let not_added = Arc::new(index(ScriptedGit::new()).answers(&LS_TREE, &listed).fails(
        &["update-index", "-z", "--index-info"],
        128,
        "fatal: index info malformed\n",
    ));
    assert_eq!(
        vcs(&not_added)
            .tree_with(&rev(TREE), &rev(HEAD), &paths)
            .unwrap_err()
            .to_string(),
        "git update-index failed: fatal: index info malformed"
    );
    assert!(
        not_added.asked().iter().all(|c| c.args[0] != "write-tree"),
        "no tree written"
    );
}

#[test]
fn a_tree_a_file_in_it_and_the_diff_between_two_are_gits() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["rev-parse", "--verify", "--end-of-options", "main^{tree}"],
                &format!("{TREE}\n"),
            )
            .answers(&["show", "--end-of-options", "t1:a.md"], "text\n")
            .answers(
                &[
                    "--literal-pathspecs",
                    "-c",
                    "core.quotepath=off",
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    "-M",
                    "--end-of-options",
                    "t1",
                    "t2",
                    "--",
                    "a.md",
                ],
                "+x\n",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.tree_of(&rev("main")).unwrap(), TREE);
    assert!(vcs.tree_of(&rev("gone")).is_err());
    assert_eq!(vcs.file_in(&rev("t1"), "a.md").as_deref(), Some("text\n"));
    assert_eq!(vcs.file_in(&rev("t1"), "b.md"), None);
    assert_eq!(
        vcs.diff_trees(&rev("t1"), &rev("t2"), &["a.md".into()])
            .unwrap(),
        "+x\n"
    );
    assert!(vcs.empty_tree().is_err(), "git couldn't answer");
}

#[test]
fn the_diff_between_two_rounds_is_of_the_paths_named_or_all_but_those_left_out() {
    let only = ["--end-of-options", "t1", "t2", "--", ":(literal)a.md"];
    let all = [
        "--end-of-options",
        "t1",
        "t2",
        "--",
        ".",
        ":(exclude).agentic-task-manager",
    ];
    let git = Arc::new(diffing(
        diffing(ScriptedGit::new(), &only, "+a\n", "", "M\0a.md\0"),
        &all,
        "+all\n",
        "",
        "M\0a.md\0M\0b.md\0",
    ));
    let vcs = vcs(&git);
    assert_eq!(
        vcs.diff_between(&rev("t1"), &rev("t2"), &["a.md".into()], &[])
            .unwrap()
            .patch,
        "+a\n"
    );
    let everything = vcs
        .diff_between(&rev("t1"), &rev("t2"), &[], &[".agentic-task-manager"])
        .unwrap();
    assert_eq!(everything.files.len(), 2);
}

/// A submodule's repository, `lib`, running `git`.
fn submodule(git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs {
        root: atm_common::test_path::absolute("repo/lib"),
        shown: "lib/".into(),
        git: crate::git::test_support::scripted(git),
    }
}

#[test]
fn a_submodules_diff_names_its_files_under_its_folder_and_refuses_others() {
    let args = ["--end-of-options", "t1", "t2", "--", ":(literal)b.md"];
    let prefixed: Vec<&str> = vec!["--src-prefix=a/lib/", "--dst-prefix=b/lib/"];
    let mut patch_args: Vec<&str> = DIFF.to_vec();
    patch_args.push("-M");
    patch_args.extend(&prefixed);
    patch_args.extend(args);
    let git = Arc::new(
        diffing(ScriptedGit::new(), &args, "", "", "R100\0a.md\0b.md\0")
            .answers(&patch_args, "diff --git a/lib/b.md b/lib/b.md\n")
            .answers_starting(&["rev-parse", "--git-path"], ".git/atm-index")
            .answers(&["read-tree", "--empty"], "")
            .answers(
                &[
                    "apply",
                    "--cached",
                    "--whitespace=nowarn",
                    "-p2",
                    "--exclude=x.png",
                    "-",
                ],
                "",
            )
            .answers(&["write-tree"], &format!("{TREE}\n")),
    );
    let sub = submodule(&git);
    let diff = sub
        .diff_between(&rev("t1"), &rev("t2"), &["lib/b.md".into()], &[])
        .unwrap();
    assert_eq!(diff.patch, "diff --git a/lib/b.md b/lib/b.md\n");
    assert_eq!(diff.files, [file("lib/b.md", 'R', Some("lib/a.md"), false)]);
    let outside = sub
        .diff_between(&rev("t1"), &rev("t2"), &["a.md".into()], &[])
        .unwrap_err();
    assert_eq!(outside.to_string(), "a.md isn't in the submodule lib");
    assert!(sub.diff_files(&["a.md".into()]).is_err());
    assert!(
        sub.diff_trees(&rev("t1"), &rev("t2"), &["a.md".into()])
            .is_err()
    );
    assert_eq!(sub.file_in(&rev("t1"), "a.md"), None, "a path outside it");
    // Its patch applied one level deeper, its binary files named as it has them
    assert_eq!(
        sub.tree_after(None, "+x\n", &["lib/x.png".into()]).unwrap(),
        TREE
    );
}
