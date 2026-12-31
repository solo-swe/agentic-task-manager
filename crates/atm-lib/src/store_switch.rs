use std::sync::Arc;

use atm_common::project_config::{DataLocation, ProjectStores};
use atm_common::{ConfigValues, ProjectConfig, ProjectPath, Result, TASK_DIR};
use atm_db::LocalRecord;
use atm_vcs::Rev;

use crate::convert::{carry_reviews, carry_tasks, everything};
use crate::project::{Project, ProjectRuntime};

/// The stores `config` names: its `store` and `reviews`, each's default when it names none.
///
/// # Errors
/// A review store `config` names that atm doesn't have.
pub fn named_stores(config: &ProjectConfig) -> Result<ProjectStores> {
    Ok(ProjectStores {
        store: crate::stores::store_key(config).to_owned(),
        reviews: atm_review::open::review_store_key(config)?.to_owned(),
    })
}

fn has_store(runtime: &dyn ProjectRuntime, stores: &ProjectStores) -> bool {
    runtime.stores().keys().any(|key| key == stores.store)
        && atm_review::open::review_store_keys().contains(&stores.reviews.as_str())
}

fn location(stores: ProjectStores, until_pulled: Option<ProjectStores>) -> DataLocation {
    DataLocation {
        stores,
        until_pulled,
    }
}

/// The configuration a project opens with (ADR-022 §8): `config`, as checked out, on the stores the clone's data is in,
/// as its local record says. A record that names none (the clone's data has never synced, so it is all in git) takes
/// `config`'s; one naming `config`'s keeps them; one naming others while `config` still names the stores the clone
/// left, following a switch it hasn't pulled, keeps its own. Otherwise the clone follows `config`: its data carried
/// into `config`'s stores by the merge rule, under the record's lock, the record changed last; unless this atm hasn't
/// `config`'s stores, when the clone stays on its own.
///
/// # Errors
/// A store `config` or the record names that can't be opened; the record's lock; what the carrying refuses.
pub fn followed(
    config: ProjectConfig,
    runtime: &dyn ProjectRuntime,
    local: &dyn LocalRecord,
) -> Result<ProjectConfig> {
    let named = named_stores(&config)?;
    let Some(recorded) = local.read().data().cloned() else {
        return Ok(config);
    };
    if recorded.stores == named {
        if recorded.until_pulled.is_some() {
            record(local, location(named, None))?;
        }
        return Ok(config);
    }
    if recorded.until_pulled.as_ref() == Some(&named) || !has_store(runtime, &named) {
        return Ok(recorded.stores.applied_to(&config));
    }
    let mut held = local.hold()?;
    let from = held
        .record
        .data()
        .map_or(recorded.stores, |at| at.stores.clone());
    if from != named {
        carried(&config, runtime, &from, &named)?;
    }
    held.record.set_data(location(named, None));
    local.write(held)?;
    Ok(config)
}

fn record(local: &dyn LocalRecord, at: DataLocation) -> Result<()> {
    let mut held = local.hold()?;
    held.record.set_data(at);
    local.write(held)
}

/// The clone's data is in `stores` now, as a conversion made it (`atm db convert`).
///
/// # Errors
/// The record's lock, or the record can't be written.
pub fn converted_to(local: &dyn LocalRecord, stores: ProjectStores) -> Result<()> {
    record(local, location(stores, None))
}

/// `project`'s data, which just synced with its remote, recorded where it is, when the clone's record says nothing yet:
/// it is no longer all in git, so a switch the clone pulls later is followed from there.
///
/// # Errors
/// The record's lock, or the record can't be written.
pub fn synced_in(project: &Project) -> Result<()> {
    let local = project.local_record();
    if local.read().data().is_some() {
        return Ok(());
    }
    record(local, location(named_stores(project.config())?, None))
}

fn carried(
    config: &ProjectConfig,
    runtime: &dyn ProjectRuntime,
    from: &ProjectStores,
    to: &ProjectStores,
) -> Result<()> {
    let (source, target) = (from.applied_to(config), to.applied_to(config));
    let stores = runtime.stores();
    if from.store != to.store {
        let source_store = stores.open_store(&from.store, &source, None)?;
        if source_store.store().exists() {
            let record = everything(&source_store, &source)?;
            drop(source_store);
            let mut target_store = stores.open_store(&to.store, &target, None)?;
            carry_tasks(&record, (&mut target_store, &target), &mut |_| {})?;
        }
    }
    if from.reviews != to.reviews {
        let open = |config: &ProjectConfig| {
            atm_review::open::open(config, Arc::clone(runtime.clock()), runtime.git().clone())
        };
        let source_reviews = open(&source)?;
        let mut target_reviews = open(&target)?;
        carry_reviews(&source_reviews, &mut target_reviews, &mut |_| {})?;
    }
    Ok(())
}

/// What `atm sync` does first (ADR-022 §8): when the upstream of the branch checked out names other stores than the
/// clone's data is in, the clone follows it before the pull, without touching git: its data carried into those stores
/// by the merge rule, the old stores' files put back as `HEAD` has them so the pull goes in cleanly, its record
/// naming the new stores until the pull brings their configuration. The stores it followed into; none when there was
/// nothing to follow, or no upstream to read (offline, no branch, no origin), or the upstream names stores this atm
/// hasn't.
///
/// # Errors
/// The record's lock; what the carrying refuses; git refusing to put the files back.
pub fn follow_upstream(project: &Project) -> Result<Option<ProjectStores>> {
    let (Some(root), Some(vcs), Some(branch)) =
        (project.root(), project.vcs(), project.here().branch)
    else {
        return Ok(None);
    };
    if vcs.fetch_branch(&branch).is_err() {
        return Ok(None);
    }
    let config_path = format!("{TASK_DIR}/{}", atm_db::open::CONFIG_FILE);
    let Some(text) = vcs.file_in(&Rev::remote_branch(&branch), &config_path) else {
        return Ok(None);
    };
    let upstream = named_stores(&ProjectConfig::of(ConfigValues::parse(&text)?))?;
    let checked_out = named_stores(&atm_db::open::project_config(root)?)?;
    let here = named_stores(project.config())?;
    if upstream == here || upstream == checked_out || !has_store(project.runtime(), &upstream) {
        return Ok(None);
    }
    let runtime = project.runtime();
    let local = project.local_record();
    let mut held = local.hold()?;
    carried(project.config(), runtime, &here, &upstream)?;
    let old_store = runtime
        .stores()
        .open_store(&here.store, project.config(), None)?;
    let old_files = [
        old_store.data_files(),
        project
            .review_store()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .data_files(),
    ]
    .concat();
    let tracked: Vec<ProjectPath> = old_files
        .iter()
        .filter_map(|path| ProjectPath::parse(path).ok())
        .filter(|path| vcs.tracked(path) == Some(true))
        .collect();
    vcs.restore_from_head(&tracked)?;
    held.record
        .set_data(location(upstream.clone(), Some(checked_out)));
    local.write(held)?;
    Ok(Some(upstream))
}

#[cfg(test)]
mod tests;
