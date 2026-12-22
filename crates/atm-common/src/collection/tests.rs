use super::{AccessType, Collection, EditWindow, Feature};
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
        [policy.add, policy.edit, policy.restore, policy.comment],
        [AccessType::Anyone; 4]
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
        [AccessType::PersonOnly; 3]
    );
    assert_eq!(
        policy.comment,
        AccessType::Anyone,
        "an item's thread, as it has always been"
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

/// Each feature the tasks have and the inbox hasn't: the tasks pass, the inbox is refused by name
#[test]
fn a_rule_requires_its_feature_of_the_collection() {
    let features = [
        (Feature::Claims, "the inbox has no claims or the loop"),
        (Feature::Sprints, "the inbox has no sprints or releases"),
        (Feature::Reviews, "the inbox has no code reviews"),
        (
            Feature::TypesAndPriorities,
            "the inbox has no types or priorities",
        ),
    ];
    for (feature, refusal) in features {
        assert_eq!(Collection::Tasks.require(feature), Ok(()));
        assert_eq!(
            Collection::Inbox.require(feature),
            Err(crate::Error::Refused(refusal.into()))
        );
    }
}

/// A person, or no one named, passes either rule; an agent only where anyone may
#[test]
fn a_person_only_rule_refuses_an_agent_alone() {
    let agent = crate::Actor::from("claude:0f56a916");
    let person = crate::Actor::from("Hakan Serce");
    for who in [None, Some(&person)] {
        assert_eq!(
            Collection::Inbox.require_person(AccessType::PersonOnly, who, "add"),
            Ok(())
        );
    }
    assert_eq!(
        Collection::Tasks.require_person(AccessType::Anyone, Some(&agent), "add"),
        Ok(())
    );
    assert_eq!(
        Collection::Inbox.require_person(AccessType::PersonOnly, Some(&agent), "edit an item"),
        Err(crate::Error::Refused(
            "only a person may edit an item in the inbox".into()
        ))
    );
}

/// The tasks are edited whatever their status; the inbox's items only while open (todo or active, or no status)
#[test]
fn a_finished_task_is_edited_only_where_the_window_is_always() {
    assert_eq!(Collection::Tasks.policy().edit_window, EditWindow::Always);
    assert_eq!(
        Collection::Inbox.policy().edit_window,
        EditWindow::WhileOpen
    );
    for kind in [
        None,
        Some(Kind::Todo),
        Some(Kind::Active),
        Some(Kind::Review),
        Some(Kind::Blocked),
    ] {
        assert_eq!(Collection::Inbox.require_editable(kind), Ok(()), "{kind:?}");
    }
    for kind in [Kind::Done, Kind::Skipped] {
        assert_eq!(Collection::Tasks.require_editable(Some(kind)), Ok(()));
        assert_eq!(
            Collection::Inbox.require_editable(Some(kind)),
            Err(crate::Error::Refused(
                "a task of the inbox is edited only while it is open".into()
            ))
        );
    }
}

fn info_of(meta: serde_json::Value) -> crate::ProjectInfo {
    serde_json::from_value(meta).unwrap()
}

#[test]
fn a_file_holds_the_collection_its_meta_names_tasks_when_none_or_unreadable() {
    let cases = [
        (serde_json::json!({}), Collection::Tasks),
        (
            serde_json::json!({"collection": "tasks"}),
            Collection::Tasks,
        ),
        (
            serde_json::json!({"collection": "inbox"}),
            Collection::Inbox,
        ),
        (
            serde_json::json!({"collection": "boards"}),
            Collection::Tasks,
        ),
        (serde_json::json!({"collection": 3}), Collection::Tasks),
    ];
    for (meta, collection) in cases {
        assert_eq!(info_of(meta.clone()).collection(), collection, "{meta}");
    }
}

#[test]
fn setting_the_collection_writes_the_inbox_and_leaves_tasks_unsaid() {
    let inbox = crate::ProjectInfo::default().of_collection(Collection::Inbox);
    assert_eq!(
        serde_json::to_value(&inbox).unwrap(),
        serde_json::json!({"collection": "inbox"})
    );
    let tasks = inbox.of_collection(Collection::Tasks);
    assert_eq!(serde_json::to_value(&tasks).unwrap(), serde_json::json!({}));
}

#[test]
fn the_inbox_vocabulary_has_its_fixed_statuses_whatever_meta_says_and_no_active_kind() {
    let vocabulary = crate::Vocabulary::of_info(&info_of(serde_json::json!({
        "collection": "inbox",
        "statuses": [{"id": "todo", "label": "To Do", "kind": "todo"}]
    })))
    .unwrap();
    let ids: Vec<String> = vocabulary
        .statuses
        .iter()
        .map(|s| s.id.to_string())
        .collect();
    assert_eq!(ids, ["created", "injected", "discarded"]);
    assert_eq!(vocabulary.collection, Collection::Inbox);
    assert_eq!(vocabulary.policy(), Collection::Inbox.policy());
}

#[test]
fn the_tasks_vocabulary_is_the_project_s_and_still_needs_its_kinds() {
    let vocabulary = crate::Vocabulary::default();
    assert_eq!(vocabulary.collection, Collection::Tasks);
    assert_eq!(vocabulary.policy(), Collection::Tasks.policy());
    let refused = crate::Vocabulary::of_info(&info_of(serde_json::json!({
        "statuses": [{"id": "todo", "label": "To Do", "kind": "todo"}]
    })));
    assert_eq!(
        refused.unwrap_err().to_string(),
        "meta.statuses needs at least one status of the kind 'active'"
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
