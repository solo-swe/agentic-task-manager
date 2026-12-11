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

/// The odd cases: a file without meta, a phase whose ID isn't a number (left out) and one that isn't whole, a phase
/// whose sprint exists already (SR-8.5: its tasks join it), an entry that isn't a task, a phase with no sprint to go
/// to; and nothing at all to convert
#[test]
fn odd_phases_and_sprints_there_already_are_converted_as_they_can_be() {
    let now = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    let mut nothing = json!({"tasks": [{"id": "T-1"}]});
    assert_eq!(
        phases_to_sprints(&mut nothing, &mut [], &vocabulary(), now),
        Vec::<Value>::new()
    );
    assert_eq!(nothing["meta"], json!({}), "a meta to hold sprints");
    let mut document = json!({
        "meta": {
            "phases": [{"id": "one", "name": "Not a number"}, {"id": 1, "name": "Setup"}, {"id": 1.5, "name": " "}],
            "sprints": [{"id": "setup", "state": "active"}]
        },
        "tasks": [
            {"id": "T-1", "phase": 1, "status": "todo"},
            {"id": "T-2", "phase": 1.5, "status": "todo"},
            {"id": "T-3", "phase": "two", "status": "todo"},
            "not a task"
        ]
    });
    let added = phases_to_sprints(&mut document, &mut [], &vocabulary(), now);
    let ids: Vec<&Value> = added.iter().map(|s| &s["id"]).collect();
    assert_eq!(ids, [&json!("Phase 1.5")], "Setup is there already");
    assert_eq!(
        document["tasks"][0]["sprint"],
        json!("setup"),
        "its ID as written"
    );
    assert_eq!(document["tasks"][1]["sprint"], json!("Phase 1.5"));
    assert!(
        document["tasks"][2].get("sprint").is_none() && document["tasks"][2].get("phase").is_none(),
        "a phase that isn't a number goes, to no sprint"
    );
    assert_eq!(document["tasks"][3], json!("not a task"));
    // Leftover phases only (SR-8.5): their tasks moved, no sprint added, said so
    assert_eq!(
        describe_sprints_from_phases(&[]),
        ["Moved the tasks' phases to their sprints (staged, not committed)."]
    );
}

#[test]
fn phases_become_sprints_named_after_them() {
    let mut document = json!({
        "meta": {"phases": [{"id": 1, "name": " Setup "}, {"id": 2, "name": "Setup"}]},
        "tasks": [
            {
                "id": "T-1", "phase": 1, "status": "done", "completed_at": "2026-01-02T00:00:00Z",
                "created_at": "2026-01-01T00:00:00Z"
            },
            {"id": "T-2", "phase": 2, "status": "todo", "created_at": "c"},
            {"id": "T-3", "phase": 3, "status": "todo", "sprint": "Mine"}
        ]
    });
    let now = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    let added = phases_to_sprints(&mut document, &mut [], &vocabulary(), now);
    let ids: Vec<&Value> = added.iter().map(|s| &s["id"]).collect();
    assert_eq!(
        ids,
        [
            &json!("Setup"),
            &json!("Setup (phase 2)"),
            &json!("Phase 3")
        ]
    );
    assert_eq!(added[0]["state"], json!("closed"));
    assert_eq!(added[0]["report"], json!({"done": ["T-1"], "carried": []}));
    assert_eq!(document["tasks"][0]["sprint"], json!("Setup"));
    assert_eq!(
        document["tasks"][0]["sprint_history"],
        json!([{"sprint": "Setup", "from": "2026-01-01T00:00:00Z"}])
    );
    // A creation time that isn't one: in the sprint from the migration
    assert_eq!(
        document["tasks"][1]["sprint_history"],
        json!([{"sprint": "Setup (phase 2)", "from": "2026-05-01T08:00:00Z"}])
    );
    assert_eq!(document["tasks"][2]["sprint"], json!("Mine"));
    assert!(
        document["tasks"][2].get("phase").is_none() && document["meta"].get("phases").is_none()
    );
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
