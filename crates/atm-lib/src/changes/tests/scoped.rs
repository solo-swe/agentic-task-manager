use atm_common::Error;
use serde_json::{Value, json};

use super::super::test_support::{field, held, project_read_by_name, project_with, tid};
use crate::changes::local_work::LocalWork;
use crate::changes::{change_every_task, decide_named};
use crate::project::Project;

fn three_tasks(claims: &Value) -> Project {
    project_read_by_name(
        &json!([
            {"id": "T-1", "name": "a", "status": "todo", "type": "feature"},
            {"id": "T-2", "name": "b", "status": "todo", "type": "feature"},
            {"id": "T-3", "name": "c", "status": "in_progress", "type": "feature"}
        ]),
        &json!([]),
        "claude:x",
        claims,
    )
}

fn rename_all(work: &mut atm_db::working::ChangeData) -> usize {
    rename(work.tasks())
}

fn rename_local(work: &mut LocalWork) -> usize {
    rename(work.tasks())
}

fn rename(tasks: &mut [atm_common::Task]) -> usize {
    for task in tasks.iter_mut() {
        task.set_name("renamed");
    }
    tasks.len()
}

fn names(p: &Project) -> Vec<Value> {
    ["T-1", "T-2", "T-3"]
        .iter()
        .map(|id| field(p, id, "name"))
        .collect()
}

#[test]
fn a_named_change_sees_and_writes_the_tasks_it_names_and_those_the_clone_claims_alone() {
    let mut p = three_tasks(&json!({"T-3": held("T-3", "claude:x", "main", 600)}));
    let seen = decide_named(&mut p, &[tid("T-1")], |work| Ok(rename_local(work))).unwrap();
    assert_eq!(seen, 2);
    assert_eq!(names(&p), [json!("renamed"), json!("b"), json!("renamed")]);
}

#[test]
fn a_change_of_every_task_sees_and_writes_them_all() {
    let mut p = three_tasks(&json!({}));
    assert_eq!(
        change_every_task(&mut p, |work| Ok(rename_all(work))).unwrap(),
        3
    );
    assert_eq!(names(&p), vec![json!("renamed"); 3]);
}

#[test]
fn an_archived_task_a_change_of_every_task_changes_is_written_to_the_archive() {
    let mut p = project_with(
        &json!([{"id": "T-1", "name": "a", "status": "todo", "type": "feature"}]),
        &json!([{"id": "T-0", "name": "z", "status": "done", "type": "feature"}]),
        &json!({}),
        &json!({}),
        "claude:x",
        "main",
    );
    change_every_task(&mut p, |work| {
        for task in work.archive()?.tasks_mut() {
            task.set_name("renamed");
        }
        Ok(())
    })
    .unwrap();
    let archived = p.data().archived_task(&tid("T-0")).unwrap();
    assert_eq!(archived.unwrap().name(), Some("renamed"));
    assert_eq!(field(&p, "T-1", "name"), json!("a"));
}

#[test]
fn a_refused_change_writes_nothing_and_one_deferred_comes_back_after_its_writes() {
    let mut p = three_tasks(&json!({}));
    let refused = decide_named(&mut p, &[tid("T-1")], |work| {
        rename_local(work);
        Err::<(), _>(Error::Refused("no".into()))
    });
    assert!(matches!(refused, Err(Error::Refused(_))));
    assert_eq!(field(&p, "T-1", "name"), json!("a"));
    let deferred = decide_named(&mut p, &[tid("T-1")], |work| {
        rename_local(work);
        work.defer(Error::Conflict("later".into()));
        Ok(())
    });
    assert!(matches!(deferred, Err(Error::Conflict(_))));
    assert_eq!(field(&p, "T-1", "name"), json!("renamed"));
}
