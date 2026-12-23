//! The skills written and linked or copied where each harness reads them, what was written recorded, and removed by
//! that record.

use std::fs;
use std::path::{Path, PathBuf};

use atm_common::PathText;
use atm_common::home::absolute;
use atm_common::skills::{SKILLS, Skill};
use atm_common::{Error, Result};
use serde::Serialize;

use super::record::{RecordedSkill, SkillRecord};
use super::{Harnesses, SkillFolder, SkillScope, UserFolders, to_install, to_uninstall};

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

fn same_place(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// What `install_skills` did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SkillInstallReport {
    /// The skills written or found as they should be.
    pub written: Vec<WrittenSkill>,
    /// The folders left alone: in the way, and not atm's.
    pub refused: Vec<RefusedFolder>,
}

/// A skill in a skill folder, after an install: `--json` serves it as it is, the folder by its ID as `harness`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WrittenSkill {
    #[serde(rename = "harness")]
    pub folder: &'static SkillFolder,
    pub skill: &'static Skill,
    pub path: String,
    pub how: SkillCopy,
    pub action: SkillAction,
}

/// How a skill is in a skill folder: a link to the user's copy in atm's folder, or a copy of its own (a project's,
/// `--copy`, or a folder whose harnesses don't follow links).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct RefusedFolder {
    pub path: String,
    pub reason: &'static str,
}

impl Harnesses {
    /// Write the skills for the skill folders and link or copy them there: the user's folders, or `project_dir`'s with a
    /// project. `harness` names a folder (or a harness that reads it); without it, those installed into by default and
    /// those whose harnesses are in the user's home folder. Idempotent; a folder in the way that atm didn't write is
    /// refused, not replaced.
    ///
    /// # Errors
    /// `Invalid` for a harness atm doesn't know; a folder or file that can't be written.
    pub fn install(
        &self,
        harness: Option<&str>,
        project_dir: Option<&Path>,
        copy: bool,
        version: &str,
    ) -> Result<SkillInstallReport> {
        install_skills(&self.folders, harness, project_dir, copy, version)
    }

    /// Remove what install wrote in the skill folders (and, with a project, only that project's): the links or copies,
    /// and the user's copies in atm's folder. Returns the paths removed.
    ///
    /// # Errors
    /// `Invalid` for a harness atm doesn't know; something that can't be removed.
    pub fn uninstall(
        &self,
        harness: Option<&str>,
        project_dir: Option<&Path>,
    ) -> Result<Vec<String>> {
        uninstall_skills(&self.folders, harness, project_dir)
    }
}

/// [`Harnesses::install`], in its folders.
pub(super) fn install_skills(
    folders: &UserFolders,
    harness: Option<&str>,
    project_dir: Option<&Path>,
    copy: bool,
    version: &str,
) -> Result<SkillInstallReport> {
    let mut record = SkillRecord::read(folders);
    let mut written = Vec::new();
    let mut refused = Vec::new();
    for skill_folder in to_install(harness, &folders.home)? {
        let Some((folder, scope)) = skill_folder.place(project_dir, &folders.home) else {
            continue;
        };
        let source_root = folders.state.join("skills").join(skill_folder.id);
        for skill in SKILLS {
            let text = skill_folder.text_of(skill);
            let source = source_root.join(skill.name);
            if scope == SkillScope::User && read_skill(&source).as_deref() != Some(text.as_str()) {
                write_skill(&source, &text)?;
            }
            let path = folder.join(skill.name);
            let key = path.shown();
            let mut how = skill_folder.copy_for(scope, copy);
            let ours = record.at(&key).is_some();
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
                if how == SkillCopy::Link {
                    how = link(&source, &path).map_or(SkillCopy::Copy, |()| SkillCopy::Link);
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
            record.put(RecordedSkill::new(
                &key,
                skill_folder,
                skill,
                how,
                scope,
                version,
            ));
            written.push(WrittenSkill {
                folder: skill_folder,
                skill,
                path: key,
                how,
                action,
            });
        }
    }
    record.write(folders)?;
    Ok(SkillInstallReport { written, refused })
}

/// [`Harnesses::uninstall`], in its folders.
fn uninstall_skills(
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
    for entry in SkillRecord::read(folders).into_entries() {
        let in_folder = entry.folder().is_some_and(|f| wanted.contains(&f));
        let in_scope = in_folder
            && match &project {
                None => entry.scope() == Some(SkillScope::User.name()),
                Some(prefix) => entry.path().starts_with(prefix.as_str()),
            };
        if !in_scope {
            kept.push(entry);
            continue;
        }
        let path = PathBuf::from(entry.path());
        if lexists(&path) {
            remove(&path)?;
            removed.push(entry.path().to_string());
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
    SkillRecord::of(kept).write(folders)?;
    Ok(removed)
}

#[cfg(test)]
mod tests;
