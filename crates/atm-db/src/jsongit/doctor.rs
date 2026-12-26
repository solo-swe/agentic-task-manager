use atm_common::{PathText, ProjectRecord};
use serde_json::Value;

use super::files::{archive_document, load_archive};
use super::malformed;
use super::paths::Paths;
use crate::interface::StorageReport;

pub fn report(paths: &Paths) -> StorageReport {
    let mut report = StorageReport::default();
    if paths.tasks.is_file() {
        check_task_file(paths, &mut report);
    } else {
        report.errors.push(format!(
            "no tasks.json in {}. Run /atm-create-tasks first.",
            paths.dir.shown()
        ));
    }
    check_archive(paths, &mut report);
    report
}

fn check_task_file(paths: &Paths, report: &mut StorageReport) {
    let file = paths.tasks.shown();
    let text = match std::fs::read_to_string(&paths.tasks) {
        Ok(text) => text,
        Err(e) => return report.errors.push(format!("{file} can't be read: {e}")),
    };
    let document: Value = match serde_json::from_str(&text) {
        Ok(document) => document,
        Err(e) => return report.errors.push(format!("{file} is not valid JSON: {e}")),
    };
    if !document.get("tasks").is_some_and(Value::is_array) {
        return report
            .errors
            .push("tasks.json is not a task file (expected an object with a 'tasks' list)".into());
    }
    match serde_json::from_value::<ProjectRecord>(document.clone()) {
        Ok(record) => report.malformed.extend(malformed::of_task_file(
            &document,
            &serde_json::to_value(record).unwrap_or_default(),
        )),
        Err(e) => report
            .errors
            .push(format!("{file} is not a task file: {e}")),
    }
}

fn check_archive(paths: &Paths, report: &mut StorageReport) {
    match load_archive(paths) {
        Ok(archive) => {
            if let Ok(stored) = archive_document(paths) {
                report
                    .malformed
                    .extend(malformed::of_archive(&stored, &archive));
            }
        }
        Err(e) => report.errors.push(e.to_string()),
    }
}
