//! A project's store (ADR-003 §4, ADR-013 §5, ATM-929): which one its configuration names ([`StoreKind`], by its
//! `store` key), built by [`open_store`]; and the configuration of the project in a folder, as its config file says
//! ([`folder_config`]), for the scheme that opens projects in folders. Finding the project (walking up to
//! `.agentic-task-manager/`, a linked worktree's main copy) is the JSON-in-git store's own business, so it happens here.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::project_config::{
    REVIEWS_KEY, STORE_DATABASE_KEY, STORE_KEY, STORE_SYNC_INTERVAL_KEY, VCS_KEY,
};
use atm_common::{Collection, ConfigValues, Error, PathText, ProjectConfig, Result, TASK_DIR};

use crate::folder::check_task_folder;
use crate::git::Git;
use crate::jsongit::JsonGitStore;
use crate::jsongit::local::JsonGitLocalRecord;
use crate::jsongit::paths::{Paths, find_paths};
use crate::sidedb::{DatabaseName, SidedbStore, SyncInterval};
use crate::{LocalRecord, Store};

/// The project's config file (ADR-013 §5), in its `.agentic-task-manager/` folder: `key = value` lines, read before
/// any store is chosen, the same for everyone working on the project.
pub const CONFIG_FILE: &str = "config";
/// A config file larger than this is refused unread.
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// The stores atm knows, by the name a project's configuration gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreKind {
    /// The task files in the project's folder, carried by git (`json-git`): the default.
    JsonGit,
    /// sidedb's items in a database of the clone, synced through a ref of their own (`sidedb`, ADR-017).
    Sidedb,
}

impl StoreKind {
    /// Every kind, by name.
    pub const ALL: [Self; 2] = [Self::JsonGit, Self::Sidedb];

    /// Its name in a configuration.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::JsonGit => "json-git",
            Self::Sidedb => "sidedb",
        }
    }

    /// The kind `config` names (its `store` key), the default when it names none.
    ///
    /// # Errors
    /// `Invalid` for a name atm doesn't know, naming those it does.
    pub fn of(config: &ProjectConfig) -> Result<Self> {
        let Some(name) = config.get(STORE_KEY) else {
            return Ok(Self::JsonGit);
        };
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| {
                let known: Vec<&str> = Self::ALL.iter().map(|k| k.name()).collect();
                Error::Invalid(format!(
                    "the store {name:?} isn't one atm knows ({})",
                    known.join(", ")
                ))
            })
    }
}

/// The config file a project gets when it has none (`atm db migrate`): the defaults, said.
#[must_use]
pub fn default_config_text() -> String {
    format!(
        "# This project's atm configuration (ADR-013): the same for everyone working on it.\n\
         # Where its tasks are kept, its version control, and where its reviews are kept.\n\
         {STORE_KEY} = {}\n\
         {VCS_KEY} = git\n\
         {REVIEWS_KEY} = folder\n",
        StoreKind::JsonGit.name()
    )
}

/// The configuration in the task folder `dir`: its config file's values; none without one.
///
/// # Errors
/// A config file that is a link, too large, unreadable, or not `key = value` lines.
pub fn read_config(dir: &Path) -> Result<ProjectConfig> {
    let file = dir.join(CONFIG_FILE);
    let Ok(meta) = std::fs::symlink_metadata(&file) else {
        return Ok(ProjectConfig::default());
    };
    let refuse = |why: &str| Error::Invalid(format!("{}: {why}", file.shown()));
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(refuse(
            "not a plain file (atm doesn't follow links in the task folder)",
        ));
    }
    if meta.len() > MAX_CONFIG_BYTES {
        return Err(refuse("too large for a config file"));
    }
    let text = std::fs::read_to_string(&file).map_err(|e| refuse(&e.to_string()))?;
    let values = ConfigValues::parse(&text).map_err(|e| refuse(&e.to_string()))?;
    Ok(ProjectConfig::of(values))
}

/// The configuration of the project at or above `folder`: its config file's (the defaults without one), and its root.
/// The task folder's checks run here, so a project in a symlinked task folder is refused before anything of it is
/// built; and a store its file names that atm doesn't know is refused naming the file. Its working copy runs `git`.
///
/// # Errors
/// No project there, the task folder's checks (a symlink, or one leading outside the project), an unusable config
/// file, a store atm doesn't know.
pub fn folder_config(folder: &Path, git: &Git) -> Result<ProjectConfig> {
    let paths = find_paths(folder, git)?;
    check_task_folder(&paths.root, &paths.dir)?;
    let config = read_config(&paths.dir)?;
    StoreKind::of(&config)
        .map_err(|e| Error::Invalid(format!("{}: {e}", paths.dir.join(CONFIG_FILE).shown())))?;
    Ok(config.at(&paths.root))
}

/// The store `config` names, of the project at its root, opened on `collection` (ADR-019: each collection a store of
/// its own); with `tolerant`, a malformed task file is read as far as it can be, saying what is wrong instead of
/// refusing it (T-377). Nothing is read until the project's data is asked for. Its working copy runs `git`.
///
/// # Errors
/// A store atm doesn't know; a configuration that says no root; the task folder's checks (run on every open, so a file
/// linked after the configuration was read is refused too).
pub fn open_store(
    config: &ProjectConfig,
    collection: Collection,
    tolerant: bool,
    git: &Git,
) -> Result<Box<dyn Store>> {
    let kind = StoreKind::of(config)?;
    let paths = folder_paths(config, kind, git)?.of_collection(collection);
    // The inbox stays in its files beside a project's sidedb store until it is kept there too (ATM-1164)
    Ok(match (kind, collection) {
        (StoreKind::Sidedb, Collection::Tasks) => Box::new(
            SidedbStore::open(paths, DatabaseName::of(config.get(STORE_DATABASE_KEY)))?
                .syncing_every(sync_interval(config)),
        ),
        _ if tolerant => Box::new(JsonGitStore::tolerant(paths)),
        _ => Box::new(JsonGitStore::new(paths)),
    })
}

/// The sync interval `config` sets (`store.sync_interval`): none when it sets none, or a value that isn't one, read as
/// missing (`atm doctor` names it, [`sync_interval_problem`]).
#[must_use]
pub fn sync_interval(config: &ProjectConfig) -> Option<SyncInterval> {
    SyncInterval::parse(config.get(STORE_SYNC_INTERVAL_KEY)?).ok()
}

/// What is wrong with the sync interval `config` sets, in `atm doctor`'s words; none when it sets none or a good one.
#[must_use]
pub fn sync_interval_problem(config: &ProjectConfig) -> Option<String> {
    let text = config.get(STORE_SYNC_INTERVAL_KEY)?;
    SyncInterval::parse(text)
        .err()
        .map(|e| format!("{STORE_SYNC_INTERVAL_KEY}: {e}"))
}

/// The files of the project `config` says, for a store of `kind`, the task folder's checks run.
fn folder_paths(config: &ProjectConfig, kind: StoreKind, git: &Git) -> Result<Paths> {
    let root = config.root().ok_or_else(|| {
        Error::Invalid(format!(
            "the configuration of a store `{}` says no root",
            kind.name()
        ))
    })?;
    let paths = find_paths(&root, git)?;
    check_task_folder(&paths.root, &paths.dir)?;
    Ok(paths)
}

/// The local record ([`LocalRecord`], ATM-1079) of the project `config` says, kept where its store keeps it: for
/// `json-git`, the claims store of the project's clone. Its working copy runs `git`.
///
/// # Errors
/// As [`open_store`]: a store atm doesn't know, no root, the task folder's checks.
pub fn open_local_record(config: &ProjectConfig, git: &Git) -> Result<Arc<dyn LocalRecord>> {
    // The sidedb store's claims stay on the machine as the JSON store's do, until a task's worker syncs with it (A7)
    let kind = StoreKind::of(config)?;
    Ok(Arc::new(JsonGitLocalRecord::new(folder_paths(
        config, kind, git,
    )?)))
}

/// Where the project at `root` keeps its config file.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(TASK_DIR).join(CONFIG_FILE)
}

#[cfg(test)]
mod tests;
