//! ADR-018 §7: the review cache, in a folder of the test's own (its seam), over the fake repository. Each case: what
//! is read, what is computed, what is kept.

use atm_common::test_dir::TestDir;
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{ChangeKind, DiffOptions};

use super::*;
use crate::code_review::{CommitId, VersionTree};

fn recipe(from: &str, to: &str) -> DiffRecipe {
    DiffRecipe::new(
        &VersionTree::Commit(CommitId::new(id(from))),
        &VersionTree::Commit(CommitId::new(id(to))),
        &DiffOptions::default(),
    )
}

/// `base` adds a.md; `edit` changes it, the clone's data in `data`
fn repository(data: &Path) -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"a\n"))]);
    repo.commit_on_head("edit", "edit", &[("a.md", Some(b"b\n"))]);
    repo.data_folder = Some(data.to_path_buf());
    repo
}

fn paths(changes: &[RoundChange]) -> Vec<String> {
    changes
        .iter()
        .map(|change| match change {
            RoundChange::File(file) => match &file.kind {
                ChangeKind::Modified { path } => format!("M {path}"),
                other => format!("{other:?}"),
            },
            RoundChange::Pointer(pointer) => format!("P {}", pointer.path),
        })
        .collect()
}

/// The entries the cache folder holds, by name
fn entries(dir: &TestDir) -> Vec<String> {
    let Ok(listed) = fs::read_dir(dir.path().join("cache")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = listed
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_clone_without_a_data_folder_has_no_cache() {
    assert_eq!(RecipeCache::of(&*FakeRepository::default().handle()), None);
}

/// Computed once and kept, under its kind, format and key; read back after the commits are gone (an entry is never
/// stale), as it was computed
#[test]
fn changes_are_computed_once_kept_and_read_back_as_computed() {
    let dir = TestDir::new();
    let vcs = repository(dir.path()).handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let computed = cache.changes(&recipe("base", "edit"), &*vcs).unwrap();
    assert_eq!(paths(&computed), ["M a.md"]);
    assert_eq!(
        entries(&dir),
        [format!("changes-f1-{}.json", recipe("base", "edit").key())]
    );
    // A clone that hasn't the commits any more, the same data folder: read from the cache
    let mut gone = FakeRepository::default();
    gone.data_folder = Some(dir.path().to_path_buf());
    let read = RecipeCache::of(&*gone.handle())
        .unwrap()
        .changes(&recipe("base", "edit"), &*gone.handle())
        .unwrap();
    assert_eq!(read, computed);
}

/// An entry that doesn't parse, or isn't a file at all, is computed again: written over, or only not kept
#[test]
fn an_entry_that_cant_be_read_is_computed_again() {
    let dir = TestDir::new();
    let vcs = repository(dir.path()).handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let name = format!("cache/changes-f1-{}.json", recipe("base", "edit").key());
    let entry = dir.with_file(&name, "{ not json");
    let computed = cache.changes(&recipe("base", "edit"), &*vcs).unwrap();
    assert_eq!(paths(&computed), ["M a.md"]);
    let rewritten: Vec<RoundChange> = read(&entry).unwrap();
    assert_eq!(rewritten, computed);
    // A folder where the entry would be: computed, the rename refused, nothing left aside
    fs::remove_file(&entry).unwrap();
    fs::create_dir_all(entry.join("in-the-way")).unwrap();
    let computed = cache.changes(&recipe("base", "edit"), &*vcs).unwrap();
    assert_eq!(paths(&computed), ["M a.md"]);
    assert_eq!(
        entries(&dir),
        [name.trim_start_matches("cache/").to_owned()]
    );
}

/// A cache folder that can't be made (a file in its place) keeps nothing, and the changes are still given
#[test]
fn a_cache_that_cant_be_written_keeps_nothing_and_gives_the_changes() {
    let dir = TestDir::new();
    dir.with_file("cache", "a file");
    let vcs = repository(dir.path()).handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let computed = cache.changes(&recipe("base", "edit"), &*vcs).unwrap();
    assert_eq!(paths(&computed), ["M a.md"]);
    assert!(dir.path().join("cache").is_file());
}

/// A submodule this clone can't walk is its pointer alone, which a fetch changes: not kept
#[test]
fn changes_with_a_submodule_the_clone_cant_walk_are_not_kept() {
    let dir = TestDir::new();
    let mut repo = repository(dir.path());
    repo.submodules = vec![("lib".to_owned(), None)];
    repo.point_submodule("add", "lib", Some(id("s1")));
    let vcs = repo.handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let computed = cache.changes(&recipe("edit", "add"), &*vcs).unwrap();
    assert_eq!(paths(&computed), ["P lib"]);
    assert_eq!(entries(&dir), Vec::<String>::new());
}

/// Each changed line's owner, the added ones `+N`, the deleted ones `-N`
fn owned(changes: &[ChangeOwners]) -> Vec<String> {
    let name = |owner: &super::super::Owner| match owner {
        super::super::Owner::Baseline => "baseline".to_owned(),
        super::super::Owner::Task(task) => task.to_string(),
        super::super::Owner::Unknown(commit) => format!("unknown {commit}"),
    };
    let mut out = Vec::new();
    for change in changes {
        if let ChangeOwners::File(file) = change {
            out.extend(
                file.lines
                    .iter()
                    .map(|l| format!("+{} {}", l.line.0, name(&l.owner))),
            );
            out.extend(
                file.deleted
                    .iter()
                    .map(|l| format!("-{} {}", l.line.0, name(&l.owner))),
            );
        }
    }
    out
}

/// ATM-1129: the attribution by commits' messages is kept, and the record, which changes as tasks commit, is applied
/// each time it is read: a commit recorded later is its task's, from the cache, even once the commits are gone
#[test]
fn owners_are_kept_by_messages_alone_and_the_record_applied_on_each_read() {
    let dir = TestDir::new();
    let vcs = repository(dir.path()).handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let edit = format!("unknown {}", id("edit"));
    let first = cache
        .owners(&recipe("base", "edit"), &*vcs, &CommitOwners::default())
        .unwrap();
    assert_eq!(owned(&first), [format!("+1 {edit}"), format!("-1 {edit}")]);
    assert_eq!(
        entries(&dir),
        [format!("owners-f1-{}.json", recipe("base", "edit").key())]
    );
    let mut recorded = CommitOwners::default();
    recorded.record(
        CommitId::new(id("edit")),
        atm_common::TaskKey::parse("ATM-1").unwrap(),
    );
    let mut gone = FakeRepository::default();
    gone.data_folder = Some(dir.path().to_path_buf());
    let read = RecipeCache::of(&*gone.handle())
        .unwrap()
        .owners(&recipe("base", "edit"), &*gone.handle(), &recorded)
        .unwrap();
    assert_eq!(owned(&read), ["+1 ATM-1", "-1 ATM-1"]);
}

/// A pointer's move isn't kept, as the changes aren't; a recipe version control can't compute is its error
#[test]
fn owners_with_a_pointer_or_that_cant_be_computed_are_not_kept() {
    let dir = TestDir::new();
    let mut repo = repository(dir.path());
    repo.submodules = vec![("lib".to_owned(), None)];
    repo.point_submodule("add", "lib", Some(id("s1")));
    let vcs = repo.handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    let none = CommitOwners::default();
    let found = cache.owners(&recipe("edit", "add"), &*vcs, &none).unwrap();
    assert!(matches!(found.as_slice(), [ChangeOwners::Pointer(_)]));
    assert!(cache.owners(&recipe("base", "gone"), &*vcs, &none).is_err());
    assert_eq!(entries(&dir), Vec::<String>::new());
}

#[test]
fn changes_version_control_cant_compute_are_its_error_and_nothing_kept() {
    let dir = TestDir::new();
    let vcs = repository(dir.path()).handle();
    let cache = RecipeCache::of(&*vcs).unwrap();
    assert!(cache.changes(&recipe("base", "gone"), &*vcs).is_err());
    assert_eq!(entries(&dir), Vec::<String>::new());
}
