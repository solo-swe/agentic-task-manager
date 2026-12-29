use std::sync::Arc;

use atm_common::ObjectId;

use crate::Rev;
use crate::git::test_support::vcs;
use atm_fs::git::scripted::ScriptedGit;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const TREE: &str = "1111111111111111111111111111111111111111";
const C1: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
const C2: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

fn object(id: &str) -> ObjectId {
    ObjectId::parse(id).unwrap()
}

fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

#[test]
fn a_revision_resolves_to_its_commit_or_tree_or_none() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "main^{commit}",
                ],
                &format!("{SHA}\n"),
            )
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "main^{tree}",
                ],
                &format!("{TREE}\n"),
            )
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "short^{commit}",
                ],
                "0123456\n",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.resolve(&rev("main")), Some(object(SHA)));
    assert_eq!(vcs.resolve_tree(&rev("main")), Some(object(TREE)));
    assert_eq!(vcs.resolve(&rev("gone")), None, "git found no such commit");
    assert_eq!(
        vcs.resolve(&rev("short")),
        None,
        "git answered with no full object ID"
    );
}

#[test]
fn a_commit_is_in_the_history_when_git_says_it_is_an_ancestor() {
    let ask = |sha: &'static str| {
        vec![
            "merge-base",
            "--is-ancestor",
            "--end-of-options",
            sha,
            "HEAD",
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&ask("aaa"), "")
            .fails(&ask("bbb"), 1, ""),
    );
    let vcs = vcs(&git);
    assert!(vcs.in_history(&rev("aaa")));
    assert!(!vcs.in_history(&rev("bbb")));
    assert!(!vcs.in_history(&rev("ccc")), "git couldn't answer");
}

#[test]
fn a_commit_descends_from_another_when_git_says_so_and_a_commit_git_hasnt_is_an_error() {
    let ask = |ancestor: &'static str, descendant: &'static str| {
        vec![
            "merge-base",
            "--is-ancestor",
            "--end-of-options",
            ancestor,
            descendant,
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&ask(C1, C2), "")
            .fails(&ask(C2, C1), 1, "")
            .fails(
                &ask(C1, SHA),
                128,
                &format!("fatal: Not a valid commit name {SHA}\n"),
            ),
    );
    let vcs = vcs(&git);
    assert!(vcs.is_ancestor(&rev(C1), &rev(C2)).unwrap());
    assert!(!vcs.is_ancestor(&rev(C2), &rev(C1)).unwrap());
    assert_eq!(
        vcs.is_ancestor(&rev(C1), &rev(SHA))
            .unwrap_err()
            .to_string(),
        format!("git merge-base failed: fatal: Not a valid commit name {SHA}")
    );
    assert_eq!(
        vcs.is_ancestor(&rev(C2), &rev(SHA))
            .unwrap_err()
            .to_string(),
        "git isn't available"
    );
}

#[test]
fn a_message_is_read_stripped_and_a_failure_is_git_s_own_message() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["log", "-1", "--format=%B", "--end-of-options", "aaa"],
                "Fix it\n\nWhy.\n\n",
            )
            .fails(
                &["log", "-1", "--format=%B", "--end-of-options", "bbb"],
                128,
                "fatal: bad object bbb\n",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.message(&rev("aaa")).unwrap(), "Fix it\n\nWhy.");
    assert_eq!(
        vcs.message(&rev("bbb")).unwrap_err().to_string(),
        "git log failed: fatal: bad object bbb"
    );
    assert_eq!(
        vcs.message(&rev("ccc")).unwrap_err().to_string(),
        "git isn't available"
    );
}

#[test]
fn the_commits_between_two_are_listed_oldest_first_with_their_messages() {
    let args = [
        "log",
        "--reverse",
        "--format=%H%x00%B%x00",
        "--end-of-options",
        "a..b",
    ];
    let git = Arc::new(ScriptedGit::new().answers(
        &args,
        &format!("{C1}\0First\n\n\0\n{C2}\0Second\nmore\n\0\n"),
    ));
    assert_eq!(
        vcs(&git).commits_between(&rev("a"), &rev("b")).unwrap(),
        [
            (object(C1), "First".to_string()),
            (object(C2), "Second\nmore".to_string())
        ]
    );
    let not_an_id = Arc::new(ScriptedGit::new().answers(&args, "c1\0First\n\0\n"));
    assert!(
        vcs(&not_an_id)
            .commits_between(&rev("a"), &rev("b"))
            .is_err(),
        "a commit git names by something else than its ID"
    );
    let none = Arc::new(ScriptedGit::new().answers(&args, ""));
    assert_eq!(
        vcs(&none).commits_between(&rev("a"), &rev("b")).unwrap(),
        Vec::new()
    );
    let failing = Arc::new(ScriptedGit::new().fails(&args, 128, "fatal: bad revision"));
    assert!(vcs(&failing).commits_between(&rev("a"), &rev("b")).is_err());
}

const RECORDS: [&str; 9] = [
    "log",
    "--reverse",
    "-m",
    "--no-renames",
    "--name-only",
    "-z",
    "--format=%x01%H%x00%P%x00%B%x00",
    "--end-of-options",
    "a..b",
];

#[test]
fn the_commits_between_two_are_recorded_with_their_parents_messages_and_files() {
    let listed = format!(
        "\x01{C1}\0{SHA}\0feat(ATM-1): one\n\nWhy.\n\0\0\na.md\0dir/b md\0\
         \x01{C2}\0\0empty\n\0\
         \x01{TREE}\0{C1} {C2}\0Merge\n\0\0\na.md\0\
         \x01{TREE}\0{C1} {C2}\0Merge\n\0\0\nc.md\0"
    );
    let git = Arc::new(ScriptedGit::new().answers(&RECORDS, &listed));
    let records = vcs(&git).commit_records(&rev("a"), &rev("b")).unwrap();
    let path = |p: &str| atm_common::ProjectPath::parse(p).unwrap();
    assert_eq!(
        records,
        [
            crate::CommitRecord {
                id: object(C1),
                parents: vec![object(SHA)],
                message: "feat(ATM-1): one\n\nWhy.".to_owned(),
                paths: vec![path("a.md"), path("dir/b md")],
            },
            crate::CommitRecord {
                id: object(C2),
                parents: Vec::new(),
                message: "empty".to_owned(),
                paths: Vec::new(),
            },
            crate::CommitRecord {
                id: object(TREE),
                parents: vec![object(C1), object(C2)],
                message: "Merge".to_owned(),
                paths: vec![path("a.md"), path("c.md")],
            },
        ],
        "a merge listed once a parent is one commit, its files from both"
    );
}

#[test]
fn commit_records_fail_on_what_isnt_a_commit_and_on_git_s_failure() {
    for listed in ["\x01c1\0\0x\0", "\x01only an id"] {
        let git = Arc::new(ScriptedGit::new().answers(&RECORDS, listed));
        assert!(
            vcs(&git).commit_records(&rev("a"), &rev("b")).is_err(),
            "{listed:?}"
        );
    }
    let none = Arc::new(ScriptedGit::new().answers(&RECORDS, ""));
    assert_eq!(vcs(&none).commit_records(&rev("a"), &rev("b")).unwrap(), []);
    let failing = Arc::new(ScriptedGit::new().fails(&RECORDS, 128, "fatal: bad revision"));
    assert!(vcs(&failing).commit_records(&rev("a"), &rev("b")).is_err());
}

#[test]
fn the_first_commit_adding_a_file_is_the_oldest_and_an_option_is_never_asked() {
    let args = |file: &'static str| {
        vec![
            "--literal-pathspecs",
            "log",
            "--diff-filter=A",
            "--reverse",
            "--format=%H",
            "HEAD",
            "--",
            file,
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&args("a.md"), &format!("{C1}\n{C2}\n"))
            .answers(&args("never.md"), ""),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.first_commit_adding("a.md"), Some(object(C1)));
    assert_eq!(vcs.first_commit_adding("never.md"), None);
    assert_eq!(
        vcs.first_commit_adding("gone.md"),
        None,
        "git couldn't answer"
    );
    assert_eq!(vcs.first_commit_adding("--output=x"), None);
    assert!(
        !git.asked_args()
            .iter()
            .any(|a| a.contains(&"--output=x".to_string())),
        "never given to git"
    );
}

#[test]
fn head_is_the_commit_checked_out_and_none_outside_a_repository() {
    let outside = Arc::new(ScriptedGit::new().fails(
        &["rev-parse", "--git-dir"],
        128,
        "not a git repository",
    ));
    assert_eq!(vcs(&outside).head(), None);
    let inside = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--git-dir"], ".git\n")
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "HEAD^{commit}",
                ],
                SHA,
            ),
    );
    assert_eq!(vcs(&inside).head(), Some(object(SHA)));
}
