//! `atm db init`: a project's `meta` set from a file (its task data made when there is none), its `meta.id`, and the
//! whole set-up in a folder (the repository's address, atm's merge driver in git).

use std::path::Path;

use atm_common::{Error, ProjectAddress, ProjectInfo, ProjectUid, Result};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use crate::AtmRuntime;
use crate::project::Project;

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
/// before anything is written; `meta.id` is kept. On an existing project only the settings a setup file gives
/// ([`atm_common::project_record::GIVEN_SETTINGS`]) change; another key the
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
            atm_common::quote::quoted_value(key)
        )));
    }
    if !project.store().exists() {
        let mut meta = Map::new();
        meta.insert("created".into(), json!(project.now().date()));
        meta.extend(new);
        // A new project starts with task keys (ADR-007): its key given, else from its name
        if !meta.contains_key("key") {
            let name = meta
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or_default();
            meta.insert(
                "key".into(),
                json!(atm_common::ids::suggested_key(name, None)),
            );
        }
        meta.insert("format".into(), json!(atm_common::ids::KEYS_FORMAT));
        meta.insert("next_number".into(), json!(1));
        let document = json!({"meta": meta, "tasks": []});
        // Refused, naming the problem, before anything is written
        atm_common::Vocabulary::of_stored(&document)?;
        project.store_mut().create(&document)?;
        return Ok((true, keys));
    }
    // The settings the file gives, typed as the project's are: each compared with the project's and set as given
    let given: ProjectInfo = serde_json::from_value(Value::Object(new))
        .map_err(|e| Error::Invalid(format!("--meta-file: {e}")))?;
    let mut set = project.change(|work: &mut ChangeData| {
        let refused: Vec<String> = work
            .record
            .settings_not_given(&given)
            .into_iter()
            .map(|key| format!("meta.{key}: {}", changed_by(key)))
            .collect();
        if !refused.is_empty() {
            return Err(Error::Invalid(format!(
                "this project has its task data: --meta-file sets its name, settings and vocabularies, not {}",
                refused.join("; ")
            )));
        }
        let set = work.record.set_given(&given);
        atm_common::Vocabulary::of_record(&work.record)?;
        Ok(set)
    })?;
    set.sort();
    Ok((false, set))
}

/// Eight random hexadecimal digits: a new project's `meta.id`.
fn random_id() -> ProjectUid {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::hash::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.write_u32(std::process::id());
    ProjectUid::parse(&format!("{:08x}", hasher.finish() & 0xffff_ffff))
        .expect("eight hexadecimal digits are an ID")
}

/// `atm db init`: give the project a `meta.id` if it has none (the dashboard keeps each project's saved view under
/// it). The new ID, if it gave one.
///
/// # Errors
/// A store error.
pub fn ensure_project_id(project: &mut Project) -> Result<Option<ProjectUid>> {
    if !project.store().exists() {
        return Ok(None);
    }
    project.change(|work: &mut ChangeData| {
        if work.record.project_id().is_some() {
            return Ok(None);
        }
        let id = random_id();
        work.record.set_project_id(id.clone());
        Ok(Some(id))
    })
}

/// What [`set_up_project`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSetup {
    /// The meta keys given: whether that made the task data, and the keys set (sorted); none when none were given.
    pub meta: Option<(bool, Vec<String>)>,
    /// The `meta.id` it gave the project, if it had none.
    pub project_id: Option<ProjectUid>,
    /// The repository's web address it recorded, if it found one.
    pub repository: Option<String>,
    /// Whether the project is in a git repository.
    pub git: bool,
    /// Whether the clone's git config gained the merge driver (it was missing, or pointed at another atm).
    pub driver_registered: bool,
    /// Whether `.gitattributes` gained the merge driver's line (staged).
    pub gitattributes_added: bool,
    /// Where the task folder's README stood before it was written (ATM-972); none without task data.
    pub readme: Option<atm_db::readme::ReadmeState>,
    /// The rewrite hook as it found it (installed unless current; ADR-018 §4.6); none outside git.
    pub rewrite_hook: Option<crate::maintenance::RewriteHook>,
}

/// What [`set_up_project`] would do in a folder now, decided as it decides each step and changing nothing:
/// `atm db init --dry-run` (ATM-971).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSetupPlan {
    /// The meta keys given: whether they would make the task data, and the keys (sorted); none when none were given.
    pub meta: Option<(bool, Vec<String>)>,
    /// The project's `meta.id`, when it has one already.
    pub project_id: Option<ProjectUid>,
    /// Whether it would give the project a `meta.id`: there is (or will be) task data, without one.
    pub gives_id: bool,
    /// The repository's web address it would record: found, and none recorded yet.
    pub repository: Option<String>,
    /// What it would set up in git.
    pub store: crate::maintenance::StoreSetup,
}

/// `meta` as a project is set up from it (ATM-1119): for a new one (`exists` false), with the review mode its user
/// chose for the projects they create (`none` while their Review is off, a new user's), unless `meta` sets one. Written
/// out whatever it is, as a project naming none is reviewed `async`. An existing project's mode is never changed here.
fn with_new_project_review(
    runtime: &AtmRuntime,
    exists: bool,
    meta: &Map<String, Value>,
) -> Map<String, Value> {
    let mut meta = meta.clone();
    if !exists && !meta.contains_key("review") {
        let mode = runtime
            .customization_store()
            .customization()
            .0
            .customization()
            .new_project_review();
        meta.insert("review".into(), json!(mode.name()));
    }
    meta
}

/// Whether a setup writes the task folder's README, or only says where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Readme {
    Planned,
    Written,
}

/// What `atm db init` sets up for a project whose store keeps no task files (the sidedb store, ADR-017): nothing in
/// git (no merge driver, no rewrite hook for a task file), and the task folder's README beside its config once the
/// project has task data.
///
/// # Errors
/// The README can't be written.
fn setup_without_files(
    project: &Project,
    readme: Readme,
) -> Result<crate::maintenance::StoreSetup> {
    let dir = project.root().map(|root| root.join(atm_common::TASK_DIR));
    let state = match (&dir, project.store().exists(), readme) {
        (Some(dir), true, Readme::Written) => Some(atm_db::readme::ensure_readme(dir)?),
        (Some(dir), true, Readme::Planned) => Some(atm_db::readme::readme_state(dir)),
        _ => None,
    };
    Ok(crate::maintenance::StoreSetup {
        git: project.vcs().is_some(),
        driver_registered: false,
        gitattributes_added: false,
        readme: state,
        rewrite_hook: None,
    })
}

/// [`set_up_project`]'s decisions in the project at or above `cwd`, made without writing anything.
///
/// # Errors
/// A task folder that is a symlink or leads outside the project (I6), a project whose store has no task files to
/// maintain, a store error.
pub fn plan_project_setup(
    runtime: &AtmRuntime,
    cwd: &Path,
    meta: Option<&Map<String, Value>>,
) -> Result<ProjectSetupPlan> {
    let address = ProjectAddress::of_folder(cwd);
    let project = runtime.open_project(&address, false)?;
    let exists = project.store().exists();
    let meta = meta.map(|new| {
        let new = with_new_project_review(runtime, exists, new);
        let mut keys: Vec<String> = new.keys().filter(|k| *k != "id").cloned().collect();
        keys.sort();
        (!exists, keys)
    });
    let will_exist = exists || meta.is_some();
    let record = if exists {
        Some(project.store().record()?)
    } else {
        None
    };
    let project_id = record.as_ref().and_then(|r| r.project_id().cloned());
    let recorded = record.as_ref().and_then(|r| r.repository()).is_some();
    let vcs = project.vcs();
    let repository = if will_exist && !recorded {
        vcs.as_ref()
            .and_then(|v| v.remote_url())
            .and_then(|remote| atm_common::repository::repository_url(&remote))
    } else {
        None
    };
    let mut store = match project.store_maintenance() {
        Some(maintenance) => maintenance.set_up_plan()?,
        None => setup_without_files(&project, Readme::Planned)?,
    };
    if will_exist && store.readme.is_none() {
        // The meta file makes the task data first, then the README goes beside it
        store.readme = Some(atm_db::readme::ReadmeState::Missing);
    }
    Ok(ProjectSetupPlan {
        meta,
        gives_id: will_exist && project_id.is_none(),
        project_id,
        repository,
        store,
    })
}

/// `atm db init`'s work in the project at or above `cwd` (the CLI's, and the app's for a folder the user picked,
/// ATM-840): `meta`'s keys merged in as [`init_meta`] does (making the task data when there is none, with the review
/// mode its user chose for new projects: [`with_new_project_review`]), a `meta.id`, the repository's address, and atm's
/// merge driver registered in git. Joining a workspace is the caller's.
///
/// # Errors
/// What [`init_meta`] refuses, a task folder that is a symlink or leads outside the project (I6), a project whose store
/// has no task files to maintain, a store or git error.
pub fn set_up_project(
    runtime: &AtmRuntime,
    cwd: &Path,
    meta: Option<&Map<String, Value>>,
) -> Result<ProjectSetup> {
    let address = ProjectAddress::of_folder(cwd);
    let mut project = runtime.open_project(&address, false)?;
    let meta = match meta {
        Some(new) => {
            let new = with_new_project_review(runtime, project.store().exists(), new);
            let done = init_meta(&mut project, &new)?;
            // The task data as it is now
            project = runtime.open_project(&address, false)?;
            Some(done)
        }
        None => None,
    };
    let project_id = ensure_project_id(&mut project)?;
    let vcs = project.vcs();
    let repository = crate::code::ensure_repository(&mut project, vcs.as_ref())?;
    let setup = match project.store_maintenance() {
        Some(maintenance) => maintenance.set_up()?,
        None => setup_without_files(&project, Readme::Written)?,
    };
    Ok(ProjectSetup {
        meta,
        project_id,
        repository,
        git: setup.git,
        driver_registered: setup.driver_registered,
        gitattributes_added: setup.gitattributes_added,
        readme: setup.readme,
        rewrite_hook: setup.rewrite_hook,
    })
}

#[cfg(test)]
mod tests;
