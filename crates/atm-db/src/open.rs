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

/// `text`, a config file's, with each of `values` set: a key's line replaced where it has one (its first; later ones
/// for the same key dropped), else added at the end. Every other line, comments too, stays as it was.
#[must_use]
pub fn with_values(text: &str, values: &[(&str, &str)]) -> String {
    let key_of = |line: &str| {
        let line = line.trim();
        (!line.starts_with('#'))
            .then(|| line.split_once('=').map(|(key, _)| key.trim().to_string()))
            .flatten()
    };
    let mut set = vec![false; values.len()];
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match key_of(line).and_then(|key| values.iter().position(|(k, _)| *k == key)) {
            Some(at) if set[at] => {}
            Some(at) => {
                set[at] = true;
                lines.push(format!("{} = {}", values[at].0, values[at].1));
            }
            None => lines.push(line.to_string()),
        }
    }
    for (at, (key, value)) in values.iter().enumerate() {
        if !set[at] {
            lines.push(format!("{key} = {value}"));
        }
    }
    lines.join("\n") + "\n"
}

/// Set `values` in the config file of the project at `root` ([`with_values`]), the file made when there is none.
/// Whether it changed: a file that says them already is left as it is.
///
/// # Errors
/// The task folder's check, a config file that can't be read (as [`read_config`] refuses one), or written.
pub fn write_config_values(root: &Path, values: &[(&str, &str)]) -> Result<bool> {
    let dir = root.join(TASK_DIR);
    check_task_folder(root, &dir)?;
    read_config(&dir)?;
    std::fs::create_dir_all(&dir).map_err(|e| Error::failed(format!("{}: {e}", dir.shown())))?;
    let file = dir.join(CONFIG_FILE);
    let held = std::fs::read_to_string(&file).ok();
    let text = with_values(held.as_deref().unwrap_or_default(), values);
    if held.as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    atm_common::home::write_text_atomic(&file, &text)
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
    Ok(true)
}

#[cfg(test)]
mod tests;
