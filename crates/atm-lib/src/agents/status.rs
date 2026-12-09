//! What is installed where: per harness and scope, each skill's state, the tools found, and the tools that would list
//! atm's skills twice.

use std::path::Path;

use atm_common::PathText;
use atm_common::skills::SKILLS;
use serde_json::{Value, json};

use super::install::{entry_path, is_link, lexists, read_record, read_skill, target};
use super::{HARNESSES, UserFolders, skill_text};

/// Per harness and scope: whether one of its tools is installed here, and each skill's state where it reads them:
/// linked, copied, missing, stale (a copy of another version, or a link whose skill is gone) or "not atm's".
/// `project_dir` adds that project's. Each report is {harness, label, detected, scope, folder, version, skills,
/// tools: [{tool, label, detected}], duplicates: [the tools found here that list atm's skills twice, from this folder
/// and another they read]}.
#[must_use]
pub fn skills_status(
    folders: &UserFolders,
    project_dir: Option<&Path>,
    version: &str,
) -> Vec<Value> {
    let record = read_record(folders);
    let home = folders.home.as_path();
    let mut report: Vec<Value> = Vec::new();
    for h in HARNESSES {
        let mut scopes: Vec<Option<&Path>> = vec![None];
        if project_dir.is_some() {
            scopes.push(project_dir);
        }
        for where_ in scopes {
            let Some((folder, scope)) = target(h, where_, home) else {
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
                .map(|t| json!({"tool": t.id, "label": t.label, "detected": t.detected(home)}))
                .collect();
            report.push(json!({
                "harness": h.id,
                "label": h.label,
                "detected": h.detected(home),
                "scope": scope,
                "folder": folder.shown(),
                "version": version,
                "skills": skills,
                "tools": tools,
                "duplicates": [],
            }));
        }
    }
    mark_duplicates(&mut report, home);
    report
}

/// Whether atm's skills are in the report's folder (linked, copied or stale).
fn has_skills(report: &Value) -> bool {
    report["skills"].as_array().is_some_and(|s| {
        s.iter()
            .any(|s| matches!(s["state"].as_str(), Some("linked" | "copied" | "stale")))
    })
}

/// Fill each report's `duplicates`: the tools found in `home` that read its folder and another of the same scope,
/// atm's skills being in both.
fn mark_duplicates(report: &mut [Value], home: &Path) {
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
                .filter(|t| {
                    t.detected(home) && t.also.iter().any(|other| filled(other, &r["scope"]))
                })
                .map(|t| t.label)
                .collect()
        })
        .collect();
    for (r, labels) in report.iter_mut().zip(marks) {
        r["duplicates"] = json!(labels);
    }
}

#[cfg(test)]
mod tests;
