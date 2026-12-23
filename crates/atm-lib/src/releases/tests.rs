use atm_common::{PullRequestRef, TaskId, TypeId};
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

/// A release's fields, none changed.
fn kept() -> ReleaseEdit {
    ReleaseEdit::default()
}

fn date(text: &str) -> Date {
    Date::parse(text).unwrap()
}

fn id(text: &str) -> ReleaseId {
    ReleaseId::parse(text).unwrap()
}

fn list(tasks: Value) -> Vec<Task> {
    match tasks {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    }
}

fn project(tasks: Value, meta: Value) -> Project {
    project_with_archive(tasks, json!([]), meta)
}

fn project_with_archive(tasks: Value, archive: Value, meta: Value) -> Project {
    let store = MemoryStore::new(
        list(tasks),
        list(archive),
        &serde_json::from_value(meta).expect("settings"),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn document(p: &Project) -> Value {
    serde_json::to_value(p.store().record().unwrap()).unwrap()
}

/// The refusal's message, with the store left as it was.
fn refused<T: std::fmt::Debug>(
    p: &mut Project,
    change: impl FnOnce(&mut Project) -> Result<T>,
) -> String {
    let before = document(p);
    let error = change(p).unwrap_err();
    assert_eq!(document(p), before, "a refusal changes nothing");
    assert_eq!(error.code(), 2, "{error}");
    error.to_string()
}

#[test]
fn a_release_already_there_is_refused() {
    let mut p = project(json!([]), json!({"releases": [{"id": "1.0"}]}));
    assert_eq!(
        refused(&mut p, |p| add_release(p, &id("1.0"), &kept(), &[], None)),
        "there is already a release '1.0'"
    );
}

#[test]
fn a_new_release_checks_its_pr_numbers_and_takes_its_target() {
    let mut p = project(json!([]), json!({}));
    for n in [0, -3] {
        assert_eq!(
            refused(&mut p, |p| add_release(p, &id("1.0"), &kept(), &[n], None)),
            "--pr needs a pull request number"
        );
    }
    let target = ReleaseEdit {
        target: FieldChange::Set(date("2026-12-01")),
        ..kept()
    };
    let added = add_release(
        &mut p,
        &id("1.0"),
        &target,
        &[],
        atm_common::Instant::parse("2026-10-24T18:00:00Z"),
    )
    .unwrap();
    assert_eq!(
        json!(added.release),
        json!({"id": "1.0", "state": "released", "target": "2026-12-01", "released_at": "2026-10-24T18:00:00Z"})
    );
    assert_eq!(added.tasks.len(), 0);
}

#[test]
fn a_release_from_pull_requests_takes_their_tasks_in_both_files() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "done", "pr": {"number": 7, "url": "https://x/7"}},
            {"id": "T-2", "status": "done", "pr": {"number": 8}},
            {"id": "T-3", "status": "done", "pr": {"number": 9}}
        ]),
        json!([{"id": "T-0", "status": "done", "pr": {"number": 7}}]),
        json!({}),
    );
    assert_eq!(
        refused(&mut p, |p| add_release(
            p,
            &id("1.0"),
            &kept(),
            &[7, 5],
            None
        )),
        "no task is in pull request #5"
    );
    let added = add_release(&mut p, &id("1.0"), &kept(), &[7, 8], None).unwrap();
    assert_eq!(added.tasks, ["T-1", "T-0", "T-2"]);
    // the PR recorded is the last one with an address
    assert_eq!(
        added.release.pull_request(),
        Some(&PullRequestRef::new(7, Some("https://x/7")))
    );
    let doc = document(&p);
    assert_eq!(doc["tasks"][1]["release"], json!("1.0"));
    assert!(doc["tasks"][2].get("release").is_none());
    assert_eq!(
        p.store().list_archived().unwrap()[0]
            .release()
            .map(ReleaseId::as_str),
        Some("1.0")
    );
}

#[test]
fn the_release_list_counts_each_tasks_effective_release_by_kind_and_stage() {
    let p = project_with_archive(
        json!([
            {"id": "T-1", "status": "done", "release": "1.0"},
            {"id": "T-2", "status": "done", "release": "1.0", "pr": {"number": 1}},
            {"id": "T-3", "status": "done", "release": "1.0", "pr": {"number": 1}, "merged_at": "2026-05-01T08:00:00Z"},
            {"id": "T-4", "status": "todo", "sprint": "S"},
            {"id": "T-5", "status": "todo", "sprint": "S", "release": "2.0"},
            {"id": "T-6", "status": "done", "release": "1.0", "merged_at": "2026-05-01T08:00:00Z"}
        ]),
        json!([{"id": "T-0", "status": "done", "release": "1.0"}]),
        json!({
            "releases": [{"id": "1.0"}, {"id": "2.0"}, {"id": "0.9", "state": "archived"}],
            "sprints": [{"id": "S", "release": "1.0"}]
        }),
    );
    let (listed, any) = list_releases(&p, false).unwrap();
    assert!(any);
    assert_eq!(listed.len(), 2, "the archived release is hidden");
    let one = &listed[0];
    assert_eq!(one.tasks, 6);
    assert_eq!(
        (one.by_kind.of(Kind::Todo), one.by_kind.of(Kind::Done)),
        (1, 5)
    );
    // Merged once pushed or its PR merged, as the task views and the dashboard say it (ATM-667, audit L11): a
    // merged_at without a PR is a direct push's
    assert_eq!(
        one.by_stage,
        StageCounts {
            done: 2,
            in_pr: 1,
            merged: 2
        }
    );
    // Served as the release with its counts beside its fields; a stage no task is at is left out
    assert_eq!(
        serde_json::to_value(&listed[1]).unwrap(),
        json!({"id": "2.0", "state": "planned", "tasks": 1, "by_kind": {"todo": 1}, "by_stage": {}})
    );
    assert_eq!(list_releases(&p, true).unwrap().0.len(), 3);
    let none = project(json!([]), json!({}));
    assert_eq!(list_releases(&none, true).unwrap(), (Vec::new(), false));
}

/// A release is served as its entry, its state said after its fields only where the entry has none
#[test]
fn a_release_is_served_as_its_entry_with_its_state_said_once() {
    let served = |entry: &str| {
        let release = serde_json::from_str(entry).unwrap();
        serde_json::to_string(&ReleaseDetails::of(release)).unwrap()
    };
    for (entry, text) in [
        (
            r#"{"id":"1.0","name":"One"}"#,
            r#"{"id":"1.0","name":"One","state":"planned"}"#,
        ),
        (
            r#"{"state":"archived","id":"1.0"}"#,
            r#"{"id":"1.0","state":"archived"}"#,
        ),
        (
            r#"{"id":"1.0","state":"gone"}"#,
            r#"{"id":"1.0","state":"planned"}"#,
        ),
    ] {
        assert_eq!(served(entry), text, "{entry}");
    }
}

#[test]
fn editing_a_release_leaves_what_isnt_given_and_refuses_an_unknown_one() {
    let mut p = project(
        json!([]),
        json!({"releases": [{"id": "1.0", "name": "One"}]}),
    );
    let named = |name: &str| ReleaseEdit {
        name: FieldChange::Set(name.into()),
        ..kept()
    };
    let (release, changed) = edit_release(&mut p, &id("1.0"), &named("One")).unwrap();
    assert_eq!(changed.len(), 0);
    assert_eq!(
        json!(ReleaseDetails::of(release)),
        json!({"id": "1.0", "name": "One", "state": "planned"}),
        "served with its state said"
    );
    assert_eq!(
        serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"]["releases"],
        json!([{"id": "1.0", "name": "One"}]),
        "the file is left as it was"
    );
    assert_eq!(
        refused(&mut p, |p| edit_release(p, &id("2.0"), &named("x"))),
        "no release '2.0'; the releases: 1.0"
    );
    let edit = ReleaseEdit {
        name: FieldChange::Remove,
        target: FieldChange::Set(date("2026-12-01")),
    };
    let (release, changed) = edit_release(&mut p, &id("1.0"), &edit).unwrap();
    assert_eq!(changed, ["name", "target"]);
    assert_eq!(
        json!(ReleaseDetails::of(release)),
        json!({"id": "1.0", "target": "2026-12-01", "state": "planned"})
    );
    let mut empty = project(json!([]), json!({}));
    assert_eq!(
        refused(&mut empty, |p| edit_release(p, &id("1.0"), &kept())),
        "no release '1.0'; the releases: none yet: atm release add <R>"
    );
}

#[test]
fn renaming_a_release_renames_it_on_its_tasks_and_sprints() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo", "release": "1.0", "updated_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "status": "todo", "release": "2.0"},
            {"id": "T-3", "status": "todo", "sprint": "S"}
        ]),
        json!([{"id": "T-0", "status": "done", "release": "1.0"}]),
        json!({
            "releases": [{"id": "1.0", "name": "One", "state": "released"}, {"id": "2.0"}],
            "sprints": [{"id": "S", "release": "1.0"}]
        }),
    );
    let renamed = rename_release(&mut p, &id("1.0"), &id("1.1")).unwrap();
    assert_eq!(
        renamed,
        RenamedRelease {
            from: id("1.0"),
            to: id("1.1"),
            tasks: 1,
            archived: 1,
            sprints: 1
        }
    );
    let doc = document(&p);
    assert_eq!(
        doc["meta"]["releases"][0],
        json!({"id": "1.1", "name": "One", "state": "released"})
    );
    assert_eq!(doc["tasks"][0]["release"], json!("1.1"));
    assert_eq!(doc["tasks"][0]["updated_at"], json!("2020-01-01T00:00:00Z"));
    assert_eq!(doc["meta"]["sprints"][0]["release"], json!("1.1"));
    assert_eq!(
        p.store().list_archived().unwrap()[0]
            .release()
            .map(ReleaseId::as_str),
        Some("1.1")
    );
}

#[test]
fn a_release_is_renamed_only_to_a_free_id() {
    let mut p = project(
        json!([]),
        json!({"releases": [{"id": "1.0"}, {"id": "2.0"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| rename_release(p, &id("1.0"), &id("1.0"))),
        "the release is already '1.0'"
    );
    assert_eq!(
        refused(&mut p, |p| rename_release(p, &id("1.0"), &id("2.0"))),
        "there is already a release '2.0'"
    );
    assert_eq!(
        refused(&mut p, |p| rename_release(p, &id("3.0"), &id("4.0"))),
        "no release '3.0'; the releases: 1.0, 2.0"
    );
}

#[test]
fn marking_a_release_counts_its_sprints_and_archived_tasks_and_dates_it_now_without_a_date() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo", "sprint": "S"},
            {"id": "T-2", "status": "in_progress", "release": "1.0"}
        ]),
        json!([{"id": "T-0", "status": "done", "release": "1.0"}]),
        json!({"releases": [{"id": "1.0"}], "sprints": [{"id": "S", "release": "1.0"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| mark_release(
            p,
            &id("1.0"),
            &Mark::Released(None),
            false
        )),
        "T-1, T-2 are still open in the release '1.0': finish them, move them to another release, or mark it with --force"
    );
    let marked = mark_release(&mut p, &id("1.0"), &Mark::Released(None), true).unwrap();
    assert_eq!(marked.unmerged, ["T-0"]);
    // Released now, by the project's clock
    assert_eq!(marked.release.released_at(), Some(p.now()));
}

#[test]
fn an_archived_release_isnt_archived_again_and_an_unknown_one_is_refused() {
    let mut p = project(json!([]), json!({"releases": [{"id": "1.0"}]}));
    assert_eq!(
        json!(archive_release(&mut p, &id("1.0")).unwrap()),
        json!({"id": "1.0", "state": "archived"})
    );
    assert_eq!(
        refused(&mut p, |p| archive_release(p, &id("1.0"))),
        "the release '1.0' is already archived"
    );
    assert_eq!(
        refused(&mut p, |p| archive_release(p, &id("2.0"))),
        "no release '2.0'; the releases: 1.0"
    );
}

#[test]
fn release_notes_group_the_done_tasks_by_type_in_the_projects_order() {
    let p = project_with_archive(
        json!([
            {"id": "T-1", "status": "done", "type": "bugfix", "name": "Fix", "release": "1.0",
             "notes": [{"kind": "outcome", "text": "first"}, {"kind": "note", "text": "n"},
                       {"kind": "outcome", "text": "last"}]},
            {"id": "T-2", "status": "done", "type": "feature", "name": "Feat", "sprint": "S"},
            {"id": "T-3", "status": "done", "type": "odd", "name": "Odd", "release": "1.0"},
            {"id": "T-4", "status": "blocked", "name": "Wait", "release": "1.0"},
            {"id": "T-5", "status": "skipped", "release": "1.0"},
            {"id": "T-6", "status": "done", "type": "feature", "release": "2.0"}
        ]),
        json!([{"id": "T-0", "status": "done", "type": "feature", "name": "Old", "release": "1.0"}]),
        json!({
            "releases": [{"id": "1.0"}, {"id": "2.0"}],
            "sprints": [{"id": "S", "release": "1.0"}]
        }),
    );
    let notes = release_notes(&p, &id("1.0")).unwrap();
    assert_eq!(notes.release.release().id(), "1.0");
    let groups: Vec<(Option<&str>, Vec<Option<&str>>)> = notes
        .draft
        .groups
        .iter()
        .map(|g| {
            (
                g.task_type.as_ref().map(TypeId::as_str),
                g.tasks
                    .iter()
                    .map(|t| t.id.as_ref().map(TaskId::as_str))
                    .collect(),
            )
        })
        .collect();
    let vocab = p.store().vocabulary().unwrap();
    let place = |ty: &str| vocab.types.iter().position(|t| t.id == ty).unwrap();
    assert!(
        place("feature") < place("bugfix"),
        "the fixture assumes the default order"
    );
    assert_eq!(
        groups,
        [
            (Some("feature"), vec![Some("T-2"), Some("T-0")]),
            (Some("bugfix"), vec![Some("T-1")]),
            // a type the project doesn't list comes last, under its own name
            (Some("odd"), vec![Some("T-3")]),
        ]
    );
    let groups = &notes.draft.groups;
    // the last outcome note; none without one
    assert_eq!(groups[1].tasks[0].outcome.as_deref(), Some("last"));
    assert_eq!(groups[0].tasks[0].outcome, None);
    assert_eq!(groups[2].label.as_deref(), Some("odd"));
    // Served as the release, its groups and its open tasks; a task without a key has none
    let served = serde_json::to_value(&notes).unwrap();
    assert_eq!(
        served["release"],
        json!({"id": "1.0", "state": "planned"}),
        "its state said where its entry has none"
    );
    assert_eq!(
        served["groups"][1],
        json!({"type": "bugfix", "label": groups[1].label, "tasks": [{"id": "T-1", "name": "Fix", "outcome": "last"}]})
    );
    assert_eq!(
        served["open"],
        json!([{"id": "T-4", "name": "Wait", "status": "blocked"}])
    );
}

#[test]
fn a_release_takes_the_tasks_of_its_pull_requests() {
    let mut p = project(
        json!([
            {"id": "T-1", "status": "done", "type": "feature", "pr": {"number": 7, "url": "https://x/7"}},
            {"id": "T-2", "status": "todo", "type": "bugfix"}
        ]),
        json!({}),
    );
    assert!(add_release(&mut p, &id("1.0"), &kept(), &[9], None).is_err());
    let one = ReleaseEdit {
        name: FieldChange::Set("One".into()),
        ..kept()
    };
    let added = add_release(&mut p, &id("1.0"), &one, &[7], None).unwrap();
    assert_eq!(added.tasks, ["T-1"]);
    assert_eq!(
        added.release.pull_request(),
        Some(&PullRequestRef::new(7, Some("https://x/7")))
    );
    assert!(add_release(&mut p, &id("1.0"), &kept(), &[], None).is_err());
    let (listed, any) = list_releases(&p, false).unwrap();
    assert!(any);
    assert_eq!(
        listed[0].by_stage,
        StageCounts {
            in_pr: 1,
            ..StageCounts::default()
        }
    );
    let edit = ReleaseEdit {
        name: FieldChange::Remove,
        target: FieldChange::Set(date("2026-12-01")),
    };
    let (edited, changed) = edit_release(&mut p, &id("1.0"), &edit).unwrap();
    assert_eq!(changed, ["name", "target"]);
    assert_eq!(edited.name(), None);
    let notes = release_notes(&p, &id("1.0")).unwrap();
    assert_eq!(
        notes.draft.groups[0].task_type.as_ref().map(TypeId::as_str),
        Some("feature")
    );
    archive_release(&mut p, &id("1.0")).unwrap();
    assert!(archive_release(&mut p, &id("1.0")).is_err());
    assert_eq!(list_releases(&p, false).unwrap().0.len(), 0);
    assert_eq!(
        release_notes(&p, &id("2.0")).unwrap_err().to_string(),
        "no release '2.0'; the releases: 1.0"
    );
}

/// T-527: a release marked by hand. Open tasks refuse it unless forced, done but unmerged ones are only named, a
/// skipped one counts as neither; planned again drops its date
#[test]
fn a_release_is_marked_released_by_hand_and_open_tasks_refuse_it() {
    let mut p = project(
        json!([
            {"id": "T-1", "status": "done", "release": "1.0", "pr": {"number": 7}, "merged_at": "2026-11-13T03:00:00Z"},
            {"id": "T-2", "status": "done", "release": "1.0"},
            {"id": "T-3", "status": "skipped", "release": "1.0"},
            {"id": "T-4", "status": "blocked", "release": "1.0"}
        ]),
        json!({"releases": [{"id": "1.0"}]}),
    );
    let on = Mark::Released(Some(date("2026-11-13")));
    let refused = mark_release(&mut p, &id("1.0"), &on, false).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("T-4 is still open in the release '1.0'"),
        "{refused}"
    );
    let no_such_day = Mark::Released(Some(date("2026-02-30")));
    assert!(mark_release(&mut p, &id("1.0"), &no_such_day, true).is_err());
    let marked = mark_release(&mut p, &id("1.0"), &on, true).unwrap();
    assert_eq!(marked.open, ["T-4"]);
    assert_eq!(marked.unmerged, ["T-2"]);
    assert_eq!(marked.release.state(), ReleaseState::Released);
    assert_eq!(
        marked.release.released_at(),
        atm_common::Instant::parse("2026-11-13T00:00:00Z")
    );
    let planned = mark_release(&mut p, &id("1.0"), &Mark::Planned, false).unwrap();
    assert_eq!(
        json!(planned.release),
        json!({"id": "1.0", "state": "planned"})
    );
    assert!(mark_release(&mut p, &id("2.0"), &Mark::Planned, false).is_err());
}

/// ATM-720: the releases as atm serves them with the tasks, so the dashboard counts nothing itself
#[test]
fn each_release_with_its_sprints_counts_by_stage_and_notes() {
    let p = project_with_archive(
        json!([
            // Its own release, merged
            {"id": "T-1", "key": "ATM-1", "name": "a", "type": "feature", "status": "done", "release": "1.0",
             "pr": {"number": 7}, "merged_at": "2026-11-13T03:00:00Z"},
            // Its sprint's release, in a PR
            {"id": "T-2", "name": "b", "type": "bugfix", "status": "done", "sprint": "S", "pr": {"number": 8}},
            // Skipped: not counted, not in the notes
            {"id": "T-3", "name": "c", "type": "feature", "status": "skipped", "release": "1.0"},
            // Open: in the notes' open list
            {"id": "T-4", "key": "ATM-4", "name": "d", "type": "feature", "status": "todo", "sprint": "S"},
            // Another release's
            {"id": "T-5", "name": "e", "type": "feature", "status": "done", "release": "2.0"}
        ]),
        // The archive counts too
        json!([{"id": "T-0", "name": "z", "type": "feature", "status": "done", "release": "1.0"}]),
        json!({
            "releases": [{"id": "1.0", "name": "First"}, {"id": "2.0", "state": "archived"}],
            "sprints": [{"id": "S", "release": "1.0"}, {"id": "Other"}]
        }),
    );
    let views = release_views(&p).unwrap();
    let figures: Vec<_> = views
        .iter()
        .map(|r| {
            (
                r.release.release().id().as_str(),
                r.release.release().state(),
                r.sprints
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>(),
                r.total,
                r.done,
                r.in_pr,
                r.merged,
            )
        })
        .collect();
    assert_eq!(
        figures,
        [
            (
                "1.0",
                ReleaseState::Planned,
                vec!["S".to_string()],
                4,
                3,
                1,
                1
            ),
            // Archived releases come too: the dashboard decides whether to show them
            ("2.0", ReleaseState::Archived, vec![], 1, 1, 0, 0)
        ]
    );
    let notes = &views[0].notes;
    let done: Vec<(Option<&str>, Option<&str>, Option<String>)> = notes
        .groups
        .iter()
        .flat_map(|g| {
            g.tasks.iter().map(|t| {
                (
                    g.task_type.as_ref().map(TypeId::as_str),
                    t.id.as_ref().map(TaskId::as_str),
                    t.key.as_ref().map(ToString::to_string),
                )
            })
        })
        .collect();
    assert_eq!(
        done,
        [
            (Some("feature"), Some("T-1"), Some("ATM-1".to_string())),
            (Some("feature"), Some("T-0"), None),
            (Some("bugfix"), Some("T-2"), None)
        ]
    );
    // Served as the release's stored fields, then its figures and notes
    let served = serde_json::to_value(&views[0]).unwrap();
    assert_eq!(served["name"], json!("First"));
    let keys: Vec<&str> = served
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "id", "name", "state", "sprints", "total", "done", "in_pr", "merged", "notes"
        ],
        "its state said after its entry's fields, where the entry has none"
    );
    assert_eq!(
        (served["total"].clone(), served["merged"].clone()),
        (json!(4), json!(1))
    );
    assert_eq!(
        served["notes"]["open"],
        json!([{"id": "T-4", "key": "ATM-4", "name": "d", "status": "todo"}])
    );
}
