//! Opening a project's store from a folder in it (ADR-003 §4): the project's config file says which store it uses,
//! and this factory builds it. Finding the project (walking up to `.agentic-task-manager/`, a linked worktree's main
//! copy) is the store's own business, so it happens here, behind the factory.

use std::path::{Path, PathBuf};

use atm_common::{ConfigValues, Error, PathText, Result, TASK_DIR};

use crate::Store;
use crate::jsongit::JsonGitStore;
use crate::jsongit::paths::{check_task_folder, find_paths};

/// The project's config file (ADR-013 §5), in its `.agentic-task-manager/` folder: `key = value` lines, read before
/// any store is chosen, the same for everyone working on the project.
pub const CONFIG_FILE: &str = "config";
/// The key naming the project's store.
pub const STORE_KEY: &str = "store";
/// The key naming the project's version control.
pub const VCS_KEY: &str = "vcs";
/// The store a project uses when its config file names none.
pub const DEFAULT_STORE: &str = "json-git";
/// The version control a project uses when its config file names none.
pub const DEFAULT_VCS: &str = "git";
/// The stores atm knows.
pub const STORES: [&str; 1] = [DEFAULT_STORE];
/// A config file larger than this is refused unread.
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// A project's configuration (ADR-013 §5), the same for everyone working on it: which store and which version control
/// it uses, as its config file says (the defaults without one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectConfig {
    /// The store (`json-git`).
    pub store: String,
    /// The version control (`git`).
    pub vcs: String,
    /// The keys its file has that this atm doesn't know (a newer atm's, or a typo): kept out of the way, named by
    /// `atm doctor`.
    pub unknown_keys: Vec<String>,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        Self {
            store: DEFAULT_STORE.into(),
            vcs: DEFAULT_VCS.into(),
            unknown_keys: Vec::new(),
        }
    }
}

/// The config file a project gets when it has none (`atm db migrate`): the defaults, said.
#[must_use]
pub fn default_config_text() -> String {
    format!(
        "# This project's atm configuration (ADR-013): the same for everyone working on it.\n\
         # Where its tasks are kept, and its version control.\n\
         {STORE_KEY} = {DEFAULT_STORE}\n\
         {VCS_KEY} = {DEFAULT_VCS}\n"
    )
}

/// The configuration in the task folder `dir`, the defaults when it has no config file.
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
    Ok(ProjectConfig {
        store: values.get(STORE_KEY).unwrap_or(DEFAULT_STORE).to_string(),
        vcs: values.get(VCS_KEY).unwrap_or(DEFAULT_VCS).to_string(),
        unknown_keys: values.unknown_keys(&[STORE_KEY, VCS_KEY]),
    })
}

/// A project's store, opened from a folder in it, with where the project is and what its settings say.
pub struct ProjectStore {
    /// The store its configuration names, opened on the project's root.
    pub store: Box<dyn Store>,
    /// The project's root: its working copy's top folder.
    pub root: PathBuf,
    /// Its configuration.
    pub config: ProjectConfig,
}

/// Open the store of the project at or above `cwd`, as its config file says (JSON-in-git without one). With
/// `tolerant`, a malformed task file is read as far as it can be, saying what is wrong instead of refusing it (T-377).
/// Nothing is read but the configuration until the project's data is asked for.
///
/// # Errors
/// The task folder's checks (a symlink, or one leading outside the project), an unusable config file, a store atm
/// doesn't know.
pub fn open(cwd: &Path, tolerant: bool) -> Result<ProjectStore> {
    let paths = find_paths(cwd)?;
    // The folder's checks run on every open, so a file linked after the paths were found is refused too
    check_task_folder(&paths.root, &paths.dir)?;
    let config = read_config(&paths.dir)?;
    if !STORES.contains(&config.store.as_str()) {
        return Err(Error::Invalid(format!(
            "{}: the store {:?} isn't one atm knows ({})",
            paths.dir.join(CONFIG_FILE).shown(),
            config.store,
            STORES.join(", ")
        )));
    }
    let root = paths.root.clone();
    let store: Box<dyn Store> = if tolerant {
        Box::new(JsonGitStore::tolerant(paths))
    } else {
        Box::new(JsonGitStore::new(paths))
    };
    Ok(ProjectStore {
        store,
        root,
        config,
    })
}

/// Where the project at `root` keeps its config file.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(TASK_DIR).join(CONFIG_FILE)
}

#[cfg(test)]
mod tests;
