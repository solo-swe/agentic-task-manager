use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::*;
use crate::changes::change_task_status;
use crate::edit::edit_existing_task;
use crate::runtime::MemoryRuntime;

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

/// An atm whose `p1` holds T-1, to do, named `One`, labeled `a`; a project opened in it is worked on by `actor`
fn atm() -> MemoryRuntime {
    let task = serde_json::from_value(json!(
        {"id": "T-1", "name": "One", "status": "todo", "type": "feature", "labels": ["a"]}
    ))
    .unwrap();
    let meta: Map<String, serde_json::Value> =
        serde_json::from_value(json!({"review": "none"})).unwrap();
    MemoryRuntime::of(MemoryStore::new(vec![task], Vec::new(), &meta).unwrap())
}

fn opened(atm: &MemoryRuntime) -> Project {
    atm.open("p1")
        .with_actor(Some(Actor::named("claude:0f56a916")))
}

fn task(atm: &MemoryRuntime) -> Task {
    opened(atm)
        .store()
        .get_task(&tid("T-1"))
        .unwrap()
        .unwrap()
        .clone()
}

fn rename(atm: &MemoryRuntime, name: &str) {
    let edit = TaskEdit {
        name: Some(name.into()),
        ..TaskEdit::default()
    };
    edit_existing_task(&mut opened(atm), &tid("T-1"), &edit).unwrap();
}

fn status(atm: &MemoryRuntime) -> String {
    task(atm).status().unwrap().to_string()
}

/// ATM-1244's case: undo of a rename keeps a later status change, made by another command since
#[test]
fn undo_of_a_rename_keeps_a_later_status_change() {
    let atm = atm();
    rename(&atm, "Renamed");
    change_task_status(&mut opened(&atm), &StatusCommand::Start, &tid("T-1"), None).unwrap();
    // The start is the task's last change: it is taken back first, by a release
    let undone = undo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(undone.kind, ChangeKind::Status(Command::Start));
    assert_eq!(status(&atm), "todo");
    let undone = undo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(undone.kind, ChangeKind::Edit);
    assert_eq!(task(&atm).name(), Some("One"));
    // Nothing left
    assert!(matches!(
        undo_task(&mut opened(&atm), &tid("T-1")),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn an_edit_is_taken_back_field_by_field_and_made_again() {
    let atm = atm();
    let edit = TaskEdit {
        name: Some("Renamed".into()),
        add_labels: vec![atm_common::Label::parse("b").unwrap()],
        remove_labels: vec![atm_common::Label::parse("a").unwrap()],
        ..TaskEdit::default()
    };
    edit_existing_task(&mut opened(&atm), &tid("T-1"), &edit).unwrap();
    let labels = |atm: &MemoryRuntime| -> Vec<String> {
        task(atm).labels().map(ToString::to_string).collect()
    };
    assert_eq!(labels(&atm), ["b"]);
    undo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(
        (task(&atm).name(), labels(&atm)),
        (Some("One"), vec!["a".to_string()])
    );
    let redone = redo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(redone.kind, ChangeKind::Edit);
    assert_eq!(
        (task(&atm).name(), labels(&atm)),
        (Some("Renamed"), vec!["b".to_string()])
    );
    // Redone, it can be undone again; nothing is left to redo
    assert!(matches!(
        redo_task(&mut opened(&atm), &tid("T-1")),
        Err(Error::NotFound(_))
    ));
    undo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(task(&atm).name(), Some("One"));
}

#[test]
fn a_field_set_again_since_is_refused_never_written_over() {
    let atm = atm();
    rename(&atm, "Renamed");
    // The name set again, outside atm's commands (another machine's change): the store alone
    let mut project = opened(&atm);
    project
        .change(|work| {
            let at = crate::lookup::task_at(work, &tid("T-1"))?;
            let mut value = serde_json::to_value(&work.tasks()[at]).unwrap();
            value["name"] = json!("Theirs");
            work.tasks()[at] = serde_json::from_value(value).unwrap();
            Ok(())
        })
        .unwrap();
    let refused = undo_task(&mut opened(&atm), &tid("T-1"));
    assert!(
        matches!(&refused, Err(Error::Refused(m)) if m.contains("name was changed since")),
        "{refused:?}"
    );
    assert_eq!(task(&atm).name(), Some("Theirs"));
}

#[test]
fn a_status_change_goes_through_the_rules_and_one_without_a_way_back_stops_the_undo() {
    let atm = atm();
    change_task_status(&mut opened(&atm), &StatusCommand::Start, &tid("T-1"), None).unwrap();
    let done = StatusCommand::Done {
        note: None,
        commit: None,
    };
    change_task_status(&mut opened(&atm), &done, &tid("T-1"), None).unwrap();
    // Done has no command back: refused, and the start before it isn't reached
    let refused = undo_task(&mut opened(&atm), &tid("T-1"));
    assert!(
        matches!(&refused, Err(Error::Refused(m)) if m.contains("(done) can't be undone")),
        "{refused:?}"
    );
    assert_eq!(status(&atm), "done");
    // A skip is taken back by a reopen
    let atm = self::atm();
    let skip = StatusCommand::Skip {
        resolution: SkipResolution::Obsolete,
        reason: None,
    };
    change_task_status(&mut opened(&atm), &skip, &tid("T-1"), None).unwrap();
    undo_task(&mut opened(&atm), &tid("T-1")).unwrap();
    assert_eq!(status(&atm), "todo");
    // The rules judge it: started since by another command, the reopen's skip can't be made again from in progress
    change_task_status(&mut opened(&atm), &StatusCommand::Start, &tid("T-1"), None).unwrap();
    assert!(
        redo_task(&mut opened(&atm), &tid("T-1")).is_err(),
        "a change since ends the redo"
    );
}

#[test]
fn an_edit_that_changes_nothing_is_not_kept_and_a_list_is_kept_short() {
    let atm = atm();
    rename(&atm, "One");
    assert!(matches!(
        undo_task(&mut opened(&atm), &tid("T-1")),
        Err(Error::NotFound(_))
    ));
    for n in 0..=KEPT_PER_TASK {
        rename(&atm, &format!("Name {n}"));
    }
    let list = UndoList::of_text(&opened(&atm).runtime().undo_store().text());
    let kept = list.projects.values().next().unwrap()[&tid("T-1")]
        .done
        .len();
    assert_eq!(kept, KEPT_PER_TASK);
}

#[test]
fn a_project_keeps_the_changes_of_its_latest_tasks_only() {
    let tasks = (0..=KEPT_TASKS)
        .map(|n| {
            serde_json::from_value(json!({"id": format!("T-{n}"), "name": "One", "status": "todo"}))
                .unwrap()
        })
        .collect();
    let atm = MemoryRuntime::of(MemoryStore::new(tasks, Vec::new(), &Map::new()).unwrap());
    for n in 0..=KEPT_TASKS {
        let edit = TaskEdit {
            name: Some("Two".into()),
            ..TaskEdit::default()
        };
        edit_existing_task(&mut opened(&atm), &tid(&format!("T-{n}")), &edit).unwrap();
    }
    let list = UndoList::of_text(&opened(&atm).runtime().undo_store().text());
    assert_eq!(list.projects.values().next().unwrap().len(), KEPT_TASKS);
}

#[test]
fn text_that_isnt_a_list_reads_as_an_empty_one() {
    assert_eq!(UndoList::of_text("not json"), UndoList::default());
    assert_eq!(UndoList::of_text(""), UndoList::default());
}
