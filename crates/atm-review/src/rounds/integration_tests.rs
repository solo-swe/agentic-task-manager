//! The rounds' integration tests: rounds made from throwaway repositories, through git. Reading hunks and following
//! anchors on values is `tests`.

use super::Placement;
use atm_vcs::Rev;

mod own_commits;
mod views;

/// A repository with `a.rs` committed, and two rounds of uncommitted changes to it in a review.
#[test]
fn two_uncommitted_rounds_compare_and_a_comment_moves_or_drifts_across_them() {
    use super::{compare, from_working, place};
    use crate::memory::MemoryStore;
    use crate::model::{Actor, Anchor, ReviewRef, Status};
    use crate::rules::Reviews;
    use crate::store::NewReview;

    let dir = atm_common::test_dir::TestDir::new();
    let root = dir.path();
    let git = |args: &[&str]| {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
        all.extend_from_slice(args);
        assert!(
            atm_fs::git::Git::system().ask(&all, root).is_some(),
            "git {args:?}"
        );
    };
    git(&["init", "-q"]);
    std::fs::write(
        root.join("a.rs"),
        "fn a() {}\nfn b() {}\nlet shell = 0;\nfn c() {}\n",
    )
    .unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "base"]);
    let vcs = atm_vcs::Vcs::git(root, atm_fs::git::Git::system());
    let agent = Actor::from("claude:0f56a916");

    // Round 1: line 3 changed
    std::fs::write(
        root.join("a.rs"),
        "fn a() {}\nfn b() {}\nlet shell = 1;\nfn c() {}\n",
    )
    .unwrap();
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews
        .create(&NewReview {
            title: "Rounds".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(agent.clone()),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: from_working(&vcs, "HEAD", &agent).unwrap(),
        })
        .unwrap();
    let on = |lines: (u32, u32), quote: &str| Anchor {
        round: Some(1),
        path: Some("a.rs".into()),
        lines: Some(lines),
        quote: Some(quote.into()),
        ..Anchor::default()
    };

    // Round 2: two lines added at the top, line 3 rewritten again
    std::fs::write(
        root.join("a.rs"),
        "// one\n// two\nfn a() {}\nfn b() {}\nlet shell = shell_pid();\nfn c() {}\n",
    )
    .unwrap();
    reviews
        .add_round(
            &ReviewRef::numbered(1),
            &from_working(&vcs, "HEAD", &agent).unwrap(),
        )
        .unwrap();
    let review = crate::test_support::served(&store, &ReviewRef::numbered(1)).unwrap();
    let rounds = crate::store::ReviewStore::review(&store, &ReviewRef::numbered(1)).unwrap();
    let between = compare(&vcs, &rounds, &review, 1, 2).unwrap();
    assert!(
        between.0.contains("+// one") && between.0.contains("+let shell = shell_pid();"),
        "{}",
        between.0
    );
    assert!(
        !between.0.contains("+let shell = 1;"),
        "only what changed since round 1"
    );

    // `fn b` untouched: moved down two lines; `let shell = 1;` rewritten: drifted
    assert_eq!(
        place(&vcs, &rounds, &review, &on((2, 2), "fn b() {}"), 2).unwrap(),
        Placement::At((4, 4))
    );
    assert_eq!(
        place(&vcs, &rounds, &review, &on((3, 3), "let shell = 1;"), 2).unwrap(),
        Placement::Drifted {
            last: (5, 5),
            made_on: 1,
            lines: (3, 3)
        }
    );
    // The user's index was never touched: the file is still only modified in the working tree
    let status = atm_fs::git::Git::system()
        .ask(&["status", "--porcelain"], root)
        .unwrap();
    assert_eq!(status, "M a.rs");
}

/// A throwaway repository, its files committed as `base`.
fn repo(files: &[(&str, &[u8])]) -> (atm_common::test_dir::TestDir, atm_vcs::Vcs) {
    let dir = atm_common::test_dir::TestDir::new();
    git(dir.path(), &["init", "-q"]);
    write(dir.path(), files);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "base"]);
    let vcs = atm_vcs::Vcs::git(dir.path(), atm_fs::git::Git::system());
    (dir, vcs)
}

fn git(root: &std::path::Path, args: &[&str]) {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend_from_slice(args);
    assert!(
        atm_fs::git::Git::system().ask(&all, root).is_some(),
        "git {args:?}"
    );
}

fn write(root: &std::path::Path, files: &[(&str, &[u8])]) {
    for (path, data) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
}

const TASKS: &str = ".agentic-task-manager/tasks.json";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\0";

fn changes(round: &crate::store::NewRound) -> Vec<(String, crate::model::FileStatus, bool)> {
    let mut files: Vec<_> = round
        .files
        .iter()
        .map(|f| (f.path.clone(), f.status.clone(), f.binary))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn a_range_round_names_its_commits_and_every_change_but_the_task_folders() {
    use super::{from_range, tree};
    use crate::model::{Actor, FileStatus, Round, RoundKind};

    let old = b"one\ntwo\nthree\nfour\nfive\n";
    let (dir, vcs) = repo(&[
        ("a.rs", b"fn a() {}\n"),
        ("b.txt", b"b\n"),
        ("old.md", old),
        (TASKS, b"{}\n"),
    ]);
    let root = dir.path();
    write(
        root,
        &[
            ("a.rs", b"fn a() { 1 }\n"),
            ("c.rs", b"fn c() {}\n"),
            ("img.png", PNG),
            (TASKS, b"{\"x\": 1}\n"),
        ],
    );
    git(root, &["rm", "-q", "b.txt"]);
    git(root, &["mv", "old.md", "new.md"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "head"]);
    let by = Actor::from("claude:A");
    let made = from_range(&vcs, "HEAD~1", "HEAD", &by).unwrap();
    let round = made.round;
    assert_eq!(
        round.kind,
        RoundKind::Commit {
            commit: vcs.resolve(&Rev::head()).unwrap().to_string(),
            version: super::COMMIT_ROUND_FORMAT,
        }
    );
    assert_eq!(
        made.base.as_str(),
        vcs.resolve(&Rev::new("HEAD~1").unwrap())
            .unwrap()
            .to_string()
    );
    assert_eq!(round.by, by);
    assert_eq!(
        changes(&round),
        [
            ("a.rs".into(), FileStatus::Modified, false),
            ("b.txt".into(), FileStatus::Deleted, false),
            ("c.rs".into(), FileStatus::Added, false),
            ("img.png".into(), FileStatus::Added, true),
            (
                "new.md".into(),
                FileStatus::Renamed {
                    from: "old.md".into()
                },
                false
            ),
        ]
    );
    // No diff stored (ADR-018 §7)
    assert_eq!(round.patch, crate::model::Patch::default());
    // Its tree is the head commit's
    let first = Round {
        number: 1,
        kind: round.kind.clone(),
        submodule: round.submodule.clone(),
        files: round.files.clone(),
        by: by.clone(),
        at: atm_common::Instant::EPOCH,
        note: None,
    };
    let head_tree = tree(&vcs, &first, &round.patch).unwrap();
    assert_eq!(head_tree, Rev::of(&vcs.tree_of(&Rev::head()).unwrap()));
    assert_eq!(
        vcs.file_in(&head_tree, "c.rs").as_deref(),
        Some("fn c() {}\n")
    );
    // An end that isn't a commit
    for (base, head) in [("nope", "HEAD"), ("HEAD", "nope")] {
        assert!(matches!(
            from_range(&vcs, base, head, &by),
            Err(atm_common::Error::Invalid(_))
        ));
    }
}

#[test]
fn a_working_round_has_new_files_too_its_binary_ones_listed_and_its_tree_rebuilt() {
    use super::{from_working, tree};
    use crate::model::{Actor, FileStatus, Round, RoundKind};

    let (dir, vcs) = repo(&[("a.rs", b"fn a() {}\n"), (TASKS, b"{}\n")]);
    let root = dir.path();
    write(
        root,
        &[
            ("a.rs", b"fn a() { 1 }\n"),
            ("src/new.rs", b"fn new() {}\n"),
            ("img.png", PNG),
            (TASKS, b"{\"x\": 1}\n"),
        ],
    );
    let by = Actor::from("claude:A");
    let round = from_working(&vcs, "HEAD", &by).unwrap();
    assert_eq!(
        round.kind,
        RoundKind::Working {
            base: vcs.resolve(&Rev::head()).unwrap().to_string()
        }
    );
    assert_eq!(
        changes(&round),
        [
            ("a.rs".into(), FileStatus::Modified, false),
            ("img.png".into(), FileStatus::Added, true),
            ("src/new.rs".into(), FileStatus::Added, false),
        ]
    );
    // The files stay as the user left them: new ones untracked
    let status = atm_fs::git::Git::system()
        .ask(&["status", "--porcelain"], root)
        .unwrap();
    assert!(status.contains("?? src/"), "{status}");
    // Rebuilt from its base and its diff, the binary file left as the base had it (not at all)
    let first = Round {
        number: 1,
        kind: round.kind.clone(),
        submodule: round.submodule.clone(),
        files: round.files.clone(),
        by,
        at: atm_common::Instant::EPOCH,
        note: None,
    };
    let rebuilt = tree(&vcs, &first, &round.patch).unwrap();
    assert_eq!(
        vcs.file_in(&rebuilt, "src/new.rs").as_deref(),
        Some("fn new() {}\n")
    );
    assert_eq!(
        vcs.file_in(&rebuilt, "a.rs").as_deref(),
        Some("fn a() { 1 }\n")
    );
    assert_eq!(vcs.file_in(&rebuilt, "img.png"), None);
    assert_eq!(vcs.file_in(&rebuilt, TASKS).as_deref(), Some("{}\n"));
    assert!(matches!(
        from_working(&vcs, "nope", &Actor::from("claude:A")),
        Err(atm_common::Error::Invalid(_))
    ));
}

// ATM-622 (Hakan, 2026-11-18): a later files round naming only the file that changed showed every other file of
// the review as deleted since the round before
#[test]
fn a_files_round_that_names_fewer_files_compares_only_what_it_has() {
    use super::{compare, from_files};
    use crate::memory::MemoryStore;
    use crate::model::{Actor, ReviewRef, Status};
    use crate::rules::Reviews;
    use crate::store::NewReview;

    let (dir, vcs) = repo(&[
        ("docs/plan.md", b"# Plan\n\nOld step.\nKept step.\n"),
        ("docs/notes.md", b"# Notes\n\nA note.\n"),
    ]);
    let by = Actor::from("claude:A");
    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews
        .create(&NewReview {
            title: "Plan".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(by.clone()),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: from_files(
                &vcs,
                &[
                    atm_common::ProjectPath::parse("docs/plan.md").unwrap(),
                    atm_common::ProjectPath::parse("docs/notes.md").unwrap(),
                ],
                &by,
            )
            .unwrap(),
        })
        .unwrap();
    write(
        dir.path(),
        &[("docs/plan.md", b"# Plan\n\nNew step.\nKept step.\n")],
    );
    reviews
        .add_round(
            &ReviewRef::numbered(1),
            &from_files(
                &vcs,
                &[atm_common::ProjectPath::parse("docs/plan.md").unwrap()],
                &by,
            )
            .unwrap(),
        )
        .unwrap();
    let review = crate::test_support::served(&store, &ReviewRef::numbered(1)).unwrap();
    let rounds = crate::store::ReviewStore::review(&store, &ReviewRef::numbered(1)).unwrap();
    let between = compare(&vcs, &rounds, &review, 1, 2).unwrap();
    // The one line that changed, and nothing about the file round 2 didn't name
    assert!(
        between.0.contains("-Old step.") && between.0.contains("+New step."),
        "{}",
        between.0
    );
    assert!(!between.0.contains("notes.md"), "{}", between.0);
    assert!(!between.0.contains("deleted file"), "{}", between.0);
}

#[test]
fn a_files_round_is_its_files_whole_as_if_added_and_compares_with_the_next() {
    use super::{compare, from_files, place, tree};
    use crate::memory::MemoryStore;
    use crate::model::{Actor, Anchor, FileStatus, ReviewRef, RoundKind, Status};
    use crate::rules::Reviews;
    use crate::store::{NewReview, ReviewStore};

    let (dir, vcs) = repo(&[
        ("docs/plan.md", b"# Plan\n\nOld step.\nKept step.\n"),
        ("a.rs", b"fn a() {}\n"),
    ]);
    let by = Actor::from("claude:A");
    assert!(matches!(
        from_files(&vcs, &[], &by),
        Err(atm_common::Error::Invalid(_))
    ));
    assert!(
        from_files(
            &vcs,
            &[atm_common::ProjectPath::parse("none.md").unwrap()],
            &by
        )
        .is_err()
    );
    let first = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("docs/plan.md").unwrap()],
        &by,
    )
    .unwrap();
    assert_eq!(first.kind, RoundKind::Files);
    assert_eq!(
        changes(&first),
        [("docs/plan.md".into(), FileStatus::Added, false)]
    );
    assert!(first.patch.0.contains("+Old step."), "{}", first.patch.0);

    let mut store = MemoryStore::new();
    let mut reviews = Reviews::new(&mut store);
    reviews
        .create(&NewReview {
            title: "Plan".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(by.clone()),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first,
        })
        .unwrap();
    write(
        dir.path(),
        &[("docs/plan.md", b"# Plan\n\nNew step.\nKept step.\n")],
    );
    reviews
        .add_round(
            &ReviewRef::numbered(1),
            &from_files(
                &vcs,
                &[atm_common::ProjectPath::parse("docs/plan.md").unwrap()],
                &by,
            )
            .unwrap(),
        )
        .unwrap();
    let review = crate::test_support::served(&store, &ReviewRef::numbered(1)).unwrap();
    let rounds = store.review(&ReviewRef::numbered(1)).unwrap();
    // Rebuilt from nothing: the named files only
    let rebuilt = tree(
        &vcs,
        &review.rounds[0],
        &super::RoundDiffs::diff_of(&rounds, 1).unwrap(),
    )
    .unwrap();
    assert!(vcs.file_in(&rebuilt, "docs/plan.md").is_some());
    assert_eq!(vcs.file_in(&rebuilt, "a.rs"), None);
    let between = compare(&vcs, &rounds, &review, 1, 2).unwrap();
    assert!(
        between.0.contains("-Old step.") && between.0.contains("+New step."),
        "{}",
        between.0
    );
    assert!(!between.0.contains("+# Plan"), "{}", between.0);
    // A comment on the kept line stays on it
    let kept = Anchor {
        round: Some(1),
        path: Some("docs/plan.md".into()),
        lines: Some((4, 4)),
        quote: Some("Kept step.".into()),
        ..Anchor::default()
    };
    assert_eq!(
        place(&vcs, &rounds, &review, &kept, 2).unwrap(),
        Placement::At((4, 4))
    );
}
