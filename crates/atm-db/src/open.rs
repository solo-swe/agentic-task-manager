//! A project's configuration (ADR-003 §4, ADR-013 §5, ATM-929): its config file at the project's root
//! ([`project_config`]), and which store it names ([`StoreKind`], by its `store` key). Each store is opened by its own
//! opener, given what it needs by atm-lib, which builds a project's parts; this module knows none of them.

use std::path::{Path, PathBuf};

use atm_common::project_config::{REVIEWS_KEY, STORE_KEY, VCS_KEY};
use atm_common::{ConfigValues, Error, PathText, ProjectConfig, Result, TASK_DIR};

use crate::folder::check_task_folder;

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

/// The configuration of the project at `root` (the project's root, as its version control names it for a folder in
/// it): its config file's (the defaults without one), and the root. The config file is read there, never looked for
/// elsewhere. The task folder's check runs here, so a project in a symlinked task folder is refused before anything of
/// it is built; and a store its file names that atm doesn't know is refused naming the file.
///
/// # Errors
/// The task folder's check (a symlink, or one leading outside the project), an unusable config file, a store atm
/// doesn't know.
pub fn project_config(root: &Path) -> Result<ProjectConfig> {
    let dir = root.join(TASK_DIR);
    check_task_folder(root, &dir)?;
    let config = read_config(&dir)?;
    StoreKind::of(&config)
        .map_err(|e| Error::Invalid(format!("{}: {e}", dir.join(CONFIG_FILE).shown())))?;
    Ok(config.at(root))
}

/// Where the project at `root` keeps its config file.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(TASK_DIR).join(CONFIG_FILE)
}

#[cfg(test)]
mod tests;
