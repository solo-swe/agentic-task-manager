//! ADR-018 §4.2: submodule pointers paired across a recipe's ends. Pure values: each case is a row.

use atm_vcs::fake::{FakeRepository, id};

use super::*;
use atm_vcs::DiffOptions;

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn at(p: &str, name: &str) -> SubmoduleState {
    SubmoduleState {
        path: path(p),
        commit: commit(name),
    }
}

fn pointer(p: &str, before: Option<&str>, after: Option<&str>) -> SubmodulePointer {
    SubmodulePointer {
        path: path(p),
        before: before.map(commit),
        after: after.map(commit),
    }
}

#[test]
fn each_change_is_named_from_its_two_ends() {
    let cases = [
        (None, Some("s1"), PointerChange::Added),
        (Some("s1"), None, PointerChange::Removed),
        (Some("s1"), Some("s2"), PointerChange::Moved),
        (Some("s1"), Some("s1"), PointerChange::Unchanged),
    ];
    for (before, after, change) in cases {
        assert_eq!(
            pointer("lib", before, after).change(),
            change,
            "{before:?} to {after:?}"
        );
    }
}

#[test]
fn submodules_pair_by_path_and_only_changed_ones_are_listed() {
    let pointers = SubmodulePointers::between(
        vec![at("same", "s1"), at("moved", "m1"), at("gone", "g1")],
        vec![at("same", "s1"), at("moved", "m2"), at("new", "n1")],
    );
    assert_eq!(
        pointers.all(),
        [
            pointer("gone", Some("g1"), None),
            pointer("moved", Some("m1"), Some("m2")),
            pointer("new", None, Some("n1")),
            pointer("same", Some("s1"), Some("s1")),
        ],
        "every submodule at either end, in path order"
    );
    let changed: Vec<_> = pointers.changed().map(|p| p.path.as_str()).collect();
    assert_eq!(changed, ["gone", "moved", "new"]);
}

#[test]
fn no_submodules_at_either_end_lists_none() {
    let cases = [
        (vec![], vec![]),
        (vec![at("lib", "s1")], vec![at("lib", "s1")]),
    ];
    for (from, to) in cases {
        assert_eq!(SubmodulePointers::between(from, to).changed().count(), 0);
    }
}

#[test]
fn a_pointer_moved_back_shows_nothing() {
    // Moved by a commit in the range and moved back by a later one: the ends agree, so nothing changed
    let pointers = SubmodulePointers::between(vec![at("lib", "s1")], vec![at("lib", "s1")]);
    assert_eq!(pointers.all(), [pointer("lib", Some("s1"), Some("s1"))]);
    assert_eq!(pointers.changed().count(), 0);
}

#[test]
fn a_pointer_moved_twice_is_one_move_between_the_ends() {
    // s1 at from, s2 in between (never seen here), s3 at to
    let pointers = SubmodulePointers::between(vec![at("lib", "s1")], vec![at("lib", "s3")]);
    let changed: Vec<_> = pointers.changed().cloned().collect();
    assert_eq!(changed, [pointer("lib", Some("s1"), Some("s3"))]);
}

#[test]
fn a_submodule_in_a_renamed_folder_is_removed_at_the_old_path_and_added_at_the_new() {
    let pointers = SubmodulePointers::between(
        vec![at("vendor/lib", "s1")],
        vec![at("third_party/lib", "s1")],
    );
    let changed: Vec<_> = pointers
        .changed()
        .map(|p| (p.path.as_str(), p.change()))
        .collect();
    assert_eq!(
        changed,
        [
            ("third_party/lib", PointerChange::Added),
            ("vendor/lib", PointerChange::Removed),
        ]
    );
}

/// The history the recipes below read: `base`, then `lib` added at s1 and `vendor/x` at v1, then `lib` moved to s2,
/// to s3, and back to s2, then `vendor/x` removed
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.rs", Some(b"a"))]);
    repo.point_submodule("add", "lib", Some(id("s1")));
    repo.point_submodule("add-x", "vendor/x", Some(id("v1")));
    repo.point_submodule("to-s2", "lib", Some(id("s2")));
    repo.point_submodule("to-s3", "lib", Some(id("s3")));
    repo.point_submodule("back-to-s2", "lib", Some(id("s2")));
    repo.point_submodule("remove-x", "vendor/x", None);
    repo
}

fn recipe(from: &str, to: &str) -> DiffRecipe {
    DiffRecipe::new(
        &VersionTree::Commit(commit(from)),
        &VersionTree::Commit(commit(to)),
        &DiffOptions::default(),
    )
}

/// ADR-018 §4.2 and §11.1 on the fake repository: a recipe's ends read from version control, each net change a row
#[test]
fn a_recipes_submodule_changes_are_the_net_change_between_its_ends() {
    use PointerChange::{Added, Moved, Removed};
    let vcs = history().handle();
    let row = |path: &str, change| (path.to_owned(), change);
    let cases = [
        ("base", "base", vec![]),
        ("base", "add", vec![row("lib", Added)]),
        (
            "base",
            "add-x",
            vec![row("lib", Added), row("vendor/x", Added)],
        ),
        ("add-x", "to-s2", vec![row("lib", Moved)]),
        // moved twice in the range: one move
        ("add-x", "to-s3", vec![row("lib", Moved)]),
        // moved and moved back: nothing
        ("to-s2", "back-to-s2", vec![]),
        ("back-to-s2", "remove-x", vec![row("vendor/x", Removed)]),
        ("add", "remove-x", vec![row("lib", Moved)]),
        // backwards: what was added is removed
        (
            "add-x",
            "base",
            vec![row("lib", Removed), row("vendor/x", Removed)],
        ),
    ];
    for (from, to, rows) in cases {
        let changed: Vec<_> = SubmodulePointers::of(&recipe(from, to), &*vcs)
            .unwrap()
            .changed()
            .map(|p| (p.path.to_string(), p.change()))
            .collect();
        assert_eq!(changed, rows, "{from}..{to}");
    }
}

#[test]
fn a_pointer_moved_twice_in_a_recipe_runs_from_its_commit_at_from_to_its_commit_at_to() {
    let pointers = SubmodulePointers::of(&recipe("add-x", "to-s3"), &*history().handle()).unwrap();
    let moved: Vec<_> = pointers.changed().cloned().collect();
    assert_eq!(moved, [pointer("lib", Some("s1"), Some("s3"))]);
}

/// A commit the clone hasn't, at either end, is version control's error, as it says it
#[test]
fn an_end_the_clone_hasnt_is_version_controls_error() {
    let vcs = history().handle();
    for (from, to) in [("gone", "add"), ("add", "gone")] {
        let refused = SubmodulePointers::of(&recipe(from, to), &*vcs).unwrap_err();
        assert!(
            refused.to_string().contains("Not a valid object name"),
            "{from}..{to}: {refused}"
        );
    }
}

#[test]
fn a_path_listed_twice_at_one_end_counts_once_with_its_last_state() {
    let pointers = SubmodulePointers::between(
        vec![at("lib", "s1"), at("lib", "s2")],
        vec![at("lib", "s2")],
    );
    assert_eq!(pointers.all(), [pointer("lib", Some("s2"), Some("s2"))]);
}
