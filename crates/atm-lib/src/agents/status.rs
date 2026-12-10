//! What is installed where: per harness and scope, each skill's state, the tools found, and the tools that would list
//! atm's skills twice.

use std::path::Path;

use atm_common::PathText;
use atm_common::skills::SKILLS;
use serde::Serialize;
use serde_json::Value;

use super::install::{entry_path, is_link, lexists, read_record, read_skill, target};
use super::{HARNESSES, UserFolders, skill_text};

/// Where one harness reads skills in one scope, and what is there (`atm agents status`; `--json` serves it as it is).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HarnessSkills {
    pub harness: &'static str,
    pub label: &'static str,
    /// Whether one of its tools is installed here.
    pub detected: bool,
    /// `user` or `project`.
    pub scope: &'static str,
    pub folder: String,
    /// The atm asking, whose skills a copy is compared with.
    pub version: String,
    pub skills: Vec<PlacedSkill>,
    pub tools: Vec<ToolPresence>,
    /// The tools found here that list atm's skills twice: from this folder and another they read.
    pub duplicates: Vec<&'static str>,
}

impl HarnessSkills {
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

/// One of atm's skills where a harness reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlacedSkill {
    pub skill: &'static str,
    pub path: String,
    pub state: SkillState,
    /// The atm version that installed it, as recorded; none when atm didn't, or the record has none.
    pub version: Option<String>,
}

/// What is where a harness reads a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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

/// One of a harness's tools, and whether it is installed here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ToolPresence {
    pub tool: &'static str,
    pub label: &'static str,
    pub detected: bool,
}

/// Per harness and scope, the user's and with `project_dir` that project's: where it reads skills and what is there.
#[must_use]
pub fn skills_status(
    folders: &UserFolders,
    project_dir: Option<&Path>,
    version: &str,
) -> Vec<HarnessSkills> {
    let record = read_record(folders);
    let home = folders.home.as_path();
    let mut report: Vec<HarnessSkills> = Vec::new();
    for h in HARNESSES {
        let mut scopes: Vec<Option<&Path>> = vec![None];
        if project_dir.is_some() {
            scopes.push(project_dir);
        }
        for where_ in scopes {
            let Some((folder, scope)) = target(h, where_, home) else {
                continue;
            };
            let skills: Vec<PlacedSkill> = SKILLS
                .iter()
                .map(|(name, core)| {
                    let path = folder.join(name);
                    let key = path.shown();
                    let entry = record.iter().find(|e| entry_path(e) == key);
                    let state = if !lexists(&path) {
                        SkillState::Missing
                    } else if entry.is_none() {
                        SkillState::NotAtms
                    } else if read_skill(&path).as_deref()
                        != Some(skill_text(h, name, core).as_str())
                    {
                        SkillState::Stale
                    } else if is_link(&path) {
                        SkillState::Linked
                    } else {
                        SkillState::Copied
                    };
                    let installed = entry
                        .and_then(|e| e.get("version"))
                        .and_then(Value::as_str)
                        .map(String::from);
                    PlacedSkill {
                        skill: name,
                        path: key,
                        state,
                        version: installed,
                    }
                })
                .collect();
            let tools = h
                .tools
                .iter()
                .map(|t| ToolPresence {
                    tool: t.id,
                    label: t.label,
                    detected: t.detected(home),
                })
                .collect();
            report.push(HarnessSkills {
                harness: h.id,
                label: h.label,
                detected: h.detected(home),
                scope,
                folder: folder.shown(),
                version: version.to_string(),
                skills,
                tools,
                duplicates: Vec::new(),
            });
        }
    }
    mark_duplicates(&mut report, home);
    report
}

/// Fill each report's `duplicates`: the tools found in `home` that read its folder and another of the same scope,
/// atm's skills being in both.
fn mark_duplicates(report: &mut [HarnessSkills], home: &Path) {
    let filled = |id: &str, scope: &str| {
        report
            .iter()
            .any(|r| r.harness == id && r.scope == scope && r.has_skills())
    };
    let marks: Vec<Vec<&'static str>> = report
        .iter()
        .map(|r| {
            let Some(h) = HARNESSES.iter().find(|h| r.harness == h.id) else {
                return Vec::new();
            };
            if !r.has_skills() {
                return Vec::new();
            }
            h.tools
                .iter()
                .filter(|t| t.detected(home) && t.also.iter().any(|other| filled(other, r.scope)))
                .map(|t| t.label)
                .collect()
        })
        .collect();
    for (r, labels) in report.iter_mut().zip(marks) {
        r.duplicates = labels;
    }
}

#[cfg(test)]
mod tests;
