//! Installing atm's skills where the agent harnesses read them (T-442, docs/better-way-to-distribute-atm.md §3, §5).
//!
//! The skills of this atm's version ([`Skill`]) are written once per skill folder into atm's state folder
//! (`<state>/skills/<folder>/<skill>/SKILL.md`) and linked from the folder where harnesses read their skills; copied
//! there instead with `copy`, where a link can't be made, and always for a project (whose copy is committed for a team,
//! so it can't point into one person's home folder). What install wrote is recorded (`<state>/agents.json`), so
//! uninstall removes exactly that and status can say what is missing or stale ([`install`], [`status`]). A folder atm
//! didn't write is never touched.
//!
//! Harnesses read skills from a few shared folders (T-413): Codex, Copilot, Cursor, `OpenCode` and Gemini CLI all read
//! `~/.agents/skills`. So atm installs into a [`SkillFolder`] once, whichever of its [`AgentHarness`]es was named, and
//! status says which harnesses read each folder, and which of them would list atm's skills twice.

mod install;
mod record;
mod status;

pub use install::{RefusedFolder, SkillAction, SkillCopy, SkillInstallReport, WrittenSkill};
pub use status::{FolderSkills, HarnessPresence, PlacedSkill, SkillState};

use std::path::{Path, PathBuf};

use atm_common::home::absolute;
pub use atm_common::skills::{SKILLS, Skill};
use atm_common::{Error, Result};
use serde::{Serialize, Serializer};

use crate::AtmRuntime;
use crate::project::Project;

/// The user's agent harnesses, as the atm it runs in has them ([`crate::AtmRuntime::harnesses`]): what atm installs
/// its skills for, uninstalls them from and reports on ([`Harnesses::install`], [`Harnesses::uninstall`],
/// [`Harnesses::status`]). Where they are is theirs to know: the harnesses read skill folders in the user's home, and
/// atm keeps its copies and the record of what it wrote in its state folder; no caller is given a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harnesses {
    folders: UserFolders,
}

impl Harnesses {
    /// The harnesses of the user `runtime` runs for (a unit test's runtime is one of memory parts, so the test never
    /// reads or writes the user's).
    #[must_use]
    pub(crate) fn of(runtime: &AtmRuntime) -> Self {
        Self {
            folders: UserFolders::of(runtime),
        }
    }

    /// Claude Code's settings file, where atm's hook goes (`crate::agent_hooks`): the project's at `project`, else the
    /// user's, in the home folder.
    #[must_use]
    pub fn hooks_file(&self, project: Option<&Path>) -> PathBuf {
        crate::agent_hooks::settings_in(project.unwrap_or(&self.folders.home))
    }
}

/// Where the harnesses are, for [`Harnesses`] alone: the user's home folder, where the harnesses read the user's skills
/// and leave their traces, and atm's state folder, where atm keeps its copies and the record of what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
struct UserFolders {
    home: PathBuf,
    state: PathBuf,
}

impl UserFolders {
    /// As `runtime` has them: its environment's home folder (`~` when it names none, as `in_home_of` does), and its
    /// state folder, as atm's configuration says. The one folder atm-lib takes from the configuration (ATM-959): the
    /// skills' copies there are files the harnesses' folders link to, so they are at a path, as the harnesses' own
    /// folders are.
    fn of(runtime: &AtmRuntime) -> Self {
        Self {
            home: runtime
                .environment()
                .home_folder()
                .unwrap_or_else(|| PathBuf::from("~")),
            state: runtime.config().state_dir().to_path_buf(),
        }
    }
}

/// An agent harness that reads skills (Claude Code, Codex, Cursor, …): found by what it leaves in the home folder once
/// installed and run, and reading one skill folder, or more. Served by its ID.
#[derive(Debug, PartialEq, Eq)]
pub struct AgentHarness {
    /// Its ID: `--harness` takes it too, for the folder it reads.
    pub id: &'static str,
    /// Its name, for people.
    pub label: &'static str,
    /// What it leaves in the home folder (atm says so; installing doesn't need it).
    detect: &'static str,
    /// The other skill folders it reads, by ID, listing atm's skills twice when atm is in both.
    also: &'static [&'static str],
}

/// A folder agent harnesses read skills from, and the harnesses that read it: what atm installs into. Its settings
/// are those of every harness reading it. Served by its ID.
#[derive(Debug, PartialEq, Eq)]
pub struct SkillFolder {
    /// Its ID (`--harness`).
    pub id: &'static str,
    /// Its name, for people: the harnesses reading it.
    pub label: &'static str,
    /// Where it is for the user, in the home folder.
    user_dir: &'static str,
    /// Where it is for a project, from the project's root (none when another folder is the same there).
    project_dir: Option<&'static str>,
    /// Whether its harnesses read `allowed-tools` in a skill's frontmatter.
    allowed_tools: bool,
    /// Whether its harnesses follow symlinked skill folders.
    links: bool,
    /// Whether `atm agents install` without `--harness` installs into it even when none of its harnesses is found.
    default: bool,
    /// The harnesses that read it.
    pub harnesses: &'static [AgentHarness],
}

/// Whose skills a skill folder holds: the user's, read in every project, or one project's, committed with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SkillScope {
    User,
    Project,
}

impl SkillScope {
    /// As it is recorded and said.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project => "project",
        }
    }
}

/// The skill folders atm knows, as the harnesses' versions tried in T-413 read them
/// (docs/better-way-to-distribute-atm.md §5).
pub static SKILL_FOLDERS: &[SkillFolder] = &[
    SkillFolder {
        id: "claude",
        label: "Claude Code",
        user_dir: ".claude/skills",
        project_dir: Some(".claude/skills"),
        allowed_tools: true,
        links: true,
        default: true,
        harnesses: &[AgentHarness {
            id: "claude",
            label: "Claude Code",
            detect: ".claude",
            also: &[],
        }],
    },
    SkillFolder {
        id: "agents",
        label: "Codex, Copilot, Cursor, OpenCode and Gemini CLI",
        user_dir: ".agents/skills",
        project_dir: Some(".agents/skills"),
        allowed_tools: false,
        links: true,
        default: true,
        harnesses: &[
            AgentHarness {
                id: "codex",
                label: "Codex",
                detect: ".codex",
                also: &[],
            },
            AgentHarness {
                id: "copilot",
                label: "Copilot CLI",
                detect: ".copilot",
                also: &[],
            },
            AgentHarness {
                id: "cursor",
                label: "Cursor",
                detect: ".cursor",
                also: &["claude"],
            },
            // It reads ~/.claude/skills too, but lists a skill once by its name
            AgentHarness {
                id: "opencode",
                label: "OpenCode",
                detect: ".config/opencode",
                also: &[],
            },
            AgentHarness {
                id: "gemini",
                label: "Gemini CLI",
                detect: ".gemini/settings.json",
                also: &[],
            },
        ],
    },
    SkillFolder {
        id: "antigravity",
        label: "Antigravity",
        user_dir: ".gemini/config/skills",
        // A project's are in .agents/skills, the agents folder's
        project_dir: None,
        allowed_tools: false,
        links: true,
        default: false,
        harnesses: &[AgentHarness {
            id: "antigravity",
            label: "Antigravity CLI",
            detect: ".gemini/antigravity-cli",
            also: &[],
        }],
    },
];

impl AgentHarness {
    /// Whether it is installed in the user's home folder `home`.
    #[must_use]
    pub fn is_installed(&self, home: &Path) -> bool {
        home.join(self.detect).exists()
    }
}

impl SkillFolder {
    /// The folder `id` names: a skill folder, or the one a harness reads.
    ///
    /// # Errors
    /// `Invalid` for an ID atm doesn't know, naming those it does.
    pub fn named(id: &str) -> Result<&'static Self> {
        SKILL_FOLDERS
            .iter()
            .find(|f| f.id == id)
            .or_else(|| {
                SKILL_FOLDERS
                    .iter()
                    .find(|f| f.harnesses.iter().any(|h| h.id == id))
            })
            .ok_or_else(|| {
                let known: Vec<&str> = harness_ids().into_iter().map(|(id, _)| id).collect();
                Error::Invalid(format!(
                    "no harness '{id}' (atm knows: {})",
                    known.join(", ")
                ))
            })
    }

    /// Whether one of its harnesses is installed in the user's home folder `home`.
    #[must_use]
    pub fn is_read_here(&self, home: &Path) -> bool {
        self.harnesses.iter().any(|h| h.is_installed(home))
    }

    /// Where it is: the user's in `home`, or with `project` that project's; none for a project whose folder is another
    /// skill folder's.
    #[must_use]
    pub fn place(&self, project: Option<&Path>, home: &Path) -> Option<(PathBuf, SkillScope)> {
        match project {
            Some(project) => self
                .project_dir
                .map(|dir| (absolute(project).join(dir), SkillScope::Project)),
            None => Some((home.join(self.user_dir), SkillScope::User)),
        }
    }

    /// How a skill is put in it: a link to atm's copy for the user, where its harnesses follow links and no copy was
    /// asked for; else a copy.
    #[must_use]
    pub fn copy_for(&self, scope: SkillScope, copy: bool) -> SkillCopy {
        if copy || scope == SkillScope::Project || !self.links {
            SkillCopy::Copy
        } else {
            SkillCopy::Link
        }
    }

    /// A skill's `SKILL.md` as its harnesses get it: the portable core, with Claude Code's pre-approved commands for
    /// harnesses that read them.
    #[must_use]
    pub fn text_of(&self, skill: &Skill) -> String {
        if self.allowed_tools {
            skill.text_with_allowed_tools()
        } else {
            skill.text.to_string()
        }
    }
}

impl Serialize for AgentHarness {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id)
    }
}

impl Serialize for SkillFolder {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id)
    }
}

// Served by their IDs, as their `Serialize` has them
impl specta::Type for AgentHarness {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

impl specta::Type for SkillFolder {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        <String as specta::Type>::definition(types)
    }
}

/// The project's folder, for `--project`: its working copy (where its task folder is).
#[must_use]
pub fn project_folder(project: &Project) -> Option<PathBuf> {
    project.store().working_copy().map(Path::to_path_buf)
}

/// The IDs `--harness` takes: each skill folder's, then each harness's that isn't one already, with their names.
#[must_use]
pub fn harness_ids() -> Vec<(&'static str, &'static str)> {
    let mut ids: Vec<(&str, &str)> = SKILL_FOLDERS.iter().map(|f| (f.id, f.label)).collect();
    for f in SKILL_FOLDERS {
        for h in f.harnesses {
            if !ids.iter().any(|(id, _)| *id == h.id) {
                ids.push((h.id, h.label));
            }
        }
    }
    ids
}

/// The folders to install into: the one named, else those installed into by default and those whose harnesses are in
/// the user's home folder `home`.
fn to_install(harness: Option<&str>, home: &Path) -> Result<Vec<&'static SkillFolder>> {
    match harness {
        None => Ok(SKILL_FOLDERS
            .iter()
            .filter(|f| f.default || f.is_read_here(home))
            .collect()),
        Some(id) => SkillFolder::named(id).map(|f| vec![f]),
    }
}

/// The folders to uninstall from: the one named, else all of them.
fn to_uninstall(harness: Option<&str>) -> Result<Vec<&'static SkillFolder>> {
    match harness {
        None => Ok(SKILL_FOLDERS.iter().collect()),
        Some(id) => SkillFolder::named(id).map(|f| vec![f]),
    }
}

#[cfg(test)]
mod tests;
