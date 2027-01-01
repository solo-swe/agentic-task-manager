use std::sync::Arc;

use atm_common::TASK_DIR;
use serde_json::json;

use super::{JsonGitStore, paths};
use crate::Store;
use crate::interface::Problems;
use crate::test_support::{
    ChangeSetStore, archived_of, archived_task_of, change, outside_git, tasks_of, working_task,
    working_task_of,
};
use atm_common::test_dir::TestDir;

fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

fn task(stored: serde_json::Value) -> atm_common::Task {
    serde_json::from_value(stored).expect("a task")
}

fn project_with(tasks: &str) -> (TestDir, JsonGitStore) {
    let dir = TestDir::new();
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), tasks).unwrap();
    let store = JsonGitStore::new(paths::paths_at(dir.path(), &outside_git()).unwrap());
    (dir, store)
}

#[test]
fn a_stored_value_is_quoted_when_a_text_and_its_json_otherwise() {
    for (value, shown) in [
        (json!("soon"), "'soon'"),
        (json!(5), "5"),
        (json!(0.5), "0.5"),
        (json!(null), "null"),
        (json!(true), "true"),
        (json!({"number": "x"}), r#"{"number":"x"}"#),
    ] {
        assert_eq!(super::quoted_value(&value), shown, "{value}");
    }
}

#[test]
fn its_tasks_are_worked_on_the_shared_branch_only_saying_why() {
    let (_dir, store) = project_with(r#"{"tasks": []}"#);
    let can = store.capabilities();
    let crate::TaskBranchSupport::SharedOnly(why) = can.task_branches else {
        panic!("a branch per task refused (ATM-1132)");
    };
    assert!(why.contains("committed with the work"), "{why}");
    assert_eq!(can.archive, crate::ArchiveSupport::Kept);
    assert_eq!(can.status_ids, crate::StatusIdSupport::Changeable);
}

#[test]
fn the_store_reads_tasks_and_the_archive_on_first_use() {
    let (dir, store) = project_with(r#"{"tasks": [{"id": "T-2"}]}"#);
    let folder = dir.path().join(TASK_DIR);
    std::fs::write(
        folder.join("tasks-archive.json"),
        r#"{"tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    assert!(working_task(&store, &tid("T-2")).unwrap().is_some());
    assert!(working_task(&store, &tid("T-1")).unwrap().is_none());
    assert!(archived_task_of(&store, &tid("T-1")).unwrap().is_some());
    assert_eq!(
        crate::test_support::held_vocabulary(&store)
            .unwrap()
            .default_priority,
        "P2"
    );
    assert_eq!(store.paths().tasks, folder.join("tasks.json"));
}

#[test]
fn what_it_read_is_kept_until_it_forgets_it_then_the_files_are_read_again() {
    let (dir, mut store) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let folder = dir.path().join(TASK_DIR);
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    assert_eq!(archived_of(&store).unwrap().len(), 0);
    std::fs::write(
        folder.join("tasks.json"),
        r#"{"tasks": [{"id": "T-1"}, {"id": "T-2"}]}"#,
    )
    .unwrap();
    std::fs::write(
        folder.join("tasks-archive.json"),
        r#"{"tasks": [{"id": "A-1"}]}"#,
    )
    .unwrap();
    assert!(
        working_task(&store, &tid("T-2")).unwrap().is_none(),
        "kept: written behind it"
    );
    assert_eq!(
        archived_of(&store).unwrap().len(),
        0,
        "the archive kept too"
    );
    store.refresh().unwrap();
    assert!(working_task(&store, &tid("T-2")).unwrap().is_some());
    assert_eq!(archived_of(&store).unwrap().len(), 1);
}

#[test]
fn what_it_read_is_kept_when_told_to_forget_it_with_the_files_unchanged_since() {
    let (dir, mut store) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let read = store.files.snapshot().unwrap();
    let archive = store.files.archive().unwrap();
    store.refresh().unwrap();
    assert!(Arc::ptr_eq(&read, &store.files.snapshot().unwrap()));
    assert!(Arc::ptr_eq(&archive, &store.files.archive().unwrap()));
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks.json"),
        r#"{"tasks": [{"id": "T-1"}, {"id": "T-2"}]}"#,
    )
    .unwrap();
    store.refresh().unwrap();
    assert!(!Arc::ptr_eq(&read, &store.files.snapshot().unwrap()));
    assert!(working_task(&store, &tid("T-2")).unwrap().is_some());
}

#[test]
fn what_it_wrote_is_kept_when_told_to_forget_it_with_nothing_written_since() {
    let (_dir, mut store) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.create(task(json!({"id": "T-2"})));
            Ok(changes)
        })
        .unwrap();
    let written = store.files.snapshot().unwrap();
    store.refresh().unwrap();
    assert!(Arc::ptr_eq(&written, &store.files.snapshot().unwrap()));
    assert!(working_task(&store, &tid("T-2")).unwrap().is_some());
}

#[cfg(unix)]
#[test]
fn its_folder_is_checked_again_as_on_opening_a_file_linked_since_refused() {
    let (dir, mut store) = project_with(r#"{"tasks": []}"#);
    assert!(store.refresh().is_ok());
    let secret = dir.path().join("secret.json");
    std::fs::write(&secret, r#"{"tasks": []}"#).unwrap();
    std::os::unix::fs::symlink(
        &secret,
        dir.path().join(TASK_DIR).join("tasks-archive.json"),
    )
    .unwrap();
    let refused = store.refresh().unwrap_err().to_string();
    assert!(refused.contains("is a symlink"), "{refused}");
}

#[test]
fn another_working_copys_tasks_and_store_are_its_own() {
    let (_dir, store) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let store = crate::task_store::TaskStore::JsonGit(Box::new(store));
    let (other, _) = project_with(
        r#"{"tasks": [{"id": "T-7"}, {"name": "no ID"}, "not a task", {"id": "T-8"}]}"#,
    );
    let folder = other.path().to_str().expect("a folder");
    let ids: Vec<String> = store
        .working_copy_tasks(folder)
        .unwrap_or_default()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    assert_eq!(ids, ["T-7", "T-8"]);
    let opened = store.working_copy_store(folder).expect("its store");
    assert!(working_task_of(&opened, &tid("T-7")).unwrap().is_some());
    assert!(working_task_of(&opened, &tid("T-1")).unwrap().is_none());
    let empty = TestDir::new();
    let nowhere = empty.path().to_str().expect("a folder");
    assert_eq!(
        store.working_copy_tasks(nowhere),
        Some(Vec::new()),
        "no task file"
    );
    std::fs::write(other.path().join(TASK_DIR).join("tasks.json"), "{}").unwrap();
    assert_eq!(
        store.working_copy_tasks(folder),
        Some(Vec::new()),
        "no list of tasks"
    );
}

#[test]
fn the_doctor_reports_what_is_wrong_with_the_task_files() {
    let (dir, store) = project_with("[]");
    let report = store.doctor();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(
        report.errors[0].contains("is not a task file"),
        "{:?}",
        report.errors
    );
    std::fs::write(&store.paths().tasks, "{\n  \"tasks\": [\n").unwrap();
    let report = store.doctor();
    assert!(
        report.errors[0].contains("is not valid JSON") && report.errors[0].contains("line 3"),
        "the position: {:?}",
        report.errors
    );
    std::fs::write(dir.path().join(TASK_DIR).join("tasks-archive.json"), "{").unwrap();
    std::fs::write(
        &store.paths().tasks,
        r#"{"meta": {"types": [], "key": 5}, "tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    let report = store.doctor();
    assert_eq!(report.errors.len(), 1, "the archive: {:?}", report.errors);
    assert_eq!(
        report
            .malformed
            .iter()
            .map(|m| m.field.name())
            .collect::<Vec<_>>(),
        ["key"]
    );
    std::fs::remove_file(&store.paths().tasks).unwrap();
    assert!(store.doctor().errors[0].contains("Run /atm-create-tasks first"));
    assert_eq!(
        project_with(r#"{"tasks": []}"#).1.doctor(),
        crate::StorageReport::default()
    );
}

#[test]
fn the_stored_size_is_its_two_files() {
    use crate::StoredSize;
    use atm_common::ByteCount;
    let tasks = r#"{"tasks": [{"id": "T-2"}]}"#;
    let (dir, store) = project_with(tasks);
    let working = ByteCount::new(tasks.len() as u64);
    assert_eq!(
        store.stored_size(),
        StoredSize {
            working,
            archive: ByteCount::new(0)
        }
    );
    let archive = dir.path().join(TASK_DIR).join("tasks-archive.json");
    std::fs::write(&archive, "{\"tasks\": []}\n").unwrap();
    assert_eq!(store.stored_size().archive, ByteCount::new(14));
    std::fs::remove_file(&archive).unwrap();
    std::fs::create_dir(&archive).unwrap();
    assert_eq!(store.stored_size().archive, ByteCount::new(0));
    assert_eq!(store.stored_size().working, working);
}

#[test]
fn the_folders_watched_are_the_task_folders_there() {
    let (_dir, store) = project_with(r#"{"tasks": []}"#);
    let folders = store.watched_folders();
    assert!(folders.contains(&store.paths().dir), "{folders:?}");
    assert!(folders.iter().all(|f| f.is_dir()), "{folders:?}");
    let mut deduped = folders.clone();
    deduped.dedup();
    assert_eq!(deduped, folders);
}

#[test]
fn each_working_copy_is_stamped_and_watched() {
    let (dir, store) = project_with(r#"{"tasks": []}"#);
    dir.with_file(".git/HEAD", "ref: refs/heads/main\n");
    let main = dir.path().to_str().expect("a folder");
    assert!(
        store.working_copy_revision(main).is_some(),
        "its task file's revision"
    );
    let empty = TestDir::new();
    assert_eq!(
        store.working_copy_revision(empty.path().to_str().expect("a folder")),
        None,
        "no task file"
    );
    let folders = store.watched_folders();
    assert!(
        folders.iter().filter(|f| **f == store.paths().dir).count() >= 1,
        "{folders:?}"
    );
    drop(store.subscribe(std::sync::Arc::new(|| {})).unwrap());
}

#[test]
fn a_change_writes_what_changed_and_the_store_reads_it_again() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    change(&mut store, &mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Ok(())
    })
    .unwrap();
    assert_eq!(tasks_of(&store).unwrap().len(), 2);
    let text = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert_eq!(
        text,
        "{\n  \"tasks\": [\n    {\n      \"id\": \"T-1\"\n    },\n    {\n      \"id\": \"T-2\"\n    }\n  ]\n}\n"
    );
    assert!(
        !store.paths().dir.join(".lock").exists(),
        "the lock is released"
    );
}

#[test]
fn a_batchs_writes_are_read_back_at_once_and_written_to_the_file_when_it_ends() {
    use crate::interface::Dao;
    let held = "{\"tasks\": [{\"id\": \"T-1\"}]}";
    let (_dir, store) = project_with(held);
    let ids = |store: &JsonGitStore| -> Vec<String> {
        tasks_of(store)
            .unwrap()
            .iter()
            .filter_map(|t| t.id().map(ToString::to_string))
            .collect()
    };
    store
        .batch(|| {
            let mut dao = store.task_dao()?;
            dao.create(&task(json!({"id": "T-2"})))?;
            assert!(dao.read(&tid("T-2"))?.is_some());
            dao.update(&task(json!({"id": "T-2", "name": "Two"})))?;
            dao.delete(&tid("T-1"))?;
            assert_eq!(ids(&store), ["T-2"], "read back inside the batch");
            assert_eq!(
                std::fs::read_to_string(&store.paths().tasks).unwrap(),
                held,
                "nothing written yet"
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        "{\n  \"tasks\": [\n    {\n      \"id\": \"T-2\",\n      \"name\": \"Two\"\n    }\n  ]\n}\n"
    );
    assert_eq!(ids(&store), ["T-2"]);
}

#[test]
fn a_deleted_task_should_be_kept_out_of_reads_and_made_again_over_its_deletion() {
    let (_dir, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-2\"}]}");
    crate::test_support::a_deleted_task_should_be_kept_out_of_reads_and_made_again_over_its_deletion(
        store.task_dao().unwrap(),
        &tid("T-1"),
    );
    let text = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert!(
        !text.contains("deleted"),
        "made again, no deletion kept: {text}"
    );
}

#[test]
fn a_task_made_keeps_the_collections_counter_in_step_where_it_keeps_one() {
    use crate::interface::Dao;
    let meta = |store: &JsonGitStore| -> serde_json::Value {
        let text = std::fs::read_to_string(&store.paths().tasks).unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["meta"].clone()
    };
    let (_keyed, store) = project_with(
        "{\"meta\": {\"format\": 2, \"key\": \"REF\", \"next_number\": 2}, \"tasks\": [{\"id\": \"01a00000-0000-7000-8000-000000000001\", \"number\": 1}]}",
    );
    store
        .task_dao()
        .unwrap()
        .create(&task(
            json!({"id": "01a00000-0000-7000-8000-000000000005", "number": 5}),
        ))
        .unwrap();
    assert_eq!(meta(&store)["next_number"], 6);

    let (_legacy, store) =
        project_with("{\"meta\": {\"next_id\": 2}, \"tasks\": [{\"id\": \"T-1\"}]}");
    store
        .task_dao()
        .unwrap()
        .create(&task(json!({"id": "T-7"})))
        .unwrap();
    assert_eq!(meta(&store)["next_id"], 8);

    let (_uncounted, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    store
        .task_dao()
        .unwrap()
        .create(&task(json!({"id": "T-7"})))
        .unwrap();
    assert_eq!(meta(&store), serde_json::Value::Null, "none begun");
}

#[test]
fn a_batch_that_fails_halfway_writes_what_came_before_and_says_why() {
    use crate::interface::Dao;
    let (_dir, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    let refused = store
        .batch(|| {
            let mut dao = store.task_dao()?;
            dao.create(&task(json!({"id": "T-2"})))?;
            dao.create(&task(json!({"id": "T-2"})))?;
            Ok(())
        })
        .unwrap_err();
    assert!(
        matches!(refused, atm_common::Error::Conflict(_)),
        "{refused}"
    );
    assert_eq!(tasks_of(&store).unwrap().len(), 2, "T-2 written");
    let unchanged = store.batch(|| Ok(7)).unwrap();
    assert_eq!(unchanged, 7);
    let nested = store.batch(|| store.batch(|| Ok("inner"))).unwrap();
    assert_eq!(nested, "inner");
}

#[test]
fn a_change_set_applies_to_the_file_as_it_is_under_the_lock() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(tasks_of(&store).unwrap().len(), 1, "the snapshot read");
    std::fs::write(
        &store.paths().tasks,
        "{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-3\"}]}",
    )
    .unwrap();
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.create(task(json!({"id": "T-2"})));
            Ok(changes)
        })
        .unwrap();
    let ids: Vec<String> = tasks_of(&store)
        .unwrap()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    assert_eq!(ids, ["T-1", "T-3", "T-2"]);
}

#[test]
fn changes_in_a_row_each_start_from_what_the_last_wrote() {
    let (_dir, mut store) = project_with("{\"tasks\": []}");
    for id in ["T-1", "T-2"] {
        change(&mut store, &mut |work| {
            work.tasks().push(task(json!({"id": id})));
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(tasks_of(&store).unwrap().len(), 2);
    let written = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert!(
        written.contains("T-1") && written.contains("T-2"),
        "{written}"
    );
    let time = std::fs::metadata(&store.paths().tasks)
        .unwrap()
        .modified()
        .unwrap();
    change(&mut store, &mut |_| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        written
    );
    assert_eq!(
        std::fs::metadata(&store.paths().tasks)
            .unwrap()
            .modified()
            .unwrap(),
        time,
        "not written again"
    );
}

#[test]
fn tasks_json_never_holds_a_heartbeat() {
    let (_dir, mut store) = project_with(
        "{\"tasks\": [{\"id\": \"T-1\", \"status\": \"todo\", \"heartbeat\": {\"at\": \"2026-05-01T07:00:00Z\", \"from\": \"watch\"}}]}",
    );
    let at = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    change(&mut store, &mut |work| {
        work.tasks()[0].start(at, Some(&atm_common::Actor::named("claude:a")));
        Ok(())
    })
    .unwrap();
    let written = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert!(written.contains("\"worker\""), "{written}");
    assert!(!written.contains("heartbeat"), "{written}");
    assert_eq!(tasks_of(&store).unwrap()[0].heartbeat(), None);
    let time = std::fs::metadata(&store.paths().tasks)
        .unwrap()
        .modified()
        .unwrap();
    change(&mut store, &mut |work| {
        let beat = atm_common::task::Heartbeat::new(at, atm_common::task::HeartbeatSource::Command);
        work.tasks()[0].beat(beat);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        written
    );
    assert_eq!(
        std::fs::metadata(&store.paths().tasks)
            .unwrap()
            .modified()
            .unwrap(),
        time,
        "not written again"
    );
}

#[test]
fn after_a_failed_change_the_store_reads_the_file_again() {
    let tasks = "{\"tasks\": [{\"id\": \"T-1\"}]}";
    let (_dir, mut store) = project_with(tasks);
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    let refused = change(&mut store, &mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Err(atm_common::Error::failed("refused"))
    });
    assert_eq!(refused.unwrap_err().to_string(), "refused");
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        tasks
    );
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
}

#[test]
fn a_malformed_file_is_read_with_what_is_wrong_with_it() {
    let (_dir, store) =
        project_with("{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-2\", \"dependencies\": 3}]}");
    assert_eq!(tasks_of(&store).unwrap().len(), 2);
    let problems = store.problems().unwrap();
    assert_eq!(problems.tasks.keys().cloned().collect::<Vec<_>>(), ["T-2"]);
    let (_dir, sound) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(sound.problems().unwrap(), Problems::default());
}

#[test]
fn a_refusal_with_no_problem_found_is_the_files_problem() {
    let (_dir, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    let snapshot = store
        .files
        .read_as_far_as_it_can_be(&atm_common::Error::failed("refused"))
        .unwrap();
    assert_eq!(snapshot.problems.file, ["refused"]);
    assert!(snapshot.text.is_none());
}

#[test]
fn a_change_to_a_malformed_file_is_refused_and_writes_nothing() {
    let malformed = "{\"tasks\": [{\"id\": \"T-1\", \"dependencies\": 3}]}";
    let (_dir, mut store) = project_with(malformed);
    assert_eq!(store.problems().unwrap().tasks.len(), 1);
    let refused = change(&mut store, &mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Ok(())
    });
    assert!(refused.is_err());
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        malformed
    );
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    std::fs::write(&store.paths().tasks, "{\"tasks\": [{\"id\": \"T-1\"}]}").unwrap();
    change(&mut store, &mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Ok(())
    })
    .unwrap();
    assert_eq!(tasks_of(&store).unwrap().len(), 2);
    assert_eq!(store.problems().unwrap(), Problems::default());
}

#[test]
fn a_change_that_changes_nothing_leaves_the_file_as_it_was() {
    let (_dir, mut store) = project_with("{\"tasks\":[{\"id\":\"T-1\"}]}");
    change(&mut store, &mut |_| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        "{\"tasks\":[{\"id\":\"T-1\"}]}"
    );
}

#[test]
fn a_task_moves_into_the_archive_and_back() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    change(&mut store, &mut |work| {
        let moving = std::mem::take(work.tasks());
        work.moving_into_archive();
        work.archive()?.tasks_mut().extend(moving);
        Ok(())
    })
    .unwrap();
    assert!(working_task(&store, &tid("T-1")).unwrap().is_none());
    assert!(archived_task_of(&store, &tid("T-1")).unwrap().is_some());
    change(&mut store, &mut |work| {
        let back = std::mem::take(work.archive()?.tasks_mut());
        work.tasks().extend(back);
        Ok(())
    })
    .unwrap();
    assert!(working_task(&store, &tid("T-1")).unwrap().is_some());
    assert!(archived_task_of(&store, &tid("T-1")).unwrap().is_none());
}

#[test]
fn a_change_set_moves_a_task_into_the_archive_and_back() {
    use crate::TaskPlace::{Archive, Working};
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    let one = working_task(&store, &tid("T-1")).unwrap().unwrap().clone();
    assert_eq!(store.archive_record().unwrap().tasks(), []);
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.remove(Working, one.clone(), Some(one.clone()));
            Ok(changes)
        })
        .unwrap();
    assert!(working_task(&store, &tid("T-1")).unwrap().is_none());
    assert_eq!(
        store.archive_record().unwrap().tasks(),
        std::slice::from_ref(&one)
    );
    store
        .write_changes(&mut || {
            let mut changes = crate::ChangeSet::default();
            changes.remove(Archive, one.clone(), Some(one.clone()));
            Ok(changes)
        })
        .unwrap();
    assert!(working_task(&store, &tid("T-1")).unwrap().is_some());
    assert!(archived_task_of(&store, &tid("T-1")).unwrap().is_none());
}

fn stored_json(file: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn the_archive_dao_moves_a_task_into_the_archive_and_back_in_a_batch() {
    use crate::interface::Dao;
    let (_dir, store) = project_with(
        "{\"meta\": {\"format\": 2, \"key\": \"REF\"}, \"tasks\": [{\"id\": \"01a00000-0000-7000-8000-000000000001\", \"number\": 1}, {\"id\": \"01a00000-0000-7000-8000-000000000003\", \"number\": 3}]}",
    );
    let three = tid("01a00000-0000-7000-8000-000000000003");
    let task_three = store.task_dao().unwrap().read(&three).unwrap().unwrap();
    store
        .batch(|| {
            store.archive_dao()?.create(&task_three)?;
            assert!(store.archive_dao()?.read(&three)?.is_some(), "held");
            store.task_dao()?.delete(&three)
        })
        .unwrap();
    assert_eq!(store.task_dao().unwrap().read(&three).unwrap(), None);
    assert_eq!(
        store.archive_dao().unwrap().read(&three).unwrap(),
        Some(task_three.clone())
    );
    let meta = stored_json(&store.paths().tasks)["meta"].clone();
    assert_eq!(
        meta["next_number"], 4,
        "the archived number isn't given again"
    );
    assert_eq!(meta["archived"], 1);
    let archive = stored_json(&store.paths().archive());
    assert!(archive["meta"]["archived_at"].is_string());
    store
        .batch(|| {
            store.task_dao()?.create(&task_three)?;
            store.archive_dao()?.delete(&three)
        })
        .unwrap();
    assert!(store.task_dao().unwrap().read(&three).unwrap().is_some());
    assert_eq!(store.archive_dao().unwrap().read(&three).unwrap(), None);
    assert_eq!(stored_json(&store.paths().tasks)["meta"]["archived"], 0);
}

#[test]
fn the_archive_dao_reads_writes_and_lists_the_archive_alone() {
    use crate::interface::Dao;
    let (dir, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks-archive.json"),
        "{\"tasks\": [{\"id\": \"T-0\", \"name\": \"Zero\"}]}",
    )
    .unwrap();
    let mut archive = store.archive_dao().unwrap();
    assert_eq!(archive.read(&tid("T-1")).unwrap(), None, "a working task");
    let listed: Vec<String> = archive
        .list(&crate::Query::new(), None)
        .unwrap()
        .entries
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    assert_eq!(listed, ["T-0"]);
    let renamed = archive
        .update(&task(json!({"id": "T-0", "name": "Renamed"})))
        .unwrap();
    assert_eq!(renamed.name(), Some("Renamed"));
    assert!(matches!(
        archive.update(&task(json!({"id": "T-1"}))),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(matches!(
        archive.create(&task(json!({"id": "T-0"}))),
        Err(atm_common::Error::Conflict(_))
    ));
    archive.delete(&tid("T-0")).unwrap();
    assert_eq!(archive.read(&tid("T-0")).unwrap(), None);
    assert_eq!(
        store.task_dao().unwrap().read(&tid("T-0")).unwrap(),
        None,
        "the working DAO reads the working tasks alone"
    );
}

const TASKS_WITH_KEY: &str = r#"{"meta": {"format": 2, "key": "ATM"}, "tasks": []}"#;

const ITEM: &str = "01a29606-e8d7-74f6-b361-01bd5144f87c";

#[test]
fn the_inbox_collection_is_its_own_files() {
    let (dir, store) = project_with(TASKS_WITH_KEY);
    let inbox = store.paths().of_collection(atm_common::Collection::Inbox);
    let folder = dir.path().join(TASK_DIR);
    assert_eq!(inbox.tasks, folder.join("inbox.json"));
    assert_eq!(inbox.archive(), folder.join("inbox-archive.json"));
    assert_eq!(store.paths().tasks, folder.join("tasks.json"));
    assert_eq!(store.paths().archive(), folder.join("tasks-archive.json"));
}

#[test]
fn the_inbox_items_are_read_from_and_written_to_their_own_file() {
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    assert_eq!(tasks_of(&store).unwrap().len(), 0);
    change(&mut store, &mut |work| {
        work.tasks().push(task(
            json!({"id": ITEM, "number": 1, "status": "created", "collection": "inbox"}),
        ));
        Ok(())
    })
    .unwrap();
    let inbox = store.paths().of_collection(atm_common::Collection::Inbox);
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox.tasks).unwrap()).unwrap();
    assert_eq!(written["meta"]["collection"], "inbox");
    assert_eq!(written["meta"]["next_number"], 2);
    assert_eq!(
        written["tasks"],
        json!([{"id": ITEM, "number": 1, "status": "created"}])
    );
    let read = tasks_of(&store).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].collection(), atm_common::Collection::Inbox);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(TASK_DIR).join("tasks.json")).unwrap(),
        TASKS_WITH_KEY
    );
}

#[test]
fn an_inbox_file_of_the_old_shape_reads_as_empty_and_is_never_written_over() {
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    let file = dir.path().join(TASK_DIR).join("inbox.json");
    let old = r#"{"version": 1, "next": 2, "items": [{"number": 1, "text": "x"}]}"#;
    std::fs::write(&file, old).unwrap();
    assert_eq!(tasks_of(&store).unwrap().len(), 0);
    let problems = store.problems().unwrap().file;
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("atm db migrate rewrites it"),
        "{problems:?}"
    );
    change(&mut store, &mut |work| {
        work.tasks().push(task(
            json!({"id": "01a29606-e8d7-74f6-b361-01bd5144f870", "number": 1}),
        ));
        Ok(())
    })
    .unwrap();
    let error = change(&mut store, &mut |work| {
        work.tasks().push(task(
            json!({"id": ITEM, "number": 1, "collection": "inbox"}),
        ));
        Ok(())
    })
    .unwrap_err();
    assert!(
        error.to_string().contains("still the inbox's own file"),
        "{error}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    assert_eq!(tasks_of(&store).unwrap().len(), 1, "the tasks written");
}

#[test]
fn the_inbox_items_are_archived_in_their_own_archive() {
    const ARCHIVED: &str = "01a29606-e8d7-74f6-b361-01bd5144f871";
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    let folder = dir.path().join(TASK_DIR);
    let inbox = folder.join("inbox.json");
    let inbox_archive = folder.join("inbox-archive.json");
    std::fs::write(
        &inbox,
        json!({"meta": {"collection": "inbox", "format": 2, "key": "ATM", "next_number": 2},
               "tasks": [{"id": ITEM, "number": 1, "status": "discarded"}]})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        &inbox_archive,
        json!({"tasks": [{"id": ARCHIVED, "number": 7, "status": "injected"}]}).to_string(),
    )
    .unwrap();
    let archived = archived_of(&store).unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].collection(), atm_common::Collection::Inbox);
    let mut archive_it = |work: &mut crate::working::ChangeData| {
        let moving = std::mem::take(work.tasks());
        work.moving_into_archive();
        work.archive()?.tasks_mut().extend(moving);
        Ok(())
    };
    let before = std::fs::read_to_string(&inbox).unwrap();
    std::fs::write(&inbox_archive, "[]").unwrap();
    let mut unarchivable = JsonGitStore::new(store.paths().clone());
    let refusal = change(&mut unarchivable, &mut archive_it)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("is not a valid archive"), "{refusal}");
    assert_eq!(
        std::fs::read_to_string(&inbox).unwrap(),
        before,
        "nothing written"
    );
    std::fs::write(
        &inbox_archive,
        json!({"tasks": [{"id": ARCHIVED, "number": 7, "status": "injected"}]}).to_string(),
    )
    .unwrap();
    change(&mut store, &mut archive_it).unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox_archive).unwrap()).unwrap();
    assert_eq!(
        written["tasks"],
        json!([
            {"id": ARCHIVED, "number": 7, "status": "injected"},
            {"id": ITEM, "number": 1, "status": "discarded"}
        ])
    );
    let items: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox).unwrap()).unwrap();
    assert_eq!(items["tasks"], json!([]));
    assert_eq!(items["meta"]["next_number"], 8, "past the archived items");
    assert!(
        !folder.join("tasks-archive.json").exists(),
        "the tasks' archive left alone"
    );
}

#[test]
fn a_file_holding_another_collection_is_refused() {
    let (dir, store) = project_with(r#"{"meta": {"collection": "inbox"}, "tasks": []}"#);
    let error = tasks_of(&store).unwrap_err().to_string();
    assert!(
        error.contains("holds the collection 'inbox' where 'tasks' belongs"),
        "{error}"
    );
    let (dir2, _) = project_with(TASKS_WITH_KEY);
    std::fs::write(
        dir2.path().join(TASK_DIR).join("inbox.json"),
        r#"{"tasks": []}"#,
    )
    .unwrap();
    let paths = paths::paths_at(dir2.path(), &outside_git()).unwrap();
    let error = tasks_of(&JsonGitStore::new(paths)).unwrap_err().to_string();
    assert!(
        error.contains("holds the collection 'tasks' where 'inbox' belongs"),
        "{error}"
    );
    drop(dir);
}

#[test]
fn an_error_reading_is_the_same_on_every_ask() {
    let dir = TestDir::new();
    let store = JsonGitStore::new(paths::paths_at(dir.path(), &outside_git()).unwrap());
    let first = tasks_of(&store).unwrap_err();
    assert_eq!(working_task(&store, &tid("T-1")).unwrap_err(), first);
}

#[test]
fn the_store_opens_from_its_configuration() {
    use super::local::JsonGitLocalRecord;
    use crate::LocalRecord;
    use atm_common::{CoordinationRecord, ProjectConfig};
    let (dir, _) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let config = ProjectConfig::default().at(dir.path());
    let store = JsonGitStore::open(&config, &outside_git()).unwrap();
    assert_eq!(tasks_of(&store).unwrap().len(), 1);
    let local = JsonGitLocalRecord::open(&config, &outside_git()).unwrap();
    assert_eq!(local.read(), CoordinationRecord::default());
    let nowhere = ProjectConfig::default();
    let no_root = "the configuration of a store `json-git` says no root";
    assert_eq!(
        JsonGitStore::open(&nowhere, &outside_git())
            .unwrap_err()
            .to_string(),
        no_root
    );
    assert_eq!(
        JsonGitLocalRecord::open(&nowhere, &outside_git())
            .unwrap_err()
            .to_string(),
        no_root
    );
}
