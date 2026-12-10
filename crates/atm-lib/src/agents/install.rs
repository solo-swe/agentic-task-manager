//! The skills written and linked or copied where each harness reads them, what was written recorded, and removed by
//! that record.

use std::fs;
use std::path::{Path, PathBuf};

use atm_common::PathText;
use atm_common::home::{absolute, ensure_home, write_text_atomic};
use atm_common::py::to_json;
use atm_common::skills::SKILLS;
use atm_common::{Error, Result};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{Harness, UserFolders, skill_text, to_install, to_uninstall};

/// Where atm records what it installed, in its state folder.
const RECORD: &str = "agents.json";

fn record_path(folders: &UserFolders) -> PathBuf {
    folders.state.join(RECORD)
}

/// What install wrote: the record's entries, each with its `path`.
pub(super) fn read_record(folders: &UserFolders) -> Vec<Map<String, Value>> {
    let data = fs::read_to_string(record_path(folders))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    data.and_then(|d| d.get("installed").cloned())
        .and_then(|i| i.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_object().cloned())
        .filter(|e| e.get("path").is_some_and(Value::is_string))
        .collect()
}

pub(super) fn entry_path(entry: &Map<String, Value>) -> &str {
    entry
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn write_record(folders: &UserFolders, mut entries: Vec<Map<String, Value>>) -> Result<()> {
    ensure_home(&folders.state)
        .map_err(|e| Error::failed(format!("can't make {}: {e}", folders.state.shown())))?;
    entries.sort_by(|a, b| entry_path(a).cmp(entry_path(b)));
    let installed: Vec<Value> = entries.into_iter().map(Value::Object).collect();
    let path = record_path(folders);
    write_text_atomic(&path, &(to_json(&json!({"installed": installed})) + "\n"))
        .map_err(|e| Error::failed(format!("can't write {}: {e}", path.shown())))
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::failed(format!("{}: {e}", path.shown()))
}

fn write_skill(folder: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(folder).map_err(io(folder))?;
    let file = folder.join("SKILL.md");
    fs::write(&file, text).map_err(io(&file))
}

pub(super) fn read_skill(folder: &Path) -> Option<String> {
    fs::read_to_string(folder.join("SKILL.md")).ok()
}

pub(super) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

pub(super) fn lexists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn remove(path: &Path) -> Result<()> {
    if is_link(path) || path.is_file() {
        // A link to a folder is a directory entry on Windows
        fs::remove_file(path)
            .or_else(|_| fs::remove_dir(path))
            .map_err(io(path))
    } else if path.is_dir() {
        fs::remove_dir_all(path).map_err(io(path))
    } else {
        Ok(())
    }
}

fn link(source: &Path, path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(source, path)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(source, path)
    }
}

/// Where a harness reads skills: the folder, and the scope (`user` or `project`); none for a project whose folder is
/// another harness's.
pub(super) fn target(
    harness: &Harness,
    project_dir: Option<&Path>,
    home: &Path,
) -> Option<(PathBuf, &'static str)> {
    match project_dir {
        Some(project) => harness
            .project_dir
            .map(|dir| (absolute(project).join(dir), "project")),
        None => Some((home.join(harness.user_dir), "user")),
    }
}

fn same_place(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// What `install_skills` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillInstallReport {
    /// The skills written or found as they should be.
    pub written: Vec<WrittenSkill>,
    /// The folders left alone: in the way, and not atm's.
    pub refused: Vec<RefusedFolder>,
}

/// A skill where a harness reads it, after an install: `--json` serves it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WrittenSkill {
    pub harness: &'static str,
    pub skill: &'static str,
    pub path: String,
    pub how: SkillCopy,
    pub action: SkillAction,
}

/// How a skill is where a harness reads it: a link to the user's copy in atm's folder, or a copy of its own (a
/// project's, `--copy`, or a harness that doesn't follow links).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillCopy {
    Link,
    Copy,
}

impl SkillCopy {
    /// As it is recorded and said.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Copy => "copy",
        }
    }
}

/// What an install did to a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillAction {
    Installed,
    Updated,
    /// It was there as it should be.
    Unchanged,
}

impl SkillAction {
    /// As `atm agents install` says it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Installed => "installed",
            Self::Updated => "updated",
            Self::Unchanged => "unchanged",
        }
    }
}

/// A folder an install left alone, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RefusedFolder {
    pub path: String,
    pub reason: &'static str,
}

/// Write the skills for the harnesses and link or copy them where each reads them: the user's folder, or
/// `project_dir`'s with a project. `harness` names one (or a tool that reads it); without it, those installed by
/// default and those whose tools are in the user's home folder. Idempotent; a folder in the way that atm didn't write
/// is refused, not replaced.
///
/// # Errors
/// `Invalid` for a harness atm doesn't know; a folder or file that can't be written.
pub fn install_skills(
    folders: &UserFolders,
    harness: Option<&str>,
    project_dir: Option<&Path>,
    copy: bool,
    version: &str,
) -> Result<SkillInstallReport> {
    let mut record = read_record(folders);
    let mut written = Vec::new();
    let mut refused = Vec::new();
    for h in to_install(harness, &folders.home)? {
        let Some((folder, scope)) = target(h, project_dir, &folders.home) else {
            continue;
        };
        let source_root = folders.state.join("skills").join(h.id);
        for (name, core) in SKILLS {
            let text = skill_text(h, name, core);
            let source = source_root.join(name);
            if scope == "user" && read_skill(&source).as_deref() != Some(text.as_str()) {
                write_skill(&source, &text)?;
            }
            let path = folder.join(name);
            let key = path.shown();
            let mut how = if copy || scope == "project" || !h.links {
                SkillCopy::Copy
            } else {
                SkillCopy::Link
            };
            let ours = record.iter().any(|e| entry_path(e) == key);
            let exists = lexists(&path);
            if exists && !ours {
                refused.push(RefusedFolder {
                    path: key,
                    reason: "is there already, and atm didn't put it there",
                });
                continue;
            }
            let action = if (how == SkillCopy::Link && is_link(&path) && same_place(&path, &source))
                || (how == SkillCopy::Copy
                    && !is_link(&path)
                    && read_skill(&path).as_deref() == Some(text.as_str()))
            {
                SkillAction::Unchanged
            } else {
                remove(&path)?;
                fs::create_dir_all(&folder).map_err(io(&folder))?;
                // No links here (a file system or platform without them): a copy does
                if how == SkillCopy::Link && link(&source, &path).is_err() {
                    how = SkillCopy::Copy;
                }
                if how == SkillCopy::Copy {
                    write_skill(&path, &text)?;
                }
                if exists {
                    SkillAction::Updated
                } else {
                    SkillAction::Installed
                }
            };
            let entry = json!({"path": key, "harness": h.id, "skill": name, "how": how.name(), "scope": scope, "version": version});
            record.retain(|e| entry_path(e) != key);
            record.push(entry.as_object().cloned().unwrap_or_default());
            written.push(WrittenSkill {
                harness: h.id,
                skill: name,
                path: key,
                how,
                action,
            });
        }
    }
    write_record(folders, record)?;
    Ok(SkillInstallReport { written, refused })
}

/// Remove what install wrote for the harnesses (and, with a project, only that project's): the links or copies, and
/// the user's copies in atm's folder. Returns the paths removed.
///
/// # Errors
/// `Invalid` for a harness atm doesn't know; something that can't be removed.
pub fn uninstall_skills(
    folders: &UserFolders,
    harness: Option<&str>,
    project_dir: Option<&Path>,
) -> Result<Vec<String>> {
    let wanted: Vec<&str> = to_uninstall(harness)?.into_iter().map(|h| h.id).collect();
    let project =
        // `/`: the paths recorded are as atm shows them, on every platform
        project_dir.map(|p| format!("{}/", absolute(p).shown()));
    let mut removed = Vec::new();
    let mut kept = Vec::new();
    for entry in read_record(folders) {
        let in_harness = entry
            .get("harness")
            .and_then(Value::as_str)
            .is_some_and(|h| wanted.contains(&h));
        let in_scope = in_harness
            && match &project {
                None => entry.get("scope").and_then(Value::as_str) == Some("user"),
                Some(prefix) => entry_path(&entry).starts_with(prefix.as_str()),
            };
        if !in_scope {
            kept.push(entry);
            continue;
        }
        let path = PathBuf::from(entry_path(&entry));
        if lexists(&path) {
            remove(&path)?;
            removed.push(entry_path(&entry).to_string());
        }
    }
    if project.is_none() {
        for h in &wanted {
            let source_root = folders.state.join("skills").join(h);
            if source_root.is_dir() {
                fs::remove_dir_all(&source_root).map_err(io(&source_root))?;
            }
        }
    }
    write_record(folders, kept)?;
    Ok(removed)
}

#[cfg(test)]
mod tests;
