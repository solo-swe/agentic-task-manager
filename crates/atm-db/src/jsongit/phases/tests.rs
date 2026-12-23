use super::*;

fn vocabulary() -> Vocabulary {
    Vocabulary::default()
}

fn now() -> Instant {
    Instant::parse("2026-05-01T08:00:00Z").unwrap()
}

/// The odd cases: a file without meta, a phase whose ID isn't a number (left out) and one that isn't whole, a phase
/// whose sprint exists already (SR-8.5: its tasks join it), an entry that isn't a task, a phase with no sprint to go
/// to; and nothing at all to convert
#[test]
fn odd_phases_and_sprints_there_already_are_converted_as_they_can_be() {
    let mut nothing = json!({"tasks": [{"id": "T-1"}]});
    assert_eq!(
        phases_to_sprints(&mut nothing, &mut [], &vocabulary(), now()),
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
    let added = phases_to_sprints(&mut document, &mut [], &vocabulary(), now());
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
    let added = phases_to_sprints(&mut document, &mut [], &vocabulary(), now());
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
    assert_eq!(added[1]["state"], json!("planned"));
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
}

/// An archived task's phase is converted too, and counts toward its sprint being closed
#[test]
fn an_archived_tasks_phase_becomes_its_sprint() {
    let mut document = json!({"tasks": []});
    let mut archive =
        [json!({"id": "T-9", "phase": 4, "status": "done", "started_at": "2026-02-01T00:00:00Z"})];
    let added = phases_to_sprints(&mut document, &mut archive, &vocabulary(), now());
    assert_eq!(added[0]["id"], json!("Phase 4"));
    assert_eq!(added[0]["state"], json!("closed"));
    assert_eq!(added[0]["start"], json!("2026-02-01T00:00:00Z"));
    assert_eq!(archive[0]["sprint"], json!("Phase 4"));
    assert!(archive[0].get("phase").is_none());
}

fn task(value: Value) -> Task {
    serde_json::from_value(value).unwrap()
}

/// The views' copy: the record's and the archive's phases become sprints, and the given record and tasks are left
/// as they were; a project without phases keeps its tasks as they are
#[test]
fn the_planned_copy_has_the_sprints_its_phases_make() {
    let record: ProjectRecord = serde_json::from_value(json!({
        "meta": {"phases": [{"id": 1, "name": "Setup"}]},
        "tasks": [{"id": "T-1", "phase": 1, "status": "todo"}]
    }))
    .unwrap();
    let archived = task(json!({"id": "T-9", "phase": 2, "status": "done"}));
    let (planned, archive) = planned_from_phases(&record, &[&archived], &vocabulary(), now());
    let (vocab, _, _) = Vocabulary::tolerant(planned.info());
    let sprints: Vec<&str> = vocab.sprints.iter().map(|s| s.id().as_str()).collect();
    assert_eq!(sprints, ["Setup", "Phase 2"]);
    assert_eq!(json!(planned.tasks()[0])["sprint"], json!("Setup"));
    assert_eq!(json!(archive[0])["sprint"], json!("Phase 2"));
    assert!(record.has_phases() && archived.has_phase(), "a copy");

    let plain: ProjectRecord =
        serde_json::from_value(json!({"tasks": [{"id": "T-1", "status": "todo"}]})).unwrap();
    let plain_task = task(json!({"id": "T-2", "status": "done"}));
    let (same, archive) = planned_from_phases(&plain, &[&plain_task], &vocabulary(), now());
    assert_eq!(same.tasks(), plain.tasks());
    assert_eq!(archive, [plain_task]);
}
