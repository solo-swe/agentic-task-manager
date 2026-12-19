//! The migrations' unit tests: each step on a document, as `migrate` takes it from the files. `migrate` on a project's
//! files, in a folder of the test's own, is `files`.

use super::*;

mod files;

fn vocabulary() -> Vocabulary {
    Vocabulary::of_stored(&json!({})).unwrap()
}

#[test]
fn a_finished_task_without_a_finish_time_gets_its_update_time_once() {
    let mut tasks = vec![
        json!({"id": "T-1", "status": "done", "updated_at": "u1"}),
        json!({"id": "T-2", "status": "skipped", "updated_at": "u2"}),
        json!({"id": "T-3", "status": "done", "updated_at": "u3", "completed_at": "c3"}),
        json!({"id": "T-4", "status": "todo", "updated_at": "u4"}),
        json!({"id": "T-5", "status": "done"}),
        json!({"id": "T-6", "status": "done", "updated_at": ""}),
        json!("not a task"),
    ];
    assert_eq!(fill_finish_times(&vocabulary(), &mut tasks), 2);
    assert_eq!(tasks[0]["completed_at"], json!("u1"));
    assert_eq!(tasks[1]["skipped_at"], json!("u2"));
    assert_eq!(tasks[2]["completed_at"], json!("c3"), "its own kept");
    assert!(tasks[3].get("completed_at").is_none(), "unfinished");
    assert!(tasks[4].get("completed_at").is_none(), "nothing to give it");
    assert!(
        tasks[5].get("completed_at").is_none(),
        "an empty time is none"
    );
    // Again: nothing left to fill in
    assert_eq!(fill_finish_times(&vocabulary(), &mut tasks), 0);
}

#[test]
fn a_document_without_a_list_of_tasks_is_given_an_empty_one() {
    let mut document = json!({"tasks": {}});
    assert_eq!(*tasks_mut(&mut document), Vec::<Value>::new());
    assert_eq!(document, json!({"tasks": []}));
}

#[test]
fn a_project_has_phases_in_its_meta_or_on_a_task_or_an_archived_one() {
    let none = json!({"tasks": []});
    // (document, archive, has phases)
    for (document, archive, phases) in [
        (
            json!({"meta": {"phases": [{"id": 1}]}, "tasks": []}),
            none.clone(),
            true,
        ),
        (
            json!({"meta": {"phases": []}, "tasks": []}),
            none.clone(),
            false,
        ),
        (
            json!({"tasks": [{"id": "T-1", "phase": 1}]}),
            none.clone(),
            true,
        ),
        (
            none.clone(),
            json!({"tasks": [{"id": "T-1", "phase": 1}]}),
            true,
        ),
        (json!({"tasks": [{"id": "T-1"}]}), none.clone(), false),
        (json!({}), json!({}), false),
    ] {
        assert_eq!(
            has_phases(&document, &archive),
            phases,
            "{document} {archive}"
        );
    }
}

#[test]
fn key_final_is_counted_whatever_it_holds() {
    let tasks = [
        json!({"id": "a", "key_final": true}),
        json!({"id": "b", "key_final": "yes"}),
        json!({"id": "c"}),
    ];
    assert_eq!(with_key_final(&tasks), 2);
    assert_eq!(with_key_final(&[]), 0);
}

#[test]
fn the_unfinished_interactive_tasks_without_a_with_are_found_unless_the_migration_ran() {
    let document = json!({"tasks": [
        {"id": "T-1", "status": "todo", "labels": ["interactive"]},
        {"id": "T-2", "status": "done", "labels": ["interactive"]},
        {"id": "T-3", "status": "todo", "labels": ["interactive"], "with": "user"},
        {"id": "T-4", "status": "todo", "labels": ["ux"]},
        {"id": "T-5", "status": "in_progress", "labels": ["ux", "interactive"]},
        {"id": "T-6", "status": "skipped", "labels": ["interactive"]},
        "not a task"
    ]});
    assert_eq!(interactive_tasks(&document, &vocabulary()), [0, 4]);
    let mut ran = document.clone();
    ran["meta"] = json!({"migrations": [WITH_USER_MIGRATION]});
    assert_eq!(interactive_tasks(&ran, &vocabulary()), Vec::<usize>::new());
}

#[test]
fn the_interactive_label_moves_to_with_user_and_an_empty_label_list_goes() {
    let mut tasks = vec![
        json!({"id": "T-1", "labels": ["interactive"]}),
        json!({"id": "T-2", "labels": ["ux", "interactive"], "with": "agent"}),
        json!({"id": "T-3", "labels": ["ux"]}),
        json!({"id": "T-4"}),
        json!({"id": "T-5", "labels": "interactive"}),
    ];
    assert_eq!(move_interactive_label(&mut tasks), 2);
    assert_eq!(tasks[0], json!({"id": "T-1", "with": "user"}));
    assert_eq!(
        tasks[1],
        json!({"id": "T-2", "labels": ["ux"], "with": "agent"}),
        "its own with kept"
    );
    assert_eq!(tasks[2], json!({"id": "T-3", "labels": ["ux"]}));
    assert_eq!(tasks[3], json!({"id": "T-4"}));
    assert_eq!(
        tasks[4],
        json!({"id": "T-5", "labels": "interactive"}),
        "not a list: left alone"
    );
    assert_eq!(move_interactive_label(&mut tasks), 0, "once");
}

#[test]
fn the_label_move_ran_when_meta_migrations_says_so() {
    for (document, ran) in [
        (
            json!({"meta": {"migrations": [LABEL_MOVED_MIGRATION]}}),
            true,
        ),
        (json!({"meta": {"migrations": ["other"]}}), false),
        (
            json!({"meta": {"migrations": "interactive-label-moved"}}),
            false,
        ),
        (json!({}), false),
    ] {
        assert_eq!(label_moved(&document), ran, "{document}");
    }
}

/// What the migration says: the sprints it added, closed and planned; one phase; leftover phases only (SR-8.5:
/// their tasks moved, no sprint added)
#[test]
fn the_phase_migration_says_what_it_made_of_the_phases() {
    assert_eq!(
        describe_sprints_from_phases(&[]),
        ["Moved the tasks' phases to their sprints (staged, not committed)."]
    );
    assert_eq!(
        describe_sprints_from_phases(&[json!({"id": "Setup", "state": "closed"})]),
        [
            "Phases are now sprints: turned 1 phase into sprints (staged, not committed).",
            "Closed (all their tasks finished): Setup."
        ]
    );
    let added = [
        json!({"id": "Setup", "state": "closed"}),
        json!({"id": "Setup (phase 2)", "state": "planned"}),
        json!({"id": "Phase 3", "state": "planned"}),
    ];
    assert_eq!(
        describe_sprints_from_phases(&added),
        [
            "Phases are now sprints: turned 3 phases into sprints (staged, not committed).",
            "Closed (all their tasks finished): Setup.",
            "Planned: Setup (phase 2), Phase 3.",
            "None is active yet: plan one with /atm-plan-sprint."
        ]
    );
}
