use super::*;

mod files;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const STATUSES: [&str; 4] = ["todo", "in_progress", "done", "blocked"];

fn random_task(rng: &mut Rng, id: u64) -> Value {
    let status = STATUSES[usize::try_from(rng.below(4)).unwrap()];
    let mut task = json!({
        "id": format!("T-{id:03}"),
        "name": format!("task {}", rng.below(5)),
        "status": status,
        "updated_at": format!("2026-01-0{}T00:00:00Z", 1 + rng.below(9)),
    });
    if rng.below(2) == 0 {
        task["notes"] = json!([{"at": format!("2026-01-0{}T00:00:00Z", 1 + rng.below(9)), "kind": "note", "text": "n"}]);
    }
    task
}

fn random_document(rng: &mut Rng) -> Value {
    let count = 1 + rng.below(5);
    let tasks: Vec<Value> = (1..=count).map(|id| random_task(rng, id)).collect();
    json!({"meta": {"project": "p"}, "tasks": tasks})
}

fn edit(rng: &mut Rng, document: &Value) -> Value {
    let mut changed = document.clone();
    let tasks = changed["tasks"].as_array_mut().unwrap();
    match rng.below(3) {
        0 if !tasks.is_empty() => {
            let at = usize::try_from(rng.below(tasks.len() as u64)).unwrap();
            tasks[at]["name"] = json!(format!("renamed {}", rng.below(100)));
        }
        1 if !tasks.is_empty() => {
            let at = usize::try_from(rng.below(tasks.len() as u64)).unwrap();
            tasks[at]["status"] = json!("done");
            tasks[at]["updated_at"] = json!("2026-02-01T00:00:00Z");
        }
        _ => {
            let id = 100 + rng.below(50);
            tasks.push(random_task(rng, id));
        }
    }
    changed
}

#[test]
fn merging_a_side_with_itself_or_an_unchanged_side_changes_nothing() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let base = random_document(&mut rng);
        let ours = edit(&mut rng, &base);
        let (merged, conflicts) = merge_task_files(&base, &ours, &base);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(merged, ours);
        let (merged, conflicts) = merge_task_files(&base, &ours, &ours);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(merged, ours);
        let (merged, conflicts) = merge_task_files(&base, &base, &ours);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(merged["tasks"], ours["tasks"]);
    }
}

#[test]
fn every_task_either_side_added_is_kept_with_an_id_of_its_own() {
    let mut rng = Rng(42);
    for _ in 0..300 {
        let base = random_document(&mut rng);
        let (ours, theirs) = (edit(&mut rng, &base), edit(&mut rng, &base));
        let (merged, _) = merge_task_files(&base, &ours, &theirs);
        let ids: Vec<&str> = merged["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        let names = |d: &Value| -> Vec<String> {
            d["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| as_text(&t["name"]))
                .collect()
        };
        let added = |side: &Value| {
            side["tasks"].as_array().unwrap().len() > base["tasks"].as_array().unwrap().len()
        };
        if added(&ours) || added(&theirs) {
            assert!(names(&merged).len() >= names(&base).len() - 1);
        }
    }
}

#[test]
fn the_later_status_wins_and_notes_from_both_sides_are_kept() {
    let base = json!({"tasks": [{"id": "T-1", "status": "todo", "notes": []}]});
    let ours = json!({"tasks": [{"id": "T-1", "status": "in_progress", "updated_at": "2026-01-02T00:00:00Z",
        "notes": [{"at": "2026-01-02T00:00:00Z", "text": "a"}]}]});
    let theirs = json!({"tasks": [{"id": "T-1", "status": "done", "updated_at": "2026-01-01T00:00:00Z",
        "notes": [{"at": "2026-01-01T00:00:00Z", "text": "b"}]}]});
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0]["status"], json!("in_progress"));
    assert_eq!(merged["tasks"][0]["notes"][0]["text"], json!("b"));
    assert_eq!(merged["tasks"][0]["notes"][1]["text"], json!("a"));
}

#[test]
fn clocks_both_sides_changed_should_merge_field_by_field_to_the_later_clock_with_no_conflict() {
    let base = json!({"tasks": [{"id": "T-1", "name": "One", "clocks": {"name": "1000.0@aa"}}]});
    let ours = json!({"tasks": [{"id": "T-1", "name": "One", "status": "done",
        "clocks": {"name": "1000.0@aa", "status": "3000.0@aa", "priority": "soon"}, "deleted": "1500.0@aa"}]});
    let theirs = json!({"tasks": [{"id": "T-1", "name": "Uno", "status": "todo",
        "clocks": {"name": "2000.0@bb", "status": "2000.0@bb"}, "deleted": "2500.0@bb"}]});
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        merged["tasks"][0]["clocks"],
        json!({"id": "0.0@", "name": "2000.0@bb", "status": "3000.0@aa"})
    );
    assert_eq!(
        (&merged["tasks"][0]["name"], &merged["tasks"][0]["status"]),
        (&json!("Uno"), &json!("done"))
    );
    assert_eq!(
        merged["tasks"][0].get("deleted"),
        None,
        "both deletions earlier than the status's change"
    );
    let unreadable = json!({"tasks": [{"id": "T-1", "name": "One", "status": "todo",
        "clocks": "soon", "deleted": 7}]});
    let renamed = json!({"tasks": [{"id": "T-1", "name": "Two",
        "clocks": {"name": "2000.0@bb"}}]});
    let (merged, conflicts) = merge_task_files(&base, &unreadable, &renamed);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0]["name"], json!("Two"));
    assert_eq!(
        merged["tasks"][0].get("clocks"),
        Some(&json!({"id": "0.0@", "name": "2000.0@bb", "status": "0.0@"}))
    );
    assert_eq!(merged["tasks"][0].get("deleted"), None);
}

#[test]
fn both_sides_commits_are_kept_in_order_and_the_last_shows() {
    let task = |fields: Value| {
        let mut task = json!({"id": "T-1", "status": "in_progress"});
        task.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        json!({"tasks": [task]})
    };
    let merged_commits = |base: &Value, ours: &Value, theirs: &Value| {
        let (merged, conflicts) = merge_task_files(base, ours, theirs);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        (
            merged["tasks"][0]["commits"].clone(),
            merged["tasks"][0]["commit"].clone(),
        )
    };
    let base = task(json!({"commit": "a", "commits": ["a"]}));
    let ours = task(json!({"commit": "b", "commits": ["a", "b"]}));
    let theirs = task(json!({"commit": "c", "commits": ["a", "c"]}));
    assert_eq!(
        merged_commits(&base, &ours, &theirs),
        (json!(["a", "b", "c"]), json!("c")),
        "both sides recorded one"
    );
    assert_eq!(
        merged_commits(&base, &ours, &base),
        (json!(["a", "b"]), json!("b")),
        "one side recorded one"
    );
    let older = task(json!({"commit": "a"}));
    let older_theirs = task(json!({"commit": "d"}));
    assert_eq!(
        merged_commits(&older, &ours, &older_theirs),
        (json!(["a", "b", "d"]), json!("d")),
        "a side from before the list gives its one commit"
    );
    let (merged, _) = merge_task_files(&older, &older, &older_theirs);
    assert_eq!(
        merged["tasks"][0].get("commits"),
        None,
        "neither side has the list: as before"
    );
    assert_eq!(merged["tasks"][0]["commit"], json!("d"));
}

#[test]
fn both_sides_adding_the_same_id_renumbers_theirs_and_its_dependents() {
    let base = json!({"tasks": [{"id": "T-001"}]});
    let ours = json!({"tasks": [{"id": "T-001"}, {"id": "T-002", "name": "ours"}]});
    let theirs = json!({"tasks": [{"id": "T-001"}, {"id": "T-002", "name": "theirs"},
        {"id": "T-003", "dependencies": ["T-002"]}]});
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    let ids: Vec<&str> = merged["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["T-001", "T-002", "T-004", "T-003"]);
    assert_eq!(merged["tasks"][3]["dependencies"], json!(["T-004"]));
    assert_eq!(
        next_free_id("misc", &["misc".into(), "misc-2".into()]),
        "misc-3"
    );
}

const A: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80a1";
const B: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80b2";
const C: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80c3";

fn keyed(tasks: Value) -> Value {
    let mut file = json!({"meta": {"format": 2, "key": "ATM", "next_number": 5}});
    file["tasks"] = tasks;
    file
}

fn numbers(merged: &Value) -> Vec<(String, u64)> {
    merged["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["id"].as_str().unwrap()[34..].to_string(),
                t["number"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn keyed_two_branches_adding_a_task_keep_both_and_the_newer_takes_the_next_number() {
    let base = keyed(json!([{"id": A, "number": 4}]));
    let ours = keyed(json!([{"id": A, "number": 4}, {"id": B, "number": 5}]));
    let theirs = keyed(json!([{"id": A, "number": 4}, {"id": C, "number": 5}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        numbers(&merged),
        [("a1".into(), 4), ("b2".into(), 5), ("c3".into(), 6)]
    );
    assert_eq!(
        merged["tasks"][2]["aliases"],
        json!(["ATM-5"]),
        "its old key still finds it"
    );
    assert_eq!(merged["tasks"][1].get("aliases"), None);
    assert_eq!(merged["meta"]["next_number"], json!(7));
    assert_eq!(
        merged["meta"]["renumbered"],
        json!([{"from": "ATM-5", "to": "ATM-6"}])
    );
}

#[test]
fn keyed_a_clash_moves_the_task_not_on_the_base_branch_else_the_newer_never_a_conflict() {
    let base = keyed(json!([]));
    let ours = keyed(json!([{"id": B, "number": 5}]));
    let theirs = keyed(json!([{"id": C, "number": 5}]));
    let on = |ids: &'static [&'static str]| move |id: &str| ids.contains(&id);
    let (merged, conflicts) = merge_task_files_with(&base, &ours, &theirs, &on(&[C]));
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("b2".into(), 6), ("c3".into(), 5)]);
    assert_eq!(merged["tasks"][0]["aliases"], json!(["ATM-5"]));
    let (merged, _) = merge_task_files_with(&base, &ours, &theirs, &on(&[B]));
    assert_eq!(numbers(&merged), [("b2".into(), 5), ("c3".into(), 6)]);
    for (o, t) in [(&ours, &theirs), (&theirs, &ours)] {
        let (merged, conflicts) = merge_task_files_with(&base, o, t, &on(&[B, C]));
        assert!(conflicts.is_empty(), "{conflicts:?}");
        let mut got = numbers(&merged);
        got.sort();
        assert_eq!(got, [("b2".into(), 5), ("c3".into(), 6)]);
    }
    let ours = keyed(json!([{"id": B, "number": 5, "key_final": true}]));
    let theirs = keyed(json!([{"id": C, "number": 5, "key_final": true}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("b2".into(), 5), ("c3".into(), 6)]);
}

#[test]
fn keyed_tasks_migrated_from_ids_can_t_be_told_apart_by_age_theirs_moves() {
    const M: &str = "0193a5b2-7c1d-8e2f-8a3b-4c5d6e7f80f1";
    const N: &str = "0193a5b2-7c1d-8e2f-8a3b-4c5d6e7f80e2";
    let base = keyed(json!([]));
    let (merged, _) = merge_task_files(
        &base,
        &keyed(json!([{"id": M, "number": 5}])),
        &keyed(json!([{"id": N, "number": 5}])),
    );
    assert_eq!(numbers(&merged), [("f1".into(), 5), ("e2".into(), 6)]);
}

#[test]
fn an_inbox_clash_moves_the_newer_item_with_or_without_the_projects_key() {
    for (meta, old, new) in [
        (
            json!({"collection": "inbox", "format": 2, "key": "ATM"}),
            "ATM-IN-5",
            "ATM-IN-6",
        ),
        (json!({"collection": "inbox"}), "IN-5", "IN-6"),
    ] {
        let inbox = |tasks: Value| json!({"meta": meta, "tasks": tasks});
        let (merged, conflicts) = merge_task_files(
            &inbox(json!([])),
            &inbox(json!([{"id": B, "number": 5}])),
            &inbox(json!([{"id": C, "number": 5}])),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(numbers(&merged), [("b2".into(), 5), ("c3".into(), 6)]);
        assert_eq!(merged["tasks"][1]["aliases"], json!([old]));
        assert_eq!(
            merged["meta"]["renumbered"],
            json!([{"from": old, "to": new}])
        );
        assert_eq!(merged["meta"]["collection"], "inbox");
    }
    let old = |tasks: Value| json!({"meta": {}, "tasks": tasks});
    let (merged, _) = merge_task_files(
        &old(json!([])),
        &old(json!([{"id": B, "number": 5}])),
        &old(json!([{"id": C, "number": 5}])),
    );
    assert_eq!(merged["meta"].get("renumbered"), None);
}

#[test]
fn keyed_several_clashes_in_one_merge_each_take_a_number_of_their_own() {
    const D: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80d4";
    const E: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f80e5";
    let base = keyed(json!([]));
    let ours = keyed(json!([{"id": A, "number": 5}, {"id": B, "number": 6}]));
    let theirs = keyed(json!([{"id": D, "number": 5}, {"id": E, "number": 6}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        numbers(&merged),
        [
            ("a1".into(), 5),
            ("b2".into(), 6),
            ("d4".into(), 7),
            ("e5".into(), 8)
        ]
    );
    assert_eq!(
        merged["meta"]["renumbered"],
        json!([{"from": "ATM-5", "to": "ATM-7"}, {"from": "ATM-6", "to": "ATM-8"}])
    );
    assert_eq!(merged["meta"]["next_number"], json!(9));
}

#[test]
fn keyed_one_uuid_added_on_both_branches_differently_is_a_conflict_not_two_tasks() {
    let base = keyed(json!([]));
    let ours = keyed(json!([{"id": B, "number": 5, "name": "x"}]));
    let theirs = keyed(json!([{"id": B, "number": 5, "name": "y"}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert_eq!(
        conflicts,
        [format!("{B}: added on both branches with different fields")]
    );
    assert_eq!(merged["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(merged["tasks"][0]["name"], json!("x"));
}

#[test]
fn a_branch_from_before_the_migration_merges_into_a_migrated_one_task_by_task() {
    let legacy = |status: &str| {
        json!({"meta": {"id": "3f2a9c1e", "project": "Agentic Task Manager", "next_id": 3},
            "tasks": [{"id": "T-001", "status": "done"}, {"id": "T-002", "status": status, "dependencies": ["T-001"]}]})
    };
    let base = legacy("todo");
    let mut ours = base.clone();
    super::super::migrate::to_keys_format(&mut ours, &mut json!({"tasks": []}), &mut Map::new())
        .unwrap();
    let theirs = legacy("done");
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["format"], json!(2));
    assert_eq!(merged["meta"]["key"], json!("ATM"));
    let tasks = merged["tasks"].as_array().unwrap();
    assert_eq!(
        tasks.len(),
        2,
        "the same two tasks, matched by their worked-out UUIDs"
    );
    assert_eq!(tasks[1]["number"], json!(2));
    assert_eq!(
        tasks[1]["status"],
        json!("done"),
        "theirs' change came through"
    );
    assert_eq!(tasks[1]["dependencies"], json!([tasks[0]["id"]]));
    let (merged, conflicts) = merge_task_files(&base, &theirs, &ours);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["format"], json!(2));
    assert_eq!(merged["tasks"][1]["status"], json!("done"));
}

#[test]
fn a_field_both_sides_changed_takes_the_later_clocks_value_with_no_conflict() {
    for (our_clock, their_clock, kept) in [
        ("2000.0@aa", "1000.0@bb", "b"),
        ("1000.0@aa", "2000.0@bb", "c"),
    ] {
        let base = json!({"tasks": [{"id": "T-1", "description": "a"}]});
        let ours = json!({"tasks": [{"id": "T-1", "description": "b", "clocks": {"description": our_clock}}]});
        let theirs = json!({"tasks": [{"id": "T-1", "description": "c", "clocks": {"description": their_clock}}]});
        let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(merged["tasks"][0]["description"], json!(kept));
    }
}

#[test]
fn a_key_no_task_has_both_sides_changed_differently_is_a_conflict_and_ours_is_kept() {
    let base = json!({"tasks": [{"id": "T-1", "extra": "a"}]});
    let ours = json!({"tasks": [{"id": "T-1", "extra": "b"}]});
    let theirs = json!({"tasks": [{"id": "T-1", "extra": "c"}]});
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert_eq!(conflicts, ["T-1: both branches changed extra"]);
    assert_eq!(merged["tasks"][0]["extra"], json!("b"));
}

fn merge_one(base: Value, ours: Value, theirs: Value) -> (Value, Vec<String>) {
    let file = |mut task: Value| {
        task["id"] = json!("T-1");
        json!({"tasks": [task]})
    };
    let (merged, conflicts) = merge_task_files(&file(base), &file(ours), &file(theirs));
    assert_eq!(merged["tasks"].as_array().unwrap().len(), 1, "{merged}");
    (merged["tasks"][0].clone(), conflicts)
}

#[test]
fn a_field_one_side_removed_and_the_other_left_alone_is_removed() {
    for (ours, theirs) in [
        (json!({}), json!({"description": "a"})),
        (json!({"description": "a"}), json!({})),
    ] {
        let (task, conflicts) = merge_one(json!({"description": "a"}), ours, theirs);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task.get("description"), None);
    }
}

#[test]
fn a_field_one_side_changed_comes_through_from_either_side() {
    let (task, conflicts) = merge_one(
        json!({"name": "a", "description": "a"}),
        json!({"name": "b", "description": "a"}),
        json!({"name": "a", "description": "c"}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        (&task["name"], &task["description"]),
        (&json!("b"), &json!("c"))
    );
}

#[test]
fn progress_changed_on_one_side_only_comes_from_that_side_whatever_the_rank() {
    let (task, conflicts) = merge_one(
        json!({"status": "todo", "name": "a"}),
        json!({"status": "todo", "name": "b"}),
        json!({"status": "in_progress", "agent": "t", "name": "a"}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        (&task["status"], &task["agent"], &task["name"]),
        (&json!("in_progress"), &json!("t"), &json!("b"))
    );
    let (task, _) = merge_one(
        json!({"status": "done", "name": "a"}),
        json!({"status": "todo", "name": "a"}),
        json!({"status": "done", "name": "c"}),
    );
    assert_eq!(
        (&task["status"], &task["name"]),
        (&json!("todo"), &json!("c"))
    );
}

#[test]
fn both_sides_changed_the_status_without_clocks_the_newer_update_wins_however_far_along() {
    for (ours, theirs) in [
        ("in_progress", "done"),
        ("done", "in_progress"),
        ("blocked", "skipped"),
        ("skipped", "in_review"),
    ] {
        let (task, conflicts) = merge_one(
            json!({"status": "todo", "updated_at": "2026-01-01T00:00:00Z"}),
            json!({"status": ours, "updated_at": "2026-01-03T00:00:00Z"}),
            json!({"status": theirs, "updated_at": "2026-01-02T00:00:00Z"}),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task["status"], json!(ours), "{ours} against {theirs}");
    }
}

#[test]
fn of_two_sides_without_clocks_the_newer_update_wins_and_on_a_tie_the_greater_value() {
    for (ours, theirs, winner) in [
        ("2026-01-02T00:00:00Z", "2026-01-03T00:00:00Z", "t"),
        ("2026-01-03T00:00:00Z", "2026-01-02T00:00:00Z", "o"),
        ("2026-01-02T00:00:00Z", "2026-01-02T00:00:00Z", "t"),
    ] {
        let (task, conflicts) = merge_one(
            json!({"status": "todo"}),
            json!({"status": "in_progress", "agent": "o", "updated_at": ours}),
            json!({"status": "blocked", "agent": "t", "updated_at": theirs}),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task["agent"], json!(winner), "{ours} against {theirs}");
    }
}

#[test]
fn the_progress_fields_each_go_by_their_own_clock_one_side_alone_changed_coming_through() {
    let (task, conflicts) = merge_one(
        json!({"status": "todo"}),
        json!({"status": "in_progress", "agent": "o", "started_at": "2026-01-02T00:00:00Z",
            "clocks": {"status": "2000.0@aa", "agent": "2000.0@aa", "started_at": "2000.0@aa"}}),
        json!({"status": "done", "completed_at": "2026-01-01T00:00:00Z",
            "clocks": {"status": "3000.0@bb", "completed_at": "3000.0@bb"}}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        (
            &task["status"],
            &task["agent"],
            &task["started_at"],
            &task["completed_at"]
        ),
        (
            &json!("done"),
            &json!("o"),
            &json!("2026-01-02T00:00:00Z"),
            &json!("2026-01-01T00:00:00Z")
        )
    );
}

#[test]
fn notes_from_both_sides_are_kept_once_each_oldest_first() {
    let note =
        |at: &str, text: &str| json!({"at": format!("2026-01-0{at}T00:00:00Z"), "text": text});
    let (task, conflicts) = merge_one(
        json!({"notes": [note("1", "a")]}),
        json!({"notes": [note("3", "c"), note("1", "a")]}),
        json!({"notes": [note("1", "a"), note("2", "b")]}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(
        task["notes"],
        json!([note("1", "a"), note("2", "b"), note("3", "c")])
    );
}

#[test]
fn past_blocks_reviews_and_attempts_are_kept_one_per_start_oldest_first_whatever_the_clocks() {
    let at = |day: u32| format!("2026-01-0{day}T00:00:00Z");
    for key in ["blocks", "reviews", "attempts"] {
        let (task, conflicts) = merge_one(
            json!({}),
            json!({key: [{"from": at(2), "to": at(3)}], "clocks": {key: "2000.0@aa"}}),
            json!({key: [{"from": at(2), "to": at(4)}, {"from": at(1)}, "not an interval"],
                "clocks": {key: "1000.0@bb"}}),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(
            task[key],
            json!([{"from": at(1)}, {"from": at(2), "to": at(4)}]),
            "{key}"
        );
    }
}

#[test]
fn a_sprint_history_entry_ended_on_either_side_stays_ended() {
    let open = json!({"sprint": "A", "from": "01"});
    let ended = json!({"sprint": "A", "from": "01", "to": "02"});
    let next = json!({"sprint": "B", "from": "02"});
    for (ours, theirs) in [
        (json!([open]), json!([ended, next])),
        (json!([ended, next]), json!([open])),
    ] {
        let (task, conflicts) = merge_one(
            json!({"sprint_history": [open]}),
            json!({"sprint_history": ours}),
            json!({"sprint_history": theirs}),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task["sprint_history"], json!([ended, next]));
    }
}

#[test]
fn related_tasks_merge_as_a_union_a_side_alone_changing_the_task_coming_through() {
    for (base, ours, theirs, merged) in [
        (
            json!([]),
            json!(["a"]),
            json!(["b"]),
            Some(json!(["a", "b"])),
        ),
        (
            json!(["a", "b"]),
            json!(["a"]),
            json!(["a", "b", "c"]),
            Some(json!(["a", "b", "c"])),
        ),
        (
            json!(["a"]),
            json!(["b", "a"]),
            json!(["a", "b"]),
            Some(json!(["a", "b"])),
        ),
        (json!(["a"]), json!([]), json!(["a"]), Some(json!([]))),
        (json!(["a"]), json!(["a"]), json!([]), Some(json!([]))),
    ] {
        let (task, conflicts) = merge_one(
            json!({"related": base}),
            json!({"related": ours}),
            json!({"related": theirs}),
        );
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task.get("related"), merged.as_ref(), "{ours} with {theirs}");
    }
}

#[test]
fn a_phase_both_sides_changed_gives_way_to_a_sprint_on_either_side_else_goes_by_the_rule() {
    for (ours, theirs) in [
        (json!({"phase": 2, "sprint": "S"}), json!({"phase": 3})),
        (json!({"phase": 2}), json!({"phase": 3, "sprint": "S"})),
    ] {
        let (task, conflicts) = merge_one(json!({"phase": 1}), ours, theirs);
        assert!(conflicts.is_empty(), "{conflicts:?}");
        assert_eq!(task.get("phase"), None);
        assert_eq!(task["sprint"], json!("S"));
    }
    let (task, conflicts) = merge_one(
        json!({"phase": 1}),
        json!({"phase": 2}),
        json!({"phase": 3}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(task["phase"], json!(3));
}

#[test]
fn a_task_missing_on_one_side_should_be_kept_unless_it_holds_no_clocks_and_the_other_left_it_as_it_was()
 {
    let task = |name: &str| json!([{"id": "T-1", "name": name}]);
    let clocked =
        |name: &str| json!([{"id": "T-1", "name": name, "clocks": {"name": "1000.0@aa"}}]);
    for (base, ours, theirs, merged) in [
        (task("a"), task("b"), json!([]), task("b")),
        (task("a"), task("a"), json!([]), json!([])),
        (task("a"), json!([]), task("b"), task("b")),
        (task("a"), json!([]), task("a"), json!([])),
        (clocked("a"), clocked("a"), json!([]), clocked("a")),
        (clocked("a"), json!([]), clocked("a"), clocked("a")),
    ] {
        let (result, found) = merge_task_files(
            &json!({"tasks": base}),
            &json!({"tasks": ours}),
            &json!({"tasks": theirs}),
        );
        assert!(found.is_empty(), "{ours} with {theirs}: {found:?}");
        assert_eq!(result["tasks"], merged, "{ours} with {theirs}");
    }
}

#[test]
fn a_task_with_clocks_in_meta_deleted_should_be_deleted_when_its_deletion_is_later_than_its_changes()
 {
    let tombstone = json!({"id": "T-1", "key": "T-1", "at": "2026-05-01T12:00:00Z", "by": "me"});
    let changed_at =
        |at: &str| json!({"tasks": [{"id": "T-1", "name": "a", "clocks": {"name": at}}]});
    let deleted_by_an_older_atm = json!({"meta": {"deleted": [tombstone]}, "tasks": []});
    let before = "1777600000000.0@bb";
    let after = "1777700000000.0@bb";
    let (merged, conflicts) = merge_task_files(
        &changed_at(before),
        &changed_at(before),
        &deleted_by_an_older_atm,
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0]["deleted"], json!("1777636800000.0@"));
    let (merged, conflicts) = merge_task_files(
        &changed_at(before),
        &changed_at(after),
        &deleted_by_an_older_atm,
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0].get("deleted"), None, "changed since");
}

#[test]
fn a_task_deleted_on_one_side_should_stay_deleted_unless_the_other_changed_it_later() {
    let base = json!({"tasks": [{"id": "T-1", "name": "a", "clocks": {"name": "1000.0@aa"}}]});
    let deleted = json!({"tasks": [{"id": "T-1", "name": "a", "clocks": {"name": "1000.0@aa"},
        "deleted": "2000.0@aa"}]});
    let changed = |at: &str| json!({"tasks": [{"id": "T-1", "name": "b", "clocks": {"name": at}}]});
    let (merged, conflicts) = merge_task_files(&base, &deleted, &changed("1500.0@bb"));
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0]["deleted"], json!("2000.0@aa"));
    let (merged, conflicts) = merge_task_files(&base, &changed("3000.0@bb"), &deleted);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"][0].get("deleted"), None);
    assert_eq!(merged["tasks"][0]["name"], json!("b"));
}

#[test]
fn keyed_a_task_deleted_with_a_tombstone_stays_deleted_whatever_the_other_branch_did() {
    let tombstone = json!({"id": B, "key": "ATM-5", "at": "2026-12-02T00:00:00Z", "by": "me"});
    let with = |tasks: Value, deleted: Value| {
        let mut file = keyed(tasks);
        file["meta"]["deleted"] = deleted;
        file
    };
    let base = keyed(json!([{"id": A, "number": 4}, {"id": B, "number": 5, "name": "b"}]));
    let ours = with(json!([{"id": A, "number": 4}]), json!([tombstone.clone()]));
    let theirs = keyed(json!([{"id": A, "number": 4}, {"id": B, "number": 5, "name": "changed"}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("a1".into(), 4)]);
    assert_eq!(merged["meta"]["deleted"], json!([tombstone.clone()]));
    let (merged, conflicts) = merge_task_files(&base, &theirs, &ours);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("a1".into(), 4)]);
    let (merged, conflicts) = merge_task_files(&base, &ours, &ours);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["deleted"], json!([tombstone]));
}

#[test]
fn keyed_a_task_given_a_deleted_tasks_number_takes_a_free_one() {
    let tombstone = json!({"id": B, "key": "ATM-5", "at": "2026-12-02T00:00:00Z", "by": "me"});
    let base = keyed(json!([{"id": A, "number": 4}]));
    let mut ours = keyed(json!([{"id": A, "number": 4}]));
    ours["meta"]["deleted"] = json!([tombstone]);
    ours["meta"]["next_number"] = json!(6);
    let theirs = keyed(json!([{"id": A, "number": 4}, {"id": C, "number": 5}]));
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("a1".into(), 4), ("c3".into(), 6)]);
    assert_eq!(merged["tasks"][1]["aliases"], json!(["ATM-5"]));
    assert_eq!(merged["meta"]["next_number"], json!(7));
    assert_eq!(
        merged["meta"]["renumbered"],
        json!([{"from": "ATM-5", "to": "ATM-6"}])
    );
}

#[test]
fn a_side_with_a_task_or_item_twice_or_a_task_without_a_number_merges() {
    let twice = json!({"tasks": [{"id": "T-1", "v": 1}, {"id": "T-1", "v": 2}], "meta": {"sprints": [{"id": "s", "n": 1}, {"id": "S", "n": 2}]}});
    let (merged, conflicts) = merge_task_files(&twice, &twice, &twice);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["sprints"], json!([{"id": "S", "n": 2}]));
    let tombstone = json!({"id": B, "key": "ATM-5", "at": "2026-12-02T00:00:00Z", "by": "me"});
    let mut ours = keyed(json!([{"id": A}]));
    ours["meta"]["deleted"] = json!([tombstone]);
    let (merged, conflicts) = merge_task_files(&keyed(json!([])), &ours, &keyed(json!([])));
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"], json!([{"id": A}]));
}

#[test]
fn the_same_task_added_on_both_sides_is_kept_once() {
    let added = json!({"tasks": [{"id": "T-2", "name": "n"}]});
    let (merged, conflicts) = merge_task_files(&json!({"tasks": []}), &added, &added);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["tasks"], added["tasks"]);
}

#[test]
fn a_clashing_id_takes_the_next_number_of_its_pattern_or_a_suffix() {
    let used = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    for (id, taken, next) in [
        ("T-009", used(&["T-009", "T-010"]), "T-011"),
        ("T-9", used(&["T-9"]), "T-10"),
        ("T-001", used(&["T-001", "X-500", "T-01a", "T-"]), "T-002"),
        ("misc", used(&["misc"]), "misc-2"),
        ("misc", used(&["misc", "misc-2", "misc-3"]), "misc-4"),
    ] {
        assert_eq!(next_free_id(id, &taken), next, "{id} among {taken:?}");
    }
}

#[test]
fn meta_values_merge_three_ways_and_one_both_changed_keeps_ours_and_is_reported() {
    let workflow = |base: &str| json!({"type": "pull-request", "base": base});
    let (merged, conflicts) = merge_task_files(
        &json!({"meta": {"project": "p", "a": 1, "gone": 1, "both": 1, "workflow": workflow("main")}, "tasks": []}),
        &json!({"meta": {"project": "q", "a": 1, "gone": 1, "both": 2, "workflow": workflow("dev")}, "tasks": []}),
        &json!({"meta": {"project": "p", "a": 2, "new": 3, "both": 3, "workflow": workflow("next")}, "tasks": []}),
    );
    assert_eq!(conflicts, ["meta: both branches changed both, workflow"]);
    assert_eq!(
        merged["meta"],
        json!({"project": "q", "a": 2, "both": 2, "workflow": workflow("dev"), "new": 3})
    );
    let (_, quiet) = merge_task_files(
        &json!({"meta": {"workflow": workflow("main")}, "tasks": []}),
        &json!({"meta": {"workflow": workflow("dev")}, "tasks": []}),
        &json!({"meta": {"workflow": workflow("main")}, "tasks": []}),
    );
    assert!(quiet.is_empty(), "{quiet:?}");
}

#[test]
fn a_document_level_key_other_than_tasks_and_meta_is_ours_else_theirs() {
    let (merged, _) = merge_task_files(
        &json!({"tasks": []}),
        &json!({"version": 1, "tasks": []}),
        &json!({"version": 2, "extra": "x", "tasks": []}),
    );
    assert_eq!(merged, json!({"version": 1, "tasks": [], "extra": "x"}));
}

#[test]
fn meta_list_items_merge_item_by_item_with_each_conflict_in_words() {
    let c = |name: &str| json!({"id": "c", "name": name});
    for (base, ours, theirs, items, conflicts) in [
        (
            json!([]),
            json!([c("x")]),
            json!([c("y")]),
            json!([c("x")]),
            vec!["meta.components: 'c' was added on both branches, differently"],
        ),
        (
            json!([]),
            json!([c("x")]),
            json!([c("x")]),
            json!([c("x")]),
            vec![],
        ),
        (
            json!([]),
            json!([]),
            json!([c("x")]),
            json!([c("x")]),
            vec![],
        ),
        (
            json!([c("x")]),
            json!([c("y")]),
            json!([]),
            json!([c("y")]),
            vec!["meta.components: 'c' changed on this branch, deleted on the other"],
        ),
        (
            json!([c("x")]),
            json!([c("x")]),
            json!([]),
            json!([]),
            vec![],
        ),
        (
            json!([c("x")]),
            json!([]),
            json!([c("y")]),
            json!([c("y")]),
            vec!["meta.components: 'c' deleted on this branch, changed on the other"],
        ),
        (
            json!([c("x")]),
            json!([]),
            json!([c("x")]),
            json!([]),
            vec![],
        ),
        (
            json!([c("x")]),
            json!([c("y")]),
            json!([c("z")]),
            json!([c("y")]),
            vec!["meta.components: both branches changed 'c' (name)"],
        ),
    ] {
        let doc = |items: &Value| json!({"meta": {"components": items}, "tasks": []});
        let (merged, found) = merge_task_files(&doc(&base), &doc(&ours), &doc(&theirs));
        assert_eq!(found, conflicts, "{ours} with {theirs}");
        assert_eq!(merged["meta"]["components"], items, "{ours} with {theirs}");
    }
}

#[test]
fn sprint_ids_that_differ_only_in_case_are_one_sprint() {
    let doc = |id: &str, goal: &str| json!({"meta": {"sprints": [{"id": id, "goal": goal}]}, "tasks": []});
    let (merged, conflicts) = merge_task_files(&doc("S", "g"), &doc("S", "h"), &doc("s", "g"));
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["sprints"], json!([{"id": "s", "goal": "h"}]));
}

#[test]
fn of_an_item_whose_state_both_sides_moved_the_one_further_along_wins_the_fields_both_changed() {
    let doc = |name: &str, state: &str, notes: &str| {
        let mut meta = json!({});
        meta[name] = json!([{"id": "R", "state": state, "notes": notes}]);
        json!({"meta": meta, "tasks": []})
    };
    for (name, base, ours, theirs, winner) in [
        (
            "releases",
            "planned",
            "released",
            "archived",
            ("archived", "t"),
        ),
        (
            "releases",
            "planned",
            "archived",
            "released",
            ("archived", "o"),
        ),
        ("sprints", "planned", "closed", "active", ("closed", "o")),
        ("sprints", "planned", "active", "closed", ("closed", "t")),
    ] {
        let (merged, conflicts) = merge_task_files(
            &doc(name, base, "b"),
            &doc(name, ours, "o"),
            &doc(name, theirs, "t"),
        );
        assert!(
            conflicts.is_empty(),
            "{name} {ours} {theirs}: {conflicts:?}"
        );
        let item = &merged["meta"][name][0];
        assert_eq!(
            (
                item["state"].as_str().unwrap(),
                item["notes"].as_str().unwrap()
            ),
            winner,
            "{name} {ours} {theirs}"
        );
    }
}

#[test]
fn of_an_item_whose_state_is_equally_far_along_a_field_both_changed_is_a_conflict() {
    let doc = |state: &str, goal: &str| json!({"meta": {"sprints": [{"id": "S", "state": state, "goal": goal}]}, "tasks": []});
    let (merged, conflicts) = merge_task_files(
        &doc("planned", "a"),
        &doc("active", "b"),
        &doc("active", "c"),
    );
    assert_eq!(
        conflicts,
        ["meta.sprints: both branches changed 'S' (goal)"]
    );
    assert_eq!(merged["meta"]["sprints"][0]["goal"], json!("b"));
    let doc =
        |state: &str| json!({"meta": {"components": [{"id": "c", "state": state}]}, "tasks": []});
    let (_, conflicts) = merge_task_files(&doc("a"), &doc("b"), &doc("c"));
    assert_eq!(
        conflicts,
        ["meta.components: both branches changed 'c' (state)"]
    );
}

#[test]
fn a_project_migrated_to_sprints_on_either_side_has_no_phases_left() {
    let phases = json!([{"id": "p1"}]);
    let (merged, conflicts) = merge_task_files(
        &json!({"meta": {"phases": phases}, "tasks": []}),
        &json!({"meta": {"phases": phases}, "tasks": []}),
        &json!({"meta": {"phases": phases, "sprints": [{"id": "S"}]}, "tasks": []}),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"], json!({"sprints": [{"id": "S"}]}));
}

#[test]
fn keyed_a_renumbered_task_goes_above_either_sides_next_number_and_keeps_its_aliases() {
    let base = keyed(json!([]));
    let ours = keyed(json!([{"id": B, "number": 5}]));
    let mut theirs = keyed(json!([{"id": C, "number": 5, "aliases": ["OLD-1"]}]));
    theirs["meta"]["next_number"] = json!(9);
    let (merged, conflicts) = merge_task_files(&base, &ours, &theirs);
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(numbers(&merged), [("b2".into(), 5), ("c3".into(), 9)]);
    assert_eq!(merged["tasks"][1]["aliases"], json!(["OLD-1", "ATM-5"]));
    assert_eq!(merged["meta"]["next_number"], json!(10));
}

#[test]
fn keyed_the_next_number_is_never_below_the_highest_number_plus_one() {
    let file = |next: u64| {
        let mut file = keyed(json!([{"id": A, "number": 7}]));
        file["meta"]["next_number"] = json!(next);
        file
    };
    for (stored, next) in [(1, 8), (8, 8), (12, 12)] {
        let (merged, _) = merge_task_files(&file(stored), &file(stored), &file(stored));
        assert_eq!(
            merged["meta"]["next_number"],
            json!(next),
            "stored {stored}"
        );
    }
}

#[test]
fn a_sprint_closed_on_one_branch_stays_closed() {
    let meta = |state: &str, goal: &str| json!({"meta": {"sprints": [{"id": "S", "state": state, "goal": goal}]}, "tasks": []});
    let (merged, conflicts) = merge_task_files(
        &meta("active", "g"),
        &meta("closed", "g"),
        &meta("planned", "h"),
    );
    assert!(conflicts.is_empty(), "{conflicts:?}");
    assert_eq!(merged["meta"]["sprints"][0]["state"], json!("closed"));
}
