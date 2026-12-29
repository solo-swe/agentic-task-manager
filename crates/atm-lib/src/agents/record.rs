use std::path::PathBuf;

use atm_common::skills::Skill;
use atm_common::{ConfigEntry, ConfigValues, Result};
use atm_db::state_files::{config_or_default, move_to_config, write_config};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use super::{SkillCopy, SkillFolder, SkillScope, UserFolders};

const RECORD: &str = "agents.conf";
const JSON_RECORD: &str = "agents.json";
const INSTALLED: &str = "installed";
const HARNESS: &str = "harness";
const SKILL: &str = "skill";
const HOW: &str = "how";
const SCOPE: &str = "scope";
const VERSION: &str = "version";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct RecordedSkill {
    path: String,
    keys: ConfigValues,
}

impl RecordedSkill {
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

    pub(super) fn path(&self) -> &str {
        &self.path
    }

    pub(super) fn folder(&self) -> Option<&str> {
        self.keys.get(HARNESS)
    }

    pub(super) fn scope(&self) -> Option<&str> {
        self.keys.get(SCOPE)
    }

    pub(super) fn version(&self) -> Option<&str> {
        self.keys.get(VERSION)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SkillRecord {
    entries: Vec<RecordedSkill>,
}

struct EarlierSkillEntry {
    texts: Vec<(String, String)>,
}

impl<'de> Deserialize<'de> for EarlierSkillEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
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

#[derive(Deserialize)]
struct EarlierSkillRecord {
    #[serde(default, deserialize_with = "atm_common::lenient_elements")]
    installed: Vec<EarlierSkillEntry>,
}

fn config_of_json(text: &str) -> Option<ConfigValues> {
    let entries: Vec<ConfigEntry> = match serde_json::from_str::<EarlierSkillRecord>(text) {
        Ok(record) => record.installed,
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

    pub(super) fn of(entries: Vec<RecordedSkill>) -> Self {
        Self { entries }
    }

    pub(super) fn into_entries(self) -> Vec<RecordedSkill> {
        self.entries
    }

    pub(super) fn at(&self, path: &str) -> Option<&RecordedSkill> {
        self.entries.iter().find(|e| e.path() == path)
    }

    pub(super) fn put(&mut self, entry: RecordedSkill) {
        self.entries.retain(|e| e.path() != entry.path());
        self.entries.push(entry);
    }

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
