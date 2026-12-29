use atm_common::StoreFindings;
use sidedb::{HealthCheck, Repository, Severity};

fn part_checked(check: HealthCheck) -> &'static str {
    match check {
        HealthCheck::File => "its file",
        HealthCheck::Schema => "its schema",
        HealthCheck::Documents => "its documents",
        HealthCheck::Index => "its index",
        HealthCheck::Links => "its links",
        HealthCheck::Sync => "its sync",
        HealthCheck::Clashes => "its clashes",
        _ => "a check",
    }
}

/// The database a check is of: what it holds, and its name.
pub struct CheckedDatabase<'a> {
    pub what: &'a str,
    pub name: &'a str,
}

fn note(
    found: &mut StoreFindings,
    database: &CheckedDatabase,
    (severity, check): (Severity, HealthCheck),
    message: &str,
) {
    let line = format!(
        "{} (sidedb database {}), {}: {message}",
        database.what,
        database.name,
        part_checked(check)
    );
    match severity {
        Severity::Error => found.errors.push(line),
        _ => found.warnings.push(line),
    }
}

/// What sidedb's check of `database` in `repo` finds, reading only, in `atm doctor`'s words: each finding of an error as
/// an error, of a warning as a warning, naming what the database holds and the part checked. A database that can't be
/// checked is an error.
#[must_use]
pub fn findings<R: Repository>(repo: &R, database: &CheckedDatabase) -> StoreFindings {
    let mut found = StoreFindings::default();
    match repo.check(database.name) {
        Ok(report) => {
            for finding in report.findings {
                note(
                    &mut found,
                    database,
                    (finding.severity, finding.check),
                    &finding.message,
                );
            }
        }
        Err(e) => found.errors.push(format!(
            "{} (sidedb database {}) can't be checked: {e}",
            database.what, database.name
        )),
    }
    found
}

#[cfg(test)]
mod tests;
