use atm_fs::sidedb::health::{CheckedDatabase, findings};
use sidedb::Repository;

use crate::interface::StorageReport;

pub fn report<R: Repository>(repo: &R, database: &str) -> StorageReport {
    let found = findings(
        repo,
        &CheckedDatabase {
            what: "the task data",
            name: database,
        },
    );
    StorageReport {
        errors: found.errors,
        warnings: found.warnings,
        ..StorageReport::default()
    }
}
