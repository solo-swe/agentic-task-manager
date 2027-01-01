use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::merge_rule::resolve;
use atm_common::project_config::{
    ProjectStores, REVIEWS_KEY, ReviewStoreKey, STORE_KEY, TaskStoreKey,
};
use atm_common::sync_status::SyncOutcome;
use atm_common::timings::phase;
use atm_common::{
    ClockedRecord, Collection, Error, ProjectConfig, ProjectPath, ProjectRecord, Release, Result,
    Sprint, Task,
};
use atm_db::{ArchiveSupport, Query, Store, StoreRegistry, TaskPlace, TaskStore};
use atm_review::code_review::ReviewModel;
use atm_review::merge::merge_copies;
use atm_review::open::{DEFAULT_REVIEW_STORE, review_store_key, review_store_keys};
use atm_review::store::UnreadableReview;
use atm_review::{ReviewFilter, ReviewStore, RewriteRecording};

use crate::changes::{RecordWrite, record_writes, write_records};
use crate::project::Project;

type SharedReviewStore = Arc<Mutex<dyn ReviewStore + Send>>;

/// The stores a project's data moves to when `--to <key>` names one of `tasks`' keys: that task store, and the review
/// store of the same key when there is one, the default review store otherwise.
///
/// # Errors
/// `Invalid` for a key no task store has, naming those that do.
pub fn target_of(key: &str, tasks: &StoreRegistry) -> Result<ProjectStores> {
    if !tasks.keys().any(|known| known == key) {
        return Err(Error::Invalid(format!(
            "--to {}: atm converts to {}",
            atm_common::quote::quoted(key),
            tasks.keys().collect::<Vec<_>>().join(" or ")
        )));
    }
    let reviews = review_store_keys()
        .into_iter()
        .find(|known| *known == key)
        .unwrap_or(DEFAULT_REVIEW_STORE);
    Ok(ProjectStores {
        store: TaskStoreKey::new(key),
        reviews: ReviewStoreKey::new(reviews),
    })
}

/// What a conversion moves, in the order it moves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConvertedPart {
    Tasks,
    InboxItems,
    Reviews,
}

/// How far a conversion is in moving one of its parts: told as it starts it, and after each batch written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ConversionProgress {
    pub part: ConvertedPart,
    pub done: usize,
    pub total: usize,
}

const BATCH: usize = 500;

/// What `atm db convert` did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Conversion {
    pub to: ProjectStores,
    pub tasks: usize,
    pub inbox: usize,
    pub reviews: usize,
    pub rewrites: usize,
    pub removed: Vec<String>,
    pub commit: Option<String>,
    pub sync_failed: Option<String>,
    pub archive_kept: bool,
}

/// The settings `store` holds, its project's as `config` names it ([`Project::settings`]'s rule) with its sprints and
/// releases, each from its DAO, page by page.
///
/// # Errors
/// The store can't be read; it holds several projects and `config` names none.
pub fn settings_of(store: &TaskStore, config: &ProjectConfig) -> Result<ProjectRecord> {
    let project = if store.store().exists() {
        crate::project::own_project(config, &store.project_dao()?)?
    } else {
        atm_common::Project::default()
    };
    let mut record = ProjectRecord::of(project, Vec::new());
    let sprints = crate::pages::every(&store.sprint_dao()?, &Query::new())?;
    if !sprints.is_empty() {
        record.set_sprints(&sprints);
    }
    let releases = crate::pages::every(&store.release_dao()?, &Query::new())?;
    if !releases.is_empty() {
        record.set_releases(&releases);
    }
    Ok(record)
}

/// Every item `store` holds, of each collection, its archive's too, in one record with its settings (`config` naming
/// its project), read page by page.
///
/// # Errors
/// The store can't be read.
pub fn everything(store: &TaskStore, config: &ProjectConfig) -> Result<ProjectRecord> {
    let every_place = Query::new()
        .in_places(&[TaskPlace::Working, TaskPlace::Archive])
        .with_deleted();
    let tasks = crate::pages::every(&store.task_dao()?, &every_place)?;
    Ok(settings_of(store, config)?.with_tasks(archived_over_deleted(tasks)))
}

fn archived_over_deleted(tasks: Vec<Task>) -> Vec<Task> {
    let live: std::collections::HashSet<_> = tasks
        .iter()
        .filter(|t| !t.is_deleted())
        .filter_map(Task::id)
        .cloned()
        .collect();
    tasks
        .into_iter()
        .filter(|t| !t.is_deleted() || t.id().is_none_or(|id| !live.contains(id)))
        .collect()
}

fn resolved(held: &[Task], from: &[Task]) -> Vec<Task> {
    let mut tasks = held.to_vec();
    let at: HashMap<_, _> = held
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.id().map(|id| (id.clone(), i)))
        .collect();
    for task in from {
        match task.id().and_then(|id| at.get(id)) {
            Some(&i) => tasks[i] = resolve(&tasks[i], task),
            None => tasks.push(task.clone()),
        }
    }
    tasks
}

fn with_settings_it_lacks(held: &ProjectRecord, from: &ProjectRecord) -> ProjectRecord {
    let mut settings = held.clone();
    let sprints: Vec<Sprint> = held
        .sprint_entries()
        .chain(
            from.sprint_entries()
                .filter(|s| held.sprint_entries().all(|h| h.id() != s.id())),
        )
        .cloned()
        .collect();
    if !sprints.is_empty() {
        settings.set_sprints(&sprints);
    }
    let releases: Vec<Release> = held
        .release_entries()
        .chain(
            from.release_entries()
                .filter(|r| held.release_entries().all(|h| h.id() != r.id())),
        )
        .cloned()
        .collect();
    if !releases.is_empty() {
        settings.set_releases(&releases);
    }
    settings
}

/// Write `record`'s items into `target`: the target's data made first when it has none, with `record`'s settings, its
/// tasks then its inbox's items written in batches, each `told` as it goes. Into data there already, each item is
/// resolved with the one the target holds (ADR-022) and written with its clocks as they are, the sprints and releases
/// the target lacks added, nothing removed: one write, `told` before and after. The tasks carried and the inbox's
/// items.
///
/// # Errors
/// What the target refuses, or can't write.
pub fn carry_tasks(
    record: &ProjectRecord,
    (target, target_config): (&mut TaskStore, &ProjectConfig),
    told: &mut dyn FnMut(ConversionProgress),
) -> Result<(usize, usize)> {
    if !target.store().exists() {
        target.store_mut().create(&record.with_tasks(Vec::new()))?;
        let (inbox, tasks) = by_collection(record.tasks());
        for (part, items) in [
            (ConvertedPart::Tasks, &tasks),
            (ConvertedPart::InboxItems, &inbox),
        ] {
            in_batches(part, items, told, &mut |batch| {
                let made: Vec<RecordWrite> = batch
                    .iter()
                    .map(|task| {
                        RecordWrite::CreateTask(TaskPlace::Working, Box::new((*task).clone()))
                    })
                    .collect();
                write_records(target, &made)
            })?;
        }
        return Ok((not_deleted(&tasks), not_deleted(&inbox)));
    }
    let held_tasks = crate::pages::every(&target.task_dao()?, &Query::new().with_deleted())?;
    let carried_tasks = resolved(&held_tasks, record.tasks());
    let held = settings_of(target, target_config)?
        .with_tasks(held_tasks.into_iter().filter(|t| !t.is_deleted()).collect());
    let carried = with_settings_it_lacks(&held, record).with_tasks(carried_tasks);
    let (inbox, tasks) = by_collection(carried.tasks());
    let parts = [
        (ConvertedPart::Tasks, tasks.len()),
        (ConvertedPart::InboxItems, inbox.len()),
    ];
    let parts = parts.into_iter().filter(|(_, total)| *total > 0);
    for (part, total) in parts.clone() {
        told(ConversionProgress {
            part,
            done: 0,
            total,
        });
    }
    write_records(target, &record_writes(&held, &carried, Collection::Tasks)?)?;
    for (part, total) in parts {
        told(ConversionProgress {
            part,
            done: total,
            total,
        });
    }
    Ok((not_deleted(&tasks), not_deleted(&inbox)))
}

fn not_deleted(tasks: &[&Task]) -> usize {
    tasks.iter().filter(|t| !t.is_deleted()).count()
}

fn by_collection(tasks: &[Task]) -> (Vec<&Task>, Vec<&Task>) {
    tasks
        .iter()
        .partition(|t| t.collection() == Collection::Inbox)
}

fn in_batches<T>(
    part: ConvertedPart,
    items: &[T],
    told: &mut dyn FnMut(ConversionProgress),
    write: &mut dyn FnMut(&[T]) -> Result<()>,
) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let total = items.len();
    told(ConversionProgress {
        part,
        done: 0,
        total,
    });
    let mut done = 0;
    for batch in items.chunks(BATCH) {
        write(batch)?;
        done += batch.len();
        told(ConversionProgress { part, done, total });
    }
    Ok(())
}

/// The common ancestor of a review's two copies, when one can be found: the review as the source store held it at a
/// commit both copies come from.
pub type ReviewBase<'a> = &'a dyn Fn(&ReviewModel) -> Option<ReviewModel>;

fn merged_with(
    held: Option<&ReviewModel>,
    carried: ReviewModel,
    base: ReviewBase<'_>,
) -> Result<Option<ReviewModel>> {
    let Some(held) = held else {
        return Ok(Some(carried));
    };
    let merged = merge_copies(base(&carried).as_ref(), held, &carried)?;
    Ok((merged != *held).then_some(merged))
}

/// Keep `source`'s reviews in `target`, in batches each `told` as it goes, and record its rewrites: a review `target`
/// holds too is merged with it from their common ancestor, `base` (`merge_copies`: what each side changed kept, both
/// sides' comments; with no base, `target`'s header and resolutions stay). The reviews carried and the rewrites
/// recorded.
///
/// # Errors
/// Either store can't be read, or `target` written; two copies that can't be merged.
pub fn carry_reviews(
    source: &dyn ReviewStore,
    target: &mut dyn ReviewStore,
    base: ReviewBase<'_>,
    told: &mut dyn FnMut(ConversionProgress),
) -> Result<(usize, usize)> {
    let held: HashMap<_, _> = target
        .list(&ReviewFilter::default())?
        .into_iter()
        .map(|review| (review.identity().id.clone(), review))
        .collect();
    let carried: Vec<_> = source
        .list(&ReviewFilter::default())?
        .into_iter()
        .map(|review| merged_with(held.get(&review.identity().id), review, base))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let mut reviews = 0;
    in_batches(ConvertedPart::Reviews, &carried, told, &mut |batch| {
        reviews += target.import_all(batch.to_vec())?;
        Ok(())
    })?;
    let mut rewrites = 0;
    for rewrite in source.rewrites()? {
        if target.record_rewrite(&rewrite)? == RewriteRecording::Recorded {
            rewrites += 1;
        }
    }
    Ok((reviews, rewrites))
}

/// Refused while the source holds reviews it can't read: carried as nothing, they would be lost with the old store's
/// files. Says how many, the first and why.
///
/// # Errors
/// `Invalid` when `unreadable` lists any.
pub fn refuse_unreadable(unreadable: &[UnreadableReview]) -> Result<()> {
    match unreadable {
        [] => Ok(()),
        [first, ..] => Err(Error::Invalid(format!(
            "{} review(s) can't be read, so they can't be carried ({}: {}): make them readable first \
             (atm db migrate brings an older atm's up to date)",
            unreadable.len(),
            first.reference,
            first.problem
        ))),
    }
}

fn present(root: &Path, paths: Vec<String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|path| std::fs::symlink_metadata(root.join(path)).is_ok())
        .collect()
}

fn left_over_source(
    project: &Project,
    root: &Path,
    target: &ProjectStores,
    open_reviews: &dyn Fn(&ProjectConfig) -> Result<SharedReviewStore>,
) -> Option<ProjectConfig> {
    let config = target.applied_to(project.config());
    let stores = project.runtime().stores();
    let tasks = stores
        .keys()
        .filter(|key| target.store != **key)
        .find(|key| {
            stores
                .open_store(key, &config.clone().with(STORE_KEY, key), None)
                .is_ok_and(|store| !present(root, store.data_files()).is_empty())
        });
    let reviews = review_store_keys()
        .into_iter()
        .filter(|key| target.reviews != **key)
        .find(|key| {
            open_reviews(&config.clone().with(REVIEWS_KEY, key))
                .is_ok_and(|store| !present(root, store.data_files()).is_empty())
        });
    if tasks.is_none() && reviews.is_none() {
        return None;
    }
    let mut source = config;
    if let Some(key) = tasks {
        source = source.with(STORE_KEY, key);
    }
    if let Some(key) = reviews {
        source = source.with(REVIEWS_KEY, key);
    }
    Some(source)
}

/// `atm db convert --to <key>`: `project`'s data moved to the stores `key` names (or, on them already, what another
/// store left in the working tree carried over), its configuration naming them, the old stores' files removed, one
/// commit made; how far it is in moving the data `told` as it goes ([`ConversionProgress`]).
///
/// # Errors
/// A project not in git, or on the target already with nothing left over; what a store refuses; the commit.
pub fn convert(
    project: &Project,
    key: &str,
    told: &mut dyn FnMut(ConversionProgress),
) -> Result<Conversion> {
    let root = project
        .root()
        .ok_or_else(|| Error::Invalid("atm db convert works on a project in a folder".into()))?
        .to_path_buf();
    let vcs = project
        .vcs()
        .ok_or_else(|| Error::Invalid("atm db convert works on a project in git".into()))?;
    let runtime = project.runtime();
    let stores = runtime.stores();
    let target = target_of(key, stores)?;
    let config = project.config().clone();
    let open_reviews = |config: &ProjectConfig| {
        atm_review::open::open(config, Arc::clone(runtime.clock()), runtime.git().clone())
    };
    let on_target = target.store == *crate::stores::store_key(&config)
        && target.reviews == *review_store_key(&config)?;
    let source = if on_target {
        left_over_source(project, &root, &target, &open_reviews).ok_or_else(|| {
            Error::Invalid(format!(
                "this project's data is on {} already",
                target.store
            ))
        })?
    } else {
        config.clone()
    };
    let reading = phase("convert: the source read");
    let source_reviews = open_reviews(&source)?;
    refuse_unreadable(&source_reviews.unreadable()?)?;
    let source_store = stores.open_store(crate::stores::store_key(&source), &source, None)?;
    let record = everything(&source_store, &source)?;
    let source_files = source_store.data_files();
    drop((source_store, reading));
    let target_config = target.applied_to(&config);
    let carrying = phase("convert: the tasks carried");
    let mut target_store =
        stores.open_store(target.store.as_str(), &target_config, project.actor())?;
    let (tasks, inbox) = carry_tasks(&record, (&mut target_store, &target_config), told)?;
    drop(carrying);
    let carrying = phase("convert: the reviews carried");
    let mut target_reviews = open_reviews(&target_config)?;
    let moved_at =
        crate::store_switch::recorded_commit(project.local_record()).or_else(|| vcs.head());
    let ancestor =
        |review: &ReviewModel| source_reviews.at_commit(&vcs, review, moved_at.as_ref()?);
    let (reviews, rewrites) = carry_reviews(&source_reviews, &mut target_reviews, &ancestor, told)?;
    drop(carrying);
    let config_changed = atm_db::open::write_config_values(
        &root,
        &[
            (STORE_KEY, target.store.as_str()),
            (REVIEWS_KEY, target.reviews.as_str()),
        ],
    )?;
    let sync_failed = {
        let _syncing = phase("convert: synced");
        sync_both(target_store.store(), &target_reviews)
    };
    let _committing = phase("convert: old files removed and committed");
    let target_files = present(
        &root,
        [target_store.data_files(), target_reviews.data_files()].concat(),
    );
    let old_files: Vec<String> = [source_files, source_reviews.data_files()]
        .concat()
        .into_iter()
        .filter(|path| !target_files.contains(path))
        .collect();
    let (removed_tracked, removed) = remove_files(&root, &vcs, present(&root, old_files))?;
    let mut paths = Vec::new();
    if config_changed {
        paths.push(format!(
            "{}/{}",
            atm_common::TASK_DIR,
            atm_db::open::CONFIG_FILE
        ));
    }
    paths.extend(removed_tracked);
    paths.extend(target_files);
    let commit = committed(&vcs, &paths, target.store.as_str())?;
    crate::store_switch::record_conversion(
        project.local_record(),
        target.clone(),
        vcs.head().as_ref(),
    )?;
    let can = target_store.store().capabilities();
    let archive_kept = can.archive == ArchiveSupport::Kept;
    Ok(Conversion {
        to: target,
        tasks,
        inbox,
        reviews,
        rewrites,
        removed,
        commit,
        sync_failed,
        archive_kept,
    })
}

fn committed(vcs: &atm_vcs::Vcs, paths: &[String], store: &str) -> Result<Option<String>> {
    if paths.is_empty() {
        return Ok(None);
    }
    let paths: Vec<ProjectPath> = paths
        .iter()
        .map(|p| ProjectPath::parse(p))
        .collect::<Result<_>>()?;
    let message = format!("chore: atm db convert --to {store}");
    Ok(Some(vcs.commit(&paths, &message)?.to_string()))
}

fn sync_both(tasks: &dyn Store, reviews: &SharedReviewStore) -> Option<String> {
    let now = atm_common::sync_status::SyncUrgency::Now;
    let outcome = tasks.replica().sync(now).and_then(|_| reviews.sync(now));
    match outcome {
        Ok(SyncOutcome::Synced | SyncOutcome::NothingToSync(_)) => None,
        Err(e) => Some(e.to_string()),
    }
}

fn remove_files(
    root: &Path,
    vcs: &atm_vcs::Vcs,
    paths: Vec<String>,
) -> Result<(Vec<String>, Vec<String>)> {
    let mut tracked = Vec::new();
    let mut removed = Vec::new();
    for path in paths {
        let was_tracked = vcs.tracked(&ProjectPath::parse(&path)?) == Some(true);
        let full = root.join(&path);
        let gone = if full.is_dir() {
            std::fs::remove_dir_all(&full)
        } else {
            std::fs::remove_file(&full)
        };
        gone.map_err(|e| Error::failed(format!("{path}: {e}")))?;
        if was_tracked {
            tracked.push(path.clone());
        }
        removed.push(path);
    }
    Ok((tracked, removed))
}

#[cfg(test)]
mod tests;
