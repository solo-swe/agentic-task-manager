use super::{Collection, Feature, WhoMay};
use crate::Kind;

#[test]
fn the_project_tasks_have_every_feature_and_anyone_may_change_them() {
    let policy = Collection::Tasks.policy();
    for feature in [
        Feature::Claims,
        Feature::Sprints,
        Feature::Reviews,
        Feature::TypesAndPriorities,
    ] {
        assert!(policy.has(feature), "{feature:?}");
    }
    assert_eq!(
        [policy.add, policy.edit, policy.restore],
        [WhoMay::Anyone; 3]
    );
    assert_eq!(Collection::Tasks.key_infix(), None);
    assert_eq!(Collection::Tasks.fixed_statuses(), None);
    assert_eq!(Collection::default(), Collection::Tasks);
}

#[test]
fn the_inbox_has_no_claims_sprints_reviews_or_types_and_only_a_person_changes_it() {
    let policy = Collection::Inbox.policy();
    for feature in [
        Feature::Claims,
        Feature::Sprints,
        Feature::Reviews,
        Feature::TypesAndPriorities,
    ] {
        assert!(!policy.has(feature), "{feature:?}");
    }
    assert_eq!(
        [policy.add, policy.edit, policy.restore],
        [WhoMay::PersonOnly; 3]
    );
    assert_eq!(Collection::Inbox.key_infix(), Some("IN"));
    let statuses: Vec<(String, String, Kind)> = Collection::Inbox
        .fixed_statuses()
        .unwrap()
        .into_iter()
        .map(|s| (s.id.to_string(), s.label, s.kind))
        .collect();
    assert_eq!(
        statuses,
        [
            ("created".into(), "Created".into(), Kind::Todo),
            ("injected".into(), "Injected".into(), Kind::Done),
            ("discarded".into(), "Discarded".into(), Kind::Skipped),
        ]
    );
}

#[test]
fn a_collection_is_named_by_its_name_and_no_other() {
    for collection in Collection::ALL {
        assert_eq!(Collection::named(collection.name()).unwrap(), collection);
    }
    assert_eq!(
        Collection::named("Inbox").unwrap_err().to_string(),
        "\"Inbox\" isn't a collection (tasks, inbox)"
    );
}
