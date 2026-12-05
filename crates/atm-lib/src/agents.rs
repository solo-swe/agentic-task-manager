//! Installing atm's skills into the agent harnesses (T-442, docs/better-way-to-distribute-atm.md §3, §5): the Python
//! atm's `lib/agents.py`.
//!
//! The skills of this atm's version are written once per harness into atm's state folder
//! (`<state>/skills/<harness>/<skill>/SKILL.md`) and linked from the folder each harness reads its skills from;
//! copied there instead with `copy`, where a link can't be made, and always for a project (whose copy is committed for
//! a team, so it can't point into one person's home folder). What install wrote is recorded (`<state>/agents.json`),
//! so uninstall removes exactly that and status can say what is missing or stale. A folder atm didn't write is never
//! touched.
//!
//! Harnesses are a table of the folders they read (T-413): several tools read the same one (Codex, Copilot, Cursor,
//! `OpenCode` and Gemini CLI all read `~/.agents/skills`), so atm installs into a folder once, whichever of its tools
//! was named, and status says which tools read each folder, and which of them would list atm's skills twice.

use std::fs;

use atm_common::PathText;
use std::path::{Path, PathBuf};

use atm_common::home::{absolute, ensure_home, in_home, state_dir, write_text_atomic};
use atm_common::py::to_json;
use atm_common::skills::{SKILLS, claude_code_allowed_tools};
use atm_common::{Error, Result};
use serde_json::{Value, json};

use crate::project::Project;

const RECORD: &str = "agents.json";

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
    fn detected(&self) -> bool {
        in_home(self.detect).exists()
    }
}

impl Harness {
    /// Whether one of its tools is installed here.
    fn detected(&self) -> bool {
        self.tools.iter().any(Tool::detected)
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

/// The harnesses to install into: the one named, else those installed by default and those whose tools are here.
fn to_install(harness: Option<&str>) -> Result<Vec<&'static Harness>> {
    match harness {
        None => Ok(HARNESSES
            .iter()
            .filter(|h| h.default || h.detected())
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

fn record_path() -> PathBuf {
    state_dir().join(RECORD)
}

/// What install wrote: the record's entries, each with its `path`.
fn read_record() -> Vec<serde_json::Map<String, Value>> {
    let data = fs::read_to_string(record_path())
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

fn entry_path(entry: &serde_json::Map<String, Value>) -> &str {
    entry
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn write_record(mut entries: Vec<serde_json::Map<String, Value>>) -> Result<()> {
    let home = state_dir();
    ensure_home(&home).map_err(|e| Error::failed(format!("can't make {}: {e}", home.shown())))?;
    entries.sort_by(|a, b| entry_path(a).cmp(entry_path(b)));
    let installed: Vec<Value> = entries.into_iter().map(Value::Object).collect();
    write_text_atomic(
        &record_path(),
        &(to_json(&json!({"installed": installed})) + "\n"),
    )
    .map_err(|e| Error::failed(format!("can't write {}: {e}", record_path().shown())))
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::failed(format!("{}: {e}", path.shown()))
}

fn write_skill(folder: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(folder).map_err(io(folder))?;
    let file = folder.join("SKILL.md");
    fs::write(&file, text).map_err(io(&file))
}

fn read_skill(folder: &Path) -> Option<String> {
    fs::read_to_string(folder.join("SKILL.md")).ok()
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

fn lexists(path: &Path) -> bool {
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
fn target(harness: &Harness, project_dir: Option<&Path>) -> Option<(PathBuf, &'static str)> {
    match project_dir {
        Some(project) => harness
            .project_dir
            .map(|dir| (absolute(project).join(dir), "project")),
        None => Some((in_home(harness.user_dir), "user")),
    }
}

fn same_place(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// What `install_skills` did: `written` [{harness, skill, path, how, action}] (action: installed, updated or
/// unchanged) and `refused` [{path, reason}] (a folder in the way that atm didn't write).
#[derive(Debug, Clone, PartialEq)]
pub struct SkillInstallReport {
    /// The skills written or found as they should be.
    pub written: Vec<Value>,
    /// The folders left alone.
    pub refused: Vec<Value>,
}

/// Write the skills for the harnesses and link or copy them where each reads them: the user's folder, or
/// `project_dir`'s with a project. `harness` names one (or a tool that reads it); without it, those installed by
/// default and those whose tools are here. Idempotent; a folder in the way that atm didn't write is refused, not
/// replaced.
///
/// # Errors
/// `Invalid` for a harness atm doesn't know; a folder or file that can't be written.
pub fn install_skills(
    harness: Option<&str>,
    project_dir: Option<&Path>,
    copy: bool,
    version: &str,
) -> Result<SkillInstallReport> {
    let mut record = read_record();
    let mut written = Vec::new();
    let mut refused = Vec::new();
    for h in to_install(harness)? {
        let Some((folder, scope)) = target(h, project_dir) else {
            continue;
        };
        let source_root = state_dir().join("skills").join(h.id);
        for (name, core) in SKILLS {
            let text = skill_text(h, name, core);
            let source = source_root.join(name);
            if scope == "user" && read_skill(&source).as_deref() != Some(text.as_str()) {
                write_skill(&source, &text)?;
            }
            let path = folder.join(name);
            let key = path.shown();
            let mut how = if copy || scope == "project" || !h.links {
                "copy"
            } else {
                "link"
            };
            let ours = record.iter().any(|e| entry_path(e) == key);
            let exists = lexists(&path);
            if exists && !ours {
                refused.push(
                    json!({"path": key, "reason": "is there already, and atm didn't put it there"}),
                );
                continue;
            }
            let action = if (how == "link" && is_link(&path) && same_place(&path, &source))
                || (how == "copy"
                    && !is_link(&path)
                    && read_skill(&path).as_deref() == Some(text.as_str()))
            {
                "unchanged"
            } else {
                remove(&path)?;
                fs::create_dir_all(&folder).map_err(io(&folder))?;
                // No links here (a file system or platform without them): a copy does
                if how == "link" && link(&source, &path).is_err() {
                    how = "copy";
                }
                if how == "copy" {
                    write_skill(&path, &text)?;
                }
                if exists { "updated" } else { "installed" }
            };
            let entry = json!({"path": key, "harness": h.id, "skill": name, "how": how, "scope": scope, "version": version});
            record.retain(|e| entry_path(e) != key);
            record.push(entry.as_object().cloned().unwrap_or_default());
            written.push(
                json!({"harness": h.id, "skill": name, "path": key, "how": how, "action": action}),
            );
        }
    }
    write_record(record)?;
    Ok(SkillInstallReport { written, refused })
}

/// Remove what install wrote for the harnesses (and, with a project, only that project's): the links or copies, and
/// the user's copies in atm's folder. Returns the paths removed.
///
/// # Errors
/// `Invalid` for a harness atm doesn't know; something that can't be removed.
pub fn uninstall_skills(harness: Option<&str>, project_dir: Option<&Path>) -> Result<Vec<String>> {
    let wanted: Vec<&str> = to_uninstall(harness)?.into_iter().map(|h| h.id).collect();
    let project =
        // `/`: the paths recorded are as atm shows them, on every platform
        project_dir.map(|p| format!("{}/", absolute(p).shown()));
    let mut removed = Vec::new();
    let mut kept = Vec::new();
    for entry in read_record() {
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
            let source_root = state_dir().join("skills").join(h);
            if source_root.is_dir() {
                fs::remove_dir_all(&source_root).map_err(io(&source_root))?;
            }
        }
    }
    write_record(kept)?;
    Ok(removed)
}

/// Per harness and scope: whether one of its tools is installed here, and each skill's state where it reads them:
/// linked, copied, missing, stale (a copy of another version, or a link whose skill is gone) or "not atm's".
/// `project_dir` adds that project's. Each report is {harness, label, detected, scope, folder, version, skills,
/// tools: [{tool, label, detected}], duplicates: [the tools found here that list atm's skills twice, from this folder
/// and another they read]}.
#[must_use]
pub fn skills_status(project_dir: Option<&Path>, version: &str) -> Vec<Value> {
    let record = read_record();
    let mut report: Vec<Value> = Vec::new();
    for h in HARNESSES {
        let mut scopes: Vec<Option<&Path>> = vec![None];
        if project_dir.is_some() {
            scopes.push(project_dir);
        }
        for where_ in scopes {
            let Some((folder, scope)) = target(h, where_) else {
                continue;
            };
            let skills: Vec<Value> = SKILLS
                .iter()
                .map(|(name, core)| {
                    let path = folder.join(name);
                    let key = path.shown();
                    let entry = record.iter().find(|e| entry_path(e) == key);
                    let state = if !lexists(&path) {
                        "missing"
                    } else if entry.is_none() {
                        "not atm's"
                    } else if read_skill(&path).as_deref()
                        != Some(skill_text(h, name, core).as_str())
                    {
                        "stale"
                    } else if is_link(&path) {
                        "linked"
                    } else {
                        "copied"
                    };
                    let installed = entry
                        .and_then(|e| e.get("version"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    json!({"skill": name, "path": key, "state": state, "version": installed})
                })
                .collect();
            let tools: Vec<Value> = h
                .tools
                .iter()
                .map(|t| json!({"tool": t.id, "label": t.label, "detected": t.detected()}))
                .collect();
            report.push(json!({
                "harness": h.id,
                "label": h.label,
                "detected": h.detected(),
                "scope": scope,
                "folder": folder.shown(),
                "version": version,
                "skills": skills,
                "tools": tools,
                "duplicates": [],
            }));
        }
    }
    mark_duplicates(&mut report);
    report
}

/// Whether atm's skills are in the report's folder (linked, copied or stale).
fn has_skills(report: &Value) -> bool {
    report["skills"].as_array().is_some_and(|s| {
        s.iter()
            .any(|s| matches!(s["state"].as_str(), Some("linked" | "copied" | "stale")))
    })
}

/// Fill each report's `duplicates`: the tools found here that read its folder and another of the same scope, atm's
/// skills being in both.
fn mark_duplicates(report: &mut [Value]) {
    let filled = |id: &str, scope: &Value| {
        report
            .iter()
            .any(|r| r["harness"] == id && r["scope"] == *scope && has_skills(r))
    };
    let marks: Vec<Vec<&str>> = report
        .iter()
        .map(|r| {
            let Some(h) = HARNESSES.iter().find(|h| r["harness"] == h.id) else {
                return Vec::new();
            };
            if !has_skills(r) {
                return Vec::new();
            }
            h.tools
                .iter()
                .filter(|t| t.detected() && t.also.iter().any(|other| filled(other, &r["scope"])))
                .map(|t| t.label)
                .collect()
        })
        .collect();
    for (r, labels) in report.iter_mut().zip(marks) {
        r["duplicates"] = json!(labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_code_gets_its_pre_approvals_in_the_frontmatter() {
        let (name, core) = SKILLS[0];
        let text = skill_text(&HARNESSES[0], name, core);
        let tools = claude_code_allowed_tools(name).unwrap();
        assert!(text.contains(&format!("\nallowed-tools: {tools}\n---\n")));
        assert!(text.starts_with(&format!("---\nname: {name}\n")));
    }

    #[test]
    fn a_skill_without_a_closing_frontmatter_is_left_as_it_is() {
        assert_eq!(
            skill_text(&HARNESSES[0], SKILLS[0].0, "no frontmatter"),
            "no frontmatter"
        );
    }

    #[test]
    fn an_unknown_harness_names_the_known_ones() {
        assert_eq!(
            to_install(Some("nope")).unwrap_err(),
            Error::Invalid(
                "no harness 'nope' (atm knows: claude, agents, antigravity, codex, copilot, cursor, opencode, gemini)"
                    .into()
            )
        );
        assert_eq!(to_uninstall(None).unwrap().len(), HARNESSES.len());
    }

    #[test]
    fn a_tool_names_the_folder_it_reads() {
        for (tool, harness) in [
            ("codex", "agents"),
            ("cursor", "agents"),
            ("agents", "agents"),
            ("antigravity", "antigravity"),
            ("claude", "claude"),
        ] {
            assert_eq!(to_install(Some(tool)).unwrap()[0].id, harness, "{tool}");
        }
    }

    #[test]
    fn only_claude_code_gets_the_pre_approvals() {
        let (name, core) = SKILLS[0];
        for h in &HARNESSES[1..] {
            assert_eq!(skill_text(h, name, core), core, "{}", h.id);
        }
    }

    #[test]
    fn every_tool_id_is_unique_and_no_folder_is_written_twice_for_a_project() {
        let ids: Vec<&str> = harness_ids().into_iter().map(|(id, _)| id).collect();
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len());
        let project: Vec<&str> = HARNESSES.iter().filter_map(|h| h.project_dir).collect();
        let unique: std::collections::BTreeSet<&str> = project.iter().copied().collect();
        assert_eq!(unique.len(), project.len());
    }
}
