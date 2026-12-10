//! One atm's configuration on one machine (ADR-013 §5): its state folder, where its workspaces are kept, its clock and
//! its environment. A front end builds one where it starts and hands it down; below it, projects and workspaces are
//! opened through it, so a test builds one of its own parts (a workspace store in memory, a fake environment) and
//! nothing it runs reads or writes the user's.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::config::variable_name;
use atm_common::home::{STATE_DIR_KEY, absolute, state_dir_in};
use atm_common::{
    Clock, ConfigFile, ConfigValues, Environment, Error, Result, SystemClock, SystemEnvironment,
};
use atm_db::{FileWorkspaceStore, WorkspaceStore};

use crate::{Project, Workspaces};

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

/// atm's configuration: what a project or a workspace opened through it is given.
#[derive(Clone)]
pub struct AtmConfig {
    state_dir: PathBuf,
    workspaces: Arc<dyn WorkspaceStore>,
    clock: Arc<dyn Clock>,
    environment: Arc<dyn Environment>,
}

impl AtmConfig {
    /// A real run's, in the process's environment: each key from `parameters` (the program's options), else its
    /// environment variable, else the config file, else its default. With no file and nothing set, it is atm as it
    /// always was: its state folder the platform's, its workspaces in files there.
    ///
    /// # Errors
    /// A config file that can't be read, a value atm can't work with.
    pub fn load(parameters: &ConfigValues) -> Result<Self> {
        Self::load_in(Arc::new(SystemEnvironment), parameters)
    }

    /// [`AtmConfig::load`], in `environment`.
    ///
    /// # Errors
    /// As [`AtmConfig::load`].
    pub fn load_in(environment: Arc<dyn Environment>, parameters: &ConfigValues) -> Result<Self> {
        let file = ConfigFile::read_in(&*environment)?;
        let state_dir = match parameters.get(STATE_DIR_KEY) {
            Some(given) => absolute(Path::new(given)),
            None => state_dir_in(&*environment),
        };
        let store = parameters
            .get(WORKSPACES_STORE_KEY)
            .map(String::from)
            .or_else(|| environment.var(&variable_name(WORKSPACES_STORE_KEY)))
            .or_else(|| file.values.get(WORKSPACES_STORE_KEY).map(String::from));
        match store.as_deref() {
            None | Some(FILES) => {}
            Some(other) => {
                return Err(Error::Invalid(format!(
                    "{WORKSPACES_STORE_KEY} = {other}: atm keeps workspaces in {FILES} only"
                )));
            }
        }
        let workspaces = Arc::new(FileWorkspaceStore::at(&state_dir));
        Ok(Self::new(state_dir, workspaces).with_environment(environment))
    }

    /// The configuration of these parts: atm's state folder and the store its workspaces are kept in, on the system's
    /// clock in the process's environment until given others.
    #[must_use]
    pub fn new(state_dir: PathBuf, workspaces: Arc<dyn WorkspaceStore>) -> Self {
        Self {
            state_dir,
            workspaces,
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
        }
    }

    /// The same, on `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The same, in `environment`.
    #[must_use]
    pub fn with_environment(mut self, environment: Arc<dyn Environment>) -> Self {
        self.environment = environment;
        self
    }

    /// atm's state folder.
    #[must_use]
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// Where the workspaces are kept.
    #[must_use]
    pub fn workspace_store(&self) -> &Arc<dyn WorkspaceStore> {
        &self.workspaces
    }

    /// Its clock.
    #[must_use]
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// The workspaces. Each call is a set of its own, with its own summaries: a front end keeps one.
    #[must_use]
    pub fn workspaces(&self) -> Workspaces {
        Workspaces::of(self.clone())
    }

    /// The project at or above `folder` ([`Project::open`]), on this clock and environment and with this state folder.
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn open_project(&self, folder: &Path) -> Result<Project> {
        Ok(self.given(Project::open(folder)?))
    }

    /// The project at or above `folder`, read tolerantly ([`Project::open_tolerant`]), as [`AtmConfig::open_project`].
    ///
    /// # Errors
    /// As [`Project::open_tolerant`].
    pub fn open_project_tolerant(&self, folder: &Path) -> Result<Project> {
        Ok(self.given(Project::open_tolerant(folder)?))
    }

    fn given(&self, project: Project) -> Project {
        project
            .with_clock(Arc::clone(&self.clock))
            .with_environment(Arc::clone(&self.environment))
            .with_state_dir(self.state_dir.clone())
    }
}

#[cfg(test)]
mod tests;
