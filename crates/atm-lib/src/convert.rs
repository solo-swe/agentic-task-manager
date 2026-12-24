//! `atm db convert` (ATM-1086; ADR-017 §1, docs/git-ref-store-design.md §3.3): a project's task data, its inbox and its
//! reviews moved from one store to the other, both ways. Every item each store holds is carried, the archive's too (the
//! items store keeps none: archived tasks become items like any other), and every review whole, its drafts and the
//! recorded rewrites. The configuration then names the new stores, the old stores' files leave the working tree, and
//! one commit records it; the items store syncs, so its remote has the data. Going back writes the files again; the
//! data ref stays on the remote, so nothing is lost.
//!
//! A clone that hadn't pulled the move meets a task file left in its task folder (the items store names it as a
//! problem, refusing every command until it is carried over): converting to the items store again carries what that
//! file and the review folder hold that the store hadn't, or holds older, then removes them.

use std::collections::HashMap;
use std::path::Path;

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::project_config::{REVIEWS_KEY, STORE_KEY};
use atm_common::review::ReviewRef;
use atm_common::{
    ARCHIVE_FILE, Collection, Error, ProjectConfig, ProjectPath, ProjectRecord, Result, TASK_DIR,
    TASKS_FILE, Task,
};
use atm_db::{JsonGitStore, SidedbStore, Store};
use atm_review::folder::REVIEWS_DIR;
use atm_review::open::ReviewStoreKind;
use atm_review::store::UnreadableReview;
use atm_review::{ReviewFilter, ReviewStore, RewriteRecording};

use crate::project::Project;

/// The store a project's data moves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StoreTarget {
    /// The items store (`sidedb`), its reviews in a database of its own (ADR-017).
    Sidedb,
    /// The task files (`json-git`), its reviews in the task folder's `reviews/`.
    JsonGit,
}

impl StoreTarget {
    /// The target `name` says: its store's key.
    ///
    /// # Errors
    /// `Invalid` for a name that isn't one, naming those that are.
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            n if n == SidedbStore::KEY => Ok(Self::Sidedb),
            n if n == JsonGitStore::KEY => Ok(Self::JsonGit),
            _ => Err(Error::Invalid(format!(
                "--to {}: atm converts to {} or {}",
                atm_common::quote::quoted(name),
                SidedbStore::KEY,
                JsonGitStore::KEY
            ))),
        }
    }

    /// Its store's key, as a project's configuration names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sidedb => SidedbStore::KEY,
            Self::JsonGit => JsonGitStore::KEY,
        }
    }

    /// The review store that goes with it.
    #[must_use]
    pub fn reviews(self) -> ReviewStoreKind {
        match self {
            Self::Sidedb => ReviewStoreKind::Sidedb,
            Self::JsonGit => ReviewStoreKind::Folder,
        }
    }

    /// `config` naming it and its review store.
    fn configured(self, config: &ProjectConfig) -> ProjectConfig {
        config
            .clone()
            .with(STORE_KEY, self.name())
            .with(REVIEWS_KEY, self.reviews().name())
    }
}

/// How the data carried meets what the target holds already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrying {
    /// The source is the truth: the target ends holding exactly its items (a project moved from one store to the
    /// other; an items store kept from an earlier move holds older data).
    Replace,
    /// What the target hasn't, or holds an older version of, is taken from the source, and the rest stays (a clone's
    /// files left from before the move, carried over once).
    Merge,
}

/// What `atm db convert` did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Conversion {
    /// The store the data is on now.
    pub to: StoreTarget,
    /// The tasks carried, and the inbox's items.
    pub tasks: usize,
    pub inbox: usize,
    /// The reviews carried, and the rewrites recorded.
    pub reviews: usize,
    pub rewrites: usize,
    /// The files it removed from the working tree, from the project's root.
    pub removed: Vec<String>,
    /// The commit that records it.
    pub commit: Option<String>,
    /// Why the stores couldn't sync, when they couldn't: the data is kept, and goes at their next sync.
    pub sync_failed: Option<String>,
}

/// Every item `store` holds, of each collection, its archive's too, in one record with its settings.
///
/// # Errors
/// The store can't be read.
pub fn everything(store: &dyn Store) -> Result<ProjectRecord> {
    let record = store.record()?;
    let mut tasks = record.tasks().to_vec();
    tasks.extend(store.list_archived()?.into_iter().cloned());
    Ok(record.with_tasks(tasks))
}

/// `held` with `from`'s tasks it hasn't, or holds older (by their update), in their place: its others as they are.
fn merged(held: &[Task], from: &[Task]) -> Vec<Task> {
    let mut tasks = held.to_vec();
    let at: HashMap<_, _> = held
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.id().map(|id| (id.clone(), i)))
        .collect();
    for task in from {
        match task.id().and_then(|id| at.get(id)) {
            Some(&i) if task.updated_at() > tasks[i].updated_at() => tasks[i] = task.clone(),
            Some(_) => {}
            None => tasks.push(task.clone()),
        }
    }
    tasks
}

/// Write `record`'s items into `target` as `carrying` says, its settings too when it replaces; the target's data made
/// first when it has none. The tasks carried and the inbox's items.
///
/// # Errors
/// What the target refuses, or can't write.
pub fn carry_tasks(
    record: &ProjectRecord,
    target: &mut dyn Store,
    carrying: Carrying,
) -> Result<(usize, usize)> {
    if !target.exists() {
        target.create(&record.with_tasks(Vec::new()))?;
    }
    let mut written = Vec::new();
    target.change(&mut |work| {
        let tasks = match carrying {
            Carrying::Replace => record.tasks().to_vec(),
            Carrying::Merge => merged(work.record.tasks(), record.tasks()),
        };
        work.record = match carrying {
            Carrying::Replace => record.with_tasks(tasks),
            Carrying::Merge => work.record.with_tasks(tasks),
        };
        written = work.record.tasks().to_vec();
        Ok(())
    })?;
    let inbox = written
        .iter()
        .filter(|t| t.collection() == Collection::Inbox)
        .count();
    Ok((written.len() - inbox, inbox))
}

/// Keep `source`'s reviews in `target`, each whole, as `carrying` says (merging, one `target` holds updated as late or
/// later stays), and record its rewrites. The reviews carried and the rewrites recorded.
///
/// # Errors
/// Either store can't be read, or `target` written.
pub fn carry_reviews(
    source: &dyn ReviewStore,
    target: &mut dyn ReviewStore,
    carrying: Carrying,
) -> Result<(usize, usize)> {
    let mut reviews = 0;
    for review in source.list(&ReviewFilter::default())? {
        if carrying == Carrying::Merge
            && let Ok(held) = target.review(&ReviewRef(review.identity().id.0.clone()))
            && held.data().updated >= review.data().updated
        {
            continue;
        }
        target.import(review)?;
        reviews += 1;
    }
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

/// The paths of the task folder's files a store keeps (the task files and their archives, the inbox's, the reviews'
/// folder), from the project's root, that `root` has.
fn store_files(root: &Path) -> Vec<String> {
    [
        TASKS_FILE,
        ARCHIVE_FILE,
        INBOX_FILE,
        INBOX_ARCHIVE_FILE,
        REVIEWS_DIR,
    ]
    .iter()
    .map(|name| format!("{TASK_DIR}/{name}"))
    .filter(|path| std::fs::symlink_metadata(root.join(path)).is_ok())
    .collect()
}

/// `atm db convert --to <to>`: `project`'s data moved to `to`'s stores (or, on them already, a task file left from
/// before the move carried over), its configuration naming them, the old stores' files removed, one commit made.
///
/// # Errors
/// A project not in git, or on `to` already with nothing left over; what a store refuses; the commit.
pub fn convert(project: &Project, to: StoreTarget) -> Result<Conversion> {
    let root = project
        .root()
        .ok_or_else(|| Error::Invalid("atm db convert works on a project in a folder".into()))?
        .to_path_buf();
    let vcs = project
        .vcs()
        .ok_or_else(|| Error::Invalid("atm db convert works on a project in git".into()))?;
    let config = project.config().clone();
    let on_target = crate::stores::store_key(&config) == to.name()
        && ReviewStoreKind::of(&config)? == to.reviews();
    let left_over = root.join(TASK_DIR).join(TASKS_FILE).is_file();
    let (carrying, source_config) = match (on_target, to, left_over) {
        (false, _, _) => (Carrying::Replace, config.clone()),
        (true, StoreTarget::Sidedb, true) => {
            (Carrying::Merge, StoreTarget::JsonGit.configured(&config))
        }
        (true, _, _) => {
            return Err(Error::Invalid(format!(
                "this project's data is on {} already",
                to.name()
            )));
        }
    };
    let target_config = to.configured(&config);
    let runtime = project.runtime();
    let open_reviews = |config: &ProjectConfig| {
        atm_review::open::open(
            config,
            std::sync::Arc::clone(runtime.clock()),
            runtime.git().clone(),
        )
    };
    let source_reviews = open_reviews(&source_config)?;
    refuse_unreadable(&source_reviews.unreadable()?)?;
    let stores = runtime.stores();
    let source = stores.open_store(crate::stores::store_key(&source_config), &source_config)?;
    let record = everything(&*source)?;
    drop(source);
    let mut target = stores.open_store(to.name(), &target_config)?;
    let (tasks, inbox) = carry_tasks(&record, &mut *target, carrying)?;
    let mut target_reviews = open_reviews(&target_config)?;
    let (reviews, rewrites) = carry_reviews(&source_reviews, &mut target_reviews, carrying)?;
    let config_changed = atm_db::open::write_config_values(
        &root,
        &[(STORE_KEY, to.name()), (REVIEWS_KEY, to.reviews().name())],
    )?;
    let sync_failed = target
        .sync()
        .and_then(|()| target_reviews.sync())
        .err()
        .map(|e| e.to_string());
    // Only what changed is committed: a task file left over that git never tracked, carried with the configuration as
    // it was, leaves nothing to commit
    let mut paths = Vec::new();
    if config_changed {
        paths.push(format!("{TASK_DIR}/{}", atm_db::open::CONFIG_FILE));
    }
    let mut removed = Vec::new();
    if to == StoreTarget::Sidedb {
        for path in store_files(&root) {
            let tracked = vcs.tracked(&ProjectPath::parse(&path)?) == Some(true);
            let full = root.join(&path);
            let gone = if full.is_dir() {
                std::fs::remove_dir_all(&full)
            } else {
                std::fs::remove_file(&full)
            };
            gone.map_err(|e| Error::failed(format!("{path}: {e}")))?;
            if tracked {
                paths.push(path.clone());
            }
            removed.push(path);
        }
    } else {
        paths.extend(store_files(&root));
    }
    let paths: Vec<ProjectPath> = paths
        .iter()
        .map(|p| ProjectPath::parse(p))
        .collect::<Result<_>>()?;
    let message = format!("chore: atm db convert --to {}", to.name());
    let commit = if paths.is_empty() {
        None
    } else {
        Some(vcs.commit(&paths, &message)?.to_string())
    };
    Ok(Conversion {
        to,
        tasks,
        inbox,
        reviews,
        rewrites,
        removed,
        commit,
        sync_failed,
    })
}

#[cfg(test)]
mod tests;
