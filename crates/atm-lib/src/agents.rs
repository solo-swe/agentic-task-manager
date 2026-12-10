//! Installing atm's skills into the agent harnesses (T-442, docs/better-way-to-distribute-atm.md §3, §5): the Python
//! atm's `lib/agents.py`.
//!
//! The skills of this atm's version are written once per harness into atm's state folder
//! (`<state>/skills/<harness>/<skill>/SKILL.md`) and linked from the folder each harness reads its skills from;
//! copied there instead with `copy`, where a link can't be made, and always for a project (whose copy is committed for
//! a team, so it can't point into one person's home folder). What install wrote is recorded (`<state>/agents.json`),
//! so uninstall removes exactly that and status can say what is missing or stale ([`install`], [`status`]). A folder
//! atm didn't write is never touched.
//!
//! Harnesses are a table of the folders they read (T-413): several tools read the same one (Codex, Copilot, Cursor,
//! `OpenCode` and Gemini CLI all read `~/.agents/skills`), so atm installs into a folder once, whichever of its tools
//! was named, and status says which tools read each folder, and which of them would list atm's skills twice.

mod install;
mod status;

pub use install::{
    RefusedFolder, SkillAction, SkillCopy, SkillInstallReport, WrittenSkill, install_skills,
    uninstall_skills,
};
pub use status::{HarnessSkills, PlacedSkill, SkillState, ToolPresence, skills_status};

use std::path::{Path, PathBuf};

use atm_common::skills::claude_code_allowed_tools;
use atm_common::{Error, Result};

use crate::project::Project;

/// A user's folders atm installs skills in: their home folder, where the harnesses read the user's skills and their
/// tools leave their traces, and atm's state folder, where atm keeps its copies and the record of what it wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserFolders {
    /// The user's home folder.
    pub home: PathBuf,
    /// atm's state folder.
    pub state: PathBuf,
}

impl UserFolders {
    /// The folders of the user running atm (`HOME`, `ATM_STATE_DIR`, else the platform's).
    #[must_use]
    pub fn of_user() -> Self {
        Self {
            // As `in_home` names it without one: `~`
            home: atm_common::home::home_dir().unwrap_or_else(|| PathBuf::from("~")),
            state: atm_common::home::state_dir(),
        }
    }
}

/// A tool that reads a harness folder's skills.
#[derive(Debug)]
pub struct Tool {
    /// Its ID (`--harness` takes it too).
    pub id: &'static str,
    /// Its name, for people.
    pub label: &'static str,
    /// What it leaves in the home folder once installed and run (atm says so; installing doesn't need it).
    detect: &'static str,
    /// The other harness folders it also reads, listing atm's skills twice when atm is in both.
    also: &'static [&'static str],
}

/// A folder agent harnesses read skills from, and the tools that read it: what atm installs into.
#[derive(Debug)]
pub struct Harness {
    /// Its ID (`--harness`).
    pub id: &'static str,
    /// Its name, for people.
    pub label: &'static str,
    /// Where it reads the user's skills, in the home folder.
    user_dir: &'static str,
    /// Where it reads a project's skills, from the project's root (none when another harness's folder is the same).
    project_dir: Option<&'static str>,
    /// Whether it reads `allowed-tools` in a skill's frontmatter.
    allowed_tools: bool,
    /// Whether it follows symlinked skill folders.
    links: bool,
    /// Whether `atm agents install` without `--harness` installs into it even when none of its tools is found.
    default: bool,
    /// The tools that read it.
    pub tools: &'static [Tool],
}

/// The harnesses atm knows, as the tools' versions tried in T-413 read them (docs/better-way-to-distribute-atm.md §5).
pub static HARNESSES: &[Harness] = &[
    Harness {
        id: "claude",
        label: "Claude Code",
        user_dir: ".claude/skills",
        project_dir: Some(".claude/skills"),
        allowed_tools: true,
        links: true,
        default: true,
        tools: &[Tool {
            id: "claude",
            label: "Claude Code",
            detect: ".claude",
            also: &[],
        }],
    },
    Harness {
        id: "agents",
        label: "Codex, Copilot, Cursor, OpenCode and Gemini CLI",
        user_dir: ".agents/skills",
        project_dir: Some(".agents/skills"),
        allowed_tools: false,
        links: true,
        default: true,
        tools: &[
            Tool {
                id: "codex",
                label: "Codex",
                detect: ".codex",
                also: &[],
            },
            Tool {
                id: "copilot",
                label: "Copilot CLI",
                detect: ".copilot",
                also: &[],
            },
            Tool {
                id: "cursor",
                label: "Cursor",
                detect: ".cursor",
                also: &["claude"],
            },
            // It reads ~/.claude/skills too, but lists a skill once by its name
            Tool {
                id: "opencode",
                label: "OpenCode",
                detect: ".config/opencode",
                also: &[],
            },
            Tool {
                id: "gemini",
                label: "Gemini CLI",
                detect: ".gemini/settings.json",
                also: &[],
            },
        ],
    },
    Harness {
        id: "antigravity",
        label: "Antigravity",
        user_dir: ".gemini/config/skills",
        // A project's are in .agents/skills, the agents harness's
        project_dir: None,
        allowed_tools: false,
        links: true,
        default: false,
        tools: &[Tool {
            id: "antigravity",
            label: "Antigravity CLI",
            detect: ".gemini/antigravity-cli",
            also: &[],
        }],
    },
];

impl Tool {
    /// Whether it is installed in the user's home folder `home`.
    fn detected(&self, home: &Path) -> bool {
        home.join(self.detect).exists()
    }
}

impl Harness {
    /// Whether one of its tools is installed in the user's home folder `home`.
    fn detected(&self, home: &Path) -> bool {
        self.tools.iter().any(|t| t.detected(home))
    }
}

/// The project's folder, for `--project`: its working copy (where its task folder is).
#[must_use]
pub fn project_folder(project: &Project) -> Option<PathBuf> {
    project.store().working_copy().map(Path::to_path_buf)
}

/// The IDs `--harness` takes: each harness's, then each tool's that isn't one already.
#[must_use]
pub fn harness_ids() -> Vec<(&'static str, &'static str)> {
    let mut ids: Vec<(&str, &str)> = HARNESSES.iter().map(|h| (h.id, h.label)).collect();
    for h in HARNESSES {
        for t in h.tools {
            if !ids.iter().any(|(id, _)| *id == t.id) {
                ids.push((t.id, t.label));
            }
        }
    }
    ids
}

/// The harness `id` names: a harness, or the one a tool reads.
fn named(id: &str) -> Result<&'static Harness> {
    HARNESSES
        .iter()
        .find(|h| h.id == id)
        .or_else(|| {
            HARNESSES
                .iter()
                .find(|h| h.tools.iter().any(|t| t.id == id))
        })
        .ok_or_else(|| {
            let known: Vec<&str> = harness_ids().into_iter().map(|(id, _)| id).collect();
            Error::Invalid(format!(
                "no harness '{id}' (atm knows: {})",
                known.join(", ")
            ))
        })
}

/// The harnesses to install into: the one named, else those installed by default and those whose tools are in the
/// user's home folder `home`.
fn to_install(harness: Option<&str>, home: &Path) -> Result<Vec<&'static Harness>> {
    match harness {
        None => Ok(HARNESSES
            .iter()
            .filter(|h| h.default || h.detected(home))
            .collect()),
        Some(id) => named(id).map(|h| vec![h]),
    }
}

/// The harnesses to uninstall from: the one named, else all of them.
fn to_uninstall(harness: Option<&str>) -> Result<Vec<&'static Harness>> {
    match harness {
        None => Ok(HARNESSES.iter().collect()),
        Some(id) => named(id).map(|h| vec![h]),
    }
}

/// A skill's `SKILL.md` as this harness gets it: the portable core, with Claude Code's pre-approved commands added to
/// its frontmatter for Claude Code.
#[must_use]
pub fn skill_text(harness: &Harness, name: &str, text: &str) -> String {
    match claude_code_allowed_tools(name).filter(|t| harness.allowed_tools && !t.is_empty()) {
        Some(tools) => match text.split_once("\n---\n") {
            Some((head, body)) => format!("{head}\nallowed-tools: {tools}\n---\n{body}"),
            None => text.to_string(),
        },
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests;
