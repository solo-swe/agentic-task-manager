//! One atm's configuration on one machine (ADR-013 §5): what was resolved, as values, from the program's parameters,
//! `ATM_` variables, the config file and the defaults. What a running atm has (its stores, clock, environment, the
//! schemes it opens projects by) is its [`crate::AtmRuntime`], built from this.

use std::path::{Path, PathBuf};

use atm_common::config::variable_name;
use atm_common::home::{STATE_DIR_KEY, absolute, state_dir_in};
use atm_common::{ConfigFile, ConfigValues, Environment, Error, Result, SystemEnvironment};

/// The key naming where the workspaces are kept: `files`, in the state folder (the default, and the only one yet).
pub const WORKSPACES_STORE_KEY: &str = "workspaces.store";
/// The workspaces kept in the state folder's files.
pub const FILES: &str = "files";
/// The keys this atm reads from its config file.
pub const KNOWN_KEYS: [&str; 2] = [STATE_DIR_KEY, WORKSPACES_STORE_KEY];

/// What `atm doctor` says of the user's config file, as `environment` names it: why it can't be read, or the keys it
/// has that this atm doesn't know. Nothing when there is none or all is well.
#[must_use]
pub fn config_file_warnings(environment: &dyn Environment) -> Vec<String> {
    match ConfigFile::read_in(environment) {
        Err(e) => vec![e.to_string()],
        Ok(ConfigFile {
            file: Some(file),
            values,
        }) => unknown_keys_warning(&file, &values.unknown_keys(&KNOWN_KEYS))
            .into_iter()
            .collect(),
        Ok(_) => Vec::new(),
    }
}

/// The warning for a config file's keys this atm doesn't know (a newer atm's, or a typo), which it ignores; none
/// without any.
#[must_use]
pub fn unknown_keys_warning(file: &Path, keys: &[String]) -> Option<String> {
    let (first, rest) = keys.split_first()?;
    let (named, it) = if rest.is_empty() {
        (format!("the key {first}"), "it")
    } else {
        (format!("the keys {}", keys.join(", ")), "them")
    };
    Some(format!(
        "{}: atm doesn't know {named} (a newer atm's, or a typo?) and ignores {it}",
        atm_common::PathText::shown(file)
    ))
}

/// atm's configuration, as values: every one a running atm needs, each resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtmConfig {
    state_dir: PathBuf,
}

impl AtmConfig {
    /// A real run's, in the process's environment: each key from `parameters` (the program's options), else its
    /// environment variable, else the config file, else its default. With no file and nothing set, it is atm as it
    /// always was: its state folder the platform's, its workspaces in files there.
    ///
    /// # Errors
    /// A config file that can't be read, a value atm can't work with.
    pub fn load(parameters: &ConfigValues) -> Result<Self> {
        Self::load_in(&SystemEnvironment, parameters)
    }

    /// [`AtmConfig::load`], in `environment`.
    ///
    /// # Errors
    /// As [`AtmConfig::load`].
    pub fn load_in(environment: &dyn Environment, parameters: &ConfigValues) -> Result<Self> {
        let file = ConfigFile::read_in(environment)?;
        let state_dir = match parameters.get(STATE_DIR_KEY) {
            Some(given) => absolute(Path::new(given)),
            None => state_dir_in(environment),
        };
        let store = parameters
            .get(WORKSPACES_STORE_KEY)
            .map(String::from)
            .or_else(|| environment.var(&variable_name(WORKSPACES_STORE_KEY)))
            .or_else(|| file.values.get(WORKSPACES_STORE_KEY).map(String::from));
        match store.as_deref() {
            None | Some(FILES) => Ok(Self::new(state_dir)),
            Some(other) => Err(Error::Invalid(format!(
                "{WORKSPACES_STORE_KEY} = {other}: atm keeps workspaces in {FILES} only"
            ))),
        }
    }

    /// The configuration with this state folder, its workspaces kept in files there.
    #[must_use]
    pub fn new(state_dir: PathBuf) -> Self {
        Self { state_dir }
    }

    /// atm's state folder.
    #[must_use]
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }
}

#[cfg(test)]
mod tests;
