//! ADR-018 §4.1 and §11.1: a review's rounds and the recipes derived from them, on atm-vcs's fake repository (and
//! mockall's mock where a call's arguments or a failure are the point). No git, no files, no clock: each case is a row.

use atm_common::{Instant, TaskHandle};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{
    BinaryFiles, ContextLines, DiffAlgorithm, MockVersionControl, RenameDetection, Similarity,
};

use super::*;

const AT: &str = "2026-12-19T10:00:00Z";

/// The history: `base`, then `a`, `b` and `c` on it, one after the other; `x` on no branch
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    for name in ["base", "a", "b", "c"] {
        repo.commit_on_head(name, name, &[("f.rs", Some(name.as_bytes()))]);
    }
    repo.commit("x", &[("x.rs", b"x")]);
    repo
}

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn tree(name: &str) -> VersionTree {
    VersionTree::Commit(commit(name))
}

fn n(number: u32) -> RoundNumber {
    RoundNumber::new(number).unwrap()
}

fn at() -> Instant {
    Instant::parse(AT).unwrap()
}

/// Who made a round, and when
fn made() -> (Actor, Instant) {
    (Actor::named("claude:7"), at())
}

fn review() -> CodeReview {
    CodeReview::new(
        test_support::identity("CR-7"),
        test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1071").unwrap()],
        commit("base"),
    )
}

/// The review with a round at each of `commits`, in order
fn with_rounds(commits: &[&str]) -> CodeReview {
    let vcs = history().handle();
    let mut review = review();
    for name in commits {
        review
            .add_round(commit(name), Markdown::new(*name), made(), &*vcs)
            .unwrap();
    }
    review
}

#[test]
fn a_review_opens_with_its_task_and_baseline_and_no_round() {
    let review = review();
    assert_eq!(review.reference().0, "CR-7");
    assert_eq!(review.data, test_support::waiting_data());
    assert_eq!(review.covers, [TaskHandle::parse("ATM-1071").unwrap()]);
    assert_eq!(review.references, []);
    assert_eq!(review.submodule, None, "the project's own commits");
    assert_eq!(review.baseline().commit(), Some(&commit("base")));
    assert_eq!(review.rounds(), []);
}

#[test]
fn the_first_round_starts_at_the_baseline_and_each_next_one_where_the_one_before_ended() {
    let review = with_rounds(&["a", "c"]);
    let rounds = review.rounds();
    assert_eq!(
        rounds
            .iter()
            .map(|r| (r.content.number, r.content.version.commit().cloned()))
            .collect::<Vec<_>>(),
        [(n(1), Some(commit("a"))), (n(2), Some(commit("c")))]
    );
    assert_eq!((rounds[0].content.by.clone(), rounds[0].at), made());
    assert_eq!(
        review.start_of(n(1)).unwrap().commit(),
        Some(&commit("base"))
    );
    assert_eq!(review.start_of(n(2)).unwrap().commit(), Some(&commit("a")));
    assert_eq!(review.round(n(2)).unwrap().content.note.as_str(), "c");
}

/// Every refusal of a round, each writing nothing: a round with nothing in it (at its start's own commit), for round 1
/// and a later one; a commit that doesn't descend from where the round starts (behind it, or on another branch)
#[test]
fn a_round_with_nothing_in_it_or_not_after_its_start_is_refused_and_nothing_added() {
    let vcs = history().handle();
    let cases: [(&[&str], &str, String); 5] = [
        (
            &[],
            "base",
            format!(
                "CR-7: round 1 would have nothing in it: {} is where it starts",
                id("base")
            ),
        ),
        (
            &["b"],
            "b",
            format!(
                "CR-7: round 2 would have nothing in it: {} is where it starts",
                id("b")
            ),
        ),
        (
            &["b"],
            "a",
            format!(
                "CR-7: round 2's commit {} doesn't come after {}, where it starts",
                id("a"),
                id("b")
            ),
        ),
        (
            &[],
            "x",
            format!(
                "CR-7: round 1's commit {} doesn't come after {}, where it starts",
                id("x"),
                id("base")
            ),
        ),
        (
            &["a", "b"],
            "x",
            format!(
                "CR-7: round 3's commit {} doesn't come after {}, where it starts",
                id("x"),
                id("b")
            ),
        ),
    ];
    for (before, next, refusal) in cases {
        let mut review = with_rounds(before);
        let error = review
            .add_round(commit(next), Markdown::new("n"), made(), &*vcs)
            .unwrap_err();
        assert!(matches!(error, Error::Refused(_)), "{before:?} then {next}");
        assert_eq!(error.to_string(), refusal);
        assert_eq!(review.rounds().len(), before.len(), "nothing added");
        let number = n(u32::try_from(before.len()).unwrap() + 1);
        assert_eq!(
            vcs.kept(&review.keep_name(number).unwrap()),
            None,
            "nothing kept"
        );
    }
}

/// Each round's commit kept under `rounds/<review>/<n>` as it is added (C13)
#[test]
fn each_rounds_commit_is_kept_under_the_reviews_name_for_the_round() {
    let vcs = history().handle();
    let mut review = review();
    for name in ["a", "c"] {
        review
            .add_round(commit(name), Markdown::new(name), made(), &*vcs)
            .unwrap();
    }
    assert_eq!(
        review.keep_name(n(2)).unwrap().git_ref(),
        "refs/atm/rounds/CR-7/2"
    );
    for (number, name) in [(1, "a"), (2, "c")] {
        let kept = vcs.kept(&review.keep_name(n(number)).unwrap());
        assert_eq!(kept, Some(id(name)), "round {number}");
    }
}

/// The round's keep holding another commit (a review folder copied from another clone's), or a reference no keep can
/// be named by: the round is refused, nothing added
#[test]
fn a_round_whose_commit_cant_be_kept_is_refused_and_nothing_added() {
    let mut repo = history();
    let taken = review().keep_name(n(1)).unwrap();
    repo.keeps.insert(taken, id("b"));
    let vcs = repo.handle();
    let mut held = review();
    let error = held
        .add_round(commit("a"), Markdown::new("n"), made(), &*vcs)
        .unwrap_err();
    assert!(matches!(error, Error::Conflict(_)), "{error}");
    assert_eq!(held.rounds(), []);
    let mut odd = CodeReview::new(
        test_support::identity("CR 7"),
        test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1071").unwrap()],
        commit("base"),
    );
    let error = odd
        .add_round(
            commit("a"),
            Markdown::new("n"),
            made(),
            &*history().handle(),
        )
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "CR 7 can't name a keep: only letters, digits, - and _ can"
    );
    assert_eq!(odd.rounds(), []);
}

/// A commit version control hasn't (gone, or never fetched) is its error, not a refusal; asked exactly where the round
/// starts and its commit
#[test]
fn a_commit_version_control_cant_tell_about_is_its_error_and_nothing_added() {
    let gone = commit("gone");
    let mut vcs = MockVersionControl::new();
    let (start, asked) = (commit("base").rev(), gone.rev());
    vcs.expect_is_ancestor()
        .withf(move |a, d| a == &start && d == &asked)
        .times(1)
        .returning(|_, _| {
            Err(Error::failed(
                "git merge-base failed: fatal: Not a valid commit name",
            ))
        });
    let mut review = review();
    let error = review
        .add_round(gone, Markdown::new("n"), made(), &vcs)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "git merge-base failed: fatal: Not a valid commit name"
    );
    assert_eq!(review.rounds(), []);
}

/// A note is kept as written: empty, long, Markdown with its marks and blank lines
#[test]
fn a_rounds_note_is_kept_as_written() {
    let vcs = history().handle();
    let long = "word ".repeat(10_000);
    let markdown = "## What changed\n\n- **one**\n- `two`\n\n```rust\nfn x() {}\n```\n";
    let mut review = review();
    for (commit_name, note) in [("a", ""), ("b", long.as_str()), ("c", markdown)] {
        let round = review
            .add_round(commit(commit_name), Markdown::new(note), made(), &*vcs)
            .unwrap();
        assert_eq!(round.content.note.as_str(), note);
        assert_eq!(round.content.note, Markdown::new(note.to_string()));
    }
}

/// A round the review hasn't, asked for in every way: round 1 of a review with none, and the round after the last
#[test]
fn a_round_the_review_hasnt_is_not_found_wherever_it_is_asked_for() {
    let options = DiffOptions::default();
    let vcs = history().handle();
    let none = review();
    assert_eq!(
        none.round(n(1)).unwrap_err().to_string(),
        "CR-7 has no round 1"
    );
    assert_eq!(
        none.start_of(n(1)).unwrap_err().to_string(),
        "CR-7 has no round 1"
    );
    assert_eq!(
        none.whole(&options, &*vcs).unwrap_err().to_string(),
        "CR-7 has no round yet"
    );
    let two = with_rounds(&["a", "b"]);
    for error in [
        two.start_of(n(3)).unwrap_err(),
        two.recipe(n(3), &options, &*vcs).unwrap_err(),
        two.span(n(1), n(3), &options, &*vcs).unwrap_err(),
        two.span(n(3), n(3), &options, &*vcs).unwrap_err(),
    ] {
        assert!(matches!(error, Error::NotFound(_)), "{error}");
        assert_eq!(error.to_string(), "CR-7 has no round 3");
    }
}

#[test]
fn a_round_number_is_never_zero_and_counts_on_from_one() {
    assert_eq!(RoundNumber::new(0), None);
    assert_eq!(RoundNumber::FIRST, n(1));
    assert_eq!(RoundNumber::FIRST.previous(), None);
    assert_eq!(n(2).previous(), Some(n(1)));
    assert_eq!(n(1).next(), n(2));
    assert_eq!(n(41).to_string(), "41");
    // Read from a round's record: 0 isn't a round
    assert!(serde_json::from_str::<RoundNumber>("0").is_err());
    assert_eq!(serde_json::from_str::<RoundNumber>("3").unwrap(), n(3));
    assert_eq!(serde_json::to_string(&n(3)).unwrap(), "3");
}

#[test]
#[should_panic(expected = "fewer than 4 billion rounds")]
fn there_is_no_round_after_the_last_number() {
    let _ = n(u32::MAX).next();
}

/// A round's own change, rounds together and the whole review: from where the first starts to the last's commit
#[test]
fn a_recipe_runs_from_where_its_first_round_starts_to_its_last_rounds_commit() {
    let options = DiffOptions::default();
    let vcs = history().handle();
    let vcs = &*vcs;
    let one = with_rounds(&["a"]);
    let many = with_rounds(&["a", "b", "c"]);
    let ends = |recipe: DiffRecipe| (recipe.from, recipe.to);
    let cases = [
        (one.recipe(n(1), &options, vcs), ("base", "a")),
        (one.whole(&options, vcs), ("base", "a")),
        (many.recipe(n(1), &options, vcs), ("base", "a")),
        (many.recipe(n(2), &options, vcs), ("a", "b")),
        (many.recipe(n(3), &options, vcs), ("b", "c")),
        (many.span(n(2), n(2), &options, vcs), ("a", "b")),
        (many.span(n(1), n(2), &options, vcs), ("base", "b")),
        (many.span(n(2), n(3), &options, vcs), ("a", "c")),
        (many.span(n(1), n(3), &options, vcs), ("base", "c")),
        (many.whole(&options, vcs), ("base", "c")),
    ];
    for (recipe, (from, to)) in cases {
        assert_eq!(
            ends(recipe.unwrap()),
            (tree(from), tree(to)),
            "{from}..{to}"
        );
    }
    // A span of one round is that round's recipe, and of every round the whole review
    assert_eq!(
        many.span(n(2), n(2), &options, vcs).unwrap(),
        many.recipe(n(2), &options, vcs).unwrap()
    );
    assert_eq!(
        many.span(n(1), n(3), &options, vcs).unwrap(),
        many.whole(&options, vcs).unwrap()
    );
}

#[test]
fn a_span_that_runs_backwards_is_refused() {
    let many = with_rounds(&["a", "b", "c"]);
    let error = many
        .span(n(3), n(1), &DiffOptions::default(), &*history().handle())
        .unwrap_err();
    assert!(matches!(error, Error::Invalid(_)));
    assert_eq!(error.to_string(), "CR-7: rounds 3 to 1 run backwards");
}

/// The same inputs give the same recipe and key, every time; each option, either commit and the version give another
#[test]
fn a_recipes_key_is_the_same_for_the_same_inputs_and_changes_with_each_part() {
    let options = DiffOptions::default();
    let recipe = DiffRecipe::new(&tree("a"), &tree("b"), &options);
    assert_eq!(recipe.version, RecipeVersion::CURRENT);
    assert_eq!(recipe, DiffRecipe::new(&tree("a"), &tree("b"), &options));
    assert_eq!(
        recipe.key(),
        DiffRecipe::new(&tree("a"), &tree("b"), &options).key()
    );
    assert_eq!(
        recipe.key().to_string(),
        format!(
            "v1-{}-{}-renames50-histogram-context3-binarylisted",
            id("a"),
            id("b")
        )
    );
    let with = |change: fn(&mut DiffOptions)| {
        let mut changed = options;
        change(&mut changed);
        DiffRecipe::new(&tree("a"), &tree("b"), &changed)
    };
    let mut others = vec![
        DiffRecipe::new(&tree("b"), &tree("b"), &options),
        DiffRecipe::new(&tree("a"), &tree("c"), &options),
        // An old round's end: the tree its stored change made
        DiffRecipe::new(&tree("a"), &VersionTree::Tree(id("made")), &options),
        with(|o| o.renames = RenameDetection::Off),
        with(|o| o.renames = RenameDetection::Similar(Similarity::percent(90).unwrap())),
        with(|o| o.algorithm = DiffAlgorithm::Myers),
        with(|o| o.algorithm = DiffAlgorithm::Minimal),
        with(|o| o.algorithm = DiffAlgorithm::Patience),
        with(|o| o.context = ContextLines(0)),
        with(|o| o.binary = BinaryFiles::Patched),
        DiffRecipe {
            version: RecipeVersion::new(2).unwrap(),
            ..recipe.clone()
        },
    ];
    others.push(recipe.clone());
    let keys: std::collections::HashSet<String> =
        others.iter().map(|r| r.key().to_string()).collect();
    assert_eq!(
        keys.len(),
        others.len(),
        "every part changes the key: {keys:#?}"
    );
    // Each names a file anywhere
    for key in &keys {
        assert!(
            key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
            "{key}"
        );
    }
}

#[test]
fn a_recipe_version_is_never_zero() {
    assert_eq!(RecipeVersion::new(0), None);
    assert_eq!(RecipeVersion::new(1).unwrap(), RecipeVersion::CURRENT);
}
