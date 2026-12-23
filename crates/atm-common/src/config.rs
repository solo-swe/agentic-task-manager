//! atm's configuration (ADR-013 §5): plain `key = value` lines with dotted keys, in a file of the user's
//! (`ATM_CONFIG`, else `atm/config` in the platform's config folder), each key also settable by its own environment
//! variable (`ATM_` and the key in capitals, `_` for `.` and `-`: `state.dir` is `ATM_STATE_DIR`).
//!
//! ```text
//! # Where atm keeps its state
//! state.dir = ~/atm-state
//! workspaces.store = files
//! ```
//!
//! A key this atm doesn't know is kept and ignored, so a file written for a newer atm still works in an older one.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::{Environment, Error, PathText, Result};

/// The variable naming the config file, over the platform's.
pub const CONFIG_VARIABLE: &str = "ATM_CONFIG";
/// The config file's folder in the platform's config folder, and its name there.
pub const CONFIG_PLACE: [&str; 2] = ["atm", "config"];
/// A config file larger than this is refused unread.
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// Keys and their values, as a config file or a program's parameters give them; a key once. A value set empty is
/// as if not set, as an empty environment variable is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigValues(BTreeMap<String, String>);

impl ConfigValues {
    /// The values of a config file's text: a line is `key = value`, blank, or a `#` comment.
    ///
    /// # Errors
    /// `Invalid`, naming the line: one without `=`, a key that isn't one, a key given twice.
    pub fn parse(text: &str) -> Result<Self> {
        let mut values = BTreeMap::new();
        let mut lines = BTreeMap::new();
        for (n, line) in text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(Error::Invalid(format!("line {n}: not `key = value`")));
            };
            let key = key.trim();
            if !valid_key(key) {
                return Err(Error::Invalid(format!(
                    "line {n}: {key:?} isn't a key (dotted words of a-z, 0-9, _ and -)"
                )));
            }
            if let Some(first) = lines.insert(key.to_string(), n) {
                return Err(Error::Invalid(format!(
                    "line {n}: {key} is given on line {first} already"
                )));
            }
            values.insert(key.to_string(), value.trim().to_string());
        }
        Ok(Self(values))
    }

    /// These values (a program's parameters, a test's configuration).
    ///
    /// # Errors
    /// `Invalid`: a key that isn't one.
    pub fn of(pairs: &[(&str, &str)]) -> Result<Self> {
        let mut values = BTreeMap::new();
        for (key, value) in pairs {
            if !valid_key(key) {
                return Err(Error::Invalid(format!("{key:?} isn't a configuration key")));
            }
            values.insert((*key).to_string(), (*value).to_string());
        }
        Ok(Self(values))
    }

    /// Key `key`'s value, if it is set.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// The keys given, sorted.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// The same, `key` set to `value` (in the place of what it had).
    ///
    /// # Panics
    /// `key` isn't a configuration key: the caller's constant is wrong.
    #[must_use]
    pub fn with(mut self, key: &'static str, value: &str) -> Self {
        assert!(valid_key(key), "{key:?} isn't a configuration key");
        self.0.insert(key.to_string(), value.to_string());
        self
    }

    /// The keys given that aren't among `known`: a newer atm's, or a typo, for `atm doctor` to name.
    #[must_use]
    pub fn unknown_keys(&self, known: &[&str]) -> Vec<String> {
        self.keys()
            .filter(|key| !known.contains(key))
            .map(String::from)
            .collect()
    }

    /// Whether it gives no key.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The values under the namespace `prefix`, the prefix and its dot taken off their keys: `atm.db.params` of
    /// `atm.db.params.database = tasks` gives `database = tasks`.
    #[must_use]
    pub fn section(&self, prefix: &str) -> Self {
        let lead = format!("{prefix}.");
        Self(
            self.0
                .iter()
                .filter_map(|(key, value)| {
                    Some((key.strip_prefix(&lead)?.to_string(), value.clone()))
                })
                .collect(),
        )
    }

    /// The ordered list under `prefix`: its entries are indexed keys (`prefix.0 = p1`, `prefix.1 = p2`), each with
    /// sub-keys of its own (`prefix.0.name`), in the order of their indexes. A key whose index isn't a number is no
    /// entry's.
    #[must_use]
    pub fn list(&self, prefix: &str) -> Vec<ConfigEntry> {
        let mut entries: BTreeMap<u64, ConfigEntry> = BTreeMap::new();
        for (key, value) in &self.section(prefix).0 {
            let (index, rest) = key.split_once('.').unwrap_or((key, ""));
            let Ok(index) = index.parse::<u64>() else {
                continue;
            };
            let entry = entries.entry(index).or_default();
            if rest.is_empty() {
                entry.value = Some(value.clone()).filter(|v| !v.is_empty());
            } else {
                entry.keys.0.insert(rest.to_string(), value.clone());
            }
        }
        entries.into_values().collect()
    }

    /// `key` set to `value`, in the place of what it had: a value is one line, so a line break in it is a space.
    ///
    /// # Errors
    /// `Invalid`: `key` isn't a configuration key.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(Error::Invalid(format!("{key:?} isn't a configuration key")));
        }
        let line = value.replace(['\r', '\n'], " ");
        self.0.insert(key.to_string(), line.trim().to_string());
        Ok(())
    }

    /// `key` set to `value` when there is one, else unset.
    ///
    /// # Errors
    /// As [`Self::set`].
    pub fn set_or_remove(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        if let Some(value) = value {
            return self.set(key, value);
        }
        self.0.remove(key);
        Ok(())
    }

    /// The namespace `prefix` emptied: `prefix` itself and every key under it go.
    pub fn clear(&mut self, prefix: &str) {
        let lead = format!("{prefix}.");
        self.0
            .retain(|key, _| key != prefix && !key.starts_with(&lead));
    }

    /// The namespace `prefix` holds `section` and nothing else: each of its keys under the prefix.
    ///
    /// # Errors
    /// `Invalid`: `prefix` isn't a configuration key.
    pub fn set_section(&mut self, prefix: &str, section: &Self) -> Result<()> {
        if !valid_key(prefix) {
            return Err(Error::Invalid(format!(
                "{prefix:?} isn't a configuration key"
            )));
        }
        self.clear(prefix);
        for (key, value) in &section.0 {
            self.0.insert(format!("{prefix}.{key}"), value.clone());
        }
        Ok(())
    }

    /// The list under `prefix` is `entries`, indexed from 0 in their order ([`Self::list`]), and nothing else.
    ///
    /// # Errors
    /// `Invalid`: `prefix` isn't a configuration key.
    pub fn set_list(&mut self, prefix: &str, entries: &[ConfigEntry]) -> Result<()> {
        if !valid_key(prefix) {
            return Err(Error::Invalid(format!(
                "{prefix:?} isn't a configuration key"
            )));
        }
        self.clear(prefix);
        for (index, entry) in entries.iter().enumerate() {
            if let Some(value) = &entry.value {
                self.set(&format!("{prefix}.{index}"), value)?;
            }
            for (key, value) in &entry.keys.0 {
                self.0
                    .insert(format!("{prefix}.{index}.{key}"), value.clone());
            }
        }
        Ok(())
    }

    /// Its text as a config file holds it, a `key = value` line each, by key: what [`Self::parse`] reads back the same.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for (key, value) in &self.0 {
            text.push_str(key);
            text.push_str(" = ");
            text.push_str(value);
            text.push('\n');
        }
        text
    }
}

/// One entry of an ordered list in config ([`ConfigValues::list`]): its own value (`prefix.0 = p1`) and its sub-keys
/// (`prefix.0.name = Website`, as `name = Website`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigEntry {
    pub value: Option<String>,
    pub keys: ConfigValues,
}

/// Whether `key` is a configuration key: words of lowercase letters, digits, `_` and `-`, joined by dots.
#[must_use]
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.split('.').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        })
}

/// The environment variable that sets `key`: `ATM_` and the key in capitals, `_` for `.` and `-`.
#[must_use]
pub fn variable_name(key: &str) -> String {
    let name: String = key
        .chars()
        .map(|c| match c {
            '.' | '-' => '_',
            c => c.to_ascii_uppercase(),
        })
        .collect();
    format!("ATM_{name}")
}

/// The user's config file, as read: where it is (none when the environment names no place for one) and what it says
/// (nothing when it isn't there).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigFile {
    /// Where it is, or would be
    pub file: Option<PathBuf>,
    /// What it says
    pub values: ConfigValues,
}

impl ConfigFile {
    /// The config file `environment` names: `ATM_CONFIG`, else `atm/config` in its config folder. A file that isn't
    /// there is empty.
    ///
    /// # Errors
    /// `Invalid`, naming the file: not a plain file, too large, not readable, or not `key = value` lines.
    pub fn read_in(environment: &dyn Environment) -> Result<Self> {
        let Some(file) = place_in(environment) else {
            return Ok(Self::default());
        };
        let refuse = |why: &str| Error::Invalid(format!("{}: {why}", file.shown()));
        let values = match std::fs::metadata(&file) {
            Err(_) => ConfigValues::default(),
            Ok(meta) if !meta.is_file() => return Err(refuse("not a file")),
            Ok(meta) if meta.len() > MAX_CONFIG_BYTES => {
                return Err(refuse("too large for a config file"));
            }
            Ok(_) => {
                let text = std::fs::read_to_string(&file).map_err(|e| refuse(&e.to_string()))?;
                ConfigValues::parse(&text).map_err(|e| refuse(&e.to_string()))?
            }
        };
        Ok(Self {
            file: Some(file),
            values,
        })
    }

    /// Key `key` as a path: `~` the home folder `home`, and a relative path from the file's folder.
    #[must_use]
    pub fn path(&self, key: &str, home: Option<&Path>) -> Option<PathBuf> {
        let value = self.values.get(key)?;
        let path = crate::home::expand(Path::new(value), home);
        Some(match self.file.as_deref().and_then(Path::parent) {
            Some(folder) if path.is_relative() => folder.join(path),
            _ => path,
        })
    }
}

fn place_in(environment: &dyn Environment) -> Option<PathBuf> {
    if let Some(named) = environment.var(CONFIG_VARIABLE) {
        let home = environment.home_folder();
        return Some(crate::home::absolute(&crate::home::expand(
            Path::new(&named),
            home.as_deref(),
        )));
    }
    let [folder, name] = CONFIG_PLACE;
    Some(environment.config_folder()?.join(folder).join(name))
}

#[cfg(test)]
mod tests;
