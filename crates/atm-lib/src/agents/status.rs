//! What is installed where: per skill folder and scope, each skill's state, the harnesses found, and the harnesses that
//! would list atm's skills twice.

use std::path::Path;

use atm_common::PathText;
use atm_common::skills::{SKILLS, Skill};
use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use super::install::{is_link, lexists, read_skill};
use super::record::{RecordedSkill, SkillRecord};
use super::{AgentHarness, Harnesses, SKILL_FOLDERS, SkillFolder, SkillScope, UserFolders};

/// A skill folder in one scope, and what is there (`atm agents status`). `--json` serves it as atm always has, for the
/// dashboard and the app: `{harness, label, detected, scope, folder, version, skills, tools, duplicates}`, the folder
/// by its ID and name, its path as `folder`, its harnesses as `tools`, and the duplicates by their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSkills {
    pub folder: &'static SkillFolder,
    pub scope: SkillScope,
    pub path: String,
    /// Whether one of its harnesses is installed here.
    pub detected: bool,
    /// The atm asking, whose skills a copy is compared with.
    pub version: String,
    pub skills: Vec<PlacedSkill>,
    pub harnesses: Vec<HarnessPresence>,
    /// The harnesses found here that list atm's skills twice: from this folder and another they read.
    pub duplicates: Vec<&'static AgentHarness>,
}

impl FolderSkills {
    /// Whether atm's skills are in its folder (linked, copied or stale).
    fn has_skills(&self) -> bool {
        self.skills.iter().any(|s| {
            matches!(
                s.state,
                SkillState::Linked | SkillState::Copied | SkillState::Stale
            )
        })
    }
}

impl Serialize for FolderSkills {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let duplicates: Vec<&str> = self.duplicates.iter().map(|h| h.label).collect();
        let mut s = serializer.serialize_struct("FolderSkills", 9)?;
        s.serialize_field("harness", self.folder)?;
        s.serialize_field("label", self.folder.label)?;
        s.serialize_field("detected", &self.detected)?;
        s.serialize_field("scope", &self.scope)?;
        s.serialize_field("folder", &self.path)?;
        s.serialize_field("version", &self.version)?;
        s.serialize_field("skills", &self.skills)?;
        s.serialize_field("tools", &self.harnesses)?;
        s.serialize_field("duplicates", &duplicates)?;
        s.end()
    }
}

// Its TypeScript type, as its `Serialize` writes it
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "FolderSkills")]
    struct ServedFolderSkills {
        /// The skill folder's ID.
        harness: String,
        label: String,
        detected: bool,
        scope: SkillScope,
        /// Its path.
        folder: String,
        version: String,
        skills: Vec<PlacedSkill>,
        tools: Vec<HarnessPresence>,
        /// The harnesses' names.
        duplicates: Vec<String>,
    }
    impl specta::Type for FolderSkills {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedFolderSkills as specta::Type>::definition(types)
        }
    }
};

/// One of atm's skills in a skill folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct PlacedSkill {
    pub skill: &'static Skill,
    pub path: String,
    pub state: SkillState,
    /// The atm version that installed it, as recorded; none when atm didn't, or the record has none.
    pub version: Option<String>,
}

/// What is where a skill folder holds a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub enum SkillState {
    #[serde(rename = "missing")]
    Missing,
    /// Something atm didn't put there.
    #[serde(rename = "not atm's")]
    NotAtms,
    /// A copy of another version, or a link whose skill is gone.
    #[serde(rename = "stale")]
    Stale,
    #[serde(rename = "linked")]
    Linked,
    #[serde(rename = "copied")]
    Copied,
}

impl SkillState {
    /// As `atm agents status` says it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::NotAtms => "not atm's",
            Self::Stale => "stale",
            Self::Linked => "linked",
            Self::Copied => "copied",
        }
    }
}

/// One of a skill folder's harnesses, and whether it is installed here: served as `{tool, label, detected}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarnessPresence {
    pub harness: &'static AgentHarness,
    pub detected: bool,
}

impl Serialize for HarnessPresence {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("HarnessPresence", 3)?;
        s.serialize_field("tool", self.harness)?;
        s.serialize_field("label", self.harness.label)?;
        s.serialize_field("detected", &self.detected)?;
        s.end()
    }
}

// Its TypeScript type, as its `Serialize` writes it
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "HarnessPresence")]
    struct ServedHarnessPresence {
        /// The harness's ID.
        tool: String,
        label: String,
        detected: bool,
    }
    impl specta::Type for HarnessPresence {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedHarnessPresence as specta::Type>::definition(types)
        }
    }
};

/// The state of `skill` at `path` in `folder`, by the record's `entry` for that path, if any.
fn state_of(
    folder: &SkillFolder,
    skill: &Skill,
    path: &Path,
    entry: Option<&RecordedSkill>,
) -> SkillState {
    if !lexists(path) {
        SkillState::Missing
    } else if entry.is_none() {
        SkillState::NotAtms
    } else if read_skill(path).as_deref() != Some(folder.text_of(skill).as_str()) {
        SkillState::Stale
    } else if is_link(path) {
        SkillState::Linked
    } else {
        SkillState::Copied
    }
}

impl Harnesses {
    /// Per skill folder and scope, the user's and with `project_dir` that project's: where it is and what is there.
    #[must_use]
    pub fn status(&self, project_dir: Option<&Path>, version: &str) -> Vec<FolderSkills> {
        skills_status(&self.folders, project_dir, version)
    }
}

/// [`Harnesses::status`], in its folders.
fn skills_status(
    folders: &UserFolders,
    project_dir: Option<&Path>,
    version: &str,
) -> Vec<FolderSkills> {
    let record = SkillRecord::read(folders);
    let home = folders.home.as_path();
    let mut report: Vec<FolderSkills> = Vec::new();
    for skill_folder in SKILL_FOLDERS {
        let mut scopes: Vec<Option<&Path>> = vec![None];
        if project_dir.is_some() {
            scopes.push(project_dir);
        }
        for where_ in scopes {
            let Some((folder, scope)) = skill_folder.place(where_, home) else {
                continue;
            };
            let skills: Vec<PlacedSkill> = SKILLS
                .iter()
                .map(|skill| {
                    let path = folder.join(skill.name);
                    let key = path.shown();
                    let entry = record.at(&key);
                    PlacedSkill {
                        skill,
                        state: state_of(skill_folder, skill, &path, entry),
                        path: key,
                        version: entry.and_then(RecordedSkill::version).map(String::from),
                    }
                })
                .collect();
            let harnesses = skill_folder
                .harnesses
                .iter()
                .map(|harness| HarnessPresence {
                    harness,
                    detected: harness.is_installed(home),
                })
                .collect();
            report.push(FolderSkills {
                folder: skill_folder,
                scope,
                path: folder.shown(),
                detected: skill_folder.is_read_here(home),
                version: version.to_string(),
                skills,
                harnesses,
                duplicates: Vec::new(),
            });
        }
    }
    mark_duplicates(&mut report);
    report
}

/// Fill each report's `duplicates`: the harnesses found that read its folder and another of the same scope, atm's
/// skills being in both.
fn mark_duplicates(report: &mut [FolderSkills]) {
    let filled = |id: &str, scope: SkillScope| {
        report
            .iter()
            .any(|r| r.folder.id == id && r.scope == scope && r.has_skills())
    };
    let marks: Vec<Vec<&'static AgentHarness>> = report
        .iter()
        .map(|r| {
            if !r.has_skills() {
                return Vec::new();
            }
            r.harnesses
                .iter()
                .filter(|p| p.detected && p.harness.also.iter().any(|other| filled(other, r.scope)))
                .map(|p| p.harness)
                .collect()
        })
        .collect();
    for (r, harnesses) in report.iter_mut().zip(marks) {
        r.duplicates = harnesses;
    }
}

#[cfg(test)]
mod tests;
