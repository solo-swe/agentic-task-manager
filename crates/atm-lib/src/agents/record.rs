//! What `atm agents install` wrote, recorded in atm's state folder (`agents.conf`, config; `agents.json`, an earlier
//! atm's, moved to it when first met): uninstall removes exactly that, and status tells atm's skills from someone
//! else's by it.
//!
//! ```text
//! installed.0 = /home/me/.claude/skills/atm-do-task
//! installed.0.harness = claude
//! installed.0.how = link
//! installed.0.scope = user
//! installed.0.skill = atm-do-task
//! installed.0.version = 0.52.0
//! ```

use std::path::PathBuf;

use atm_common::skills::Skill;
use atm_common::{ConfigEntry, ConfigValues, Result};
use atm_db::state_files::{config_or_default, move_to_config, write_config};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use super::{SkillCopy, SkillFolder, SkillScope, UserFolders};

/// Where atm records what it installed, in its state folder.
const RECORD: &str = "agents.conf";
/// Where an earlier atm recorded it.
const JSON_RECORD: &str = "agents.json";
/// The record's list of entries.
const INSTALLED: &str = "installed";
/// An entry's keys, under it.
const HARNESS: &str = "harness";
const SKILL: &str = "skill";
const HOW: &str = "how";
const SCOPE: &str = "scope";
const VERSION: &str = "version";

/// One skill install put in a skill folder, as the record has it: its path, and its keys as stored, so a key another
/// version of atm wrote stays when this one writes the record again.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RecordedSkill {
    path: String,
    keys: ConfigValues,
}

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
        Self {
            path: path.to_string(),
            keys: ConfigValues::default()
                .with(HARNESS, folder.id)
                .with(SKILL, skill.name)
                .with(HOW, how.name())
                .with(SCOPE, scope.name())
                .with(VERSION, version),
        }
    }

    /// The entry a config list entry is: none without a path.
    fn from_config(entry: &ConfigEntry) -> Option<Self> {
        Some(Self {
            path: entry.value.clone()?,
            keys: entry.keys.clone(),
        })
    }

    fn to_config(&self) -> ConfigEntry {
        ConfigEntry {
            value: Some(self.path.clone()),
            keys: self.keys.clone(),
        }
    }

    /// The entry an earlier atm's is: its fields that are text; none without a path.
    fn from_earlier(entry: EarlierSkillEntry) -> Option<Self> {
        let mut path = None;
        let mut keys = ConfigValues::default();
        for (field, text) in entry.texts {
            if field == "path" {
                path = Some(text);
            } else {
                let _ = keys.set(&field, &text);
            }
        }
        Some(Self { path: path?, keys })
    }

    /// Where it is, as atm shows paths: what the record is keyed by.
    pub(super) fn path(&self) -> &str {
        &self.path
    }

    /// The ID of the skill folder it is in.
    pub(super) fn folder(&self) -> Option<&str> {
        self.keys.get(HARNESS)
    }

    /// Whose skills it is among: `user` or `project`.
    pub(super) fn scope(&self) -> Option<&str> {
        self.keys.get(SCOPE)
    }

    /// The atm version that put it there.
    pub(super) fn version(&self) -> Option<&str> {
        self.keys.get(VERSION)
    }
}

/// What install wrote, entry by entry. A record that can't be read is an empty one: an install starts it again.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SkillRecord {
    entries: Vec<RecordedSkill>,
}

/// An entry of an earlier atm's `agents.json`: its fields that are text, in its order (what else it holds is
/// dropped).
struct EarlierSkillEntry {
    texts: Vec<(String, String)>,
}

impl<'de> Deserialize<'de> for EarlierSkillEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        /// A field's value: a text, or anything else.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum FieldValue {
            Text(String),
            Other(IgnoredAny),
        }
        struct EntryVisitor;
        impl<'de> Visitor<'de> for EntryVisitor {
            type Value = EarlierSkillEntry;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut texts = Vec::new();
                while let Some((field, value)) = map.next_entry::<String, FieldValue>()? {
                    if let FieldValue::Text(text) = value {
                        texts.push((field, text));
                    }
                }
                Ok(EarlierSkillEntry { texts })
            }
        }
        deserializer.deserialize_map(EntryVisitor)
    }
}

/// An earlier atm's `agents.json`: its entries that are objects.
#[derive(Deserialize)]
struct EarlierSkillRecord {
    #[serde(default, deserialize_with = "atm_common::lenient_elements")]
    installed: Vec<EarlierSkillEntry>,
}

/// What an earlier atm's `agents.json` text holds as config, to move it: none when it isn't JSON.
fn config_of_json(text: &str) -> Option<ConfigValues> {
    let entries: Vec<ConfigEntry> = match serde_json::from_str::<EarlierSkillRecord>(text) {
        Ok(record) => record.installed,
        // JSON that isn't an object, or whose `installed` isn't a list: nothing to move
        Err(error) if error.is_data() => Vec::new(),
        Err(_) => return None,
    }
    .into_iter()
    .filter_map(RecordedSkill::from_earlier)
    .map(|entry| entry.to_config())
    .collect();
    let mut values = ConfigValues::default();
    let _ = values.set_list(INSTALLED, &entries);
    Some(values)
}

impl SkillRecord {
    fn path(folders: &UserFolders) -> PathBuf {
        let file = folders.state.join(RECORD);
        move_to_config(&folders.state.join(JSON_RECORD), &file, config_of_json);
        file
    }

    /// The record in `folders`' state folder: its entries that have a path; none when it can't be read.
    pub(super) fn read(folders: &UserFolders) -> Self {
        let values = config_or_default(&Self::path(folders));
        Self {
            entries: values
                .list(INSTALLED)
                .iter()
                .filter_map(RecordedSkill::from_config)
                .collect(),
        }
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
        self.entries.sort_by(|a, b| a.path().cmp(b.path()));
        let entries: Vec<ConfigEntry> = self.entries.iter().map(RecordedSkill::to_config).collect();
        let mut values = ConfigValues::default();
        values.set_list(INSTALLED, &entries)?;
        write_config(&Self::path(folders), &values)
    }
}

#[cfg(test)]
mod tests;
