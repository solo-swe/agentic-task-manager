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
