use sidedb::Database;

use crate::interface::StorageReport;

pub fn report(db: &impl Database) -> StorageReport {
    let mut report = StorageReport::default();
    match db.status() {
        Ok(shown) => {
            let sync = shown.status;
            if let Some(failure) = sync.last_failure.filter(|_| sync.failures > 0) {
                report.warnings.push(format!(
                    "the last {} syncs of the task data failed: {}",
                    sync.failures, failure.message
                ));
            }
        }
        Err(e) => report
            .errors
            .push(format!("the task data's sync status can't be read: {e}")),
    }
    report
}
