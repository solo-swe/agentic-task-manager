use atm_common::{ProjectRecord, Task};
use atm_db::Query;

use crate::project::Project;

/// The working tasks of the collection `project` is on, as its task DAO lists them.
///
/// # Panics
/// When the tasks can't be read.
#[must_use]
pub fn working_tasks(project: &Project) -> Vec<Task> {
    project.data().tasks(&Query::new()).expect("the tasks")
}

/// The settings of the collection `project` is on, with its working tasks.
///
/// # Panics
/// When the settings or the tasks can't be read.
#[must_use]
pub fn whole_record(project: &Project) -> ProjectRecord {
    project
        .data()
        .settings()
        .expect("the settings")
        .with_tasks(working_tasks(project))
}
