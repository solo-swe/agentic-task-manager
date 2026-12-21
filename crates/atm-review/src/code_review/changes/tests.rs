//! ADR-018 §4.2 and §11.1: a recipe's changes on the fake repository, each submodule walked under its path. Each case
//! is a row: a change as `A path` (added), `D path`, `M path`, `R from -> to`, or `P path before..after` (a pointer the
//! clone can't walk, `-` for an end it isn't at).

use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{ChangeKind, DiffOptions};

use super::*;

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn recipe(from: &str, to: &str) -> DiffRecipe {
    DiffRecipe::new(
        &VersionTree::Commit(commit(from)),
        &VersionTree::Commit(commit(to)),
        &DiffOptions::default(),
    )
}

/// A pointer's end as a row writes it: the commit's name, from the fake's IDs, or `-`
fn end(commit: Option<&CommitId>, names: &[&str]) -> String {
    commit.map_or_else(
        || "-".to_owned(),
        |c| {
            names
                .iter()
                .find(|n| CommitId::new(id(n)) == *c)
                .map_or_else(|| c.to_string(), |n| (*n).to_owned())
        },
    )
}

/// `recipe`'s changes in `repo` as rows, the pointers' ends named from `names`
fn rows(repo: &FakeRepository, recipe: &DiffRecipe, names: &[&str]) -> Vec<String> {
    changes(recipe, &*repo.handle())
        .unwrap()
        .iter()
        .map(|change| match change {
            RoundChange::File(file) => match &file.kind {
                ChangeKind::Added { path } => format!("A {path}"),
                ChangeKind::Deleted { path } => format!("D {path}"),
                ChangeKind::Modified { path } => format!("M {path}"),
                ChangeKind::Renamed { from, to, .. } => format!("R {from} -> {to}"),
            },
            RoundChange::Pointer(p) => format!(
                "P {} {}..{}",
                p.path,
                end(p.before.as_ref(), names),
                end(p.after.as_ref(), names)
            ),
        })
        .collect()
}

/// `lib`'s history: s1 adds `x.rs` and `old.rs`; s2 changes `x.rs` and renames `old.rs` to `new.rs`
fn lib() -> FakeRepository {
    let mut lib = FakeRepository::default();
    let kept: &[u8] = b"one line kept\nanother line kept\na third line kept\n";
    lib.commit_on_head(
        "s1",
        "s1",
        &[("x.rs", Some(b"x\n")), ("old.rs", Some(kept))],
    );
    lib.commit_on_head(
        "s2",
        "s2",
        &[
            ("x.rs", Some(b"x2\n")),
            ("old.rs", None),
            ("new.rs", Some(kept)),
        ],
    );
    lib
}

/// The project: `base` adds `a.rs`; `lib` added at s1, moved to s2; `a.rs` edited; `lib` back at s1; removed
fn project(lib: Option<FakeRepository>) -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.rs", Some(b"a\n"))]);
    repo.submodules = vec![("lib".to_owned(), lib)];
    repo.point_submodule("add", "lib", Some(id("s1")));
    repo.point_submodule("move", "lib", Some(id("s2")));
    repo.commit_on_head("edit", "edit", &[("a.rs", Some(b"b\n"))]);
    repo.point_submodule("back", "lib", Some(id("s1")));
    repo.point_submodule("remove", "lib", None);
    repo
}

const NAMES: &[&str] = &["s1", "s2"];

#[test]
fn a_recipes_changes_are_its_files_then_each_submodules_own_under_its_path() {
    let repo = project(Some(lib()));
    let cases: &[(&str, &str, &[&str])] = &[
        ("base", "base", &[]),
        // added: every file in it, added
        ("base", "add", &["A lib/old.rs", "A lib/x.rs"]),
        // moved: its own diff between the two commits, a rename in it with both paths under it
        ("add", "move", &["R lib/old.rs -> lib/new.rs", "M lib/x.rs"]),
        // the project's files first, then the submodule's
        (
            "add",
            "edit",
            &["M a.rs", "R lib/old.rs -> lib/new.rs", "M lib/x.rs"],
        ),
        // moved and moved back: nothing of it, as a file edited and reverted
        ("add", "back", &["M a.rs"]),
        // removed: every file in it at the commit it pointed to, removed
        ("back", "remove", &["D lib/old.rs", "D lib/x.rs"]),
    ];
    for (from, to, expected) in cases {
        assert_eq!(
            rows(&repo, &recipe(from, to), NAMES),
            *expected,
            "{from}..{to}"
        );
    }
}

#[test]
fn a_submodule_the_clone_cant_walk_is_its_pointers_change_only() {
    // Not checked out here
    let unchecked = project(None);
    // Checked out, but fetched before s2
    let mut early = FakeRepository::default();
    early.commit_on_head("s1", "s1", &[("x.rs", Some(b"x\n"))]);
    let behind = project(Some(early));
    let cases: &[(&FakeRepository, &str, &str, &[&str])] = &[
        (&unchecked, "base", "add", &["P lib -..s1"]),
        (&unchecked, "add", "edit", &["M a.rs", "P lib s1..s2"]),
        (&unchecked, "back", "remove", &["P lib s1..-"]),
        (&behind, "add", "move", &["P lib s1..s2"]),
        // what it holds is walked
        (&behind, "base", "add", &["A lib/x.rs"]),
    ];
    for (repo, from, to, expected) in cases {
        assert_eq!(
            rows(repo, &recipe(from, to), NAMES),
            *expected,
            "{from}..{to}"
        );
    }
}

#[test]
fn a_submodule_in_a_submodule_is_walked_under_both_paths() {
    let mut deep = FakeRepository::default();
    deep.commit_on_head("d1", "d1", &[("f.rs", Some(b"f\n"))]);
    deep.commit_on_head("d2", "d2", &[("f.rs", Some(b"f2\n"))]);
    let mut lib = FakeRepository::default();
    lib.commit_on_head("l0", "l0", &[("x.rs", Some(b"x\n"))]);
    lib.submodules = vec![("deep".to_owned(), Some(deep))];
    lib.point_submodule("l1", "deep", Some(id("d1")));
    lib.point_submodule("l2", "deep", Some(id("d2")));
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.rs", Some(b"a\n"))]);
    repo.submodules = vec![("vendor/lib".to_owned(), Some(lib))];
    repo.point_submodule("at-l1", "vendor/lib", Some(id("l1")));
    repo.point_submodule("at-l2", "vendor/lib", Some(id("l2")));
    assert_eq!(
        rows(&repo, &recipe("at-l1", "at-l2"), &[]),
        ["M vendor/lib/deep/f.rs"]
    );
    assert_eq!(
        rows(&repo, &recipe("base", "at-l1"), &[]),
        ["A vendor/lib/x.rs", "A vendor/lib/deep/f.rs"],
        "added: its files, then its own submodule's, all added"
    );
    // Its own submodule not checked out: the pointer, at its path from the project's root
    if let Some((_, Some(lib))) = repo.submodules.first_mut() {
        lib.submodules = vec![("deep".to_owned(), None)];
    }
    assert_eq!(
        rows(&repo, &recipe("at-l1", "at-l2"), &["d1", "d2"]),
        ["P vendor/lib/deep d1..d2"]
    );
}

#[test]
fn a_submodule_in_a_renamed_folder_is_removed_at_the_old_path_and_added_at_the_new() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.rs", Some(b"a\n"))]);
    repo.submodules = vec![
        ("third_party/lib".to_owned(), Some(lib())),
        ("vendor/lib".to_owned(), Some(lib())),
    ];
    repo.point_submodule("in-vendor", "vendor/lib", Some(id("s1")));
    repo.point_submodule("moved-out", "vendor/lib", None);
    repo.point_submodule("in-third-party", "third_party/lib", Some(id("s1")));
    assert_eq!(
        rows(&repo, &recipe("in-vendor", "in-third-party"), NAMES),
        [
            "A third_party/lib/old.rs",
            "A third_party/lib/x.rs",
            "D vendor/lib/old.rs",
            "D vendor/lib/x.rs"
        ]
    );
}

/// The project's own end the clone hasn't is version control's error, as it says it
#[test]
fn an_end_the_clone_hasnt_is_version_controls_error() {
    let vcs = project(Some(lib())).handle();
    for (from, to) in [("gone", "add"), ("add", "gone")] {
        let refused = changes(&recipe(from, to), &*vcs).unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("isn't a commit or a tree here"),
            "{from}..{to}: {refused}"
        );
    }
}
