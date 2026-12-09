//! `atm db init`: a project's `meta` set from a file (its task data made when there is none), its `meta.id`, and the
//! whole set-up in a folder (the repository's address, atm's merge driver in git).

use std::path::Path;

use atm_common::{Error, Result};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use super::meta_mut;
use crate::project::Project;

/// The `meta` keys `atm db init --meta-file` sets on a project that already has its task data (ATM-669, audit L5):
/// its name and description, its settings and its vocabularies. Every other key is kept by a command of its own, or by
/// atm itself, so the file never bypasses it.
const INIT_KEYS: [&str; 16] = [
    "project",
    "description",
    "repository",
    "repository_type",
    "logo",
    "lease_minutes",
    "statuses",
    "types",
    "priorities",
    "default_priority",
    "labels",
    "components",
    "workflow",
    "archive",
    "sprint_names",
    "review",
];

/// What changes a `meta` key `--meta-file` may not set on an existing project.
fn changed_by(key: &str) -> &'static str {
    match key {
        "key" | "key_history" => {
            "atm project key set <KEY> changes it, keeping the old key as its tasks' alias"
        }
        "sprints" | "phases" => "the atm sprint commands change the sprints",
        "releases" => "the atm release commands change the releases",
        "format" | "next_number" | "next_id" | "archived" | "created" => {
            "atm keeps it itself (atm db migrate, atm task add, atm db archive)"
        }
        _ => "it isn't a project setting atm knows",
    }
}

/// `atm db init --meta-file`: merge `new`'s keys into `meta` (project, description, vocabularies, ...), creating the
/// task data when there is none, so `/atm-create-tasks` never writes the file itself. The vocabularies are checked
/// before anything is written; `meta.id` is kept. On an existing project only [`INIT_KEYS`] change; another key the
/// file gives with a new value is refused, naming what changes it, and nothing is written (one with the value the
/// project has is left as it is). Returns (created, the keys set, sorted).
///
/// # Errors
/// Vocabularies that can't work, a key an existing project's file may not change, a store error.
pub fn init_meta(project: &mut Project, new: &Map<String, Value>) -> Result<(bool, Vec<String>)> {
    let new: Map<String, Value> = new
        .iter()
        .filter(|(k, _)| *k != "id")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut keys: Vec<String> = new.keys().cloned().collect();
    keys.sort();
    // The project's short name, its tasks' key prefix (ADR-007 §2)
    if let Some(key) = new.get("key")
        && !key.as_str().is_some_and(atm_common::ids::valid_project_key)
    {
        return Err(Error::Invalid(format!(
            "meta.key {} isn't a project key: 3 to 6 letters and digits (ATM)",
            atm_common::py::py_repr(key)
        )));
    }
    if !project.store().exists() {
        let mut meta = Map::new();
        meta.insert("created".into(), json!(&project.now_iso()[..10]));
        meta.extend(new);
        // A new project starts with task keys (ADR-007): its key given, else from its name
        if !meta.contains_key("key") {
            let name = meta
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or_default();
            meta.insert(
                "key".into(),
                json!(atm_db::jsongit::migrate::suggested_key(name, None)),
            );
        }
        meta.insert("format".into(), json!(atm_common::ids::KEYS_FORMAT));
        meta.insert("next_number".into(), json!(1));
        let document = json!({"meta": meta, "tasks": []});
        // Refused, naming the problem, before anything is written
        atm_common::Vocabulary::of_document(&document)?;
        project.store_mut().create(&document)?;
        return Ok((true, keys));
    }
    let mut set = project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        let refused: Vec<String> = new
            .iter()
            .filter(|(key, value)| !INIT_KEYS.contains(&key.as_str()) && meta.get(*key) != Some(*value))
            .map(|(key, _)| format!("meta.{key}: {}", changed_by(key)))
            .collect();
        if !refused.is_empty() {
            return Err(Error::Invalid(format!(
                "this project has its task data: --meta-file sets its name, settings and vocabularies, not {}",
                refused.join("; ")
            )));
        }
        let mut set = Vec::new();
        for (key, value) in &new {
            if INIT_KEYS.contains(&key.as_str()) {
                meta.insert(key.clone(), value.clone());
                set.push(key.clone());
            }
        }
        atm_common::Vocabulary::of_document(&work.document)?;
        Ok(set)
    })?;
    set.sort();
    Ok((false, set))
}

/// Eight random hexadecimal digits: a new project's `meta.id`.
fn random_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::hash::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.write_u32(std::process::id());
    format!("{:08x}", hasher.finish() & 0xffff_ffff)
}

/// `atm db init`: give the project a `meta.id` if it has none (the dashboard keeps each project's saved view under
/// it). The new ID, if it gave one.
///
/// # Errors
/// A store error.
pub fn ensure_project_id(project: &mut Project) -> Result<Option<String>> {
    if !project.store().exists() {
        return Ok(None);
    }
    project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        if meta
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
        {
            return Ok(None);
        }
        let id = random_id();
        meta.insert("id".into(), json!(id));
        Ok(Some(id))
    })
}

/// What [`set_up_project`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSetup {
    /// The meta keys given: whether that made the task data, and the keys set (sorted); none when none were given.
    pub meta: Option<(bool, Vec<String>)>,
    /// The `meta.id` it gave the project, if it had none.
    pub project_id: Option<String>,
    /// The repository's web address it recorded, if it found one.
    pub repository: Option<String>,
    /// Whether the project is in a git repository.
    pub git: bool,
    /// Whether `.gitattributes` gained the merge driver's line (staged).
    pub gitattributes_added: bool,
}

/// `atm db init`'s work in the project at or above `cwd` (the CLI's, and the app's for a folder the user picked,
/// ATM-840): `meta`'s keys merged in as [`init_meta`] does (making the task data when there is none), a `meta.id`, the
/// repository's address, and atm's merge driver registered in git. Joining a workspace is the caller's.
///
/// # Errors
/// What [`init_meta`] refuses, a task folder that is a symlink or leads outside the project (I6), a project whose store
/// has no task files to maintain, a store or git error.
pub fn set_up_project(cwd: &Path, meta: Option<&Map<String, Value>>) -> Result<ProjectSetup> {
    let mut project = Project::open(cwd)?;
    let meta = match meta {
        Some(new) => {
            let done = init_meta(&mut project, new)?;
            // The task data as it is now
            project = Project::open(cwd)?;
            Some(done)
        }
        None => None,
    };
    let project_id = ensure_project_id(&mut project)?;
    let vcs = project.vcs();
    let repository = crate::code::ensure_repository(&mut project, vcs.as_ref())?;
    let setup = project
        .store_maintenance()
        .ok_or_else(|| Error::Invalid("this project's store has no task files to maintain".into()))?
        .set_up()?;
    Ok(ProjectSetup {
        meta,
        project_id,
        repository,
        git: setup.git,
        gitattributes_added: setup.gitattributes_added,
    })
}

#[cfg(test)]
mod tests;
