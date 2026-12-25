use std::path::Path;
use std::sync::Arc;

use atm_common::test_dir::TestDir;
use atm_common::{ConfigValues, FixedClock, Instant, ProjectConfig};

use super::*;
use crate::folder::REVIEWS_DIR;
use crate::model::{Actor, Status};
use crate::test_support::{commit_round, opened, outside_git};

fn named(key: &str, root: &Path) -> ProjectConfig {
    ProjectConfig::of(ConfigValues::of(&[(REVIEWS_KEY, key)]).unwrap()).at(root)
}

fn epoch() -> Arc<dyn Clock> {
    Arc::new(FixedClock::at(Instant::EPOCH))
}

#[test]
fn a_project_keeps_its_reviews_in_its_task_folder_by_default_on_the_clock_given() {
    let dir = TestDir::new();
    assert_eq!(
        review_store_key(&ProjectConfig::default()).unwrap(),
        DEFAULT_REVIEW_STORE
    );
    assert!(review_store_keys().len() > 1);
    for key in review_store_keys() {
        assert_eq!(review_store_key(&named(key, dir.path())).unwrap(), key);
    }
    let clock = Arc::new(FixedClock::at_iso("2026-05-01T08:00:00Z"));
    for config in [
        ProjectConfig::default().at(dir.path()),
        named(DEFAULT_REVIEW_STORE, dir.path()),
    ] {
        let store = open(&config, clock.clone(), outside_git()).unwrap();
        let ann = Actor::from("Ann");
        let review = opened(
            "A",
            Status::Waiting,
            &[],
            Some(&ann),
            Some(&"a1".repeat(20)),
        );
        let first = commit_round(&"b2".repeat(20), &ann);
        let header =
            crate::records::keep_opened(&mut *store.lock().unwrap(), review, &first).unwrap();
        assert_eq!(header.created.to_string(), "2026-05-01T08:00:00Z");
        assert!(dir.path().join(TASK_DIR).join(REVIEWS_DIR).is_dir());
    }
}

#[test]
fn a_review_store_atm_doesnt_know_or_one_nowhere_is_refused() {
    let dir = TestDir::new();
    let unknown = open(&named("cloud", dir.path()), epoch(), outside_git())
        .err()
        .unwrap()
        .to_string();
    assert!(
        unknown.starts_with("the review store \"cloud\" isn't one atm knows ("),
        "{unknown}"
    );
    for key in review_store_keys() {
        assert!(unknown.contains(key), "{unknown}");
        let nowhere = ProjectConfig::of(ConfigValues::of(&[(REVIEWS_KEY, key)]).unwrap());
        let refused = open(&nowhere, epoch(), outside_git())
            .err()
            .unwrap()
            .to_string();
        assert!(refused.contains("says no root"), "{key}: {refused}");
    }
}

#[cfg(unix)]
#[test]
fn a_review_store_refuses_a_symlinked_reviews_folder() {
    let dir = TestDir::new();
    let elsewhere = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    std::os::unix::fs::symlink(
        elsewhere.path(),
        dir.path().join(TASK_DIR).join(REVIEWS_DIR),
    )
    .unwrap();
    for key in review_store_keys() {
        let refused = open(&named(key, dir.path()), epoch(), outside_git())
            .err()
            .unwrap();
        assert!(matches!(refused, Error::Refused(_)), "{key}: {refused}");
    }
}
