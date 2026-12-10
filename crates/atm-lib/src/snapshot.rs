//! The project's task data as the REST API and `atm task list --json --all` serve it, in one snapshot, and the stamp
//! its `ETag`s are made from.

use atm_common::Result;
use serde_json::{Value, json};

use crate::project::Project;

/// The project's tasks as the REST API's v1 route gives them (docs/multi-project-api.md §2.5), in one snapshot:
/// `meta` (as read: a tolerant read leaves out what doesn't work), `vocabulary` (as atm resolved it:
/// [`crate::vocabulary::served`]), `sprints` and `releases` with their figures ([`crate::sprints::sprint_views`],
/// [`crate::releases::release_views`]), `bytes` (how big the task data is), `tasks` (each with what atm derives for it),
/// `problems` (what a tolerant read found wrong with the file) and, for the working tasks, `archive_hint` when atm
/// suggests archiving (CLI-5.1: the working tasks are over the threshold).
///
/// # Errors
/// A filter naming no such sprint or release (exit code 2), task data that can't be read.
pub fn task_snapshot(project: &Project, filters: &crate::query::Filters) -> Result<Value> {
    let store = project.store();
    let meta = store
        .document()?
        .stored_meta()
        .filter(|m| atm_common::py::truthy(m))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let vocabulary = crate::vocabulary::served(
        store.vocabulary()?,
        meta.as_object().unwrap_or(&serde_json::Map::new()),
    );
    let mut snapshot = json!({
        "meta": meta,
        "vocabulary": vocabulary,
        "sprints": crate::sprints::sprint_views(project)?,
        "releases": crate::releases::release_views(project)?,
        "bytes": store.sizes().0,
        "tasks": crate::query::task_views(project, filters)?,
        "problems": crate::query::read_problems(project)?,
    });
    if !filters.archived
        && let Some(hint) = atm_common::archive::archive_hint(
            store.document()?,
            store.vocabulary()?,
            store.sizes().0,
            project.now(),
        )
    {
        snapshot["archive_hint"] = json!(hint);
    }
    Ok(snapshot)
}

/// What changes when the project's data does (`{tasks, archive, claims, head, copies}`), for the REST API's `ETag`s.
#[must_use]
pub fn project_stamp(project: &Project) -> Value {
    project.store().stamp()
}

#[cfg(test)]
mod tests;
