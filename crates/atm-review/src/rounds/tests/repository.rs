//! The rounds' rules on a repository in memory (ATM-918, ATM-921: atm-vcs's `FakeRepository`, which works out diffs and
//! trees from its files): which repository a round is in, what a round records, how a round's tree is had, what a view
//! spans, a new round as its increment, and an anchor placed. Git itself is `integration_tests`'.

use std::collections::HashMap;

use atm_common::{Error, ObjectId, Result, TASK_DIR};
use atm_vcs::fake::{FakeRepository, id, tree_id};
use atm_vcs::{Rev, Vcs};

use super::super::{
    COMMIT_ROUND_FORMAT, Placement, RoundDiffs, RoundStart, as_increment, between, file_changes,
    from_files, from_range, from_working, place, repository, round_tree, tree,
};
use crate::model::{
    Actor, Anchor, FileChange, FileStatus, Patch, Review, ReviewHeader, ReviewId, ReviewRef, Round,
    RoundKind, Status,
};
use crate::store::NewRound;

fn short(sha: &str) -> String {
    sha.chars().take(12).collect()
}

fn rev(text: &str) -> Rev {
    Rev::new(text).unwrap()
}

fn task_file() -> String {
    format!("{TASK_DIR}/tasks.json")
}

/// `HEAD`'s history: a (a.rs, and atm's task file), b (a.rs's first line and the task file changed), c (b.rs added);
/// x on no branch
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    let tasks = task_file();
    repo.commit_on_head(
        "a",
        "feat(ATM-1): a",
        &[
            ("a.rs", Some(b"1\n2\n3\n4\nfive\n")),
            (&tasks, Some(b"{}\n")),
        ],
    );
    repo.commit_on_head(
        "b",
        "feat(ATM-1): b",
        &[
            ("a.rs", Some(b"one\n2\n3\n4\nfive\n")),
            (&tasks, Some(b"{\"b\": 1}\n")),
        ],
    );
    repo.commit_on_head("c", "feat(ATM-1): c", &[("b.rs", Some(b"b\n"))]);
    repo.commit("x", &[("x.rs", b"x\n")]);
    repo
}

/// A store's rounds' diffs, faked
struct FakeDiffs(HashMap<u32, Patch>);

impl RoundDiffs for FakeDiffs {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        self.0
            .get(&round)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no round {round}")))
    }
}

fn no_diffs() -> FakeDiffs {
    FakeDiffs(HashMap::new())
}

/// Each round's diff an empty patch, for rounds 1 to `rounds`
fn empty_diffs(rounds: u32) -> FakeDiffs {
    FakeDiffs((1..=rounds).map(|n| (n, Patch::default())).collect())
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
        at: atm_common::Instant::EPOCH,
        note: None,
    }
}

/// The round a new one is recorded as
fn recorded(number: u32, new: &NewRound) -> Round {
    Round {
        files: new.files.clone(),
        submodule: new.submodule.clone(),
        ..round(number, new.kind.clone())
    }
}

fn file(path: &str, status: FileStatus, binary: bool) -> FileChange {
    FileChange {
        path: path.into(),
        status,
        binary,
    }
}

fn range(base: &str, head: &str) -> RoundKind {
    RoundKind::Range {
        base: id(base).to_string(),
        head: id(head).to_string(),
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
            worker: None,
            reviewers: Vec::new(),
            baseline: None,
            created: atm_common::Instant::EPOCH,
            updated: atm_common::Instant::EPOCH,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

/// A review of commit rounds whose work starts at the commit `baseline` names.
fn based_review(baseline: &str, rounds: Vec<Round>) -> Review {
    let mut review = review(rounds);
    review.header.baseline = Some(ObjectId::parse(id(baseline).as_ref()).unwrap());
    review
}

fn text(vcs: &Vcs, tree: &Rev, path: &str) -> Option<String> {
    vcs.file_in(tree, path)
}

#[test]
fn a_round_is_in_the_projects_repository_or_the_submodule_it_names() {
    let mut vcs = FakeRepository::default();
    let mut lib = FakeRepository::default();
    lib.shown_folder = Some("lib".into());
    vcs.submodules.push(("lib".into(), Some(lib)));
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

/// A review's commits are in the project's repository, or in the submodule it was opened in
#[test]
fn a_review_is_in_the_projects_repository_or_its_submodules() {
    use crate::code_review::{CodeReview, CommitId};
    let mut vcs = FakeRepository::default();
    let mut lib = FakeRepository::default();
    lib.shown_folder = Some("lib".into());
    vcs.submodules.push(("lib".into(), Some(lib)));
    let mut review = CodeReview::new(
        crate::code_review::test_support::identity("CR-7"),
        crate::code_review::test_support::waiting_data(),
        Vec::new(),
        CommitId::new(id("base")),
    );
    let in_folder = |review: &CodeReview| {
        super::super::review_repository(&vcs.handle(), review).map(|repo| repo.shown_folder())
    };
    assert_eq!(in_folder(&review), Ok(None));
    review.submodule = Some(atm_common::ProjectPath::parse("lib").unwrap());
    assert_eq!(in_folder(&review), Ok(Some("lib".to_owned())));
    review.submodule = Some(atm_common::ProjectPath::parse("vendor").unwrap());
    assert_eq!(
        in_folder(&review),
        Err(Error::NotFound(
            "CR-7 is of the submodule vendor, which isn't checked out here (git submodule update --init vendor)"
                .into()
        ))
    );
}

#[test]
fn a_range_round_is_a_commit_round_listing_its_files_without_atms_folder() {
    let vcs = history().handle();
    let made = from_range(&vcs, "a", "b", &by()).unwrap();
    // At its head, by SHA, its base as where a new review starts; no diff stored (ADR-018 §7)
    assert_eq!(made.round.kind, commit_kind("b"));
    assert_eq!(made.base.as_str(), id("a").to_string());
    assert_eq!(made.round.submodule, None);
    assert_eq!(made.round.patch, Patch::default());
    // The task file changed too, and is left out
    assert_eq!(
        made.round.files,
        [file("a.rs", FileStatus::Modified, false)]
    );
    // A revision that isn't a commit here
    let refused = from_range(&vcs, "a", "nope", &by()).unwrap_err();
    assert_eq!(refused.to_string(), "nope isn't a commit here");
    assert_eq!(refused.code(), 2);
}

#[test]
fn a_working_round_is_the_working_copy_against_its_base_and_a_submodules_records_its_folder() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[
        ("a.rs", "one\n2\n3\n4\nfive\n"),
        ("b.rs", "b\n"),
        ("new.rs", "n\n"),
        (&task_file(), "{\"now\": 1}\n"),
    ])
    .working;
    let made = from_working(&repo.handle(), "HEAD", &by()).unwrap();
    assert_eq!(
        made.kind,
        RoundKind::Working {
            base: id("c").to_string()
        }
    );
    assert_eq!(made.submodule, None);
    assert_eq!(made.files, [file("new.rs", FileStatus::Added, false)]);
    // In a submodule: its folder recorded
    repo.shown_folder = Some("lib".into());
    let made = from_working(&repo.handle(), "HEAD", &by()).unwrap();
    assert_eq!(made.submodule.as_deref(), Some("lib"));
}

#[test]
fn a_files_round_needs_a_file_there() {
    let vcs = FakeRepository::with_files(&[("plan.md", "plan\n")]).handle();
    let refused = from_files(&vcs, &[], &by()).unwrap_err();
    assert_eq!(refused.to_string(), "name at least one file to review");
    let made = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("plan.md").unwrap()],
        &by(),
    )
    .unwrap();
    assert_eq!(made.kind, RoundKind::Files);
    assert_eq!(made.files, [file("plan.md", FileStatus::Added, false)]);
    assert!(
        from_files(
            &vcs,
            &[atm_common::ProjectPath::parse("gone.md").unwrap()],
            &by()
        )
        .is_err()
    );
}

#[test]
fn a_rounds_tree_is_its_heads_or_its_files_rebuilt_without_binaries() {
    let mut repo = history();
    let patch = Patch::default();
    // A range's: its head's tree
    assert_eq!(
        tree(&repo.handle(), &round(1, range("a", "b")), &patch).unwrap(),
        Rev::of(&tree_id(&id("b")))
    );
    // A working round's: its base with its patch, its binary files left out
    repo.working =
        FakeRepository::with_files(&[("a.rs", "ONE\nTWO\n3\n4\nfive\n"), ("b.rs", "b\n")]).working;
    repo.file("logo.png").data = vec![0x89, b'P', 0];
    let vcs = repo.handle();
    let working = from_working(&vcs, "c", &by()).unwrap();
    assert!(
        working
            .files
            .iter()
            .any(|f| f.path == "logo.png" && f.binary)
    );
    let rebuilt = tree(&vcs, &recorded(1, &working), &working.patch).unwrap();
    assert_eq!(
        text(&vcs, &rebuilt, "a.rs").as_deref(),
        Some("ONE\nTWO\n3\n4\nfive\n")
    );
    assert_eq!(text(&vcs, &rebuilt, "logo.png"), None);
    // Files reviewed whole: on the empty tree
    let whole = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("b.rs").unwrap()],
        &by(),
    )
    .unwrap();
    let rebuilt = tree(&vcs, &recorded(1, &whole), &whole.patch).unwrap();
    assert_eq!(text(&vcs, &rebuilt, "b.rs").as_deref(), Some("b\n"));
    assert_eq!(text(&vcs, &rebuilt, "a.rs"), None);
    // A patch that doesn't apply to its base (a's first line isn't c's): refused
    let elsewhere = round(
        1,
        RoundKind::Working {
            base: id("a").to_string(),
        },
    );
    assert!(tree(&vcs, &elsewhere, &working.patch).is_err());
    // A round of own commits is rebuilt from the one before, not here
    let commits = RoundKind::Commits {
        base: id("a").to_string(),
        head: id("b").to_string(),
        commits: Vec::new(),
    };
    let refused = tree(&vcs, &round(2, commits), &patch).unwrap_err();
    assert!(refused.to_string().contains("read it with round_tree"));
    // A recorded commit that isn't a full object ID is refused before git
    let bad = round(
        1,
        RoundKind::Working {
            base: "HEAD".into(),
        },
    );
    assert!(tree(&vcs, &bad, &patch).is_err());
}

#[test]
fn a_round_of_own_commits_is_the_round_befores_tree_with_its_diff() {
    let vcs = history().handle();
    let own = Patch(
        vcs.diff_range(&rev("b"), &rev("c"), &[TASK_DIR])
            .unwrap()
            .patch,
    );
    let commits = RoundKind::Commits {
        base: id("b").to_string(),
        head: id("c").to_string(),
        commits: vec![id("c").to_string()],
    };
    let r = review(vec![round(1, range("a", "b")), round(2, commits.clone())]);
    let diffs = FakeDiffs(HashMap::from([(1, Patch::default()), (2, own)]));
    let made = round_tree(&vcs, &diffs, &r, 2).unwrap();
    assert_eq!(text(&vcs, &made, "b.rs").as_deref(), Some("b\n"));
    assert_eq!(
        text(&vcs, &made, "a.rs").as_deref(),
        Some("one\n2\n3\n4\nfive\n")
    );
    // None before it
    let alone = review(vec![round(1, commits)]);
    let refused = round_tree(&vcs, &empty_diffs(1), &alone, 1).unwrap_err();
    assert!(refused.to_string().contains("there is none"), "{refused}");
    // No such round
    assert!(matches!(
        round_tree(&vcs, &diffs, &r, 9),
        Err(Error::NotFound(_))
    ));
}

/// ATM-1027: the binary files a round of own commits changes come from its commits, listed in it or not (an older
/// atm's round lists none)
#[test]
fn a_round_of_own_commits_takes_its_binary_files_from_its_commits() {
    let mut repo = history();
    repo.commit_on_head(
        "d",
        "test(ATM-1): report",
        &[("shot.png", Some(b"PNG\0d")), ("b.rs", Some(b"b\nd\n"))],
    );
    repo.commit_on_head("e", "test(ATM-1): again", &[("shot.png", Some(b"PNG\0e"))]);
    let vcs = repo.handle();
    let change = vcs.diff_range(&rev("c"), &rev("e"), &[TASK_DIR]).unwrap();
    let commits = RoundKind::Commits {
        base: id("c").to_string(),
        head: id("e").to_string(),
        commits: vec![id("d").to_string(), id("e").to_string()],
    };
    let listed = Round {
        files: file_changes(change.files.clone()),
        ..round(2, commits.clone())
    };
    assert!(listed.files.iter().any(|f| f.binary));
    let diffs = FakeDiffs(HashMap::from([
        (1, Patch::default()),
        (2, Patch(change.patch.clone())),
    ]));
    for second in [listed, round(2, commits.clone())] {
        let r = review(vec![round(1, range("b", "c")), second]);
        let made = round_tree(&vcs, &diffs, &r, 2).unwrap();
        assert_eq!(text(&vcs, &made, "shot.png").as_deref(), Some("PNG\0e"));
        assert_eq!(text(&vcs, &made, "b.rs").as_deref(), Some("b\nd\n"));
    }
    // A commit it names that isn't here: refused
    let gone = RoundKind::Commits {
        base: id("c").to_string(),
        head: id("e").to_string(),
        commits: vec![id("nowhere").to_string()],
    };
    let r = review(vec![round(1, range("b", "c")), round(2, gone)]);
    assert!(round_tree(&vcs, &diffs, &r, 2).is_err());
}

#[test]
fn a_view_from_the_base_starts_at_the_first_rounds_base_or_the_empty_tree() {
    let mut repo = history();
    let ranged = review(vec![round(1, range("a", "b"))]);
    let view = between(
        &repo.handle(),
        &empty_diffs(1),
        &ranged,
        RoundStart::Base,
        1,
    )
    .unwrap();
    assert_eq!(view.before, Rev::of(&id("a")));
    assert_eq!(view.after, Rev::of(&tree_id(&id("b"))));
    // What the two differ in, atm's task folder left out
    let paths: Vec<&str> = view.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.rs"]);
    // Files reviewed whole: from the empty tree
    repo.working = FakeRepository::with_files(&[("plan.md", "plan\n")]).working;
    let vcs = repo.handle();
    let plan = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("plan.md").unwrap()],
        &by(),
    )
    .unwrap();
    let whole = review(vec![recorded(1, &plan)]);
    let diffs = FakeDiffs(HashMap::from([(1, plan.patch.clone())]));
    let view = between(&vcs, &diffs, &whole, RoundStart::Base, 1).unwrap();
    assert_eq!(view.before, Rev::of(&vcs.empty_tree().unwrap()));
    assert_eq!(view.diff.patch, plan.patch.0);
}

#[test]
fn a_view_with_a_files_round_spans_only_the_files_it_names() {
    let mut repo = FakeRepository::with_files(&[("a.md", "a\n"), ("b.md", "b\n")]);
    let first = from_files(
        &repo.handle(),
        &[
            atm_common::ProjectPath::parse("a.md").unwrap(),
            atm_common::ProjectPath::parse("b.md").unwrap(),
        ],
        &by(),
    )
    .unwrap();
    repo.file("a.md").data = b"A\n".to_vec();
    let vcs = repo.handle();
    let second = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("a.md").unwrap()],
        &by(),
    )
    .unwrap();
    let r = review(vec![recorded(1, &first), recorded(2, &second)]);
    let diffs = FakeDiffs(HashMap::from([(1, first.patch), (2, second.patch)]));
    // Round 2 names a.md only: b.md, which its tree hasn't, isn't shown deleted
    let view = between(&vcs, &diffs, &r, RoundStart::Base, 2).unwrap();
    let paths: Vec<&str> = view.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.md"]);
    assert!(view.diff.patch.contains("+A\n"), "{}", view.diff.patch);
}

#[test]
fn a_view_since_a_round_needs_an_earlier_round_of_the_same_repository() {
    let vcs = history().handle();
    let diffs = empty_diffs(2);
    let r = review(vec![round(1, range("a", "b")), round(2, range("b", "c"))]);
    for m in [2, 3] {
        let refused = between(&vcs, &diffs, &r, RoundStart::Round(m), 2).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!("round 2 since round {m}: name an earlier round")
        );
    }
    let view = between(&vcs, &diffs, &r, RoundStart::Round(1), 2).unwrap();
    assert_eq!(view.before, Rev::of(&tree_id(&id("b"))));
    let paths: Vec<&str> = view.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["b.rs"]);
    let of_lib = Round {
        submodule: Some("lib".into()),
        ..round(2, range("b", "c"))
    };
    let mixed = review(vec![round(1, range("a", "b")), of_lib]);
    let refused = between(&vcs, &diffs, &mixed, RoundStart::Round(1), 2).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "round 1 is of the project and round 2 of the submodule lib: rounds of different repositories don't compare"
    );
    assert!(matches!(
        between(&vcs, &diffs, &review(Vec::new()), RoundStart::Base, 1),
        Err(Error::NotFound(_))
    ));
}

/// A commit round's kind as a range makes it: at `commit`
fn commit_kind(commit: &str) -> RoundKind {
    RoundKind::Commit {
        commit: id(commit).to_string(),
        version: COMMIT_ROUND_FORMAT,
    }
}

/// The commit `name` names, as a range's base is recorded
fn object(name: &str) -> ObjectId {
    ObjectId::parse(id(name).as_ref()).unwrap()
}

/// The new round of a review whose round 1 is `a..b`: a range to `c`, as `from_range` makes it (its base given apart)
fn next_range() -> NewRound {
    NewRound {
        kind: commit_kind("c"),
        submodule: None,
        files: Vec::new(),
        patch: Patch("as given".into()),
        by: by(),
        note: None,
    }
}

#[test]
fn a_new_round_that_doesnt_follow_on_is_kept_as_it_is() {
    let vcs = history().handle();
    // No round before, a working round before, a files round now, another repository, a range's base not given
    let b = object("b");
    let cases = [
        (review(Vec::new()), next_range(), Some(&b)),
        (
            review(vec![round(
                1,
                RoundKind::Working {
                    base: id("a").to_string(),
                },
            )]),
            next_range(),
            Some(&b),
        ),
        (
            review(vec![round(1, range("a", "b"))]),
            NewRound {
                kind: RoundKind::Files,
                ..next_range()
            },
            None,
        ),
        (
            review(vec![round(1, range("a", "b"))]),
            NewRound {
                submodule: Some("lib".into()),
                ..next_range()
            },
            Some(&b),
        ),
        (review(vec![round(1, range("a", "b"))]), next_range(), None),
    ];
    for (r, new, base) in cases {
        let (kept, said) = as_increment(&vcs, &r, new.clone(), base);
        assert_eq!((kept, said), (new, None));
    }
}

#[test]
fn a_range_from_elsewhere_is_recorded_from_where_the_round_before_ended() {
    let vcs = history().handle();
    let r = review(vec![round(1, range("a", "b"))]);
    let (made, said) = as_increment(&vcs, &r, next_range(), Some(&object("x")));
    // A commit round at c, from where round 1 ended: its files from b, no diff stored
    assert_eq!(made.kind, commit_kind("c"));
    assert_eq!(made.files, [file("b.rs", FileStatus::Added, false)]);
    assert_eq!(made.patch, Patch::default());
    assert_eq!(
        said.unwrap(),
        format!(
            "its range started at {}, not where round 1 ended ({}): recorded from there, so the round is what it changed",
            short(id("x").as_str()),
            short(id("b").as_str())
        )
    );
    // Following on: no words
    let (made, said) = as_increment(&vcs, &r, next_range(), Some(&object("b")));
    assert_eq!((made.kind, said), (commit_kind("c"), None));
    // The round before's head not here: kept as given
    let elsewhere = review(vec![round(1, range("a", "gone"))]);
    let (made, said) = as_increment(&vcs, &elsewhere, next_range(), Some(&object("x")));
    assert_eq!((made, said), (next_range(), None));
}

/// ADR-018 §2, §4.3: every commit of the range is in the round, another task's made meanwhile too (attribution shows
/// its lines as that task's); after a round of own commits (an older atm's), from its head
#[test]
fn other_work_in_the_range_is_in_the_round_and_a_round_after_own_commits_starts_at_their_head() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "feat(ATM-1): b", &[("a.rs", Some(b"one\n2\n3\n"))]);
    repo.commit_on_head(
        "mine",
        "feat(ATM-1): mine",
        &[("a.rs", Some(b"one\ntwo\n3\n"))],
    );
    repo.commit_on_head(
        "c",
        "feat(ATM-2): other",
        &[("a.rs", Some(b"one\ntwo\nthree\n")), ("o.rs", Some(b"o\n"))],
    );
    let vcs = repo.handle();
    let r = review(vec![round(1, range("a", "b"))]);
    let (made, said) = as_increment(&vcs, &r, next_range(), Some(&object("b")));
    assert_eq!((made.kind, said), (commit_kind("c"), None));
    assert_eq!(
        made.files,
        [
            file("a.rs", FileStatus::Modified, false),
            file("o.rs", FileStatus::Added, false)
        ]
    );
    let own = RoundKind::Commits {
        base: id("b").to_string(),
        head: id("mine").to_string(),
        commits: vec![id("mine").to_string()],
    };
    let after_own = review(vec![round(1, range("a", "b")), round(2, own)]);
    let (made, said) = as_increment(&vcs, &after_own, next_range(), Some(&object("mine")));
    assert_eq!((made.kind, said), (commit_kind("c"), None));
}

#[test]
fn a_range_whose_previous_repository_cant_be_had_is_kept_as_given() {
    // The round before's submodule isn't here
    let in_lib = Round {
        submodule: Some("lib".into()),
        ..round(1, range("a", "b"))
    };
    let new = NewRound {
        submodule: Some("lib".into()),
        ..next_range()
    };
    let (made, said) = as_increment(
        &history().handle(),
        &review(vec![in_lib]),
        new.clone(),
        Some(&object("b")),
    );
    assert_eq!((made, said), (new, None));
}

#[test]
fn a_view_from_the_base_of_a_first_round_of_own_commits_starts_at_its_base() {
    let vcs = history().handle();
    let r = review(vec![
        round(
            1,
            RoundKind::Commits {
                base: id("a").to_string(),
                head: id("b").to_string(),
                commits: vec![id("b").to_string()],
            },
        ),
        round(2, range("b", "c")),
    ]);
    let view = between(&vcs, &empty_diffs(2), &r, RoundStart::Base, 2).unwrap();
    assert_eq!(view.before, Rev::of(&id("a")));
    let paths: Vec<&str> = view.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.rs", "b.rs"]);
}

#[test]
fn a_view_spanning_a_files_round_and_a_range_holds_every_file_they_name() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[("a.rs", "one\n2\n3\n4\nfive\n")]).working;
    let vcs = repo.handle();
    let plan = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("a.rs").unwrap()],
        &by(),
    )
    .unwrap();
    let r = review(vec![
        recorded(1, &plan),
        Round {
            files: vec![file("b.rs", FileStatus::Added, false)],
            ..round(2, range("b", "c"))
        },
    ]);
    let diffs = FakeDiffs(HashMap::from([
        (1, plan.patch.clone()),
        (2, Patch::default()),
    ]));
    let view = between(&vcs, &diffs, &r, RoundStart::Base, 2).unwrap();
    let paths: Vec<&str> = view.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.rs", "b.rs"]);
}

#[test]
fn an_anchor_on_an_earlier_round_is_followed_through_the_change_between_the_trees() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n4\n5\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\n2\n3\n4\nfive\n"))]);
    // Two lines added above line 5
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"x\ny\n1\n2\n3\n4\nfive\n"))]);
    let r = review(vec![round(1, range("a", "b")), round(2, range("b", "c"))]);
    let anchor = Anchor {
        round: Some(1),
        path: Some("a.rs".into()),
        lines: Some((5, 5)),
        quote: Some("five".into()),
        ..Anchor::default()
    };
    assert_eq!(
        place(&repo.handle(), &empty_diffs(2), &r, &anchor, 2).unwrap(),
        Placement::At((7, 7))
    );
    // The same round: where it was
    assert_eq!(
        place(&repo.handle(), &empty_diffs(2), &r, &anchor, 1).unwrap(),
        Placement::At((5, 5))
    );
}

/// A commit round (ATM-1071)
fn commit_round(number: u32, commit: &str) -> Round {
    round(number, commit_kind(commit))
}

/// ATM-1071: a commit round's tree is its commit's, its diff never read (none is stored); a view from the base starts
/// at the review's baseline (ADR-018 §7), one since a round at that round's tree; an anchor follows through them
#[test]
fn a_commit_rounds_tree_is_its_commits_and_a_view_from_the_base_starts_at_its_baseline() {
    let vcs = history().handle();
    let r = based_review("a", vec![commit_round(1, "b"), commit_round(2, "c")]);
    assert_eq!(
        round_tree(&vcs, &no_diffs(), &r, 2).unwrap(),
        Rev::of(&tree_id(&id("c")))
    );
    let whole = between(&vcs, &no_diffs(), &r, RoundStart::Base, 2).unwrap();
    assert_eq!(whole.before, Rev::of(&id("a")));
    let paths: Vec<&str> = whole.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["a.rs", "b.rs"]);
    let since = between(&vcs, &no_diffs(), &r, RoundStart::Round(1), 2).unwrap();
    assert_eq!(since.before, Rev::of(&tree_id(&id("b"))));
    let paths: Vec<&str> = since.diff.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["b.rs"]);
    let anchor = Anchor {
        round: Some(1),
        path: Some("a.rs".into()),
        lines: Some((1, 1)),
        quote: Some("one".into()),
        ..Anchor::default()
    };
    assert_eq!(
        place(&vcs, &no_diffs(), &r, &anchor, 2).unwrap(),
        Placement::At((1, 1))
    );
    // A review with no baseline (its file edited by hand): where its work starts isn't known
    let unknown = review(vec![commit_round(1, "b")]);
    let refused = between(&vcs, &no_diffs(), &unknown, RoundStart::Base, 1).unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)));
    assert_eq!(
        refused.to_string(),
        "CR-1 records no baseline: where its work starts isn't known"
    );
}

/// After a commit round, a new range is recorded from its commit, as after a range
#[test]
fn a_range_after_a_commit_round_is_recorded_from_its_commit() {
    let vcs = history().handle();
    let r = based_review("a", vec![commit_round(1, "b")]);
    let (made, said) = as_increment(&vcs, &r, next_range(), Some(&object("x")));
    assert_eq!(made.kind, commit_kind("c"));
    assert!(said.unwrap().contains("not where round 1 ended"));
}

/// A store's rounds' diffs, faked, counting each round's reads, and keeping the trees it is given as a store kept
/// across page loads would
#[derive(Default)]
struct CountedDiffs {
    diffs: HashMap<u32, Patch>,
    reads: std::cell::RefCell<HashMap<u32, u32>>,
    kept: std::cell::RefCell<HashMap<u32, Rev>>,
}

impl CountedDiffs {
    fn reads(&self) -> Vec<(u32, u32)> {
        let mut reads: Vec<(u32, u32)> = self.reads.borrow().clone().into_iter().collect();
        reads.sort_unstable();
        reads
    }
}

impl RoundDiffs for CountedDiffs {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        *self.reads.borrow_mut().entry(round).or_default() += 1;
        self.diffs
            .get(&round)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no round {round}")))
    }

    fn kept_tree(&self, round: u32) -> Option<Rev> {
        self.kept.borrow().get(&round).cloned()
    }

    fn keep_tree(&self, round: u32, tree: &Rev) {
        self.kept.borrow_mut().insert(round, tree.clone());
    }
}

/// Rounds 1 (a range, a to b), 2 (own commits: c) and 3 (own commits: none) of `history`, and their diffs
fn three_rounds(vcs: &Vcs) -> (Review, HashMap<u32, Patch>) {
    let own = Patch(
        vcs.diff_range(&rev("b"), &rev("c"), &[TASK_DIR])
            .unwrap()
            .patch,
    );
    let commits = |base: &str, head: &str, commits: &[&str]| RoundKind::Commits {
        base: id(base).to_string(),
        head: id(head).to_string(),
        commits: commits.iter().map(|c| id(c).to_string()).collect(),
    };
    let r = review(vec![
        round(1, range("a", "b")),
        round(2, commits("b", "c", &["c"])),
        round(3, commits("c", "c", &[])),
    ]);
    let diffs = HashMap::from([(1, Patch::default()), (2, own), (3, Patch::default())]);
    (r, diffs)
}

/// What a review's page asks of its rounds: round 3's view since round 1, and an anchor on round 1 placed in round 3
fn page_load<S: RoundDiffs + ?Sized>(vcs: &Vcs, rounds: &S, r: &Review) {
    let anchor = Anchor {
        round: Some(1),
        path: Some("a.rs".into()),
        lines: Some((1, 1)),
        quote: Some("one".into()),
        ..Anchor::default()
    };
    between(vcs, rounds, r, RoundStart::Round(1), 3).unwrap();
    assert_eq!(
        place(vcs, rounds, r, &anchor, 3).unwrap(),
        Placement::At((1, 1))
    );
    assert_eq!(
        text(vcs, &round_tree(vcs, rounds, r, 3).unwrap(), "b.rs").as_deref(),
        Some("b\n")
    );
}

/// ATM-1134: a round of own commits is rebuilt from every round before it, and a page asks for the same rounds' trees
/// for its view and each chain; through `RoundTrees` each round's tree is rebuilt once, its diff read once (a range's,
/// its head's tree, never)
#[test]
fn round_trees_rebuild_each_rounds_tree_once_however_often_it_is_asked_for() {
    let vcs = history().handle();
    let (r, diffs) = three_rounds(&vcs);
    // Without it, every ask rebuilds round 3 and the rounds before it
    let alone = NoKeeping(CountedDiffs {
        diffs: diffs.clone(),
        ..CountedDiffs::default()
    });
    page_load(&vcs, &alone, &r);
    assert!(
        alone.0.reads().iter().all(|(_, n)| *n > 1),
        "{:?}",
        alone.0.reads()
    );
    // Through it, once each
    let counted = NoKeeping(CountedDiffs {
        diffs,
        ..CountedDiffs::default()
    });
    let trees = super::super::RoundTrees::new(&counted);
    page_load(&vcs, &trees, &r);
    page_load(&vcs, &trees, &r);
    assert_eq!(counted.0.reads(), [(2, 1), (3, 1)]);
}

/// ATM-1134: a tree its rounds kept is taken as it is, and one rebuilt is passed on to them to keep: a second page load
/// on rounds that keep trees reads no diff
#[test]
fn a_kept_tree_is_taken_as_it_is_and_one_rebuilt_is_kept() {
    let vcs = history().handle();
    let (r, diffs) = three_rounds(&vcs);
    let keeping = CountedDiffs {
        diffs,
        ..CountedDiffs::default()
    };
    page_load(&vcs, &super::super::RoundTrees::new(&keeping), &r);
    assert_eq!(keeping.reads(), [(2, 1), (3, 1)]);
    assert_eq!(
        keeping
            .kept
            .borrow()
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        [1, 2, 3].into()
    );
    // The second load: every tree kept, no diff read
    page_load(&vcs, &super::super::RoundTrees::new(&keeping), &r);
    assert_eq!(keeping.reads(), [(2, 1), (3, 1)]);
    // A tree kept is what round_tree answers, whatever the round's diff
    let planted = Rev::of(&tree_id(&id("planted")));
    keeping.kept.borrow_mut().insert(3, planted.clone());
    assert_eq!(round_tree(&vcs, &keeping, &r, 3).unwrap(), planted);
}

/// Rounds that keep no tree: `CountedDiffs`' diffs with the trait's own `kept_tree` and `keep_tree`
struct NoKeeping(CountedDiffs);

impl RoundDiffs for NoKeeping {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        self.0.diff_of(round)
    }
}
