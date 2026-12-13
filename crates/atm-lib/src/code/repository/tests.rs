//! The repository's web address (ATM-918), on the in-memory store: read, set (the PR links moving with it), and
//! filled from the version control's remote.

use serde_json::{Value, json};

use atm_vcs::fake::FakeRepository;

use super::super::test_support::{project, stored};
use super::{RepositoryMove, default_base, ensure_repository, get_repository, set_repository};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn with(meta: Value, tasks: Value, archived: Value) -> Project {
    project(meta, tasks, archived, json!({}), "claude:me")
}

fn bare(meta: Value) -> Project {
    with(meta, json!([]), json!([]))
}

#[test]
fn the_repositorys_address_is_read_as_set() {
    assert_eq!(get_repository(&bare(json!({}))).unwrap(), None);
    assert_eq!(
        get_repository(&bare(json!({"repository": ""}))).unwrap(),
        None
    );
    assert_eq!(
        get_repository(&bare(json!({"repository": "https://github.com/solo/atm"})))
            .unwrap()
            .as_deref(),
        Some("https://github.com/solo/atm")
    );
}

#[test]
fn a_new_address_moves_the_pr_links_of_the_old_one_in_both_files() {
    let old_pr =
        |n: i64| json!({"number": n, "url": format!("https://github.com/old/atm/pull/{n}")});
    let mut p = with(
        json!({"repository": "git@github.com:old/atm.git"}),
        json!([
            {"id": "T-1", "status": "done", "pr": old_pr(1)},
            {"id": "T-2", "status": "done", "pr": {"number": 2, "url": "https://elsewhere.example/x/2"}}
        ]),
        json!([{"id": "T-0", "status": "done", "pr": old_pr(0)}]),
    );
    let set = set_repository(&mut p, "git@github.com:new/atm.git", None).unwrap();
    assert_eq!(
        set,
        RepositoryMove {
            repository: "https://github.com/new/atm".into(),
            moved_links: 2,
            previous: Some("https://github.com/old/atm".into()),
        }
    );
    assert_eq!(
        stored(&p, "T-1")["pr"]["url"],
        json!("https://github.com/new/atm/pull/1")
    );
    assert_eq!(
        stored(&p, "T-2")["pr"]["url"],
        json!("https://elsewhere.example/x/2")
    );
    assert_eq!(
        json!(
            p.store()
                .get_archived_task(&super::super::test_support::tid("T-0"))
                .unwrap()
                .unwrap()
        )["pr"]["url"],
        json!("https://github.com/new/atm/pull/0")
    );
}

#[test]
fn the_old_address_can_be_named_and_the_same_address_moves_nothing() {
    let mut p = with(
        json!({}),
        json!([{"id": "T-1", "status": "done", "pr": {"number": 1, "url": "https://gitlab.com/a/b/-/merge_requests/1"}}]),
        json!([]),
    );
    let set = set_repository(
        &mut p,
        "https://github.com/a/b",
        Some("https://gitlab.com/a/b"),
    )
    .unwrap();
    assert_eq!(set.moved_links, 1);
    let again = set_repository(&mut p, "https://github.com/a/b", None).unwrap();
    assert_eq!(
        again,
        RepositoryMove {
            repository: "https://github.com/a/b".into(),
            moved_links: 0,
            previous: Some("https://github.com/a/b".into()),
        }
    );
}

#[test]
fn a_first_address_moves_nothing_and_comes_from_nowhere() {
    let mut p = with(
        json!({}),
        json!([{"id": "T-1", "status": "done", "pr": {"number": 1, "url": "https://github.com/a/b/pull/1"}}]),
        json!([]),
    );
    let set = set_repository(&mut p, "https://github.com/a/b", None).unwrap();
    assert_eq!((set.moved_links, set.previous), (0, None));
    // Serialized with no previous address as null
    assert_eq!(
        serde_json::to_value(
            set_repository(&mut bare(json!({})), "https://github.com/c/d", None).unwrap()
        )
        .unwrap(),
        json!({"repository": "https://github.com/c/d", "moved_links": 0, "previous": null})
    );
}

#[test]
fn an_address_that_isnt_one_is_refused() {
    let mut p = bare(json!({}));
    assert_eq!(
        set_repository(&mut p, "not a url", None)
            .unwrap_err()
            .to_string(),
        "'not a url' is not a repository address: give an http(s) URL or a git remote"
    );
    assert_eq!(
        set_repository(&mut p, "https://github.com/a/b", Some("nope"))
            .unwrap_err()
            .to_string(),
        "--from 'nope' is not a repository address: give an http(s) URL or a git remote"
    );
    assert_eq!(get_repository(&p).unwrap(), None);
}

#[test]
fn the_address_is_filled_from_the_remote_only_when_there_is_none() {
    let mut vcs = FakeRepository::default();
    vcs.remote = Some("git@github.com:solo/atm.git".into());
    let mut p = bare(json!({}));
    assert_eq!(
        ensure_repository(&mut p, Some(&vcs.handle()))
            .unwrap()
            .as_deref(),
        Some("https://github.com/solo/atm")
    );
    assert_eq!(
        get_repository(&p).unwrap().as_deref(),
        Some("https://github.com/solo/atm")
    );
    let mut set = bare(json!({"repository": "https://example.com/x"}));
    assert_eq!(
        ensure_repository(&mut set, Some(&vcs.handle())).unwrap(),
        None
    );
    // No version control, no remote, or a remote that isn't a web address: nothing set
    let mut local = FakeRepository::default();
    local.remote = Some("/srv/git/atm".into());
    for nothing in [
        None,
        Some(&FakeRepository::default().handle()),
        Some(&local.handle()),
    ] {
        let mut p = bare(json!({}));
        assert_eq!(ensure_repository(&mut p, nothing).unwrap(), None);
        assert_eq!(get_repository(&p).unwrap(), None);
    }
}

#[test]
fn the_default_base_is_the_one_the_version_control_names_and_main_without_one() {
    let mut git = atm_vcs::MockVersionControl::new();
    git.expect_default_base()
        .return_const(atm_common::BranchName::parse("trunk").unwrap());
    let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let with_git = MemoryRuntime::of(store)
        .with_vcs("p1", atm_vcs::Vcs::new(std::sync::Arc::new(git)))
        .open("p1");
    assert_eq!(default_base(&with_git), "trunk");
    assert_eq!(default_base(&bare(json!({}))), "main");
}
