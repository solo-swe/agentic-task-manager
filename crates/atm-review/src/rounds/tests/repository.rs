//! The rounds' rules on a mock repository (ATM-918): which repository a round is in, what a round records, how a
//! round's tree is had, what a view spans, a new round as its increment, and an anchor placed. Git itself is
//! `integration_tests`'.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use atm_common::{Error, Result, TASK_DIR};
use atm_vcs::{ChangedFile, Diff, MockVersionControl, Rev, Vcs};

use super::super::{
    Placement, RoundDiffs, RoundStart, TaskNames, as_increment, between, from_files, from_range,
    from_working, place, repository, round_tree, tree,
};
use crate::model::{
    Actor, Anchor, FileChange, FileStatus, Patch, Review, ReviewHeader, ReviewId, ReviewRef, Round,
    RoundKind, Status,
};
use crate::store::NewRound;

/// A full object ID made from `name`: the fake's commits and trees.
fn id(name: &str) -> String {
    atm_common::sha1::sha1_hex(name.as_bytes())
}

fn short(sha: &str) -> String {
    sha.chars().take(12).collect()
}

/// What a test's repository holds; [`FakeRepository::handle`] is a mock answering from it, which records what it was
/// asked and works out trees by name: a commit's tree is `id("tree <commit>")`, a patch applied `id("<base> + <patch>")`.
#[derive(Debug, Clone, Default)]
struct FakeRepository {
    shown: Option<String>,
    /// Revisions by name, to their commits
    commits: HashMap<String, String>,
    submodules: HashMap<String, FakeRepository>,
    /// `diff_range`'s answers, by (base, head) as asked
    ranges: HashMap<(String, String), Diff>,
    /// `diff_working`'s answers, by base
    working: HashMap<String, Diff>,
    /// `diff_files`' answer
    files: Diff,
    /// Patches that don't apply
    failing: Vec<String>,
    /// `commits_between`'s answers, by (base, head)
    histories: HashMap<(String, String), Vec<(String, String)>>,
    /// `diff_trees`' answers, by (from, to)
    tree_diffs: HashMap<(String, String), String>,
    /// `file_in`'s answers, by (tree, path)
    texts: HashMap<(String, String), String>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl FakeRepository {
    fn with_commits(names: &[&str]) -> Self {
        Self {
            commits: names.iter().map(|n| ((*n).to_owned(), id(n))).collect(),
            ..Self::default()
        }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn tree_name(commit: &str) -> String {
        id(&format!("tree {commit}"))
    }

    /// The version control a round is made with: a mock answering from what this holds.
    fn handle(&self) -> Vcs {
        let mut git = MockVersionControl::new();
        let held = self.clone();
        git.expect_shown_folder().return_const(held.shown.clone());
        let submodules = held.submodules.clone();
        git.expect_submodule_at()
            .returning(move |folder| submodules.get(folder).map(FakeRepository::handle));
        let commits = held.commits.clone();
        git.expect_resolve().returning(move |rev| {
            let name = rev.as_str();
            commits
                .get(name)
                .cloned()
                .or_else(|| commits.values().find(|sha| *sha == name).cloned())
        });
        let (asked, ranges) = (held.asked.clone(), held.ranges.clone());
        git.expect_diff_range()
            .returning(move |base, head, leave_out| {
                asked
                    .lock()
                    .unwrap()
                    .push(format!("diff_range {base} {head} {leave_out:?}"));
                ranges
                    .get(&(base.to_string(), head.to_string()))
                    .cloned()
                    .ok_or_else(|| Error::failed(format!("no diff {base}..{head}")))
            });
        let (asked, working) = (held.asked.clone(), held.working.clone());
        git.expect_diff_working().returning(move |base, leave_out| {
            asked
                .lock()
                .unwrap()
                .push(format!("diff_working {base} {leave_out:?}"));
            Ok(working.get(base.as_str()).cloned().unwrap_or_default())
        });
        let (asked, files) = (held.asked.clone(), held.files.clone());
        git.expect_diff_files().returning(move |paths| {
            asked.lock().unwrap().push(format!("diff_files {paths:?}"));
            Ok(files.clone())
        });
        git.expect_tree_of()
            .returning(|commit| Ok(Self::tree_name(commit.as_str())));
        let (asked, failing) = (held.asked.clone(), held.failing.clone());
        git.expect_tree_after().returning(move |base, patch, skip| {
            asked
                .lock()
                .unwrap()
                .push(format!("tree_after {base:?} {patch} {skip:?}"));
            if failing.iter().any(|p| p == patch) {
                return Err(Error::failed(format!("{patch} doesn't apply")));
            }
            let base = base.map_or("empty", Rev::as_str);
            Ok(id(&format!("{base} + {patch}")))
        });
        git.expect_empty_tree().returning(|| Ok(id("empty tree")));
        let asked = held.asked.clone();
        git.expect_diff_between()
            .returning(move |from, to, only, leave_out| {
                asked
                    .lock()
                    .unwrap()
                    .push(format!("diff_between {from} {to} {only:?} {leave_out:?}"));
                Ok(Diff {
                    patch: format!("{from}..{to}"),
                    files: Vec::new(),
                })
            });
        let histories = held.histories.clone();
        git.expect_commits_between().returning(move |base, head| {
            histories
                .get(&(base.to_string(), head.to_string()))
                .cloned()
                .ok_or_else(|| Error::failed("no history"))
        });
        let tree_diffs = held.tree_diffs.clone();
        git.expect_diff_trees().returning(move |from, to, _| {
            Ok(tree_diffs
                .get(&(from.to_string(), to.to_string()))
                .cloned()
                .unwrap_or_default())
        });
        let texts = held.texts;
        git.expect_file_in()
            .returning(move |tree, path| texts.get(&(tree.to_string(), path.to_owned())).cloned());
        Vcs::new(Arc::new(git))
    }
}

/// A store's rounds' diffs, faked
struct FakeDiffs(HashMap<u32, Patch>);

impl RoundDiffs for FakeDiffs {
    fn diff_of(&self, _: &ReviewId, round: u32) -> Result<Patch> {
        self.0
            .get(&round)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no round {round}")))
    }
}

fn no_diffs() -> FakeDiffs {
    FakeDiffs(HashMap::new())
}

fn by() -> Actor {
    Actor::from("claude:A")
}

fn round(number: u32, kind: RoundKind) -> Round {
    Round {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: by(),
        at: String::new(),
    }
}

fn file(path: &str, binary: bool) -> FileChange {
    FileChange {
        path: path.into(),
        status: FileStatus::Modified,
        binary,
    }
}

fn range(base: &str, head: &str) -> RoundKind {
    RoundKind::Range {
        base: id(base),
        head: id(head),
    }
}

fn review(rounds: Vec<Round>) -> Review {
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef::numbered(1),
            number: 1,
            title: "T".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            reviewers: Vec::new(),
            created: String::new(),
            updated: String::new(),
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

fn diff_of(changed: &str, patch: &str) -> Diff {
    Diff {
        patch: patch.into(),
        files: vec![ChangedFile {
            path: changed.into(),
            status: 'M',
            from: None,
            binary: false,
        }],
    }
}

#[test]
fn a_round_is_in_the_projects_repository_or_the_submodule_it_names() {
    let mut vcs = FakeRepository::default();
    let lib = FakeRepository {
        shown: Some("lib".into()),
        ..FakeRepository::default()
    };
    vcs.submodules.insert("lib".into(), lib);
    let mine = round(1, RoundKind::Files);
    assert_eq!(
        repository(&vcs.handle(), &mine).unwrap().shown_folder(),
        None
    );
    let of_lib = Round {
        submodule: Some("lib".into()),
        ..mine.clone()
    };
    assert_eq!(
        repository(&vcs.handle(), &of_lib).unwrap().shown_folder(),
        Some("lib".to_owned())
    );
    let of_other = Round {
        submodule: Some("vendor".into()),
        ..mine
    };
    let missing = repository(&vcs.handle(), &of_other).unwrap_err();
    assert!(matches!(missing, Error::NotFound(_)));
    assert!(
        missing
            .to_string()
            .contains("git submodule update --init vendor"),
        "{missing}"
    );
}

#[test]
fn a_range_round_records_its_commits_by_sha_without_atms_folder() {
    let mut vcs = FakeRepository::with_commits(&["main", "HEAD"]);
    vcs.ranges
        .insert((id("main"), id("HEAD")), diff_of("a.rs", "p"));
    let made = from_range(&vcs.handle(), "main", "HEAD", &by()).unwrap();
    assert_eq!(made.kind, range("main", "HEAD"));
    assert_eq!(made.submodule, None);
    assert_eq!(made.patch, Patch("p".into()));
    assert_eq!(made.files, [file("a.rs", false)]);
    assert_eq!(
        vcs.asked(),
        [format!(
            "diff_range {} {} [{TASK_DIR:?}]",
            id("main"),
            id("HEAD")
        )]
    );
    // A revision that isn't a commit here
    let refused = from_range(&vcs.handle(), "main", "nope", &by()).unwrap_err();
    assert_eq!(refused.to_string(), "nope isn't a commit here");
    assert_eq!(refused.code(), 2);
}

#[test]
fn a_submodules_round_records_its_folder() {
    let mut vcs = FakeRepository::with_commits(&["HEAD"]);
    vcs.shown = Some("lib".into());
    let made = from_working(&vcs.handle(), "HEAD", &by()).unwrap();
    assert_eq!(made.submodule.as_deref(), Some("lib"));
    assert_eq!(made.kind, RoundKind::Working { base: id("HEAD") });
    assert_eq!(
        vcs.asked(),
        [format!("diff_working {} [{TASK_DIR:?}]", id("HEAD"))]
    );
}

#[test]
fn a_files_round_needs_a_file() {
    let vcs = FakeRepository {
        files: diff_of("plan.md", "+plan"),
        ..FakeRepository::default()
    };
    let refused = from_files(&vcs.handle(), &[], &by()).unwrap_err();
    assert_eq!(refused.to_string(), "name at least one file to review");
    assert!(vcs.asked().is_empty(), "git isn't asked");
    let made = from_files(&vcs.handle(), &["plan.md".into()], &by()).unwrap();
    assert_eq!(made.kind, RoundKind::Files);
    assert_eq!(made.files, [file("plan.md", false)]);
}

#[test]
fn a_rounds_tree_is_its_heads_or_its_files_rebuilt_without_binaries() {
    let vcs = FakeRepository::default();
    let patch = Patch("p".into());
    assert_eq!(
        tree(&vcs.handle(), &round(1, range("a", "b")), &patch)
            .unwrap()
            .as_str(),
        FakeRepository::tree_name(&id("b"))
    );
    let working = Round {
        files: vec![file("a.rs", false), file("logo.png", true)],
        ..round(1, RoundKind::Working { base: id("a") })
    };
    assert_eq!(
        tree(&vcs.handle(), &working, &patch).unwrap().as_str(),
        id(&format!("{} + p", id("a")))
    );
    assert_eq!(
        tree(&vcs.handle(), &round(1, RoundKind::Files), &patch)
            .unwrap()
            .as_str(),
        id("empty + p")
    );
    assert_eq!(
        vcs.asked(),
        [
            format!("tree_after Some(Rev({:?})) p [\"logo.png\"]", id("a")),
            "tree_after None p []".to_string()
        ]
    );
    // A round of own commits is rebuilt from the one before, not here
    let commits = RoundKind::Commits {
        base: id("a"),
        head: id("b"),
        commits: Vec::new(),
    };
    let refused = tree(&vcs.handle(), &round(2, commits), &patch).unwrap_err();
    assert!(refused.to_string().contains("read it with round_tree"));
    // A recorded commit that isn't a full object ID is refused before git
    let bad = round(
        1,
        RoundKind::Working {
            base: "HEAD".into(),
        },
    );
    assert!(tree(&vcs.handle(), &bad, &patch).is_err());
}

#[test]
fn a_round_of_own_commits_is_the_round_befores_tree_with_its_diff() {
    let vcs = FakeRepository::default();
    let commits = RoundKind::Commits {
        base: id("b"),
        head: id("c"),
        commits: vec![id("c")],
    };
    let r = review(vec![round(1, range("a", "b")), round(2, commits.clone())]);
    let diffs = FakeDiffs(HashMap::from([
        (1, Patch("p1".into())),
        (2, Patch("p2".into())),
    ]));
    let before = FakeRepository::tree_name(&id("b"));
    assert_eq!(
        round_tree(&vcs.handle(), &diffs, &r, 2).unwrap().as_str(),
        id(&format!("{before} + p2"))
    );
    // None before it
    let alone = review(vec![round(1, commits)]);
    let refused = round_tree(
        &vcs.handle(),
        &FakeDiffs(HashMap::from([(1, Patch::default())])),
        &alone,
        1,
    )
    .unwrap_err();
    assert!(refused.to_string().contains("there is none"), "{refused}");
    // No such round
    assert!(matches!(
        round_tree(&vcs.handle(), &diffs, &r, 9),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn a_view_from_the_base_starts_at_the_first_rounds_base_or_the_empty_tree() {
    let vcs = FakeRepository::default();
    let diffs = FakeDiffs(HashMap::from([(1, Patch::default())]));
    let ranged = review(vec![round(1, range("a", "b"))]);
    let view = between(&vcs.handle(), &diffs, &ranged, RoundStart::Base, 1).unwrap();
    assert_eq!(view.before.as_str(), id("a"));
    assert_eq!(view.after.as_str(), FakeRepository::tree_name(&id("b")));
    assert_eq!(
        vcs.asked().last().unwrap(),
        &format!(
            "diff_between {} {} [] [{TASK_DIR:?}]",
            view.before, view.after
        )
    );
    let whole = review(vec![round(1, RoundKind::Files)]);
    let view = between(&vcs.handle(), &diffs, &whole, RoundStart::Base, 1).unwrap();
    assert_eq!(view.before.as_str(), id("empty tree"));
}

#[test]
fn a_view_with_a_files_round_spans_only_the_files_it_names() {
    let vcs = FakeRepository::default();
    let diffs = FakeDiffs(HashMap::from([
        (1, Patch("p1".into())),
        (2, Patch("p2".into())),
    ]));
    let first = Round {
        files: vec![file("a.md", false), file("b.md", false)],
        ..round(1, RoundKind::Files)
    };
    let second = Round {
        files: vec![file("a.md", false)],
        ..round(2, RoundKind::Files)
    };
    let r = review(vec![first, second]);
    between(&vcs.handle(), &diffs, &r, RoundStart::Base, 2).unwrap();
    assert!(
        vcs.asked()
            .last()
            .unwrap()
            .ends_with(&format!("[\"a.md\"] [{TASK_DIR:?}]")),
        "{:?}",
        vcs.asked()
    );
}

#[test]
fn a_view_since_a_round_needs_an_earlier_round_of_the_same_repository() {
    let vcs = FakeRepository::default();
    let diffs = FakeDiffs(HashMap::from([
        (1, Patch::default()),
        (2, Patch::default()),
    ]));
    let r = review(vec![round(1, range("a", "b")), round(2, range("b", "c"))]);
    for m in [2, 3] {
        let refused = between(&vcs.handle(), &diffs, &r, RoundStart::Round(m), 2).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!("round 2 since round {m}: name an earlier round")
        );
    }
    let view = between(&vcs.handle(), &diffs, &r, RoundStart::Round(1), 2).unwrap();
    assert_eq!(view.before.as_str(), FakeRepository::tree_name(&id("b")));
    let of_lib = Round {
        submodule: Some("lib".into()),
        ..round(2, range("b", "c"))
    };
    let mixed = review(vec![round(1, range("a", "b")), of_lib]);
    let refused = between(&vcs.handle(), &diffs, &mixed, RoundStart::Round(1), 2).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "round 1 is of the project and round 2 of the submodule lib: rounds of different repositories don't compare"
    );
    assert!(matches!(
        between(
            &vcs.handle(),
            &diffs,
            &review(Vec::new()),
            RoundStart::Base,
            1
        ),
        Err(Error::NotFound(_))
    ));
}

/// The new round of a review whose round 1 is `a..b`: a range from `base` to `c`
fn next_range(base: &str) -> NewRound {
    NewRound {
        kind: range(base, "c"),
        submodule: None,
        files: Vec::new(),
        patch: Patch("as given".into()),
        by: by(),
    }
}

/// A repository with commits a, b, c and x, and the diff b..c
fn three_commits() -> FakeRepository {
    let mut vcs = FakeRepository::with_commits(&["a", "b", "c", "x"]);
    vcs.ranges
        .insert((id("b"), id("c")), diff_of("a.rs", "b..c"));
    vcs
}

#[test]
fn a_new_round_that_doesnt_follow_on_is_kept_as_it_is() {
    let vcs = three_commits();
    let tasks = TaskNames::default();
    // No round before, a working round before, a files round now, another repository
    let cases = [
        (review(Vec::new()), next_range("b")),
        (
            review(vec![round(1, RoundKind::Working { base: id("a") })]),
            next_range("b"),
        ),
        (
            review(vec![round(1, range("a", "b"))]),
            NewRound {
                kind: RoundKind::Files,
                ..next_range("b")
            },
        ),
        (
            review(vec![round(1, range("a", "b"))]),
            NewRound {
                submodule: Some("lib".into()),
                ..next_range("b")
            },
        ),
    ];
    for (r, new) in cases {
        let (kept, said) = as_increment(&vcs.handle(), &no_diffs(), &r, new.clone(), &tasks);
        assert_eq!((kept, said), (new, None));
    }
}

#[test]
fn a_range_from_elsewhere_is_recorded_from_where_the_round_before_ended() {
    let vcs = three_commits();
    let r = review(vec![round(1, range("a", "b"))]);
    let (made, said) = as_increment(
        &vcs.handle(),
        &no_diffs(),
        &r,
        next_range("x"),
        &TaskNames::default(),
    );
    assert_eq!(made.kind, range("b", "c"));
    assert_eq!(made.patch, Patch("b..c".into()));
    assert_eq!(
        said.unwrap(),
        format!(
            "its range started at {}, not where round 1 ended ({}): recorded from there, so the round is what it changed",
            short(&id("x")),
            short(&id("b"))
        )
    );
    // Following on: no words
    let (made, said) = as_increment(
        &vcs.handle(),
        &no_diffs(),
        &r,
        next_range("b"),
        &TaskNames::default(),
    );
    assert_eq!((made.kind, said), (range("b", "c"), None));
    // The round before's head not here: kept as given
    let elsewhere = review(vec![round(1, range("a", "gone"))]);
    let (made, said) = as_increment(
        &vcs.handle(),
        &no_diffs(),
        &elsewhere,
        next_range("x"),
        &TaskNames::default(),
    );
    assert_eq!((made, said), (next_range("x"), None));
}

/// A review of ATM-1 whose round 1 is `a..b`, with b..c holding commits `mine` (ATM-1's) and `other` (ATM-2's)
fn with_other_work() -> (FakeRepository, Review, FakeDiffs, TaskNames) {
    let mut vcs = three_commits();
    let (mine, other) = (id("mine"), id("other"));
    vcs.histories.insert(
        (id("b"), id("c")),
        vec![
            (mine.clone(), "feat(ATM-1): mine\n\nbody".into()),
            (other.clone(), "feat(ATM-2): other".into()),
        ],
    );
    vcs.ranges
        .insert((format!("{mine}^"), mine), diff_of("a.rs", "mine's"));
    let tasks = TaskNames {
        own: vec!["ATM-1".into()],
        others: vec!["ATM-2".into()],
    };
    let diffs = FakeDiffs(HashMap::from([(1, Patch("p1".into()))]));
    (vcs, review(vec![round(1, range("a", "b"))]), diffs, tasks)
}

#[test]
fn other_work_in_the_range_is_left_out_of_the_round() {
    let (vcs, r, diffs, tasks) = with_other_work();
    let (made, said) = as_increment(&vcs.handle(), &diffs, &r, next_range("b"), &tasks);
    assert_eq!(
        made.kind,
        RoundKind::Commits {
            base: id("b"),
            head: id("c"),
            commits: vec![id("mine")]
        }
    );
    let start = FakeRepository::tree_name(&id("b"));
    let applied = id(&format!("{start} + mine's"));
    assert_eq!(made.patch, Patch(format!("{start}..{applied}")));
    assert_eq!(
        said.unwrap(),
        format!(
            "left out 1 commit(s) of other work, made meanwhile: {} (feat(ATM-2): other)",
            short(&id("other"))
        )
    );
}

#[test]
fn own_commits_that_dont_apply_alone_keep_the_range_whole() {
    let (mut vcs, r, diffs, tasks) = with_other_work();
    vcs.failing.push("mine's".into());
    let (made, said) = as_increment(&vcs.handle(), &diffs, &r, next_range("b"), &tasks);
    assert_eq!(made.kind, range("b", "c"));
    assert_eq!(
        said.unwrap(),
        format!(
            "its own commits don't apply without the other work in its range ({} (feat(ATM-2): other)): kept whole, so the round shows that work too",
            short(&id("other"))
        )
    );
}

#[test]
fn a_range_of_only_the_reviews_own_commits_is_kept() {
    let (mut vcs, r, diffs, tasks) = with_other_work();
    vcs.histories.insert(
        (id("b"), id("c")),
        vec![
            (id("mine"), "feat(ATM-1): mine".into()),
            (id("loose"), "a commit naming no task".into()),
        ],
    );
    let (made, said) = as_increment(&vcs.handle(), &diffs, &r, next_range("b"), &tasks);
    assert_eq!((made.kind, said), (range("b", "c"), None));
}

#[test]
fn an_anchor_on_an_earlier_round_is_followed_through_the_change_between_the_trees() {
    let mut vcs = FakeRepository::default();
    let (tree_1, tree_2) = (
        FakeRepository::tree_name(&id("b")),
        FakeRepository::tree_name(&id("c")),
    );
    // Two lines added above line 5
    vcs.tree_diffs.insert(
        (tree_1.clone(), tree_2.clone()),
        "@@ -1,0 +1,2 @@\n+x\n+y\n".into(),
    );
    vcs.texts
        .insert((tree_2, "a.rs".into()), "x\ny\n1\n2\n3\n4\nfive\n".into());
    let r = review(vec![round(1, range("a", "b")), round(2, range("b", "c"))]);
    let diffs = FakeDiffs(HashMap::from([
        (1, Patch::default()),
        (2, Patch::default()),
    ]));
    let anchor = Anchor {
        round: 1,
        path: Some("a.rs".into()),
        lines: Some((5, 5)),
        quote: Some("five".into()),
        ..Anchor::default()
    };
    assert_eq!(
        place(&vcs.handle(), &diffs, &r, &anchor, 2).unwrap(),
        Placement::At((7, 7))
    );
}
