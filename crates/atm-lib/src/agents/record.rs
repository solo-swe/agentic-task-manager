//! What `atm agents install` wrote, recorded in atm's state folder (`agents.json`): uninstall removes exactly that,
//! and status tells atm's skills from someone else's by it.

use std::fs;
use std::path::PathBuf;

use atm_common::PathText;
use atm_common::home::{ensure_home, write_text_atomic};
use atm_common::json_text::to_json;
use atm_common::skills::Skill;
use atm_common::{Error, Result};
use serde_json::{Map, Value, json};

use super::{SkillCopy, SkillFolder, SkillScope, UserFolders};

/// Where atm records what it installed, in its state folder.
const RECORD: &str = "agents.json";

/// One skill install put in a skill folder, as the record has it: kept whole as stored, so a field another version of
/// atm wrote stays when this one writes the record again. Its fields are read as texts, a value of another type as none.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RecordedSkill(Map<String, Value>);

impl RecordedSkill {
    /// The entry for `skill`, put at `path` in `folder` for `scope`, as `how`, by atm `version`.
    pub(super) fn new(
        path: &str,
        folder: &SkillFolder,
        skill: &Skill,
        how: SkillCopy,
        scope: SkillScope,
        version: &str,
    ) -> Self {
        let entry = json!({
            "path": path, "harness": folder, "skill": skill, "how": how, "scope": scope, "version": version
        });
        Self(entry.as_object().cloned().unwrap_or_default())
    }

    fn text(&self, field: &str) -> Option<&str> {
        self.0.get(field).and_then(Value::as_str)
    }

    /// Where it is, as atm shows paths: what the record is keyed by.
    pub(super) fn path(&self) -> &str {
        self.text("path").unwrap_or_default()
    }

    /// The ID of the skill folder it is in.
    pub(super) fn folder(&self) -> Option<&str> {
        self.text("harness")
    }

    /// Whose skills it is among: `user` or `project`.
    pub(super) fn scope(&self) -> Option<&str> {
        self.text("scope")
    }

    /// The atm version that put it there.
    pub(super) fn version(&self) -> Option<&str> {
        self.text("version")
    }
}

/// What install wrote, entry by entry. A record that can't be read is an empty one: an install starts it again.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SkillRecord {
    entries: Vec<RecordedSkill>,
}

impl SkillRecord {
    fn path(folders: &UserFolders) -> PathBuf {
        folders.state.join(RECORD)
    }

    /// The record in `folders`' state folder: its entries that have a path; none when it can't be read.
    pub(super) fn read(folders: &UserFolders) -> Self {
        let data = fs::read_to_string(Self::path(folders))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());
        let entries = data
            .as_ref()
            .and_then(|d| d.get("installed"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .filter(|e| e.get("path").is_some_and(Value::is_string))
            .map(|e| RecordedSkill(e.clone()))
            .collect();
        Self { entries }
    }

    /// The record of these entries.
    pub(super) fn of(entries: Vec<RecordedSkill>) -> Self {
        Self { entries }
    }

    /// Its entries.
    pub(super) fn into_entries(self) -> Vec<RecordedSkill> {
        self.entries
    }

    /// The entry for what is at `path`, if atm put it there.
    pub(super) fn at(&self, path: &str) -> Option<&RecordedSkill> {
        self.entries.iter().find(|e| e.path() == path)
    }

    /// `entry` is recorded, in place of what was at its path.
    pub(super) fn put(&mut self, entry: RecordedSkill) {
        self.entries.retain(|e| e.path() != entry.path());
        self.entries.push(entry);
    }

    /// Written to `folders`' state folder, its entries by path.
    ///
    /// # Errors
    /// A state folder or file that can't be written.
    pub(super) fn write(mut self, folders: &UserFolders) -> Result<()> {
        ensure_home(&folders.state)
            .map_err(|e| Error::failed(format!("can't make {}: {e}", folders.state.shown())))?;
        self.entries.sort_by(|a, b| a.path().cmp(b.path()));
        let installed: Vec<Value> = self
            .entries
            .into_iter()
            .map(|e| Value::Object(e.0))
            .collect();
        let path = Self::path(folders);
        write_text_atomic(&path, &(to_json(&json!({"installed": installed})) + "\n"))
            .map_err(|e| Error::failed(format!("can't write {}: {e}", path.shown())))
    }
}

#[cfg(test)]
mod tests;
