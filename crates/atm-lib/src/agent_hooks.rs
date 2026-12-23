//! atm's hook for Claude Code (ATM-708): unread review events put in front of the agent by the harness, so they reach
//! it whether or not it remembers to read its watch.
//!
//! `atm agents hooks install` adds one command, [`HOOK_COMMAND`], to Claude Code's settings (the user's
//! `~/.claude/settings.json`, or a project's `.claude/settings.json`) for three events: `UserPromptSubmit` and
//! `PostToolUse` add the agent's unread review events to its context, `Stop` keeps it from ending its reply while there
//! are some ([`hook_answer`]). Only on the user's command, never from a skill; it adds and removes its own entries only,
//! every other setting kept as it was (docs/security-architecture.md, I35). The command runs atm alone.
//!
//! The settings are Claude Code's file, edited in place as JSON: whatever else it holds, in its order, and a part of it
//! that isn't as expected is left alone or refused by itself, never the whole file; so it is read as JSON values, the
//! one place outside a JSON store and `--json` answers that atm keeps them (ATM-1190).

mod answer;

pub use answer::{HookAnswer, HookContext, hook_answer};

use std::path::{Path, PathBuf};

use atm_common::pathtext::PathText;
use atm_common::{Error, Result};
use serde_json::{Map, Value, json};

/// The one command atm's hook runs: it reads the hook's input on stdin (`atm review inbox --hook`).
pub const HOOK_COMMAND: &str = "atm review inbox --hook";

/// The Claude Code events atm's hook is on.
pub const HOOK_EVENTS: [&str; 3] = ["UserPromptSubmit", "PostToolUse", "Stop"];

/// How long Claude Code lets the hook run, in seconds: it reads the reviews' files, no network.
const HOOK_TIMEOUT_SECS: u64 = 10;

/// What Claude Code gives the hook on stdin: the event, the session, and the folder it runs in. Each read leniently:
/// a field that isn't text is none, and an input that isn't Claude Code's has none of them.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct HookInput {
    #[serde(default, deserialize_with = "atm_common::lenient")]
    pub hook_event_name: Option<String>,
    #[serde(default, deserialize_with = "atm_common::lenient")]
    pub session_id: Option<String>,
    #[serde(default, deserialize_with = "atm_common::lenient")]
    pub cwd: Option<String>,
}

impl HookInput {
    /// The input `text` is: none of its fields when it isn't a JSON object.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        serde_json::from_str::<Self>(text)
            .ok()
            .filter(|_| text.trim_start().starts_with('{'))
            .unwrap_or_default()
    }
}

/// Claude Code's settings file in `folder` (a project's, or the user's home folder): `.claude/settings.json`.
#[must_use]
pub fn settings_in(folder: &Path) -> PathBuf {
    folder.join(".claude").join("settings.json")
}

/// The settings as they are: none when the file isn't there. A file that isn't a JSON object is refused, never
/// overwritten: it is the user's.
fn read_settings(file: &Path) -> Result<Map<String, Value>> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(Error::failed(format!("{}: {e}", file.shown()))),
    };
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(&text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(Error::Invalid(format!(
            "{}: not a JSON object; atm leaves it alone",
            file.shown()
        ))),
    }
}

fn write_settings(file: &Path, settings: &Map<String, Value>) -> Result<()> {
    file.parent().map_or(Ok(()), |dir| {
        std::fs::create_dir_all(dir).map_err(|e| Error::failed(format!("{}: {e}", dir.shown())))
    })?;
    let text = serde_json::to_string_pretty(&Value::Object(settings.clone()))
        .map_err(|e| Error::failed(e.to_string()))?;
    atm_common::home::write_text_atomic(file, &format!("{text}\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

/// Whether a hook entry (one command) is atm's.
fn is_ours(hook: &Value) -> bool {
    hook["command"].as_str() == Some(HOOK_COMMAND)
}

/// Whether an event's groups have atm's command.
fn has_ours(groups: &Value) -> bool {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .any(|group| group["hooks"].as_array().into_iter().flatten().any(is_ours))
}

/// What a change to the settings did: the file, and each event it was added to or removed from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HooksChange {
    pub file: String,
    pub changed: Vec<String>,
}

/// Add atm's hook to each of [`HOOK_EVENTS`] it isn't on yet, in the settings `file` (the runtime's harnesses find
/// it: [`crate::agents::Harnesses::hooks_file`]). Again changes nothing; the other hooks and settings stay as they
/// were, in their order.
///
/// # Errors
/// The settings file isn't a JSON object, or can't be read or written.
pub fn install_hooks(file: &Path) -> Result<HooksChange> {
    let mut settings = read_settings(file)?;
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(hooks) = hooks else {
        return Err(Error::Invalid(format!(
            "{}: `hooks` isn't an object; atm leaves it alone",
            file.shown()
        )));
    };
    let mut changed = Vec::new();
    for event in HOOK_EVENTS {
        let groups = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(Vec::new()));
        if has_ours(groups) {
            continue;
        }
        let Value::Array(groups) = groups else {
            return Err(Error::Invalid(format!(
                "{}: `hooks.{event}` isn't a list; atm leaves it alone",
                file.shown()
            )));
        };
        groups.push(json!({
            "hooks": [{"type": "command", "command": HOOK_COMMAND, "timeout": HOOK_TIMEOUT_SECS}]
        }));
        changed.push(event.to_string());
    }
    if !changed.is_empty() {
        write_settings(file, &settings)?;
    }
    Ok(HooksChange {
        file: file.shown(),
        changed,
    })
}

/// Remove atm's hook from every event in the settings `file`: its entries only (a group left empty goes, an event left
/// with none too, `hooks` left empty too); nothing else changes. No file, or none of atm's: nothing.
///
/// # Errors
/// The settings file isn't a JSON object, or can't be read or written.
pub fn uninstall_hooks(file: &Path) -> Result<HooksChange> {
    let mut settings = read_settings(file)?;
    let mut changed = Vec::new();
    if let Some(Value::Object(hooks)) = settings.get_mut("hooks") {
        for (event, groups) in hooks.iter_mut() {
            let Value::Array(list) = groups else { continue };
            let before = list.clone();
            for group in list.iter_mut() {
                if let Some(Value::Array(entries)) = group.get_mut("hooks") {
                    entries.retain(|h| !is_ours(h));
                }
            }
            list.retain(|g| !g["hooks"].as_array().is_some_and(Vec::is_empty));
            if *list != before {
                changed.push(event.clone());
            }
        }
        hooks.retain(|event, groups| {
            !(changed.contains(event) && groups.as_array().is_some_and(Vec::is_empty))
        });
        if hooks.is_empty() && !changed.is_empty() {
            settings.remove("hooks");
        }
    }
    if !changed.is_empty() {
        write_settings(file, &settings)?;
    }
    Ok(HooksChange {
        file: file.shown(),
        changed,
    })
}

/// The events atm's hook is on in the settings `file`, and the file as said; an unreadable file counts as none.
#[must_use]
pub fn hooks_status(file: &Path) -> (String, Vec<String>) {
    let settings = read_settings(file).unwrap_or_default();
    let on = HOOK_EVENTS
        .iter()
        .filter(|event| {
            has_ours(
                &settings
                    .get("hooks")
                    .map_or(Value::Null, |h| h[**event].clone()),
            )
        })
        .map(|e| (*e).to_string())
        .collect();
    (file.shown(), on)
}

#[cfg(test)]
mod tests;
