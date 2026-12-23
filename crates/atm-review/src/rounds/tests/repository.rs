//! The rounds' rules on a repository in memory (ATM-918, ATM-921: atm-vcs's `FakeRepository`, which works out diffs and
//! trees from its files): which repository a round is in, what a round records, how a round's tree is had, what a view
//! spans, a new round as its increment, and an anchor placed. Git itself is `integration_tests`'.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use atm_common::{Error, Result, TASK_DIR};
use atm_vcs::fake::{FakeRepository, id, tree_id};
use atm_vcs::{Rev, Vcs, VersionControl};

use super::super::{
    Placement, RoundStart, RoundTrees, between, from_files, from_range, from_working, place,
    range_files, range_moved, repository, with_working_copy, working_copy,
};
use super::{
    at_commit, chain_place, code_review, commit_review, object, patch_of, read_back, stored,
};
use crate::code_review::{
    CodeReview, CodeVersion, CommitId, Increment, LiveReview, Markdown, VersionTree,
};
use crate::model::{Actor, FileChange, FileStatus, Patch, Round, RoundKind};

fn short(sha: &str) -> String {
    sha.chars().take(12).collect()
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

fn file(path: &str, status: FileStatus, binary: bool) -> FileChange {
    FileChange {
        path: path.into(),
        status,
        binary,
    }
}

/// No files: the baseline of files reviewed whole.
fn no_files() -> Box<dyn CodeVersion> {
    stored(None, &Patch::default())
}

/// A review of files reviewed whole, its rounds `rounds` as made.
fn files_review(rounds: &[&Increment]) -> CodeReview {
    code_review(no_files(), rounds.iter().map(|r| read_back(r)).collect())
}

fn text(vcs: &Vcs, tree: &Rev, path: &str) -> Option<String> {
    vcs.file_in(tree, path)
}

/// The files a view lists, by path.
fn paths(view: &super::super::RoundView) -> Vec<&str> {
    view.diff.files.iter().map(|f| f.path.as_str()).collect()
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
fn a_range_round_is_a_commit_round_and_its_files_leave_out_atms_folder() {
    let vcs = history().handle();
    let made = from_range(&vcs, "a", "b", &by()).unwrap();
    // At its head, by SHA, its base as where a new review starts; no diff stored (ADR-018 §7)
    assert_eq!(
        made.round.version.commit(),
        Some(&CommitId::new(object("b")))
    );
    assert_eq!(made.base.as_str(), id("a").to_string());
    assert_eq!(
        (
            made.round.submodule,
            made.round.note.as_str(),
            made.round.by
        ),
        (None, "", by())
    );
    // The task file changed too, and is left out of its files
    assert_eq!(
        range_files(&vcs, "a", "b").unwrap(),
        [file("a.rs", FileStatus::Modified, false)]
    );
    // A revision that isn't a commit here
    for refused in [
        from_range(&vcs, "a", "nope", &by()).unwrap_err(),
        range_files(&vcs, "nope", "b").unwrap_err(),
    ] {
        assert_eq!(refused.to_string(), "nope isn't a commit here");
        assert_eq!(refused.code(), 2);
    }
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
    // Its change stored on its base, atm's task folder left out
    assert_eq!(made.version.commit(), None);
    assert_eq!(
        made.version.history_point(),
        Some(&CommitId::new(object("c")))
    );
    let patch = patch_of(&made);
    assert!(
        patch.contains("new.rs") && !patch.contains("a.rs") && !patch.contains("tasks.json"),
        "{patch}"
    );
    assert_eq!(made.submodule, None);
    // In a submodule: its folder recorded
    repo.shown_folder = Some("lib".into());
    let made = from_working(&repo.handle(), "HEAD", &by()).unwrap();
    assert_eq!(
        made.submodule,
        Some(atm_common::ProjectPath::parse("lib").unwrap())
    );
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
    // Its change on no files
    assert_eq!(made.version.history_point(), None);
    assert!(patch_of(&made).contains("+plan"), "{}", patch_of(&made));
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
fn a_rounds_tree_is_its_commits_or_its_stored_change_applied_without_binaries() {
    let mut repo = history();
    // A commit round's: its commit's tree
    let r = commit_review("a", &["b"]);
    assert_eq!(
        RoundTrees::new(&r).tree(&repo.handle(), 1).unwrap(),
        Rev::of(&tree_id(&id("b")))
    );
    // A working round's: its base with its patch, its binary files left out
    repo.working =
        FakeRepository::with_files(&[("a.rs", "ONE\nTWO\n3\n4\nfive\n"), ("b.rs", "b\n")]).working;
    repo.file("logo.png").data = vec![0x89, b'P', 0];
    let vcs = repo.handle();
    let working = from_working(&vcs, "c", &by()).unwrap();
    let r = code_review(at_commit("c"), vec![read_back(&working)]);
    let rebuilt = RoundTrees::new(&r).tree(&vcs, 1).unwrap();
    assert_eq!(
        text(&vcs, &rebuilt, "a.rs").as_deref(),
        Some("ONE\nTWO\n3\n4\nfive\n")
    );
    assert_eq!(text(&vcs, &rebuilt, "logo.png"), None);
    // Files reviewed whole: on no files
    let whole = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("b.rs").unwrap()],
        &by(),
    )
    .unwrap();
    let r = files_review(&[&whole]);
    let rebuilt = RoundTrees::new(&r).tree(&vcs, 1).unwrap();
    assert_eq!(text(&vcs, &rebuilt, "b.rs").as_deref(), Some("b\n"));
    assert_eq!(text(&vcs, &rebuilt, "a.rs"), None);
    // A patch that doesn't apply to its base (a's first line isn't c's): refused
    let elsewhere = code_review(
        at_commit("a"),
        vec![stored(Some(&object("a")), &Patch(patch_of(&working)))],
    );
    assert!(RoundTrees::new(&elsewhere).tree(&vcs, 1).is_err());
    // No such round
    assert!(matches!(
        RoundTrees::new(&elsewhere).tree(&vcs, 9),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        RoundTrees::new(&elsewhere).tree(&vcs, 0),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn a_view_from_the_base_starts_at_the_reviews_baseline_or_no_files() {
    let mut repo = history();
    let ranged = commit_review("a", &["b"]);
    let view = between(
        &repo.handle(),
        &RoundTrees::new(&ranged),
        RoundStart::Base,
        1,
    )
    .unwrap();
    assert_eq!(view.before, Rev::of(&id("a")));
    assert_eq!(view.after, Rev::of(&tree_id(&id("b"))));
    // What the two differ in, atm's task folder left out
    assert_eq!(paths(&view), ["a.rs"]);
    // Files reviewed whole: from no files
    repo.working = FakeRepository::with_files(&[("plan.md", "plan\n")]).working;
    let vcs = repo.handle();
    let plan = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("plan.md").unwrap()],
        &by(),
    )
    .unwrap();
    let whole = files_review(&[&plan]);
    let view = between(&vcs, &RoundTrees::new(&whole), RoundStart::Base, 1).unwrap();
    assert_eq!(view.before, Rev::of(&vcs.empty_tree().unwrap()));
    assert_eq!(view.diff.patch, patch_of(&plan));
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
    let r = files_review(&[&first, &second]);
    // Round 2 names a.md only: b.md, which its tree hasn't, isn't shown deleted
    let view = between(&vcs, &RoundTrees::new(&r), RoundStart::Base, 2).unwrap();
    assert_eq!(paths(&view), ["a.md"]);
    assert!(view.diff.patch.contains("+A\n"), "{}", view.diff.patch);
}

#[test]
fn a_view_since_a_round_needs_an_earlier_round() {
    let vcs = history().handle();
    let r = commit_review("a", &["b", "c"]);
    let trees = RoundTrees::new(&r);
    for m in [2, 3] {
        let refused = between(&vcs, &trees, RoundStart::Round(m), 2).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!("round 2 since round {m}: name an earlier round")
        );
    }
    let view = between(&vcs, &trees, RoundStart::Round(1), 2).unwrap();
    assert_eq!(view.before, Rev::of(&tree_id(&id("b"))));
    assert_eq!(paths(&view), ["b.rs"]);
    // A round the review hasn't
    let none = commit_review("a", &[]);
    assert!(matches!(
        between(&vcs, &RoundTrees::new(&none), RoundStart::Base, 1),
        Err(Error::NotFound(_))
    ));
}

/// The new round of a review whose round 1 is `a..b`: a range to `c`, as `from_range` makes it (its base given apart)
fn next_range() -> Increment {
    Increment {
        version: at_commit("c"),
        submodule: None,
        note: Markdown::new(""),
        by: by(),
    }
}

#[test]
fn a_new_round_that_doesnt_follow_on_says_nothing_of_its_start() {
    let vcs = history().handle();
    // No round before, a working round before, a files round now, another repository, a range's base not given
    let b = object("b");
    let after_working = code_review(
        at_commit("a"),
        vec![stored(Some(&object("a")), &Patch::default())],
    );
    let cases = [
        (commit_review("a", &[]), next_range(), Some(&b)),
        (after_working, next_range(), Some(&b)),
        (
            commit_review("a", &["b"]),
            Increment {
                version: no_files(),
                ..next_range()
            },
            None,
        ),
        (
            commit_review("a", &["b"]),
            Increment {
                submodule: Some(atm_common::ProjectPath::parse("lib").unwrap()),
                ..next_range()
            },
            Some(&b),
        ),
        (commit_review("a", &["b"]), next_range(), None),
    ];
    for (r, new, base) in cases {
        assert_eq!(range_moved(&vcs, &r, &new, base), None);
    }
}

#[test]
fn a_range_from_elsewhere_says_it_is_recorded_from_where_the_round_before_ended() {
    let vcs = history().handle();
    let r = commit_review("a", &["b"]);
    assert_eq!(
        range_moved(&vcs, &r, &next_range(), Some(&object("x"))).unwrap(),
        format!(
            "its range started at {}, not where round 1 ended ({}): recorded from there, so the round is what it changed",
            short(id("x").as_str()),
            short(id("b").as_str())
        )
    );
    // Following on: no words
    assert_eq!(
        range_moved(&vcs, &r, &next_range(), Some(&object("b"))),
        None
    );
    // The round before's commit not here: no words either
    let elsewhere = commit_review("a", &["gone"]);
    assert_eq!(
        range_moved(&vcs, &elsewhere, &next_range(), Some(&object("x"))),
        None
    );
}

/// ADR-018 §2, §4.3: every commit of the range is in the round, another task's made meanwhile too (attribution shows
/// its lines as that task's)
#[test]
fn other_work_in_the_range_is_in_the_round() {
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
    let r = commit_review("a", &["b"]);
    let made = from_range(&vcs, "b", "c", &by()).unwrap();
    assert_eq!(
        made.round.version.commit(),
        Some(&CommitId::new(object("c")))
    );
    assert_eq!(range_moved(&vcs, &r, &made.round, Some(&made.base)), None);
    let r = code_review(at_commit("a"), vec![at_commit("b"), read_back(&made.round)]);
    let since = between(&vcs, &RoundTrees::new(&r), RoundStart::Round(1), 2).unwrap();
    assert_eq!(paths(&since), ["a.rs", "o.rs"]);
}

#[test]
fn a_range_whose_previous_repository_cant_be_had_says_nothing_of_its_start() {
    // The review's submodule isn't here
    let mut in_lib = commit_review("a", &["b"]);
    in_lib.submodule = Some(atm_common::ProjectPath::parse("lib").unwrap());
    let new = Increment {
        submodule: Some(atm_common::ProjectPath::parse("lib").unwrap()),
        ..next_range()
    };
    assert_eq!(
        range_moved(&history().handle(), &in_lib, &new, Some(&object("x"))),
        None
    );
}

#[test]
fn a_view_spanning_a_files_round_and_a_commit_round_holds_every_file_they_name() {
    let mut repo = history();
    repo.working = FakeRepository::with_files(&[("a.rs", "one\n2\n3\n4\nfive\n")]).working;
    let vcs = repo.handle();
    let plan = from_files(
        &vcs,
        &[atm_common::ProjectPath::parse("a.rs").unwrap()],
        &by(),
    )
    .unwrap();
    let r = code_review(no_files(), vec![read_back(&plan), at_commit("c")]);
    let view = between(&vcs, &RoundTrees::new(&r), RoundStart::Base, 2).unwrap();
    assert_eq!(paths(&view), ["a.rs", "b.rs"]);
}

#[test]
fn an_anchor_on_an_earlier_round_is_followed_through_the_change_between_the_trees() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n4\n5\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\n2\n3\n4\nfive\n"))]);
    // Two lines added above line 5
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"x\ny\n1\n2\n3\n4\nfive\n"))]);
    let r = commit_review("a", &["b", "c"]);
    let trees = RoundTrees::new(&r);
    let at = chain_place(1, "a.rs", 5, "five");
    assert_eq!(
        place(&repo.handle(), &trees, &at, 1, 2).unwrap(),
        Placement::At((7, 7))
    );
    // The same round: where it was
    assert_eq!(
        place(&repo.handle(), &trees, &at, 1, 1).unwrap(),
        Placement::At((5, 5))
    );
    // About a whole file: wherever it is
    let whole = crate::code_review::ChainPlace {
        anchor: crate::code_review::Anchor::Review,
        snippet: None,
        ..at
    };
    assert_eq!(
        place(&repo.handle(), &trees, &whole, 1, 2).unwrap(),
        Placement::Whole
    );
}

/// ATM-1071: a commit round's tree is its commit's; a view from the base starts at the review's baseline (ADR-018 §7),
/// one since a round at that round's tree; an anchor follows through them
#[test]
fn a_commit_rounds_tree_is_its_commits_and_a_view_from_the_base_starts_at_its_baseline() {
    let vcs = history().handle();
    let r = commit_review("a", &["b", "c"]);
    let trees = RoundTrees::new(&r);
    assert_eq!(trees.tree(&vcs, 2).unwrap(), Rev::of(&tree_id(&id("c"))));
    let whole = between(&vcs, &trees, RoundStart::Base, 2).unwrap();
    assert_eq!(whole.before, Rev::of(&id("a")));
    assert_eq!(paths(&whole), ["a.rs", "b.rs"]);
    let since = between(&vcs, &trees, RoundStart::Round(1), 2).unwrap();
    assert_eq!(since.before, Rev::of(&tree_id(&id("b"))));
    assert_eq!(paths(&since), ["b.rs"]);
    let at = chain_place(1, "a.rs", 1, "one");
    assert_eq!(
        place(&vcs, &trees, &at, 1, 2).unwrap(),
        Placement::At((1, 1))
    );
}

/// After a commit round, a new range is recorded from its commit
#[test]
fn a_range_after_a_commit_round_is_recorded_from_its_commit() {
    let vcs = history().handle();
    let r = commit_review("a", &["b"]);
    let made = from_range(&vcs, "x", "c", &by()).unwrap();
    assert_eq!(
        made.round.version.commit(),
        Some(&CommitId::new(object("c")))
    );
    let said = range_moved(&vcs, &r, &made.round, Some(&made.base)).unwrap();
    assert!(said.contains("not where round 1 ended"), "{said}");
}

/// A live review's working copy as its one round (ATM-1123): its change on its baseline, binary files left out, its
/// chains kept
#[test]
fn a_live_reviews_working_copy_is_its_one_round() {
    let mut repo = history();
    repo.working =
        FakeRepository::with_files(&[("a.rs", "ONE\n2\n3\n4\nfive\n"), ("b.rs", "b\n")]).working;
    repo.file("logo.png").data = vec![0x89, b'P', 0];
    let vcs = repo.handle();
    let live = LiveReview {
        identity: crate::code_review::test_support::identity("CR-3"),
        data: crate::code_review::test_support::waiting_data(),
        baseline: CommitId::new(object("c")),
        chains: Vec::new(),
    };
    let working = working_copy(&vcs, &object("c"), &by()).unwrap();
    assert!(
        !patch_of(&working).contains("logo.png"),
        "binary files left out"
    );
    let review = with_working_copy(&live, working, atm_common::Instant::EPOCH);
    assert_eq!(review.rounds().len(), 1);
    assert_eq!(
        review.baseline().commit(),
        Some(&CommitId::new(object("c")))
    );
    let view = between(&vcs, &RoundTrees::new(&review), RoundStart::Base, 1).unwrap();
    assert_eq!(paths(&view), ["a.rs"]);
}

/// A version counting how often its files are made.
#[derive(Debug, Clone)]
struct CountedVersion {
    inner: Box<dyn CodeVersion>,
    made: Arc<AtomicU32>,
}

impl CodeVersion for CountedVersion {
    fn tree(&self, vcs: &dyn VersionControl) -> Result<VersionTree> {
        self.made.fetch_add(1, Ordering::Relaxed);
        self.inner.tree(vcs)
    }

    fn history_point(&self) -> Option<&CommitId> {
        self.inner.history_point()
    }

    fn commit(&self) -> Option<&CommitId> {
        self.inner.commit()
    }

    fn boxed(&self) -> Box<dyn CodeVersion> {
        Box::new(self.clone())
    }

    fn same_as(&self, other: &dyn CodeVersion) -> bool {
        self.inner.same_as(other)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// ATM-1134: a page asks for the same rounds' trees for its view and each chain; through `RoundTrees` each round's
/// files are made once, however often they are asked for
#[test]
fn round_trees_make_each_rounds_tree_once_however_often_it_is_asked_for() {
    let vcs = history().handle();
    let made = Arc::new(AtomicU32::new(0));
    let counted = |name: &str| -> Box<dyn CodeVersion> {
        Box::new(CountedVersion {
            inner: at_commit(name),
            made: made.clone(),
        })
    };
    let r = code_review(at_commit("a"), vec![counted("b"), counted("c")]);
    let trees = RoundTrees::new(&r);
    let at = chain_place(1, "a.rs", 1, "one");
    for _ in 0..3 {
        between(&vcs, &trees, RoundStart::Round(1), 2).unwrap();
        place(&vcs, &trees, &at, 1, 2).unwrap();
    }
    assert_eq!(made.load(Ordering::Relaxed), 2);
}
