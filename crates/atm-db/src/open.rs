//! A project's configuration (ADR-003 §4, ADR-013 §5, ATM-929): its config file at the project's root
//! ([`project_config`]). Which store it names (its `store` key) is opened through the [`crate::StoreRegistry`] by the
//! implementation registered under that key; this module knows none of them.

use std::path::{Path, PathBuf};

use atm_common::{ConfigValues, Error, PathText, ProjectConfig, Result, TASK_DIR};

use crate::folder::check_task_folder;

/// The project's config file (ADR-013 §5), in its `.agentic-task-manager/` folder: `key = value` lines, read before
/// any store is chosen, the same for everyone working on the project.
pub const CONFIG_FILE: &str = "config";
/// A config file larger than this is refused unread.
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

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
/// it is built.
///
/// # Errors
/// The task folder's check (a symlink, or one leading outside the project), an unusable config file.
pub fn project_config(root: &Path) -> Result<ProjectConfig> {
    let dir = root.join(TASK_DIR);
    check_task_folder(root, &dir)?;
    Ok(read_config(&dir)?.at(root))
}

/// Where the project at `root` keeps its config file.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    root.join(TASK_DIR).join(CONFIG_FILE)
}

#[cfg(test)]
mod tests;
