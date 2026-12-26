use std::path::Path;

use atm_common::{Error, ProjectAddress, ProjectRecord, ProjectUid, Result};
use atm_db::working::ChangeData;

use crate::AtmRuntime;
use crate::project::Project;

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
pub fn init_meta(project: &mut Project, new: &ProjectRecord) -> Result<(bool, Vec<String>)> {
    let given = without_id(new);
    let mut keys: Vec<String> = given
        .setting_names()
        .into_iter()
        .map(String::from)
        .collect();
    keys.sort();
    if !project.store().exists() {
        let record = ProjectRecord::new_project(&given, project.now());
        atm_common::Vocabulary::of_record(&record)?;
        project.store_mut().create(&record)?;
        return Ok((true, keys));
    }
    let fixed = project.store().status_ids();
    let mut set = crate::changes::change_named(project, &[], |work: &mut ChangeData| {
        if let atm_db::StatusIdSupport::Fixed(why) = fixed {
            let gone = left_out_statuses(work.record.info(), given.info());
            if !gone.is_empty() {
                return Err(Error::Invalid(format!(
                    "meta.statuses leaves out {}: {why}",
                    gone.join(", ")
                )));
            }
        }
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

fn without_id(given: &ProjectRecord) -> ProjectRecord {
    let mut given = given.clone();
    given.set_info(given.info().clone().without_id());
    given
}

fn left_out_statuses(held: &atm_common::Project, given: &atm_common::Project) -> Vec<String> {
    let kept: Vec<&str> = given
        .status_entries()
        .filter_map(atm_common::project::TermEntry::id)
        .collect();
    if given.status_entries().next().is_none() {
        return Vec::new();
    }
    held.status_entries()
        .filter_map(atm_common::project::TermEntry::id)
        .filter(|id| !kept.contains(id))
        .map(String::from)
        .collect()
}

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
    crate::changes::change_named(project, &[], |work: &mut ChangeData| {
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

fn with_new_project_review(
    runtime: &AtmRuntime,
    exists: bool,
    meta: &ProjectRecord,
) -> ProjectRecord {
    let mut meta = meta.clone();
    if exists {
        return meta;
    }
    let mode = runtime
        .customization_store()
        .customization()
        .0
        .customization()
        .new_project_review();
    meta.set_info(meta.info().clone().with_review_unless_named(mode.name()));
    meta
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Readme {
    Planned,
    Written,
}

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
    meta: Option<&ProjectRecord>,
) -> Result<ProjectSetupPlan> {
    let address = ProjectAddress::of_folder(cwd);
    let project = runtime.open_project(&address)?;
    let exists = project.store().exists();
    let meta = meta.map(|new| {
        let new = without_id(&with_new_project_review(runtime, exists, new));
        let mut keys: Vec<String> = new.setting_names().into_iter().map(String::from).collect();
        keys.sort();
        (!exists, keys)
    });
    let will_exist = exists || meta.is_some();
    let record = if exists {
        Some(project.store().settings_record()?)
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
    meta: Option<&ProjectRecord>,
) -> Result<ProjectSetup> {
    let address = ProjectAddress::of_folder(cwd);
    let mut project = runtime.open_project(&address)?;
    let meta = match meta {
        Some(new) => {
            let new = with_new_project_review(runtime, project.store().exists(), new);
            let done = init_meta(&mut project, &new)?;
            project = runtime.open_project(&address)?;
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
